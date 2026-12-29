use bigdecimal::BigDecimal;
use chrono::{DateTime, Utc};
use spendsense_app::{
    account::{AccountChange, AccountError, AccountStatus, AccountStore, Accounts, CurrencySetup},
    credit_card::*,
    identity::{CompleteFields, Identity, IdentityStore},
    transaction::*,
    transfer::{TransferDraft, TransferPatch, TransferStore},
};
use spendsense_postgres::{Postgres, open_first_statement};
use sqlx::PgPool;
use std::sync::Arc;
fn time(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s).unwrap().to_utc()
}
async fn fixture(pool: PgPool) -> (Arc<Postgres>, i64, i64, i64) {
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    let identity = Identity {
        issuer: "https://statements.test/".into(),
        subject: "owner".into(),
    };
    let u = db
        .provision(&identity, "owner@statements.test")
        .await
        .unwrap();
    db.complete(
        &identity,
        &CompleteFields {
            username: "owner".into(),
            first_name: "Card".into(),
            last_name: "Owner".into(),
        },
    )
    .await
    .unwrap();
    let mut tx = pool.begin().await.unwrap();
    let card:i64=sqlx::query_scalar("INSERT INTO account(name,account_type_id,person_id) SELECT 'Historical test card',t.id,p.id FROM account_type t CROSS JOIN person p WHERE t.category='credit' AND p.user_id=$1 AND p.is_self RETURNING account.id")
        .bind(u.id).fetch_one(&mut *tx).await.unwrap();
    sqlx::query(
        "INSERT INTO account_currency(account_id,currency_id,is_primary) VALUES($1,2,true)",
    )
    .bind(card)
    .execute(&mut *tx)
    .await
    .unwrap();
    // Historical origin is fixture-only; production HTTP always starts at actual creation.
    sqlx::query("INSERT INTO credit_card_settings(account_id,credit_limit,closing_day,due_days_after_close,billing_timezone,created_at) VALUES($1,20000,20,20,'America/Mexico_City','2025-01-10T18:00:00Z')")
        .bind(card).execute(&mut *tx).await.unwrap();
    open_first_statement(&mut tx, u.id, card).await.unwrap();
    tx.commit().await.unwrap();
    let category: i64 = sqlx::query_scalar(
        "SELECT id FROM category WHERE type='expense' AND is_system ORDER BY id LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    (db, u.id, card, category)
}
fn filter(card: i64, status: Option<StatementStatus>) -> StatementFilter {
    StatementFilter {
        account_id: card,
        currency_id: Some(2),
        status,
        limit: 100,
        offset: 0,
    }
}
async fn draft(db: &Postgres, user: i64, card: i64) -> Statement {
    db.statements(user, filter(card, Some(StatementStatus::Draft)))
        .await
        .unwrap()
        .items
        .into_iter()
        .next()
        .unwrap()
}
fn expense(card: i64, category: i64, amount: i64, date: &str, label: &str) -> TransactionDraft {
    TransactionDraft {
        account_id: card,
        currency_id: 2,
        kind: TransactionType::Expense,
        category_id: Some(category),
        adjustment_direction: None,
        amount: amount.into(),
        transaction_date: time(date),
        description: label.into(),
        notes: None,
    }
}
async fn buy(
    db: &Arc<Postgres>,
    user: i64,
    key: &str,
    v: TransactionDraft,
    count: Option<u16>,
) -> spendsense_app::transaction::Transaction {
    Transactions::new(db.clone())
        .create_with_plan(
            user,
            key,
            TransactionCreate {
                budget_item_id: None,
                final_payment: false,
                fields: v,
                installment_plan: count.map(|installment_count| PlanInput {
                    installment_count,
                    first_billing_date: None,
                    expected_settings_version: 1,
                }),
            },
        )
        .await
        .unwrap()
}
async fn finish(db: &Postgres, user: i64, card: i64) -> Statement {
    let s = draft(db, user, card).await;
    db.close_statement(user, s.id, s.version).await.unwrap()
}
async fn bank(db: &Arc<Postgres>, u: i64) -> i64 {
    Accounts::new(db.clone())
        .create(u, "Bank", None, 1, &[CurrencySetup::zero(2, true)])
        .await
        .unwrap()
        .id
}
fn pay(sid: i64, source: i64, amount: i64) -> PayStatement {
    PayStatement {
        statement_id: sid,
        source_account_id: source,
        amount: amount.into(),
        transfer_date: time("2025-02-10T12:00:00Z"),
        description: Some("Card payment".into()),
        notes: None,
    }
}
async fn incoming(
    db: &Arc<Postgres>,
    u: i64,
    source: i64,
    card: i64,
    amount: i64,
    key: &str,
) -> i64 {
    db.create_transfer(
        u,
        key,
        TransferDraft {
            source_account_id: source,
            source_currency_id: 2,
            source_amount: amount.into(),
            destination_account_id: card,
            destination_currency_id: 2,
            destination_amount: amount.into(),
            exchange_rate: 1.into(),
            transfer_date: time("2025-02-10T12:00:00Z"),
            description: None,
            notes: None,
        },
    )
    .await
    .unwrap()
    .id
}
async fn balance(db: &Postgres, u: i64, account: i64) -> BigDecimal {
    AccountStore::get(db, u, account)
        .await
        .unwrap()
        .unwrap()
        .currencies[0]
        .balance
        .clone()
}

#[sqlx::test(migrations = false)]
async fn partial_then_full_payment_replays_original_result_and_allows_settled_closure(
    pool: PgPool,
) {
    let (db, u, card, c) = fixture(pool.clone()).await;
    let source = bank(&db, u).await;
    buy(
        &db,
        u,
        "purchase",
        expense(card, c, 3800, "2025-01-15T12:00:00-06:00", "Regular"),
        None,
    )
    .await;
    let bill = finish(db.as_ref(), u, card).await;
    let first = db
        .pay_statement(u, "payment-1", pay(bill.id, source, 2000))
        .await
        .unwrap();
    assert_eq!(first.remaining_payment, BigDecimal::from(1800));
    assert_eq!(first.payment_status, "partially_paid");
    assert_eq!(first.credit_impact.current_balance, BigDecimal::from(-3800));
    assert_eq!(
        first.credit_impact.projected_balance,
        BigDecimal::from(-1800)
    );
    assert_eq!(
        balance(db.as_ref(), u, source).await,
        BigDecimal::from(-2000)
    );
    db.update_settings(
        u,
        card,
        SettingsChange {
            expected_version: 1,
            credit_limit: NullablePatch::Set(Some(25000.into())),
        },
    )
    .await
    .unwrap();
    let last = db
        .pay_statement(u, "payment-2", pay(bill.id, source, 1800))
        .await
        .unwrap();
    assert_eq!(last.payment_status, "paid");
    assert_eq!(last.remaining_payment, BigDecimal::from(0));
    assert_eq!(
        db.pay_statement(u, "payment-1", pay(bill.id, source, 2000))
            .await
            .unwrap(),
        first
    );
    assert_eq!(
        db.pay_statement(u, "payment-1", pay(bill.id, source, 2001))
            .await,
        Err(CardError::IdempotencyConflict)
    );
    let current = db.statement(u, bill.id).await.unwrap();
    assert_eq!(current.allocated_payments, BigDecimal::from(3800));
    assert!(!current.is_overdue);
    let page = db.payments(u, bill.id, 1, 0).await.unwrap();
    assert_eq!(page.items.len(), 1);
    assert!(page.has_more);
    let allocated = first.allocation.transfer_id;
    assert_eq!(
        db.update_transfer(
            u,
            allocated,
            TransferPatch {
                description: NullablePatch::Set(Some("Changed".into())),
                ..Default::default()
            }
        )
        .await,
        Err(TransactionError::Card(CardError::AllocationConflict))
    );
    assert_eq!(
        db.delete_transfer(u, allocated).await,
        Err(TransactionError::Card(CardError::AllocationConflict))
    );
    for query in [
        "UPDATE transfer SET notes='Changed' WHERE id=$1",
        "UPDATE financial_transaction SET notes='Changed' WHERE transfer_id=$1",
        "DELETE FROM statement_payment_allocation WHERE transfer_id=$1",
    ] {
        assert!(
            sqlx::query(query)
                .bind(allocated)
                .execute(&pool)
                .await
                .is_err()
        );
    }
    db.change(u, card, AccountChange::SetStatus(AccountStatus::Closed))
        .await
        .unwrap();
    assert_eq!(
        db.pay_statement(u, "payment-1", pay(bill.id, source, 2000))
            .await
            .unwrap(),
        first
    );
    let counts:(i64,i64)=sqlx::query_as("SELECT (SELECT count(*) FROM transfer),(SELECT count(*) FROM financial_transaction WHERE transfer_id IS NOT NULL)").fetch_one(&pool).await.unwrap();
    assert_eq!(counts, (2, 4));
}

#[sqlx::test(migrations = false)]
async fn prepayment_allocation_moves_no_money_and_excess_remains_visible(pool: PgPool) {
    let (db, u, card, c) = fixture(pool.clone()).await;
    let source = bank(&db, u).await;
    buy(
        &db,
        u,
        "purchase",
        expense(card, c, 3800, "2025-01-15T12:00:00-06:00", "Regular"),
        None,
    )
    .await;
    let pending = draft(db.as_ref(), u, card).await;
    let transfer = incoming(&db, u, source, card, 5000, "prepay").await;
    let before = balance(db.as_ref(), u, card).await;
    assert_eq!(before, BigDecimal::from(1200));
    let available = db.unallocated_payments(u, card, 50, 0).await.unwrap();
    assert_eq!(
        available.items[0].unallocated_amount,
        BigDecimal::from(5000)
    );
    assert_eq!(
        db.allocate_payment(
            u,
            "early",
            AllocatePayment {
                statement_id: pending.id,
                transfer_id: transfer,
                amount: 1000.into()
            }
        )
        .await,
        Err(CardError::AllocationConflict)
    );
    let bill = finish(db.as_ref(), u, card).await;
    let result = db
        .allocate_payment(
            u,
            "allocate",
            AllocatePayment {
                statement_id: bill.id,
                transfer_id: transfer,
                amount: 3800.into(),
            },
        )
        .await
        .unwrap();
    assert_eq!(result.payment_status, "paid");
    assert_eq!(
        result.credit_impact.current_balance,
        result.credit_impact.projected_balance
    );
    assert_eq!(balance(db.as_ref(), u, card).await, before);
    assert_eq!(
        balance(db.as_ref(), u, source).await,
        BigDecimal::from(-5000)
    );
    assert_eq!(
        db.unallocated_payments(u, card, 50, 0).await.unwrap().items[0].unallocated_amount,
        BigDecimal::from(1200)
    );
    assert_eq!(
        db.allocate_payment(
            u,
            "allocate",
            AllocatePayment {
                statement_id: bill.id,
                transfer_id: transfer,
                amount: 3800.into()
            }
        )
        .await
        .unwrap(),
        result
    );
    assert_eq!(
        db.payments(u + 10000, bill.id, 50, 0).await.unwrap_err(),
        CardError::NotFound
    );
    assert_eq!(
        db.unallocated_payments(u + 10000, card, 50, 0)
            .await
            .unwrap_err(),
        CardError::NotFound
    );
    let foreign = db
        .provision(
            &Identity {
                issuer: "https://statements.test/".into(),
                subject: "other".into(),
            },
            "other@statements.test",
        )
        .await
        .unwrap();
    assert_eq!(
        db.allocate_payment(
            foreign.id,
            "foreign",
            AllocatePayment {
                statement_id: bill.id,
                transfer_id: transfer,
                amount: 1.into()
            }
        )
        .await,
        Err(CardError::NotFound)
    );
}

#[sqlx::test(migrations = false)]
async fn combined_payment_failure_rolls_back_transfer_movements_receipt_and_allocation(
    pool: PgPool,
) {
    let (db, u, card, c) = fixture(pool.clone()).await;
    let source = bank(&db, u).await;
    buy(
        &db,
        u,
        "purchase",
        expense(card, c, 100, "2025-01-15T12:00:00-06:00", "Regular"),
        None,
    )
    .await;
    let bill = finish(db.as_ref(), u, card).await;
    sqlx::raw_sql("CREATE FUNCTION fail_test_allocation() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'Injected allocation failure'; END $$; CREATE TRIGGER zz_fail_allocation BEFORE INSERT ON statement_payment_allocation FOR EACH ROW EXECUTE FUNCTION fail_test_allocation();").execute(&pool).await.unwrap();
    assert_eq!(
        db.pay_statement(u, "fail", pay(bill.id, source, 100)).await,
        Err(CardError::Storage)
    );
    let counts:(i64,i64,i64,i64)=sqlx::query_as("SELECT (SELECT count(*) FROM transfer),(SELECT count(*) FROM financial_transaction WHERE transfer_id IS NOT NULL),(SELECT count(*) FROM card_operation_receipt),(SELECT count(*) FROM statement_payment_allocation)").fetch_one(&pool).await.unwrap();
    assert_eq!(counts, (0, 0, 0, 0));
    assert_eq!(balance(db.as_ref(), u, card).await, BigDecimal::from(-100));
    assert_eq!(balance(db.as_ref(), u, source).await, BigDecimal::from(0));
    sqlx::query("DROP TRIGGER zz_fail_allocation ON statement_payment_allocation")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        db.pay_statement(u, "excess", pay(bill.id, source, 101))
            .await,
        Err(CardError::AllocationConflict)
    );
    assert_eq!(
        db.pay_statement(u, "fail", pay(bill.id, source, 100))
            .await
            .unwrap()
            .payment_status,
        "paid"
    );
}

