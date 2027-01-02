use bigdecimal::BigDecimal;
use chrono::{DateTime, Utc};
use spendsense_app::{
    account::{AccountStatus, Accounts, CurrencySetup},
    category::{Categories, CategoryFilter},
    dashboard::*,
    identity::{CompleteFields, Identity, IdentityStore},
    transaction::*,
    transfer::*,
};
use spendsense_postgres::Postgres;
use sqlx::PgPool;
use std::sync::Arc;

async fn owner(db: &Postgres, name: &str) -> i64 {
    let i = Identity {
        issuer: "https://transactions.test/".into(),
        subject: name.into(),
    };
    let u = db
        .provision(&i, &format!("{name}@example.com"))
        .await
        .unwrap();
    db.complete(
        &i,
        &CompleteFields {
            username: name.into(),
            first_name: name.into(),
            last_name: "Test".into(),
        },
    )
    .await
    .unwrap();
    u.id
}
async fn account(db: &Arc<Postgres>, owner: i64, name: &str) -> i64 {
    Accounts::new(db.clone())
        .create(
            owner,
            name,
            None,
            1,
            &[
                CurrencySetup {
                    currency_id: 1,
                    is_primary: true,
                    opening_balance: BigDecimal::from(100),
                    opening_balance_at: None,
                },
                CurrencySetup::zero(2, false),
            ],
        )
        .await
        .unwrap()
        .id
}
async fn fixture(pool: PgPool) -> (Arc<Postgres>, i64, i64, i64, i64) {
    let db = Arc::new(Postgres::from_pool(pool));
    db.migrate().await.unwrap();
    let alice = owner(&db, "alice").await;
    let bob = owner(&db, "bob").await;
    let a = account(&db, alice, "Wallet").await;
    let b = account(&db, bob, "Wallet").await;
    (db, alice, bob, a, b)
}
fn draft(a: i64, kind: TransactionType, n: i64) -> TransactionDraft {
    TransactionDraft {
        account_id: a,
        currency_id: 1,
        kind,
        category_id: match kind {
            TransactionType::Income => Some(1),
            TransactionType::Expense => Some(5),
            _ => None,
        },
        adjustment_direction: if kind == TransactionType::Adjustment {
            Some(AdjustmentDirection::Decrease)
        } else {
            None
        },
        amount: BigDecimal::from(n),
        transaction_date: DateTime::parse_from_rfc3339("2026-11-12T10:00:00-06:00")
            .unwrap()
            .to_utc(),
        description: " Test ".into(),
        notes: None,
    }
}
async fn balance(db: &Arc<Postgres>, u: i64, a: i64, c: i64, n: i64) {
    let result = Accounts::new(db.clone()).get(u, a).await.unwrap();
    assert_eq!(
        result
            .currencies
            .iter()
            .find(|p| p.currency_id == c)
            .unwrap()
            .balance,
        BigDecimal::from(n)
    );
}
fn transfer(a: i64, b: i64) -> TransferDraft {
    TransferDraft {
        source_account_id: a,
        source_currency_id: 1,
        source_amount: 20.into(),
        destination_account_id: b,
        destination_currency_id: 1,
        destination_amount: 20.into(),
        exchange_rate: 1.into(),
        transfer_date: DateTime::parse_from_rfc3339("2026-11-12T10:00:00-06:00")
            .unwrap()
            .to_utc(),
        description: Some("Savings".into()),
        notes: Some("Monthly".into()),
    }
}
#[sqlx::test(migrations = false)]
async fn transfer_crud_replays_and_reconciles(pool: PgPool) {
    let (db, u, bob, a, foreign) = fixture(pool.clone()).await;
    let b = account(&db, u, "Savings").await;
    let v = transfer(a, b);
    let t = db.create_transfer(u, "move", v.clone()).await.unwrap();
    balance(&db, u, a, 1, 80).await;
    balance(&db, u, b, 1, 120).await;
    let history = Transactions::new(db.clone())
        .list(
            u,
            TransactionFilter {
                kind: Some(TransactionType::TransferOut),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(history.items.len(), 1);
    assert_eq!(history.items[0].transfer_id, Some(t.id));
    for id in [t.source_transaction_id, t.destination_transaction_id] {
        assert_eq!(
            Transactions::new(db.clone()).delete(u, id).await,
            Err(TransactionError::TransferImmutable)
        );
        assert_eq!(
            Transactions::new(db.clone())
                .update(
                    u,
                    id,
                    TransactionPatch {
                        amount: Some(5.into()),
                        ..Default::default()
                    }
                )
                .await,
            Err(TransactionError::TransferImmutable)
        );
    }
    assert_eq!(
        db.get_transfer(bob, t.id).await,
        Err(TransactionError::NotFound)
    );
    assert_eq!(
        db.update_transfer(
            bob,
            t.id,
            TransferPatch {
                notes: NullablePatch::Set(None),
                ..Default::default()
            }
        )
        .await,
        Err(TransactionError::NotFound)
    );
    assert_eq!(
        db.delete_transfer(bob, t.id).await,
        Err(TransactionError::NotFound)
    );
    let mut bad = v.clone();
    bad.destination_account_id = foreign;
    assert_eq!(
        db.create_transfer(u, "foreign", bad).await,
        Err(TransactionError::NotFound)
    );
    let mut changed = v.clone();
    changed.source_amount = 21.into();
    changed.destination_amount = 21.into();
    assert_eq!(
        db.create_transfer(u, "move", changed).await,
        Err(TransactionError::IdempotencyConflict)
    );
    let updated = db
        .update_transfer(
            u,
            t.id,
            TransferPatch {
                source_amount: Some(40.into()),
                destination_currency_id: Some(2),
                destination_amount: Some(2.into()),
                exchange_rate: Some("0.05".parse().unwrap()),
                notes: NullablePatch::Set(None),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(updated.fields.notes, None);
    balance(&db, u, a, 1, 60).await;
    balance(&db, u, b, 1, 100).await;
    balance(&db, u, b, 2, 2).await;
    assert_eq!(db.create_transfer(u, "move", v.clone()).await.unwrap(), t);
    let c = account(&db, u, "Third account").await;
    db.update_transfer(
        u,
        t.id,
        TransferPatch {
            source_account_id: Some(c),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    balance(&db, u, a, 1, 100).await;
    balance(&db, u, c, 1, 60).await;
    db.delete_transfer(u, t.id).await.unwrap();
    db.delete_transfer(u, t.id).await.unwrap();
    assert_eq!(
        db.get_transfer(u, t.id).await,
        Err(TransactionError::NotFound)
    );
    assert_eq!(db.create_transfer(u, "move", v).await.unwrap(), t);
    balance(&db, u, a, 1, 100).await;
    balance(&db, u, b, 1, 100).await;
    balance(&db, u, b, 2, 0).await;
}
#[sqlx::test(migrations = false)]
async fn transfers_validate_and_rollback_both_sides(pool: PgPool) {
    let (db, u, _, a, _) = fixture(pool.clone()).await;
    let b = account(&db, u, "Savings").await;
    let v = transfer(a, b);
    for amount in ["1.001", "0", "-1", "1.00001"] {
        let mut bad = v.clone();
        bad.source_amount = amount.parse().unwrap();
        bad.destination_amount = bad.source_amount.clone();
        assert_eq!(
            db.create_transfer(u, "precision", bad).await,
            Err(TransactionError::InvalidInput)
        );
    }
    let mut bad = v.clone();
    bad.destination_account_id = a;
    assert_eq!(
        db.create_transfer(u, "same", bad).await,
        Err(TransactionError::InvalidInput)
    );
    let mut bad = v.clone();
    bad.destination_currency_id = 2;
    bad.destination_amount = 2.into();
    bad.exchange_rate = "0.05".parse().unwrap();
    assert_eq!(
        db.create_transfer(u, "rate", bad).await,
        Err(TransactionError::InvalidInput)
    );
    // Failure on the second movement must roll back transfer, first movement and receipt.
    sqlx::raw_sql("CREATE FUNCTION fail_inbound() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.type='transfer_in' THEN RAISE EXCEPTION 'test failure'; END IF; RETURN NEW; END $$; CREATE TRIGGER fail_inbound BEFORE INSERT ON financial_transaction FOR EACH ROW EXECUTE FUNCTION fail_inbound();").execute(&pool).await.unwrap();
    assert!(db.create_transfer(u, "retry", v.clone()).await.is_err());
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM transfer")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM transfer_create_receipt")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 0);
    balance(&db, u, a, 1, 100).await;
    sqlx::raw_sql(
        "DROP TRIGGER fail_inbound ON financial_transaction; DROP FUNCTION fail_inbound();",
    )
    .execute(&pool)
    .await
    .unwrap();
    let t = db.create_transfer(u, "retry", v).await.unwrap();
    sqlx::raw_sql("CREATE FUNCTION fail_inbound_update() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.type='transfer_in' THEN RAISE EXCEPTION 'test failure'; END IF; RETURN NEW; END $$; CREATE TRIGGER fail_inbound_update BEFORE UPDATE ON financial_transaction FOR EACH ROW EXECUTE FUNCTION fail_inbound_update();").execute(&pool).await.unwrap();
    assert!(
        db.update_transfer(
            u,
            t.id,
            TransferPatch {
                source_amount: Some(30.into()),
                destination_amount: Some(30.into()),
                ..Default::default()
            }
        )
        .await
        .is_err()
    );
    assert!(db.delete_transfer(u, t.id).await.is_err());
    assert_eq!(db.get_transfer(u, t.id).await.unwrap(), t);
    balance(&db, u, a, 1, 80).await;
    balance(&db, u, b, 1, 120).await;
    sqlx::raw_sql("DROP TRIGGER fail_inbound_update ON financial_transaction; DROP FUNCTION fail_inbound_update();").execute(&pool).await.unwrap();

    // A lone movement, inconsistent amount or hard deletion fails at commit.
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("UPDATE financial_transaction SET amount=30 WHERE id=$1")
        .bind(t.source_transaction_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    assert!(tx.commit().await.is_err());
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("DELETE FROM financial_transaction WHERE id=$1")
        .bind(t.source_transaction_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    assert!(tx.commit().await.is_err());
    Accounts::new(db.clone())
        .set_status(u, b, AccountStatus::Inactive)
        .await
        .unwrap();
    assert_eq!(
        db.delete_transfer(u, t.id).await,
        Err(TransactionError::AccountInactive)
    );
    assert!(db.get_transfer(u, t.id).await.is_ok());
    balance(&db, u, a, 1, 80).await;
}
#[sqlx::test(migrations = false)]
async fn concurrent_transfer_retries_and_updates(pool: PgPool) {
    let (db, u, _, a, _) = fixture(pool).await;
    let b = account(&db, u, "Savings").await;
    let v = transfer(a, b);
    let (x, y) = tokio::join!(
        db.create_transfer(u, "same", v.clone()),
        db.create_transfer(u, "same", v)
    );
    let x = x.unwrap();
    assert_eq!(x, y.unwrap());
    balance(&db, u, a, 1, 80).await;
    let p = TransferPatch {
        source_amount: Some(50.into()),
        destination_amount: Some(50.into()),
        ..Default::default()
    };
    let (x, y) = tokio::join!(
        db.update_transfer(u, x.id, p.clone()),
        db.update_transfer(u, x.id, p)
    );
    x.unwrap();
    y.unwrap();
    balance(&db, u, a, 1, 50).await;
    balance(&db, u, b, 1, 150).await;
}
/// A closed account still holds what it held, so it is listed and marked. Only active money is
/// summed per currency, because that is what can still be spent.
#[sqlx::test(migrations = false)]
async fn dashboard_lists_a_closed_account_and_leaves_it_out_of_the_totals(pool: PgPool) {
    let (db, u, _, a, _) = fixture(pool).await;
    let shut = account(&db, u, "Shut").await;
    Accounts::new(db.clone())
        .set_status(u, shut, AccountStatus::Closed)
        .await
        .unwrap();
    let summary = db.dashboard(u, TransactionFilter::default()).await.unwrap();
    let closed: Vec<_> = summary
        .balances
        .iter()
        .filter(|b| b.account_id == shut)
        .collect();
    assert!(!closed.is_empty(), "a closed account is still listed");
    assert!(closed.iter().all(|b| !b.active));
    assert!(
        summary
            .balances
            .iter()
            .any(|b| b.account_id == a && b.active),
        "the open account is still listed and active"
    );
    // Both hold MXN 100, so a total that counted the closed one would read 200.
    let mxn: BigDecimal = summary
        .balances
        .iter()
        .filter(|b| b.active && b.currency_id == 1)
        .map(|b| b.balance.clone())
        .sum();
    assert_eq!(mxn, BigDecimal::from(100));
}
#[sqlx::test(migrations = false)]
async fn dashboard_reconciles_filters_history_and_timezone(pool: PgPool) {
    let (db, u, bob, a, _) = fixture(pool).await;
    let b = account(&db, u, "Savings").await;
    let svc = Transactions::new(db.clone());
    svc.create(u, "income", draft(a, TransactionType::Income, 60))
        .await
        .unwrap();
    svc.create(u, "expense", draft(a, TransactionType::Expense, 20))
        .await
        .unwrap();
    svc.create(u, "adjustment", draft(a, TransactionType::Adjustment, 150))
        .await
        .unwrap();
    let deleted = svc
        .create(u, "delete", draft(a, TransactionType::Expense, 25))
        .await
        .unwrap();
    svc.delete(u, deleted.id).await.unwrap();
    db.create_transfer(u, "move", transfer(a, b)).await.unwrap();
    let f = TransactionFilter {
        from: Some(date("2026-11-12T00:00:00-06:00")),
        to: Some(date("2026-11-13T00:00:00-06:00")),
        ..Default::default()
    };
    let counts = Categories::new(db.clone())
        .list(u, CategoryFilter::default())
        .await
        .unwrap();
    assert_eq!(
        counts.iter().find(|c| c.id == 5).unwrap().transaction_count,
        1
    );
    let other_counts = Categories::new(db.clone())
        .list(bob, CategoryFilter::default())
        .await
        .unwrap();
    assert_eq!(
        other_counts
            .iter()
            .find(|c| c.id == 5)
            .unwrap()
            .transaction_count,
        0
    );
    let summary = db.dashboard(u, f.clone()).await.unwrap();
    assert_eq!(summary.totals.len(), 1);
    assert_eq!(summary.totals[0].income, 60);
    assert_eq!(summary.totals[0].expenses, 20);
    assert_eq!(summary.spending_by_category[0].amount, 20);
    let history = svc.list(u, f.clone()).await.unwrap();
    assert_eq!(summary.recent_transactions, history.items);
    assert!(
        summary
            .balances
            .iter()
            .any(|v| v.account_id == a && v.currency_id == 1 && v.balance == -30)
    );
    let filtered = db
        .dashboard(
            u,
            TransactionFilter {
                account_id: Some(b),
                currency_id: Some(2),
                ..f.clone()
            },
        )
        .await
        .unwrap();
    assert!(filtered.totals.is_empty());
    assert!(filtered.recent_transactions.is_empty());
    assert_eq!(filtered.balances.len(), 1);
    let boundary = db
        .dashboard(
            u,
            TransactionFilter {
                to: Some(date("2026-11-12T16:00:00Z")),
                ..f.clone()
            },
        )
        .await
        .unwrap();
    assert!(boundary.recent_transactions.is_empty());
    let other = db
        .dashboard(
            bob,
            TransactionFilter {
                account_id: Some(a),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert!(other.balances.is_empty());
    assert!(other.totals.is_empty());
    Accounts::new(db.clone())
        .set_status(u, a, AccountStatus::Closed)
        .await
        .unwrap();
    let closed = db.dashboard(u, f).await.unwrap();
    // A closed account keeps its history, so it is still listed, marked as no longer active.
    assert!(
        closed
            .balances
            .iter()
            .filter(|v| v.account_id == a)
            .all(|v| !v.active)
    );
    assert!(closed.balances.iter().any(|v| v.account_id == a));
    assert_eq!(closed.totals[0].income, 60);
}
fn date(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s).unwrap().to_utc()
}
#[sqlx::test(migrations = false)]
async fn representative_history_query_performance(pool: PgPool) {
    let (db, u, _, a, _) = fixture(pool.clone()).await;
    sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,category_id,amount,transaction_date,description) SELECT $1,1,'income',1,1,'2020-01-01'::timestamptz+n*interval '1 hour','Performance fixture' FROM generate_series(1,20000) n").bind(a).execute(&pool).await.unwrap();
    sqlx::raw_sql("ANALYZE financial_transaction; ANALYZE account; ANALYZE person;")
        .execute(&pool)
        .await
        .unwrap();
    let start = std::time::Instant::now();
    let summary = db.dashboard(u, TransactionFilter::default()).await.unwrap();
    let dashboard_ms = start.elapsed().as_millis();
    assert_eq!(summary.totals[0].income, 20000);
    let start = std::time::Instant::now();
    let page = Transactions::new(db)
        .list(
            u,
            TransactionFilter {
                account_id: Some(a),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    let list_ms = start.elapsed().as_millis();
    assert_eq!(page.items.len(), 50);
    assert!(page.has_more);
    let plan:Vec<(String,)>=sqlx::query_as("EXPLAIN (ANALYZE,BUFFERS) SELECT id FROM financial_transaction WHERE account_id=$1 AND deleted_at IS NULL ORDER BY transaction_date DESC,id DESC LIMIT 50").bind(a).fetch_all(&pool).await.unwrap();
    eprintln!("20,000 movements: dashboard={dashboard_ms}ms; list={list_ms}ms; plan={plan:?}");
    assert!(plan.iter().any(|r| r.0.contains("Index")));
}
