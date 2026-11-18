use bigdecimal::BigDecimal;
use chrono::{DateTime, Utc};
use spendsense_app::{
    account::{AccountChange, AccountError, AccountStatus, AccountStore, Accounts, CurrencySetup},
    credit_card::*,
    identity::{CompleteFields, Identity, IdentityStore},
    transaction::*,
    transfer::{TransferDraft, TransferStore},
};
use spendsense_postgres::Postgres;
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
async fn transfer(db: &Arc<Postgres>, user: i64, card: i64, amount: i64, key: &str) {
    let bank = Accounts::new(db.clone())
        .create(user, "Bank", None, 1, &[CurrencySetup::zero(2, true)])
        .await
        .unwrap();
    db.create_transfer(
        user,
        key,
        TransferDraft {
            source_account_id: bank.id,
            source_currency_id: 2,
            source_amount: amount.into(),
            destination_account_id: card,
            destination_currency_id: 2,
            destination_amount: amount.into(),
            exchange_rate: 1.into(),
            transfer_date: Utc::now(),
            description: None,
            notes: None,
        },
    )
    .await
    .unwrap();
}

#[sqlx::test(migrations = false)]
async fn bills_combine_regular_and_old_new_installments_without_double_expense(pool: PgPool) {
    let (db, u, card, c) = fixture(pool.clone()).await;
    let initial = draft(db.as_ref(), u, card).await;
    assert_eq!(initial.period.closing_date.to_string(), "2025-01-20");
    assert!(initial.can_close);
    let old = buy(
        &db,
        u,
        "old",
        expense(card, c, 1800, "2024-12-26T12:00:00-06:00", "Older product"),
        Some(6),
    )
    .await;
    let first = finish(db.as_ref(), u, card).await;
    assert_eq!(first.statement_total, BigDecimal::from(300));
    assert_eq!(first.item_count, 1);
    let product = buy(
        &db,
        u,
        "product",
        expense(card, c, 12000, "2025-02-15T12:00:00-06:00", "Product"),
        Some(12),
    )
    .await;
    let groceries = buy(
        &db,
        u,
        "groceries",
        expense(card, c, 2000, "2025-02-16T12:00:00-06:00", "Groceries"),
        None,
    )
    .await;
    buy(
        &db,
        u,
        "restaurant",
        expense(card, c, 500, "2025-02-17T12:00:00-06:00", "Restaurant"),
        None,
    )
    .await;
    let estimate = draft(db.as_ref(), u, card).await;
    assert_eq!(estimate.statement_total, BigDecimal::from(3800));
    assert_eq!(estimate.item_count, 4);
    assert_eq!(estimate.remaining_payment, None);
    assert_eq!(estimate.payment_status, None);
    let page = db.statement_items(u, estimate.id, 2, 0).await.unwrap();
    assert_eq!(page.items.len(), 2);
    assert!(page.has_more);
    assert!(page.items.iter().all(|i| i.id.is_none()));
    assert_eq!(page.statement_version, estimate.version);
    let closed = db
        .close_statement(u, estimate.id, estimate.version)
        .await
        .unwrap();
    assert_eq!(closed.statement_total, BigDecimal::from(3800));
    assert_eq!(closed.remaining_payment, Some(3800.into()));
    assert_eq!(closed.payment_status.as_deref(), Some("unpaid"));
    assert!(closed.is_overdue);
    let items = db
        .statement_items(u, closed.id, 100, 0)
        .await
        .unwrap()
        .items;
    assert_eq!(items.len(), 4);
    assert!(items.iter().all(|i| i.id.is_some()));
    assert_eq!(
        items
            .iter()
            .filter(|i| i.purchase_transaction_id == product.id)
            .count(),
        1
    );
    assert_eq!(
        items
            .iter()
            .find(|i| i.purchase_transaction_id == product.id)
            .unwrap()
            .billed_amount,
        BigDecimal::from(1000)
    );
    assert_eq!(
        items
            .iter()
            .find(|i| i.purchase_transaction_id == old.id)
            .unwrap()
            .installment_number,
        Some(2)
    );
    Transactions::new(db.clone())
        .update(
            u,
            groceries.id,
            TransactionPatch {
                description: Some("New groceries label".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let frozen = db
        .statement_items(u, closed.id, 100, 0)
        .await
        .unwrap()
        .items;
    assert_eq!(
        frozen
            .iter()
            .find(|i| i.purchase_transaction_id == groceries.id)
            .unwrap()
            .description,
        "Groceries"
    );
    assert_eq!(
        AccountStore::get(db.as_ref(), u, card)
            .await
            .unwrap()
            .unwrap()
            .currencies[0]
            .balance,
        BigDecimal::from(-16300)
    );
    let entries: i64 =
        sqlx::query_scalar("SELECT count(*) FROM financial_transaction WHERE account_id=$1")
            .bind(card)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(entries, 4);
    let replay = db.close_statement(u, closed.id, 1).await.unwrap();
    assert_eq!(replay.version, closed.version);
    assert_eq!(replay.item_count, 4);
    assert_eq!(
        draft(db.as_ref(), u, card).await.period.period_start,
        closed.period.period_end_exclusive
    );
}

#[sqlx::test(migrations = false)]
async fn local_midnight_boundary_and_closed_purchase_protection(pool: PgPool) {
    let (db, u, card, c) = fixture(pool.clone()).await;
    let a = buy(
        &db,
        u,
        "before",
        expense(
            card,
            c,
            10,
            "2025-01-20T23:59:59-06:00",
            "Before local midnight",
        ),
        None,
    )
    .await;
    buy(
        &db,
        u,
        "after",
        expense(
            card,
            c,
            20,
            "2025-01-21T00:00:00-06:00",
            "After local midnight",
        ),
        None,
    )
    .await;
    let closed = finish(db.as_ref(), u, card).await;
    assert_eq!(closed.statement_total, BigDecimal::from(10));
    assert_eq!(
        draft(db.as_ref(), u, card).await.statement_total,
        BigDecimal::from(20)
    );
    let svc = Transactions::new(db.clone());
    assert_eq!(
        svc.update(
            u,
            a.id,
            TransactionPatch {
                amount: Some(11.into()),
                ..Default::default()
            }
        )
        .await,
        Err(TransactionError::Card(CardError::BilledPurchaseImmutable))
    );
    assert_eq!(
        svc.delete(u, a.id).await,
        Err(TransactionError::Card(CardError::BilledPurchaseImmutable))
    );
    assert_eq!(
        svc.create(
            u,
            "late",
            expense(card, c, 1, "2025-01-18T12:00:00-06:00", "Late entry")
        )
        .await,
        Err(TransactionError::Card(CardError::ClosedPeriod))
    );
    assert_eq!(
        db.credit_preview(
            u,
            CreditPreviewInput {
                account_id: card,
                currency_id: 2,
                amount: 11.into(),
                transaction_id: Some(a.id)
            }
        )
        .await,
        Err(CardError::BilledPurchaseImmutable)
    );
    let error = sqlx::query("UPDATE financial_transaction SET amount=11 WHERE id=$1")
        .bind(a.id)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(
        error.as_database_error().and_then(|e| e.constraint()),
        Some("card_billed_purchase_immutable")
    );
    assert!(db.statement_items(u, closed.id, 0, 0).await.is_err());
}

#[sqlx::test(migrations = false)]
async fn closed_items_drive_plan_status_and_inactive_history(pool: PgPool) {
    let (db, u, card, c) = fixture(pool.clone()).await;
    let p = buy(
        &db,
        u,
        "two",
        expense(card, c, 100, "2025-01-15T12:00:00-06:00", "Two months"),
        Some(2),
    )
    .await
    .installment_plan
    .unwrap();
    let first = finish(db.as_ref(), u, card).await;
    let details = db.get_plan(u, p.id).await.unwrap();
    assert_eq!(details.plan.status, PlanStatus::Active);
    assert_eq!(details.installments[0].billed_statement_id, Some(first.id));
    assert_eq!(details.installments[1].billed_statement_id, None);
    sqlx::query("UPDATE account SET status='inactive' WHERE id=$1")
        .bind(card)
        .execute(&pool)
        .await
        .unwrap();
    let second = finish(db.as_ref(), u, card).await;
    let details = db.get_plan(u, p.id).await.unwrap();
    assert_eq!(details.plan.status, PlanStatus::FullyBilled);
    assert_eq!(details.installments[1].billed_statement_id, Some(second.id));
    let plans = db
        .list_plans(
            u,
            PlanFilter {
                account_id: card,
                currency_id: None,
                status: Some(PlanStatus::FullyBilled),
                limit: 50,
                offset: 0,
            },
        )
        .await
        .unwrap();
    assert_eq!(plans.items.len(), 1);
    let other = db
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
        db.statement(other.id, first.id).await,
        Err(CardError::NotFound)
    );
    assert!(matches!(
        db.statement_items(other.id, first.id, 50, 0).await,
        Err(CardError::NotFound)
    ));
    assert_eq!(
        db.close_statement(other.id, first.id, 1).await,
        Err(CardError::NotFound)
    );
    let mut f = filter(card, None);
    f.limit = 1;
    let page = db.statements(u, f).await.unwrap();
    assert_eq!(page.items.len(), 1);
    assert!(page.has_more);
}

#[sqlx::test(migrations = false)]
async fn versions_change_only_for_relevant_sources_and_future_obligations_block_close(
    pool: PgPool,
) {
    let (db, u, card, c) = fixture(pool.clone()).await;
    let before = draft(db.as_ref(), u, card).await;
    let p = buy(
        &db,
        u,
        "planned",
        expense(card, c, 12000, "2025-01-15T12:00:00-06:00", "Plan"),
        Some(12),
    )
    .await;
    let changed = draft(db.as_ref(), u, card).await;
    assert!(changed.version > before.version);
    assert_eq!(
        db.close_statement(u, changed.id, before.version).await,
        Err(CardError::StatementVersionConflict)
    );
    Transactions::new(db.clone())
        .update(
            u,
            p.id,
            TransactionPatch {
                notes: NullablePatch::Set(Some("Only notes".into())),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(draft(db.as_ref(), u, card).await.version, changed.version);
    transfer(&db, u, card, 12000, "prepay").await;
    assert_eq!(draft(db.as_ref(), u, card).await.version, changed.version);
    assert_eq!(
        AccountStore::get(db.as_ref(), u, card)
            .await
            .unwrap()
            .unwrap()
            .currencies[0]
            .balance,
        BigDecimal::from(0)
    );
    assert_eq!(
        db.change(u, card, AccountChange::SetStatus(AccountStatus::Closed))
            .await,
        Err(AccountError::CardObligations)
    );
    let error = sqlx::query("UPDATE account SET status='closed' WHERE id=$1")
        .bind(card)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(
        error.as_database_error().and_then(|e| e.constraint()),
        Some("card_obligations")
    );
}

#[sqlx::test(migrations = false)]
async fn closing_is_concurrent_idempotent_and_rolls_back_if_next_draft_fails(pool: PgPool) {
    let (db, u, card, c) = fixture(pool.clone()).await;
    buy(
        &db,
        u,
        "regular",
        expense(card, c, 100, "2025-01-15T12:00:00-06:00", "Regular"),
        None,
    )
    .await;
    let pending = draft(db.as_ref(), u, card).await;
    sqlx::raw_sql("CREATE FUNCTION fail_next_draft() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.period_start>'2025-01-01'::date THEN RAISE EXCEPTION 'Injected next draft failure'; END IF; RETURN NEW; END $$; CREATE TRIGGER zz_fail_next BEFORE INSERT ON credit_card_statement FOR EACH ROW EXECUTE FUNCTION fail_next_draft();")
        .execute(&pool).await.unwrap();
    assert_eq!(
        db.close_statement(u, pending.id, pending.version).await,
        Err(CardError::Storage)
    );
    let after = db.statement(u, pending.id).await.unwrap();
    assert_eq!(after.status, StatementStatus::Draft);
    assert_eq!(after.version, pending.version);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM credit_card_statement_item")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    sqlx::query("DROP TRIGGER zz_fail_next ON credit_card_statement")
        .execute(&pool)
        .await
        .unwrap();
    let (a, b) = tokio::join!(
        db.close_statement(u, pending.id, pending.version),
        db.close_statement(u, pending.id, pending.version)
    );
    let a = a.unwrap();
    let b = b.unwrap();
    assert_eq!(a.version, b.version);
    assert_eq!(a.statement_total, b.statement_total);
    let counts:(i64,i64)=sqlx::query_as("SELECT (SELECT count(*) FROM credit_card_statement),(SELECT count(*) FROM credit_card_statement_item)")
        .fetch_one(&pool).await.unwrap();
    assert_eq!(counts, (2, 1));
    for sql in [
        "UPDATE credit_card_statement SET due_date=due_date+1 WHERE status='closed'",
        "DELETE FROM credit_card_statement_item",
        "DELETE FROM credit_card_statement WHERE status='closed'",
    ] {
        assert!(sqlx::query(sql).execute(&pool).await.is_err());
    }
}

#[sqlx::test(migrations = false)]
async fn current_period_cannot_close_early_and_draft_items_cannot_persist(pool: PgPool) {
    let (db, u, card, c) = fixture(pool.clone()).await;
    buy(
        &db,
        u,
        "purchase",
        expense(card, c, 1, "2025-01-15T12:00:00-06:00", "One"),
        None,
    )
    .await;
    let pending = draft(db.as_ref(), u, card).await;
    let error=sqlx::query("INSERT INTO credit_card_statement_item(statement_id,transaction_id,billed_amount,description_snapshot) SELECT $1,transaction_id,billed_amount,description FROM card_statement_sources($1)")
        .bind(pending.id).execute(&pool).await.unwrap_err();
    assert_eq!(
        error.as_database_error().and_then(|e| e.constraint()),
        Some("card_statement_integrity")
    );
    let error =
        sqlx::query("UPDATE credit_card_statement SET status='closed',closed_at=now() WHERE id=$1")
            .bind(pending.id)
            .execute(&pool)
            .await
            .unwrap_err();
    assert_eq!(
        error.as_database_error().and_then(|e| e.constraint()),
        Some("card_statement_integrity")
    );
    for _ in 0..48 {
        let s = draft(db.as_ref(), u, card).await;
        if !s.can_close {
            assert_eq!(
                db.close_statement(u, s.id, s.version).await,
                Err(CardError::StatementNotReady)
            );
            return;
        }
        db.close_statement(u, s.id, s.version).await.unwrap();
    }
    panic!("did not reach current period within bounded historical fixture");
}

async fn wait_for_blocked_connection(pool: &PgPool, blocker: i32) {
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        loop {
            let waiting: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)))",
            )
            .bind(blocker)
            .fetch_one(pool)
            .await
            .unwrap();
            if waiting {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("expected a database lock waiter");
}

#[sqlx::test(migrations = false)]
async fn purchase_committing_before_close_invalidates_reviewed_version(pool: PgPool) {
    let (db, u, card, c) = fixture(pool.clone()).await;
    let pending = draft(db.as_ref(), u, card).await;
    let mut writer = pool.begin().await.unwrap();
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *writer)
        .await
        .unwrap();
    sqlx::query("SELECT id FROM account WHERE id=$1 FOR UPDATE")
        .bind(card)
        .execute(&mut *writer)
        .await
        .unwrap();
    let closing = {
        let db = db.clone();
        tokio::spawn(async move { db.close_statement(u, pending.id, pending.version).await })
    };
    wait_for_blocked_connection(&pool, pid).await;
    sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,category_id,amount,transaction_date,description) VALUES($1,2,'expense',$2,25,'2025-01-15T18:00:00Z','Concurrent expense')")
        .bind(card).bind(c).execute(&mut *writer).await.unwrap();
    writer.commit().await.unwrap();
    assert_eq!(
        closing.await.unwrap(),
        Err(CardError::StatementVersionConflict)
    );
    let current = draft(db.as_ref(), u, card).await;
    assert_eq!(current.statement_total, BigDecimal::from(25));
    assert_eq!(current.status, StatementStatus::Draft);
    let closed = db
        .close_statement(u, current.id, current.version)
        .await
        .unwrap();
    assert_eq!(closed.item_count, 1);
}