#[sqlx::test(migrations = false)]
async fn concurrent_payment_retries_create_one_transfer_and_competing_funds_cannot_overpay(
    pool: PgPool,
) {
    let (db, u, card, c) = fixture(pool.clone()).await;
    let source = bank(&db, u).await;
    buy(
        &db,
        u,
        "purchase",
        expense(card, c, 200, "2025-01-15T12:00:00-06:00", "Regular"),
        None,
    )
    .await;
    let bill = finish(db.as_ref(), u, card).await;
    let (a, b) = tokio::join!(
        db.pay_statement(u, "same", pay(bill.id, source, 100)),
        db.pay_statement(u, "same", pay(bill.id, source, 100))
    );
    assert_eq!(a.unwrap(), b.unwrap());
    let (a, b) = tokio::join!(
        db.pay_statement(u, "finish-a", pay(bill.id, source, 100)),
        db.pay_statement(u, "finish-b", pay(bill.id, source, 100))
    );
    assert_eq!(usize::from(a.is_ok()) + usize::from(b.is_ok()), 1);
    assert_eq!(
        db.statement(u, bill.id).await.unwrap().allocated_payments,
        BigDecimal::from(200)
    );
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM transfer")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 2);
}

#[sqlx::test(migrations = false)]
async fn one_transfer_cannot_overfund_two_bills_and_future_schedule_survives_payment(pool: PgPool) {
    let (db, u, card, c) = fixture(pool.clone()).await;
    let source = bank(&db, u).await;
    let purchase = buy(
        &db,
        u,
        "purchase",
        expense(card, c, 300, "2025-01-15T12:00:00-06:00", "Installments"),
        Some(3),
    )
    .await;
    let first = finish(db.as_ref(), u, card).await;
    let second = finish(db.as_ref(), u, card).await;
    let transfer = incoming(&db, u, source, card, 100, "existing").await;
    let (a, b) = tokio::join!(
        db.allocate_payment(
            u,
            "a",
            AllocatePayment {
                statement_id: first.id,
                transfer_id: transfer,
                amount: 100.into()
            }
        ),
        db.allocate_payment(
            u,
            "b",
            AllocatePayment {
                statement_id: second.id,
                transfer_id: transfer,
                amount: 100.into()
            }
        )
    );
    assert_eq!(usize::from(a.is_ok()) + usize::from(b.is_ok()), 1);
    assert_eq!(
        db.get_plan(u, purchase.installment_plan.unwrap().id)
            .await
            .unwrap()
            .installments
            .len(),
        3
    );
    assert_eq!(balance(db.as_ref(), u, card).await, BigDecimal::from(-200));
    assert_eq!(
        db.change(u, card, AccountChange::SetStatus(AccountStatus::Closed))
            .await,
        Err(AccountError::NonzeroBalance)
    );
    let failed=sqlx::query("INSERT INTO card_operation_receipt(user_id,operation,key,request) VALUES($1,'pay_statement','unfinished','{}')").bind(u).execute(&pool).await.unwrap_err();
    assert_eq!(
        failed.as_database_error().and_then(|e| e.constraint()),
        Some("card_operation_incomplete")
    );
    let paid_statement = if a.is_ok() { first.id } else { second.id };
    assert!(sqlx::query("INSERT INTO statement_payment_allocation(statement_id,transfer_id,amount) VALUES($1,$2,1)").bind(paid_statement).bind(transfer).execute(&pool).await.is_err());
}

