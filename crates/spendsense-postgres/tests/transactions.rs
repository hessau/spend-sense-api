use bigdecimal::BigDecimal;
use chrono::{DateTime, Utc};
use spendsense_app::{
    account::{AccountChange, AccountStatus, AccountStore, Accounts, CurrencySetup},
    category::{Categories, CategoryType},
    identity::{CompleteFields, Identity, IdentityStore},
    transaction::*,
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
#[sqlx::test(migrations = false)]
async fn crud_reconciles(pool: PgPool) {
    let (db, u, _, a, _) = fixture(pool.clone()).await;
    let svc = Transactions::new(db.clone());
    let i = svc
        .create(u, "income", draft(a, TransactionType::Income, 50))
        .await
        .unwrap();
    balance(&db, u, a, 1, 150).await;
    let e = svc
        .create(u, "expense", draft(a, TransactionType::Expense, 200))
        .await
        .unwrap();
    balance(&db, u, a, 1, -50).await;
    let d = svc
        .create(u, "adjust", draft(a, TransactionType::Adjustment, 10))
        .await
        .unwrap();
    balance(&db, u, a, 1, -60).await;
    svc.update(
        u,
        d.id,
        TransactionPatch {
            adjustment_direction: NullablePatch::Set(Some(AdjustmentDirection::Increase)),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    balance(&db, u, a, 1, -40).await;
    svc.update(
        u,
        e.id,
        TransactionPatch {
            amount: Some(BigDecimal::from(20)),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    balance(&db, u, a, 1, 140).await;
    svc.delete(u, i.id).await.unwrap();
    svc.delete(u, i.id).await.unwrap();
    balance(&db, u, a, 1, 90).await;
    assert_eq!(svc.get(u, i.id).await, Err(TransactionError::NotFound));
    let other = account(&db, u, "Savings").await;
    svc.update(
        u,
        e.id,
        TransactionPatch {
            account_id: Some(other),
            currency_id: Some(2),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    balance(&db, u, a, 1, 110).await;
    balance(&db, u, other, 2, -20).await;
    let before = svc.get(u, e.id).await.unwrap();
    assert_eq!(
        svc.update(
            u,
            e.id,
            TransactionPatch {
                kind: Some(TransactionType::Adjustment),
                ..Default::default()
            }
        )
        .await,
        Err(TransactionError::InvalidInput)
    );
    assert_eq!(svc.get(u, e.id).await.unwrap(), before);
    svc.update(
        u,
        e.id,
        TransactionPatch {
            kind: Some(TransactionType::Income),
            category_id: NullablePatch::Set(Some(1)),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    balance(&db, u, other, 2, 20).await;
    svc.update(
        u,
        e.id,
        TransactionPatch {
            kind: Some(TransactionType::Adjustment),
            category_id: NullablePatch::Set(None),
            adjustment_direction: NullablePatch::Set(Some(AdjustmentDirection::Decrease)),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    balance(&db, u, other, 2, -20).await;
    let no_op = svc.get(u, e.id).await.unwrap();
    assert_eq!(
        svc.update(
            u,
            e.id,
            TransactionPatch {
                amount: Some(BigDecimal::from(20)),
                ..Default::default()
            }
        )
        .await
        .unwrap()
        .updated_at,
        no_op.updated_at
    );
    let opening: i64 = sqlx::query_scalar(
        "SELECT id FROM financial_transaction WHERE account_id=$1 AND is_opening_balance",
    )
    .bind(a)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(svc.get(u, opening).await.unwrap().is_opening_balance);
    assert_eq!(
        svc.delete(u, opening).await,
        Err(TransactionError::OpeningImmutable)
    );
    assert_eq!(
        svc.update(
            u,
            opening,
            TransactionPatch {
                description: Some("Changed".into()),
                ..Default::default()
            }
        )
        .await,
        Err(TransactionError::OpeningImmutable)
    );
}
#[sqlx::test(migrations = false)]
async fn owner_isolation_and_lifecycle(pool: PgPool) {
    let (db, u, bob, a, b) = fixture(pool.clone()).await;
    let svc = Transactions::new(db.clone());
    let t = svc
        .create(u, "one", draft(a, TransactionType::Income, 10))
        .await
        .unwrap();
    assert_eq!(svc.get(bob, t.id).await, Err(TransactionError::NotFound));
    assert_eq!(svc.delete(bob, t.id).await, Err(TransactionError::NotFound));
    assert_eq!(
        svc.update(
            bob,
            t.id,
            TransactionPatch {
                account_id: Some(b),
                ..Default::default()
            }
        )
        .await,
        Err(TransactionError::NotFound)
    );
    assert_eq!(
        svc.update(
            u,
            t.id,
            TransactionPatch {
                account_id: Some(b),
                ..Default::default()
            }
        )
        .await,
        Err(TransactionError::NotFound)
    );
    assert_eq!(
        svc.create(u, "foreign", draft(b, TransactionType::Income, 10))
            .await,
        Err(TransactionError::NotFound)
    );
    assert!(
        svc.list(
            bob,
            TransactionFilter {
                account_id: Some(a),
                ..Default::default()
            }
        )
        .await
        .unwrap()
        .items
        .is_empty()
    );
    let own = Categories::new(db.clone())
        .create(bob, "Private", CategoryType::Income)
        .await
        .unwrap();
    let mut hidden = draft(a, TransactionType::Income, 2);
    hidden.category_id = Some(own.id);
    assert_eq!(
        svc.create(u, "hidden", hidden).await,
        Err(TransactionError::InvalidCategory)
    );
    db.change(u, a, AccountChange::SetStatus(AccountStatus::Inactive))
        .await
        .unwrap();
    assert_eq!(
        svc.create(u, "inactive", draft(a, TransactionType::Income, 1))
            .await,
        Err(TransactionError::AccountInactive)
    );
    assert!(svc.get(u, t.id).await.is_ok());
    db.change(u, a, AccountChange::SetStatus(AccountStatus::Active))
        .await
        .unwrap();
    svc.delete(u, t.id).await.unwrap();
    db.change(u, a, AccountChange::SetStatus(AccountStatus::Closed))
        .await
        .unwrap();
    assert_eq!(svc.delete(u, t.id).await, Ok(()));
    assert_eq!(
        svc.create(u, "closed", draft(a, TransactionType::Expense, 1))
            .await,
        Err(TransactionError::AccountClosed)
    );
    // Validated successful retries still work after lifecycle changes.
    assert_eq!(
        svc.create(u, "one", draft(a, TransactionType::Income, 10))
            .await
            .unwrap(),
        t
    );
}
#[sqlx::test(migrations = false)]
async fn idempotent_create(pool: PgPool) {
    let (db, u, bob, a, b) = fixture(pool.clone()).await;
    let svc = Transactions::new(db.clone());
    let v = draft(a, TransactionType::Income, 10);
    let (x, y) = tokio::join!(
        svc.create(u, "same", v.clone()),
        svc.create(u, "same", v.clone())
    );
    let original = x.unwrap();
    assert_eq!(original, y.unwrap());
    balance(&db, u, a, 1, 110).await;
    assert_eq!(
        svc.create(u, "same", draft(a, TransactionType::Income, 11))
            .await,
        Err(TransactionError::IdempotencyConflict)
    );
    let mut equivalent = v.clone();
    equivalent.amount = "10.0000".parse().unwrap();
    equivalent.transaction_date = DateTime::parse_from_rfc3339("2026-11-12T16:00:00Z")
        .unwrap()
        .to_utc();
    assert_eq!(svc.create(u, "same", equivalent).await.unwrap(), original);
    svc.update(
        u,
        original.id,
        TransactionPatch {
            amount: Some(BigDecimal::from(22)),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(svc.create(u, "same", v.clone()).await.unwrap(), original);
    svc.delete(u, original.id).await.unwrap();
    assert_eq!(svc.create(u, "same", v).await.unwrap(), original);
    balance(&db, u, a, 1, 100).await;
    svc.create(bob, "same", draft(b, TransactionType::Income, 10))
        .await
        .unwrap();
    let mut bad = draft(a, TransactionType::Expense, 1);
    bad.category_id = Some(1);
    assert_eq!(
        svc.create(u, "retry", bad).await,
        Err(TransactionError::InvalidCategory)
    );
    svc.create(u, "retry", draft(a, TransactionType::Expense, 1))
        .await
        .unwrap();
    let count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM financial_transaction WHERE account_id=$1 AND NOT is_opening_balance",
    )
    .bind(a)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(count, 2);
    let mut tx = pool.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO transaction_create_receipt(user_id,key,request) VALUES($1,'unfinished','{}')",
    )
    .bind(u)
    .execute(&mut *tx)
    .await
    .unwrap();
    assert!(tx.commit().await.is_err());
}
#[sqlx::test(migrations = false)]
async fn filters_and_pages(pool: PgPool) {
    let (db, u, _, a, b) = fixture(pool.clone()).await;
    let svc = Transactions::new(db.clone());
    let mut ids = Vec::new();
    for n in 1..=4 {
        ids.push(
            svc.create(u, &format!("i{n}"), draft(a, TransactionType::Income, n))
                .await
                .unwrap()
                .id,
        );
    }
    let filter = TransactionFilter {
        account_id: Some(a),
        currency_id: Some(1),
        category_id: Some(1),
        kind: Some(TransactionType::Income),
        from: Some(date("2026-11-12T16:00:00Z")),
        to: Some(date("2026-11-12T16:00:01Z")),
        limit: 2,
        sort: DateSort::Asc,
        ..Default::default()
    };
    let first = svc.list(u, filter.clone()).await.unwrap();
    assert!(first.has_more);
    assert_eq!(
        first.items.iter().map(|x| x.id).collect::<Vec<_>>(),
        ids[..2]
    );
    let last = svc
        .list(
            u,
            TransactionFilter {
                offset: 2,
                ..filter.clone()
            },
        )
        .await
        .unwrap();
    assert!(!last.has_more);
    assert_eq!(
        last.items.iter().map(|x| x.id).collect::<Vec<_>>(),
        ids[2..]
    );
    let desc = svc
        .list(
            u,
            TransactionFilter {
                sort: DateSort::Desc,
                limit: 4,
                ..filter.clone()
            },
        )
        .await
        .unwrap();
    assert_eq!(
        desc.items.iter().map(|x| x.id).collect::<Vec<_>>(),
        ids.iter().copied().rev().collect::<Vec<_>>()
    );
    svc.delete(u, ids[0]).await.unwrap();
    assert_eq!(
        svc.list(
            u,
            TransactionFilter {
                limit: 100,
                ..filter.clone()
            }
        )
        .await
        .unwrap()
        .items
        .len(),
        3
    );
    assert!(
        svc.list(
            u,
            TransactionFilter {
                account_id: Some(b),
                ..filter.clone()
            }
        )
        .await
        .unwrap()
        .items
        .is_empty()
    );
    assert!(
        svc.list(
            u,
            TransactionFilter {
                to: filter.from,
                from: None,
                ..filter
            }
        )
        .await
        .unwrap()
        .items
        .is_empty()
    );
}
fn date(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s).unwrap().to_utc()
}
#[sqlx::test(migrations = false)]
async fn precision_and_schema_guards(pool: PgPool) {
    let (db, u, _, a, _) = fixture(pool.clone()).await;
    let svc = Transactions::new(db.clone());
    let mut v = draft(a, TransactionType::Income, 1);
    v.amount = "1.001".parse().unwrap();
    assert_eq!(
        svc.create(u, "precision", v).await,
        Err(TransactionError::InvalidInput)
    );
    let mut v = draft(a, TransactionType::Income, 1);
    v.amount = "1.2300".parse().unwrap();
    svc.create(u, "trailing", v).await.unwrap();
    for (kind, dir, cat) in [
        ("income", Some("increase"), Some(1_i64)),
        ("expense", None, None),
        ("adjustment", None, None),
        ("adjustment", Some("increase"), Some(1)),
    ] {
        assert!(sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,adjustment_direction,category_id,amount,description) VALUES($1,1,$2,$3,$4,1,'invalid')").bind(a).bind(kind).bind(dir).bind(cat).execute(&pool).await.is_err());
    }
    assert!(sqlx::query("UPDATE financial_transaction SET description='edited' WHERE account_id=$1 AND is_opening_balance").bind(a).execute(&pool).await.is_err());
}
#[sqlx::test(migrations = false)]
async fn write_races(pool: PgPool) {
    let (db, u, _, a, _) = fixture(pool.clone()).await;
    // Wait for an actual database lock wait, not a timing delay.
    let mut blocker = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM account WHERE id=$1 FOR UPDATE")
        .bind(a)
        .execute(&mut *blocker)
        .await
        .unwrap();
    let worker_db = db.clone();
    let task = tokio::spawn(async move {
        Transactions::new(worker_db)
            .create(u, "raced", draft(a, TransactionType::Income, 1))
            .await
    });
    wait_for_lock(&pool).await;
    sqlx::query("UPDATE account SET status='closed' WHERE id=$1")
        .bind(a)
        .execute(&mut *blocker)
        .await
        .unwrap();
    blocker.commit().await.unwrap();
    assert_eq!(task.await.unwrap(), Err(TransactionError::AccountClosed));
    balance(&db, u, a, 1, 100).await;
    let receipt: i64 =
        sqlx::query_scalar("SELECT count(*) FROM transaction_create_receipt WHERE key='raced'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(receipt, 0);
    // Two opposing moves must use the same parent lock order.
    let left = account(&db, u, "Left").await;
    let right = account(&db, u, "Right").await;
    let svc = Arc::new(Transactions::new(db.clone()));
    let x = svc
        .create(u, "x", draft(left, TransactionType::Income, 1))
        .await
        .unwrap();
    let y = svc
        .create(u, "y", draft(right, TransactionType::Income, 2))
        .await
        .unwrap();
    let (a, b) = tokio::join!(
        svc.update(
            u,
            x.id,
            TransactionPatch {
                account_id: Some(right),
                ..Default::default()
            }
        ),
        svc.update(
            u,
            y.id,
            TransactionPatch {
                account_id: Some(left),
                ..Default::default()
            }
        )
    );
    assert!(a.is_ok() && b.is_ok());
    balance(&db, u, left, 1, 102).await;
    balance(&db, u, right, 1, 101).await;
}
async fn wait_for_lock(pool: &PgPool) {
    let start = std::time::Instant::now();
    loop {
        let waiting:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND pid<>pg_backend_pid())").fetch_one(pool).await.unwrap();
        if waiting {
            break;
        }
        assert!(
            start.elapsed().as_secs() < 10,
            "worker did not wait for database lock"
        );
        tokio::task::yield_now().await;
    }
}

#[sqlx::test(migrations = false)]
async fn position_and_category_races(pool: PgPool) {
    use spendsense_app::account::{AccountError, CurrencyChange};
    let (db, u, _, a, _) = fixture(pool.clone()).await;
    let mut held = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM account WHERE id=$1 FOR UPDATE")
        .bind(a)
        .execute(&mut *held)
        .await
        .unwrap();
    let worker = db.clone();
    let mut v = draft(a, TransactionType::Income, 1);
    v.currency_id = 2;
    let task = tokio::spawn(async move {
        Transactions::new(worker)
            .create(u, "inactive-pair", v)
            .await
    });
    wait_for_lock(&pool).await;
    sqlx::query(
        "UPDATE account_currency SET status='inactive' WHERE account_id=$1 AND currency_id=2",
    )
    .bind(a)
    .execute(&mut *held)
    .await
    .unwrap();
    held.commit().await.unwrap();
    assert_eq!(task.await.unwrap(), Err(TransactionError::CurrencyInactive));
    db.change(u, a, AccountChange::Currency(CurrencyChange::Reactivate(2)))
        .await
        .unwrap();
    let mut held = pool.begin().await.unwrap();
    sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,category_id,amount,description) VALUES($1,2,'income',1,1,'Pending income')").bind(a).execute(&mut *held).await.unwrap();
    let worker = db.clone();
    let task = tokio::spawn(async move {
        worker
            .change(u, a, AccountChange::Currency(CurrencyChange::Deactivate(2)))
            .await
    });
    wait_for_lock(&pool).await;
    held.commit().await.unwrap();
    assert_eq!(task.await.unwrap(), Err(AccountError::NonzeroBalance));

    let categories = Categories::new(db.clone());
    let c = categories
        .create(u, "Raced", CategoryType::Income)
        .await
        .unwrap();
    let mut held = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM category WHERE id=$1 FOR UPDATE")
        .bind(c.id)
        .execute(&mut *held)
        .await
        .unwrap();
    let worker = db.clone();
    let mut v = draft(a, TransactionType::Income, 1);
    v.category_id = Some(c.id);
    let task = tokio::spawn(async move {
        Transactions::new(worker)
            .create(u, "inactive-category", v)
            .await
    });
    wait_for_lock(&pool).await;
    sqlx::query("UPDATE category SET status='inactive' WHERE id=$1")
        .bind(c.id)
        .execute(&mut *held)
        .await
        .unwrap();
    held.commit().await.unwrap();
    assert_eq!(task.await.unwrap(), Err(TransactionError::InvalidCategory));
    categories.set_active(u, c.id, true).await.unwrap();
    let svc = Transactions::new(db.clone());
    let mut v = draft(a, TransactionType::Income, 2);
    v.category_id = Some(c.id);
    let t = svc.create(u, "retained", v.clone()).await.unwrap();
    categories.set_active(u, c.id, false).await.unwrap();
    assert!(
        svc.update(
            u,
            t.id,
            TransactionPatch {
                description: Some("Historical edit".into()),
                ..Default::default()
            }
        )
        .await
        .is_ok()
    );
    assert_eq!(
        svc.create(u, "inactive-new", v).await,
        Err(TransactionError::InvalidCategory)
    );

    let b = account(&db, u, "Second").await;
    let c = account(&db, u, "Third").await;
    let t = svc
        .create(u, "moving", draft(a, TransactionType::Income, 4))
        .await
        .unwrap();
    let (x, y) = tokio::join!(
        svc.update(
            u,
            t.id,
            TransactionPatch {
                account_id: Some(b),
                ..Default::default()
            }
        ),
        svc.update(
            u,
            t.id,
            TransactionPatch {
                account_id: Some(c),
                ..Default::default()
            }
        )
    );
    assert!(x.is_ok() && y.is_ok());
    let final_row = svc.get(u, t.id).await.unwrap();
    assert!([b, c].contains(&final_row.fields.account_id));
    for id in [b, c] {
        balance(
            &db,
            u,
            id,
            1,
            if id == final_row.fields.account_id {
                104
            } else {
                100
            },
        )
        .await;
    }
}

#[sqlx::test(migrations = false)]
async fn migration_preserves_opening_history(pool: PgPool) {
    let all = sqlx::migrate!("./migrations");
    let previous = sqlx::migrate::Migrator {
        migrations: std::borrow::Cow::Owned(
            all.iter()
                .filter(|m| m.version < 20261112000002)
                .cloned()
                .collect(),
        ),
        ..sqlx::migrate::Migrator::DEFAULT
    };
    previous.run(&pool).await.unwrap();
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    let u = owner(&db, "legacy").await;
    // Do not run the current account adapter against a pre-feature schema.
    let mut tx = pool.begin().await.unwrap();
    let a: i64 = sqlx::query_scalar("INSERT INTO account(name,account_type_id,person_id) SELECT 'Legacy',1,id FROM person WHERE user_id=$1 AND is_self RETURNING account.id")
        .bind(u).fetch_one(&mut *tx).await.unwrap();
    sqlx::query("INSERT INTO account_currency(account_id,currency_id,is_primary) VALUES($1,1,true),($1,2,false)")
        .bind(a).execute(&mut *tx).await.unwrap();
    sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,adjustment_direction,amount,transaction_date,description,is_opening_balance) VALUES($1,1,'adjustment','increase',100,now(),'Opening balance',true)")
        .bind(a).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    let before:(i64,BigDecimal,DateTime<Utc>,bool)=sqlx::query_as("SELECT id,amount,transaction_date,is_opening_balance FROM financial_transaction WHERE account_id=$1").bind(a).fetch_one(&pool).await.unwrap();
    all.run(&pool).await.unwrap();
    all.run(&pool).await.unwrap();
    let after:(i64,BigDecimal,DateTime<Utc>,bool)=sqlx::query_as("SELECT id,amount,transaction_date,is_opening_balance FROM financial_transaction WHERE account_id=$1").bind(a).fetch_one(&pool).await.unwrap();
    assert_eq!(before, after);
    balance(&db, u, a, 1, 100).await;
    let history = Transactions::new(db).get(u, before.0).await.unwrap();
    assert!(history.is_opening_balance);
    assert_eq!(history.fields.category_id, None);
}

#[sqlx::test(migrations = false)]
async fn representative_history_query_plans(pool: PgPool) {
    let (db, u, _, a, _) = fixture(pool.clone()).await;
    sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,category_id,amount,transaction_date,description)
        SELECT $1,1,CASE WHEN n%2=0 THEN 'income' ELSE 'expense' END,CASE WHEN n%2=0 THEN 1 ELSE 5 END,1,
        '2021-01-01T00:00:00Z'::timestamptz+n*interval '2 hours','Representative history' FROM generate_series(1,20000) n")
        .bind(a).execute(&pool).await.unwrap();
    sqlx::query("ANALYZE financial_transaction")
        .execute(&pool)
        .await
        .unwrap();
    for account_filter in [false, true] {
        let account_predicate = if account_filter {
            "AND ft.account_id=$2"
        } else {
            "AND ($2::bigint IS NOT NULL)"
        };
        let sql=format!("EXPLAIN (ANALYZE,BUFFERS) SELECT ft.id FROM financial_transaction ft JOIN account a ON a.id=ft.account_id JOIN person p ON p.id=a.person_id
            WHERE p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL AND ft.deleted_at IS NULL {account_predicate}
            AND ft.transaction_date >= '2024-01-01Z'::timestamptz AND ft.currency_id=1 AND ft.type='income' AND ft.category_id=1
            ORDER BY ft.transaction_date DESC,ft.id DESC LIMIT 51");
        let plan: Vec<String> = sqlx::query_scalar(&sql)
            .bind(u)
            .bind(a)
            .fetch_all(&pool)
            .await
            .unwrap();
        assert!(plan.iter().any(|line| line.contains("Execution Time")));
        println!("account_filter={account_filter}:\n{}", plan.join("\n"));
    }
    // Newest records are within 2025; the projection reconciles 10,000 income/expense pairs.
    balance(&db, u, a, 1, 100).await;
}