#[sqlx::test(migrations = false)]
async fn close_committing_before_purchase_rejects_late_source(pool: PgPool) {
    let (db, u, card, c) = fixture(pool.clone()).await;
    let pending = draft(db.as_ref(), u, card).await;
    // An advisory gate pauses close after it owns the parent account lock.
    sqlx::raw_sql("CREATE FUNCTION pause_test_close() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.status='closed' AND OLD.status='draft' THEN PERFORM pg_advisory_xact_lock(481729); END IF; RETURN NEW; END $$; CREATE TRIGGER z_pause_test_close BEFORE UPDATE ON credit_card_statement FOR EACH ROW EXECUTE FUNCTION pause_test_close();")
        .execute(&pool).await.unwrap();
    let mut gate = pool.begin().await.unwrap();
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *gate)
        .await
        .unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock(481729)")
        .execute(&mut *gate)
        .await
        .unwrap();
    let closing = {
        let db = db.clone();
        tokio::spawn(async move { db.close_statement(u, pending.id, pending.version).await })
    };
    wait_for_blocked_connection(&pool, pid).await;
    let close_pid: i32 = sqlx::query_scalar(
        "SELECT pid FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)) LIMIT 1",
    )
    .bind(pid)
    .fetch_one(&pool)
    .await
    .unwrap();
    let purchasing = {
        let db = db.clone();
        tokio::spawn(async move {
            Transactions::new(db)
                .create(
                    u,
                    "late-race",
                    expense(card, c, 25, "2025-01-15T12:00:00-06:00", "Late expense"),
                )
                .await
        })
    };
    wait_for_blocked_connection(&pool, close_pid).await;
    gate.commit().await.unwrap();
    assert_eq!(
        closing.await.unwrap().unwrap().statement_total,
        BigDecimal::from(0)
    );
    assert_eq!(
        purchasing.await.unwrap(),
        Err(TransactionError::Card(CardError::ClosedPeriod))
    );
    let counts:(i64,i64)=sqlx::query_as("SELECT (SELECT count(*) FROM financial_transaction WHERE account_id=$1),(SELECT count(*) FROM transaction_create_receipt WHERE key='late-race')")
        .bind(card).fetch_one(&pool).await.unwrap();
    assert_eq!(counts, (0, 0));
}