async fn wait_payment_lock(pool: &PgPool, blocker: i32) {
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        loop {
            let blocked: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)))",
            )
            .bind(blocker)
            .fetch_one(pool)
            .await
            .unwrap();
            if blocked {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("expected payment lock waiter");
}
#[sqlx::test(migrations = false)]
async fn allocation_and_transfer_mutation_serialize_in_both_orders(pool: PgPool) {
    let (db, u, card, c) = fixture(pool.clone()).await;
    let source = bank(&db, u).await;
    buy(
        &db,
        u,
        "purchase",
        expense(card, c, 300, "2025-01-15T12:00:00-06:00", "Regular"),
        None,
    )
    .await;
    let bill = finish(db.as_ref(), u, card).await;
    let transfer = incoming(&db, u, source, card, 100, "incoming-a").await;
    let mut allocating = pool.begin().await.unwrap();
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *allocating)
        .await
        .unwrap();
    sqlx::query("INSERT INTO statement_payment_allocation(statement_id,transfer_id,amount) VALUES($1,$2,100)")
        .bind(bill.id).bind(transfer).execute(&mut *allocating).await.unwrap();
    let deleting = {
        let db = db.clone();
        tokio::spawn(async move { db.delete_transfer(u, transfer).await })
    };
    wait_payment_lock(&pool, pid).await;
    allocating.commit().await.unwrap();
    assert_eq!(
        deleting.await.unwrap(),
        Err(TransactionError::Card(CardError::AllocationConflict))
    );
    let transfer = incoming(&db, u, source, card, 100, "incoming-b").await;
    let mut editing = pool.begin().await.unwrap();
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *editing)
        .await
        .unwrap();
    sqlx::query("UPDATE transfer SET source_amount=50,destination_amount=50 WHERE id=$1")
        .bind(transfer)
        .execute(&mut *editing)
        .await
        .unwrap();
    sqlx::query("UPDATE financial_transaction SET amount=50 WHERE transfer_id=$1")
        .bind(transfer)
        .execute(&mut *editing)
        .await
        .unwrap();
    let allocation = {
        let db = db.clone();
        tokio::spawn(async move {
            db.allocate_payment(
                u,
                "waiting",
                AllocatePayment {
                    statement_id: bill.id,
                    transfer_id: transfer,
                    amount: 100.into(),
                },
            )
            .await
        })
    };
    wait_payment_lock(&pool, pid).await;
    editing.commit().await.unwrap();
    assert_eq!(
        allocation.await.unwrap(),
        Err(CardError::AllocationConflict)
    );
    assert_eq!(
        db.statement(u, bill.id).await.unwrap().allocated_payments,
        BigDecimal::from(100)
    );
    assert_eq!(
        db.unallocated_payments(u, card, 50, 0).await.unwrap().items[0].unallocated_amount,
        BigDecimal::from(50)
    );
}