#[sqlx::test(migrations = false)]
async fn raw_card_closure_waiting_on_purchase_rechecks_committed_obligations(pool: PgPool) {
    let (_db, _u, card, c) = fixture(pool.clone()).await;
    let mut writer = pool.begin().await.unwrap();
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *writer)
        .await
        .unwrap();
    sqlx::query("SELECT id FROM account WHERE id=$1 FOR UPDATE")
        .bind(card)
        .execute(&mut *writer)
        .await
        .unwrap();
    let closing = {
        let pool = pool.clone();
        tokio::spawn(async move {
            sqlx::query("UPDATE account SET status='closed' WHERE id=$1")
                .bind(card)
                .execute(&pool)
                .await
        })
    };
    wait_for_blocked_connection(&pool, pid).await;
    sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,category_id,amount,transaction_date,description) VALUES($1,2,'expense',$2,25,'2025-01-15T18:00:00Z','Closing race')").bind(card).bind(c).execute(&mut *writer).await.unwrap();
    writer.commit().await.unwrap();
    let result = closing.await.unwrap();
    assert!(result.is_err(), "raw closure ignored committed debt");
    let status: String = sqlx::query_scalar("SELECT status FROM account WHERE id=$1")
        .bind(card)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(status, "active");
}

#[sqlx::test(migrations = false)]
async fn fixed_day_statements_and_installments_share_saved_due_dates(pool: PgPool) {
    let (db, u, _, c) = fixture(pool.clone()).await;
    let mut tx = pool.begin().await.unwrap();
    let card:i64=sqlx::query_scalar("INSERT INTO account(name,account_type_id,person_id) SELECT 'Fixed day',t.id,p.id FROM account_type t CROSS JOIN person p WHERE t.category='credit' AND p.user_id=$1 AND p.is_self RETURNING account.id").bind(u).fetch_one(&mut *tx).await.unwrap();
    sqlx::query(
        "INSERT INTO account_currency(account_id,currency_id,is_primary) VALUES($1,2,true)",
    )
    .bind(card)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query("INSERT INTO credit_card_settings(account_id,closing_day,due_date_rule,due_day_of_month,due_month_offset,billing_timezone,created_at) VALUES($1,20,'day_of_month',31,1,'America/Mexico_City','2025-01-10T18:00:00Z')").bind(card).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    let initial = draft(db.as_ref(), u, card).await;
    assert_eq!(initial.period.due_date.to_string(), "2025-02-28");
    let purchase = buy(
        &db,
        u,
        "fixed-plan",
        expense(card, c, 300, "2025-01-15T12:00:00-06:00", "Fixed plan"),
        Some(3),
    )
    .await;
    let plan = db
        .get_plan(u, purchase.installment_plan.unwrap().id)
        .await
        .unwrap();
    assert_eq!(plan.installments.len(), 3);
    let first = finish(db.as_ref(), u, card).await;
    assert_eq!(first.period.due_date.to_string(), "2025-02-28");
    let next = draft(db.as_ref(), u, card).await;
    assert_eq!(next.period.due_date.to_string(), "2025-03-31");
    assert_eq!(
        db.statement(u, first.id).await.unwrap().period.due_date,
        first.period.due_date
    );
    assert!(
        sqlx::query("UPDATE credit_card_statement SET due_date=due_date+1 WHERE id=$1")
            .bind(first.id)
            .execute(&pool)
            .await
            .is_err()
    );
}