#[sqlx::test(migrations = false)]
async fn allocation_revalidates_precision_lifecycle_and_duplicate_pair(pool: PgPool) {
    let (db, u, card, c) = fixture(pool.clone()).await;
    let source = bank(&db, u).await;
    buy(
        &db,
        u,
        "purchase",
        expense(card, c, 300, "2025-01-15T12:00:00-06:00", "Regular"),
        None,
    )
    .await;
    let bill = finish(db.as_ref(), u, card).await;
    let transfer = incoming(&db, u, source, card, 500, "incoming").await;
    assert_eq!(
        db.allocate_payment(
            u,
            "precision",
            AllocatePayment {
                statement_id: bill.id,
                transfer_id: transfer,
                amount: "1.001".parse().unwrap()
            }
        )
        .await,
        Err(CardError::AllocationConflict)
    );
    db.change(u, card, AccountChange::SetStatus(AccountStatus::Inactive))
        .await
        .unwrap();
    assert_eq!(
        db.pay_statement(u, "inactive", pay(bill.id, source, 1))
            .await,
        Err(CardError::LifecycleConflict)
    );
    assert_eq!(
        db.allocate_payment(
            u,
            "inactive",
            AllocatePayment {
                statement_id: bill.id,
                transfer_id: transfer,
                amount: 1.into()
            }
        )
        .await,
        Err(CardError::LifecycleConflict)
    );
    db.change(u, card, AccountChange::SetStatus(AccountStatus::Active))
        .await
        .unwrap();
    db.allocate_payment(
        u,
        "first",
        AllocatePayment {
            statement_id: bill.id,
            transfer_id: transfer,
            amount: 100.into(),
        },
    )
    .await
    .unwrap();
    assert_eq!(
        db.allocate_payment(
            u,
            "another",
            AllocatePayment {
                statement_id: bill.id,
                transfer_id: transfer,
                amount: 100.into()
            }
        )
        .await,
        Err(CardError::AllocationConflict)
    );
    let receipts: i64 = sqlx::query_scalar("SELECT count(*) FROM card_operation_receipt")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(receipts, 1);
}

#[sqlx::test(migrations = false)]
async fn preview_matches_commit_and_leaves_every_financial_table_unchanged(pool: PgPool) {
    let (db, u, card, c) = fixture(pool.clone()).await;
    let source = bank(&db, u).await;
    buy(
        &db,
        u,
        "preview-purchase",
        expense(card, c, 3800, "2025-01-15T12:00:00Z", "Purchase"),
        None,
    )
    .await;
    let bill = finish(db.as_ref(), u, card).await;
    let counts = "SELECT (SELECT count(*) FROM financial_transaction), (SELECT count(*) FROM transfer), (SELECT count(*) FROM statement_payment_allocation), (SELECT count(*) FROM card_operation_receipt)";
    let before: (i64, i64, i64, i64) = sqlx::query_as(counts).fetch_one(&pool).await.unwrap();
    let input = PaymentPreviewInput {
        statement_id: bill.id,
        source_account_id: source,
        amount: 2000.into(),
        transfer_date: time("2025-02-10T12:00:00Z"),
    };
    let preview = db.payment_preview(u, input.clone()).await.unwrap();
    assert_eq!(preview.source_balance_after, BigDecimal::from(-2000));
    assert_eq!(preview.destination_balance_after, BigDecimal::from(-1800));
    assert_eq!(preview.remaining_payment_after, BigDecimal::from(1800));
    assert_eq!(preview.statement_version, bill.version);
    let after: (i64, i64, i64, i64) = sqlx::query_as(counts).fetch_one(&pool).await.unwrap();
    assert_eq!(before, after);
    assert_eq!(
        db.statement(u, bill.id).await.unwrap().version,
        bill.version
    );
    assert_eq!(balance(db.as_ref(), u, source).await, BigDecimal::from(0));
    assert_eq!(balance(db.as_ref(), u, card).await, BigDecimal::from(-3800));
    assert_eq!(
        db.payment_preview(u + 10000, input.clone())
            .await
            .unwrap_err(),
        CardError::NotFound
    );
    let mut bad = input.clone();
    bad.source_account_id = card;
    assert_eq!(
        db.payment_preview(u, bad).await.unwrap_err(),
        CardError::InvalidInput
    );
    let mut bad = input.clone();
    bad.amount = "0.001".parse().unwrap();
    assert_eq!(
        db.payment_preview(u, bad).await.unwrap_err(),
        CardError::InvalidInput
    );
    let mut bad = input.clone();
    bad.amount = 4000.into();
    assert_eq!(
        db.payment_preview(u, bad).await.unwrap_err(),
        CardError::AllocationConflict
    );
    let committed = db
        .pay_statement(u, "preview-payment", pay(bill.id, source, 2000))
        .await
        .unwrap();
    assert_eq!(committed.remaining_payment, preview.remaining_payment_after);
    assert_eq!(
        balance(db.as_ref(), u, source).await,
        preview.source_balance_after
    );
    assert_eq!(
        balance(db.as_ref(), u, card).await,
        preview.destination_balance_after
    );
    // The old preview is not a reservation: current remainder now rejects it.
    assert_eq!(
        db.payment_preview(u, input).await.unwrap_err(),
        CardError::AllocationConflict
    );
}

#[sqlx::test(migrations = false)]
async fn preview_rejects_drafts_inactive_positions_and_unsupported_sources(pool: PgPool) {
    let (db, u, card, c) = fixture(pool.clone()).await;
    let source = bank(&db, u).await;
    buy(
        &db,
        u,
        "preview-rules-purchase",
        expense(card, c, 100, "2025-01-15T12:00:00Z", "Purchase"),
        None,
    )
    .await;
    let draft = draft(db.as_ref(), u, card).await;
    let input = PaymentPreviewInput {
        statement_id: draft.id,
        source_account_id: source,
        amount: 1.into(),
        transfer_date: time("2025-02-10T12:00:00Z"),
    };
    assert_eq!(
        db.payment_preview(u, input.clone()).await.unwrap_err(),
        CardError::AllocationConflict
    );
    finish(db.as_ref(), u, card).await;
    let mut missing = input.clone();
    missing.source_account_id = i64::MAX;
    assert_eq!(
        db.payment_preview(u, missing).await.unwrap_err(),
        CardError::NotFound
    );
    db.change(u, source, AccountChange::SetStatus(AccountStatus::Inactive))
        .await
        .unwrap();
    assert_eq!(
        db.payment_preview(u, input.clone()).await.unwrap_err(),
        CardError::LifecycleConflict
    );
    db.change(u, source, AccountChange::SetStatus(AccountStatus::Active))
        .await
        .unwrap();
    let usd = Accounts::new(db.clone())
        .create(
            u,
            "Other currency",
            None,
            1,
            &[CurrencySetup::zero(1, true)],
        )
        .await
        .unwrap();
    let mut wrong_currency = input.clone();
    wrong_currency.source_account_id = usd.id;
    assert_eq!(
        db.payment_preview(u, wrong_currency).await.unwrap_err(),
        CardError::LifecycleConflict
    );
    db.change(u, card, AccountChange::SetStatus(AccountStatus::Inactive))
        .await
        .unwrap();
    assert_eq!(
        db.payment_preview(u, input.clone()).await.unwrap_err(),
        CardError::LifecycleConflict
    );
    db.change(u, card, AccountChange::SetStatus(AccountStatus::Active))
        .await
        .unwrap();
    db.pay_statement(u, "preview-rules-settle", pay(draft.id, source, 100))
        .await
        .unwrap();
    assert_eq!(
        db.payment_preview(u, input).await.unwrap_err(),
        CardError::AllocationConflict
    );
}

// Test-only historical origin: never exposed by the production HTTP API.
async fn browser_billing_fixture(
    pool: &PgPool,
    db: &Arc<Postgres>,
    owner: i64,
    project: &str,
) -> (i64, i64, i64) {
    let mut tx = pool.begin().await.unwrap();
    let card: i64 = sqlx::query_scalar("INSERT INTO account(name,account_type_id,person_id) SELECT $2,t.id,p.id FROM account_type t CROSS JOIN person p WHERE t.category='credit' AND p.user_id=$1 AND p.is_self AND p.status='active' AND p.deleted_at IS NULL RETURNING account.id")
        .bind(owner).bind(format!("E2E historical card {project}")).fetch_one(&mut *tx).await.unwrap();
    sqlx::query(
        "INSERT INTO account_currency(account_id,currency_id,is_primary) VALUES($1,2,true)",
    )
    .bind(card)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query("INSERT INTO credit_card_settings(account_id,credit_limit,closing_day,due_days_after_close,billing_timezone,created_at) VALUES($1,20000,20,20,'America/Mexico_City','2025-01-10T18:00:00Z')")
        .bind(card).execute(&mut *tx).await.unwrap();
    open_first_statement(&mut tx, owner, card).await.unwrap();
    tx.commit().await.unwrap();
    let category: i64 = sqlx::query_scalar(
        "SELECT id FROM category WHERE type='expense' AND is_system ORDER BY id LIMIT 1",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    buy(
        db,
        owner,
        &format!("browser-fixture:{project}:{card}"),
        expense(
            card,
            category,
            100,
            "2025-01-15T12:00:00Z",
            "Historical browser fixture purchase",
        ),
        None,
    )
    .await;
    let statement = draft(db.as_ref(), owner, card).await;
    let mut position = CurrencySetup::zero(2, true);
    position.opening_balance = 10000.into();
    let source = Accounts::new(db.clone())
        .create(
            owner,
            &format!("E2E source {project}"),
            None,
            1,
            &[position],
        )
        .await
        .unwrap();
    (card, statement.id, source.id)
}

#[sqlx::test(migrations = false)]
async fn browser_fixture_sets_are_independent_owned_and_ready_for_manual_closure(pool: PgPool) {
    let (db, owner, _, _) = fixture(pool.clone()).await;
    let desktop = browser_billing_fixture(&pool, &db, owner, "desktop").await;
    let mobile = browser_billing_fixture(&pool, &db, owner, "mobile").await;
    assert_ne!(desktop.0, mobile.0);
    assert_ne!(desktop.1, mobile.1);
    assert_ne!(desktop.2, mobile.2);
    for (card, id, source) in [desktop, mobile] {
        let bill = db.statement(owner, id).await.unwrap();
        assert_eq!(bill.account_id, card);
        assert_eq!(bill.status, StatementStatus::Draft);
        assert!(bill.capabilities.close.allowed);
        assert_eq!(bill.statement_total, BigDecimal::from(100));
        assert_eq!(
            balance(db.as_ref(), owner, card).await,
            BigDecimal::from(-100)
        );
        assert_eq!(
            balance(db.as_ref(), owner, source).await,
            BigDecimal::from(10000)
        );
    }
}

#[tokio::test]
#[ignore = "Explicit opt-in only: seeds an already-provisioned Auth0 test user in a disposable *_e2e database"]
async fn seed_authenticated_browser_fixtures() {
    assert_eq!(
        std::env::var("SPENDSENSE_E2E_ALLOW_WRITES").as_deref(),
        Ok("1")
    );
    let url =
        std::env::var("SPENDSENSE_E2E_DATABASE_URL").expect("Set the dedicated test database URL");
    let owner: i64 = std::env::var("SPENDSENSE_E2E_USER_ID")
        .expect("Set the provisioned local test user ID")
        .parse()
        .unwrap();
    let pool = PgPool::connect(&url)
        .await
        .expect("Test database connection failed");
    let name: String = sqlx::query_scalar("SELECT current_database()")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(
        name.ends_with("_e2e"),
        "Refusing fixture writes outside a dedicated *_e2e database"
    );
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    let active: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM person WHERE user_id=$1 AND is_self AND status='active' AND deleted_at IS NULL)")
        .bind(owner).fetch_one(&pool).await.unwrap();
    assert!(
        active,
        "Sign in and complete the dedicated Auth0 test profile first"
    );
    for (project, suffix) in [("desktop", ""), ("mobile", "_MOBILE")] {
        let (card, statement, source) = browser_billing_fixture(&pool, &db, owner, project).await;
        println!("SPENDSENSE_E2E_CARD_ID{suffix}={card}");
        println!("SPENDSENSE_E2E_STATEMENT_ID{suffix}={statement}");
        println!("SPENDSENSE_E2E_SOURCE_ID{suffix}={source}");
    }
}

#[sqlx::test(migrations = false)]
async fn preview_cash_source_reconciles_openings_income_adjustments_transfers_and_deleted_rows(
    pool: PgPool,
) {
    let (db, owner, card, expense_category) = fixture(pool.clone()).await;
    let mut setup = CurrencySetup::zero(2, true);
    setup.opening_balance = "10000.25".parse().unwrap();
    let source = Accounts::new(db.clone())
        .create(owner, "Funded preview source", None, 1, &[setup])
        .await
        .unwrap()
        .id;
    let income_category: i64 = sqlx::query_scalar(
        "SELECT id FROM category WHERE type='income' AND is_system ORDER BY id LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let transactions = Transactions::new(db.clone());
    for (key, kind, category, direction, amount) in [
        (
            "source-income",
            TransactionType::Income,
            Some(income_category),
            None,
            "500.50",
        ),
        (
            "source-expense",
            TransactionType::Expense,
            Some(expense_category),
            None,
            "100.10",
        ),
        (
            "source-increase",
            TransactionType::Adjustment,
            None,
            Some(AdjustmentDirection::Increase),
            "50.05",
        ),
        (
            "source-decrease",
            TransactionType::Adjustment,
            None,
            Some(AdjustmentDirection::Decrease),
            "25.02",
        ),
    ] {
        let mut entry = expense(source, expense_category, 1, "2025-01-15T12:00:00Z", key);
        entry.kind = kind;
        entry.category_id = category;
        entry.adjustment_direction = direction;
        entry.amount = amount.parse().unwrap();
        transactions.create(owner, key, entry).await.unwrap();
    }
    let deleted = transactions
        .create(
            owner,
            "source-deleted",
            expense(
                source,
                expense_category,
                70,
                "2025-01-15T12:00:00Z",
                "Deleted expense",
            ),
        )
        .await
        .unwrap();
    transactions.delete(owner, deleted.id).await.unwrap();
    let other = bank(&db, owner).await;
    incoming(&db, owner, other, source, 20, "source-transfer-in").await;
    incoming(&db, owner, source, other, 10, "source-transfer-out").await;
    buy(
        &db,
        owner,
        "funded-source-purchase",
        expense(
            card,
            expense_category,
            3800,
            "2025-01-15T12:00:00Z",
            "Card purchase",
        ),
        None,
    )
    .await;
    let bill = finish(db.as_ref(), owner, card).await;
    assert_eq!(
        balance(db.as_ref(), owner, source).await,
        "10435.68".parse::<BigDecimal>().unwrap()
    );
    let preview = db
        .payment_preview(
            owner,
            PaymentPreviewInput {
                statement_id: bill.id,
                source_account_id: source,
                amount: 2000.into(),
                transfer_date: time("2025-02-10T12:00:00Z"),
            },
        )
        .await
        .unwrap();
    assert_eq!(
        preview.source_balance_after,
        "8435.68".parse::<BigDecimal>().unwrap()
    );
    assert_eq!(preview.destination_balance_after, BigDecimal::from(-1800));
    db.pay_statement(owner, "funded-source-payment", pay(bill.id, source, 2000))
        .await
        .unwrap();
    assert_eq!(
        balance(db.as_ref(), owner, source).await,
        preview.source_balance_after
    );
    assert_eq!(
        balance(db.as_ref(), owner, card).await,
        preview.destination_balance_after
    );
}

#[sqlx::test(migrations = false)]
async fn due_rule_upgrade_preserves_legacy_card_statement_and_create_receipt(pool: PgPool) {
    let all = sqlx::migrate!("./migrations");
    let previous = sqlx::migrate::Migrator {
        migrations: std::borrow::Cow::Owned(
            all.iter()
                .filter(|m| m.version < 20261117000000)
                .cloned()
                .collect(),
        ),
        ..sqlx::migrate::Migrator::DEFAULT
    };
    previous.run(&pool).await.unwrap();
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    let identity = Identity {
        issuer: "https://upgrade.test/".into(),
        subject: "legacy".into(),
    };
    let user = db
        .provision(&identity, "legacy@upgrade.test")
        .await
        .unwrap();
    db.complete(
        &identity,
        &CompleteFields {
            username: "legacyowner".into(),
            first_name: "Legacy".into(),
            last_name: "Owner".into(),
        },
    )
    .await
    .unwrap();
    let mut tx = pool.begin().await.unwrap();
    let (card,kind,person):(i64,i64,i64)=sqlx::query_as("INSERT INTO account(name,account_type_id,person_id) SELECT 'Legacy card',t.id,p.id FROM account_type t CROSS JOIN person p WHERE t.category='credit' AND p.user_id=$1 AND p.is_self RETURNING id,account_type_id,person_id").bind(user.id).fetch_one(&mut *tx).await.unwrap();
    sqlx::query(
        "INSERT INTO account_currency(account_id,currency_id,is_primary) VALUES($1,2,true)",
    )
    .bind(card)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query("INSERT INTO credit_card_settings(account_id,credit_limit,closing_day,due_days_after_close,billing_timezone,created_at) VALUES($1,20000,20,15,'America/Mexico_City','2025-01-10T18:00:00Z')").bind(card).execute(&mut *tx).await.unwrap();
    let settings = serde_json::json!(["20000", 20, 15, "America/Mexico_City", 1]);
    let request = serde_json::json!({"name":"Legacy card","alias":null,"account_type_id":kind,"currencies":[[2,true,"0",null]],"card_settings":settings});
    let snapshot = serde_json::json!([
        card,
        person,
        "Legacy card",
        null,
        kind,
        "Credit Card",
        "credit",
        "active",
        [[2, "MXN", "Mexican Peso", 2, "active", true, "0"]],
        settings
    ]);
    sqlx::query("INSERT INTO account_create_receipt(user_id,key,request,account_id,snapshot) VALUES($1,'pre-upgrade',$2,$3,$4)").bind(user.id).bind(&request).bind(card).bind(&snapshot).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    let mut closing = pool.begin().await.unwrap();
    sqlx::query("UPDATE credit_card_statement SET status='closed' WHERE account_id=$1")
        .bind(card)
        .execute(&mut *closing)
        .await
        .unwrap();
    sqlx::query("INSERT INTO credit_card_statement(account_id,currency_id,period_start,period_end_exclusive,closing_date,due_date,billing_timezone) SELECT account_id,currency_id,period_end_exclusive,card_period_close(period_end_exclusive,20::smallint)+1,card_period_close(period_end_exclusive,20::smallint),card_period_close(period_end_exclusive,20::smallint)+15,billing_timezone FROM credit_card_statement WHERE account_id=$1 AND status='closed'")
        .bind(card).execute(&mut *closing).await.unwrap();
    closing.commit().await.unwrap();
    let before:(serde_json::Value,serde_json::Value)=sqlx::query_as("SELECT (SELECT jsonb_agg(to_jsonb(s) ORDER BY s.id) FROM credit_card_statement s WHERE s.account_id=$1),r.snapshot FROM account_create_receipt r WHERE r.account_id=$1").bind(card).fetch_one(&pool).await.unwrap();
    let metadata: (i64, chrono::DateTime<Utc>) =
        sqlx::query_as("SELECT version,updated_at FROM credit_card_settings WHERE account_id=$1")
            .bind(card)
            .fetch_one(&pool)
            .await
            .unwrap();
    all.run(&pool).await.unwrap();
    all.run(&pool).await.unwrap();
    let after:(serde_json::Value,serde_json::Value)=sqlx::query_as("SELECT (SELECT jsonb_agg(to_jsonb(s) ORDER BY s.id) FROM credit_card_statement s WHERE s.account_id=$1),r.snapshot FROM account_create_receipt r WHERE r.account_id=$1").bind(card).fetch_one(&pool).await.unwrap();
    assert_eq!(before, after);
    assert_eq!(
        metadata,
        sqlx::query_as("SELECT version,updated_at FROM credit_card_settings WHERE account_id=$1")
            .bind(card)
            .fetch_one(&pool)
            .await
            .unwrap()
    );
    let replay = Accounts::new(db)
        .create_configured(
            user.id,
            "Legacy card",
            None,
            kind,
            &[CurrencySetup::zero(2, true)],
            spendsense_app::account::AccountCreateOptions {
                key: Some("pre-upgrade".into()),
                card_settings: Some(CardSettings {
                    credit_limit: Some(20000.into()),
                    closing_day: 20,
                    due_rule: DueRule::DaysAfterClose { days: 15 },
                    billing_timezone: "America/Mexico_City".into(),
                    version: 1,
                }),
            },
        )
        .await
        .unwrap();
    assert_eq!(replay.id, card);
    assert_eq!(
        replay.credit_card_settings.unwrap().due_rule,
        DueRule::DaysAfterClose { days: 15 }
    );
}
