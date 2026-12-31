use spendsense_app::{
    account::{AccountError, AccountFilter, AccountStatus, AccountStore, Accounts, AliasPatch},
    identity::{CompleteFields, Identity, IdentityStore},
};
use spendsense_postgres::Postgres;
use sqlx::PgPool;
use std::sync::Arc;

async fn owner(db: &Postgres, name: &str, complete: bool) -> i64 {
    let identity = Identity {
        issuer: "https://accounts.test/".into(),
        subject: name.into(),
    };
    let user = db
        .provision(&identity, &format!("{name}@example.com"))
        .await
        .unwrap();
    if complete {
        db.complete(
            &identity,
            &CompleteFields {
                username: name.into(),
                first_name: name.into(),
                last_name: "Test".into(),
            },
        )
        .await
        .unwrap();
    }
    user.id
}
async fn type_id(pool: &PgPool, category: &str) -> i64 {
    sqlx::query_scalar("SELECT id FROM account_type WHERE category=$1")
        .bind(category)
        .fetch_one(pool)
        .await
        .unwrap()
}
async fn stamp(pool: &PgPool, id: i64) -> String {
    sqlx::query_scalar("SELECT updated_at::text FROM account WHERE id=$1")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}
async fn count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM account")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = false)]
async fn account_contract(pool: PgPool) {
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    db.migrate().await.unwrap();
    let alice = owner(&db, "alice", true).await;
    let bob = owner(&db, "bob", true).await;
    let savings = type_id(&pool, "savings").await;
    let transactional = type_id(&pool, "transactional").await;
    let accounts = Accounts::new(db.clone());
    assert!(
        accounts
            .list(alice, AccountFilter::default())
            .await
            .unwrap()
            .is_empty()
    );
    let a = accounts
        .create(
            alice,
            " Wallet ",
            Some(" Cash "),
            transactional,
            &[spendsense_app::account::CurrencySetup::zero(1, true)],
        )
        .await
        .unwrap();
    assert_eq!(a.name, "Wallet");
    assert_eq!(a.alias.as_deref(), Some("Cash"));
    assert_eq!(a.status, AccountStatus::Active);
    let person:(i64,i64,bool)=sqlx::query_as("SELECT a.person_id,p.user_id,p.is_self FROM account a JOIN person p ON p.id=a.person_id WHERE a.id=$1").bind(a.id).fetch_one(&pool).await.unwrap();
    assert_eq!(person, (a.person_id, alice, true));
    let other = accounts
        .create(
            bob,
            "Wallet",
            None,
            savings,
            &[spendsense_app::account::CurrencySetup::zero(1, true)],
        )
        .await
        .unwrap();
    let duplicate = accounts
        .create(
            alice,
            "Wallet",
            None,
            transactional,
            &[spendsense_app::account::CurrencySetup::zero(1, true)],
        )
        .await
        .unwrap();
    let early = accounts
        .create(
            alice,
            "Alpha",
            None,
            savings,
            &[spendsense_app::account::CurrencySetup::zero(1, true)],
        )
        .await
        .unwrap();
    assert_eq!(
        accounts
            .list(alice, AccountFilter::default())
            .await
            .unwrap()
            .iter()
            .map(|a| a.id)
            .collect::<Vec<_>>(),
        vec![early.id, a.id, duplicate.id]
    );
    assert_eq!(
        accounts
            .list(bob, AccountFilter::default())
            .await
            .unwrap()
            .len(),
        1
    );
    for id in [other.id, i64::MAX] {
        assert_eq!(accounts.get(alice, id).await, Err(AccountError::NotFound));
        assert_eq!(
            accounts
                .update(alice, id, Some("Stolen"), AliasPatch::Keep, None)
                .await,
            Err(AccountError::NotFound)
        );
        for s in [
            AccountStatus::Active,
            AccountStatus::Inactive,
            AccountStatus::Closed,
        ] {
            assert_eq!(
                accounts.set_status(alice, id, s).await,
                Err(AccountError::NotFound)
            );
        }
    }
    let changed = accounts
        .update(
            alice,
            a.id,
            Some("New"),
            AliasPatch::Set(None),
            Some(savings),
        )
        .await
        .unwrap();
    assert_eq!(changed.name, "New");
    assert_eq!(changed.alias, None);
    assert_eq!(changed.category, "savings");
    assert_eq!(
        accounts
            .update(
                alice,
                a.id,
                Some("Rollback"),
                AliasPatch::Set(Some("Bad".into())),
                Some(i64::MAX)
            )
            .await,
        Err(AccountError::InvalidType)
    );
    assert_eq!(accounts.get(alice, a.id).await.unwrap(), changed);
    let before = stamp(&pool, a.id).await;
    accounts
        .update(alice, a.id, Some("New"), AliasPatch::Keep, Some(savings))
        .await
        .unwrap();
    assert_eq!(stamp(&pool, a.id).await, before);
    accounts
        .set_status(alice, a.id, AccountStatus::Inactive)
        .await
        .unwrap();
    let before = stamp(&pool, a.id).await;
    accounts
        .set_status(alice, a.id, AccountStatus::Inactive)
        .await
        .unwrap();
    assert_eq!(stamp(&pool, a.id).await, before);
    accounts
        .update(
            alice,
            a.id,
            None,
            AliasPatch::Set(Some("Inactive".into())),
            None,
        )
        .await
        .unwrap();
    let filtered = accounts
        .list(
            alice,
            AccountFilter {
                category: Some("savings".into()),
                account_type_id: Some(savings),
                status: Some(AccountStatus::Inactive),
                currency_id: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].id, a.id);
    assert!(
        accounts
            .list(
                alice,
                AccountFilter {
                    category: Some("transactional".into()),
                    account_type_id: Some(savings),
                    status: None,
                    currency_id: None,
                }
            )
            .await
            .unwrap()
            .is_empty()
    );
    accounts
        .set_status(alice, a.id, AccountStatus::Active)
        .await
        .unwrap();
    let before = stamp(&pool, a.id).await;
    accounts
        .set_status(alice, a.id, AccountStatus::Active)
        .await
        .unwrap();
    assert_eq!(stamp(&pool, a.id).await, before);
    sqlx::query("UPDATE account_type SET deleted_at=now() WHERE id=$1")
        .bind(savings)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        accounts.get(alice, a.id).await.unwrap().account_type_id,
        savings
    );
    accounts
        .update(
            alice,
            a.id,
            Some("Retired"),
            AliasPatch::Keep,
            Some(savings),
        )
        .await
        .unwrap();
    let initial = count(&pool).await;
    assert_eq!(
        accounts
            .create(
                alice,
                "Retired",
                None,
                savings,
                &[spendsense_app::account::CurrencySetup::zero(1, true)]
            )
            .await,
        Err(AccountError::InvalidType)
    );
    assert_eq!(
        accounts
            .create(
                alice,
                "Missing",
                None,
                i64::MAX,
                &[spendsense_app::account::CurrencySetup::zero(1, true)]
            )
            .await,
        Err(AccountError::InvalidType)
    );
    assert_eq!(count(&pool).await, initial);
    assert_eq!(
        accounts
            .update(
                alice,
                duplicate.id,
                Some("Rollback"),
                AliasPatch::Keep,
                Some(savings)
            )
            .await,
        Err(AccountError::InvalidType)
    );
    assert_eq!(
        accounts.get(alice, duplicate.id).await.unwrap().name,
        "Wallet"
    );
    sqlx::query("INSERT INTO account_category(code) VALUES ('investment')")
        .execute(&pool)
        .await
        .unwrap();
    let non_mvp: i64 = sqlx::query_scalar(
        "INSERT INTO account_type(name,category) VALUES ('Investment','investment') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        accounts
            .create(
                alice,
                "Unsupported",
                None,
                non_mvp,
                &[spendsense_app::account::CurrencySetup::zero(1, true)]
            )
            .await,
        Err(AccountError::InvalidType)
    );
    let closed = accounts
        .set_status(alice, a.id, AccountStatus::Closed)
        .await
        .unwrap();
    let before = stamp(&pool, a.id).await;
    assert_eq!(
        accounts
            .set_status(alice, a.id, AccountStatus::Closed)
            .await
            .unwrap(),
        closed
    );
    assert_eq!(stamp(&pool, a.id).await, before);
    assert_eq!(
        accounts
            .update(alice, a.id, None, AliasPatch::Set(None), None)
            .await,
        Err(AccountError::Closed)
    );
    for s in [AccountStatus::Active, AccountStatus::Inactive] {
        assert_eq!(
            accounts.set_status(alice, a.id, s).await,
            Err(AccountError::Closed)
        );
    }
    assert_eq!(accounts.get(alice, a.id).await.unwrap(), closed);
    assert!(
        accounts
            .list(alice, AccountFilter::default())
            .await
            .unwrap()
            .iter()
            .any(|v| v.id == a.id)
    );
    let retained: (i64, i64, bool) = sqlx::query_as(
        "SELECT person_id,account_type_id,deleted_at IS NULL FROM account WHERE id=$1",
    )
    .bind(a.id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(retained, (a.person_id, savings, true));
    assert!(sqlx::query("INSERT INTO account(name,person_id,account_type_id) VALUES ('Bad',9223372036854775807,$1)").bind(transactional).execute(&pool).await.is_err());
    assert!(sqlx::query("INSERT INTO account(name,person_id,account_type_id) VALUES ('Bad',$1,9223372036854775807)").bind(a.person_id).execute(&pool).await.is_err());
    assert!(sqlx::query("INSERT INTO account(name,person_id,account_type_id,status) VALUES ('Bad',$1,$2,'other')").bind(a.person_id).bind(transactional).execute(&pool).await.is_err());
    assert!(
        sqlx::query("DELETE FROM person WHERE id=$1")
            .bind(a.person_id)
            .execute(&pool)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("DELETE FROM account_type WHERE id=$1")
            .bind(savings)
            .execute(&pool)
            .await
            .is_err()
    );
    sqlx::query("UPDATE account SET deleted_at=now() WHERE id=$1")
        .bind(duplicate.id)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        accounts.get(alice, duplicate.id).await,
        Err(AccountError::NotFound)
    );
    assert!(
        !accounts
            .list(alice, AccountFilter::default())
            .await
            .unwrap()
            .iter()
            .any(|v| v.id == duplicate.id)
    );
    // Inactive Person still permits historical reads, but cannot own newly created accounts.
    sqlx::query("UPDATE person SET status='inactive' WHERE id=$1")
        .bind(a.person_id)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(accounts.get(alice, a.id).await.unwrap(), closed);
}

#[sqlx::test(migrations = false)]
async fn creation_requires_active_self_person(pool: PgPool) {
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    let t = type_id(&pool, "savings").await;
    let missing = owner(&db, "pending", false).await;
    let inactive = owner(&db, "inactive", true).await;
    let deleted = owner(&db, "deleted", true).await;
    sqlx::query("UPDATE person SET status='inactive' WHERE user_id=$1")
        .bind(inactive)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE person SET deleted_at=now() WHERE user_id=$1")
        .bind(deleted)
        .execute(&pool)
        .await
        .unwrap();
    // A non-self Person cannot be substituted for the missing self Person.
    sqlx::query("INSERT INTO person(user_id,first_name,last_name) VALUES ($1,'Other','Person')")
        .bind(missing)
        .execute(&pool)
        .await
        .unwrap();
    let accounts = Accounts::new(db);
    for user in [missing, inactive, deleted] {
        assert_eq!(
            accounts
                .create(
                    user,
                    "No account",
                    None,
                    t,
                    &[spendsense_app::account::CurrencySetup::zero(1, true)]
                )
                .await,
            Err(AccountError::SelfPersonRequired)
        );
    }
    assert_eq!(count(&pool).await, 0);
}

// Hold the row lock until both adapter mutations are visibly waiting on PostgreSQL.
async fn wait_for_two_locks(pool: &PgPool) {
    for _ in 0..1000 {
        let waiting:i64=sqlx::query_scalar("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND query LIKE '%FOR UPDATE OF a%'").fetch_one(pool).await.unwrap();
        if waiting >= 2 {
            return;
        }
        tokio::task::yield_now().await;
    }
    panic!("both account mutations did not reach their row locks");
}
#[sqlx::test(migrations = false)]
async fn concurrent_mutations_preserve_metadata_and_terminal_close(pool: PgPool) {
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    let user = owner(&db, "racer", true).await;
    let t = type_id(&pool, "savings").await;
    let accounts = Arc::new(Accounts::new(db.clone()));
    let a = accounts
        .create(
            user,
            "Original",
            None,
            t,
            &[spendsense_app::account::CurrencySetup::zero(1, true)],
        )
        .await
        .unwrap();
    let mut held = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM account WHERE id=$1 FOR UPDATE")
        .bind(a.id)
        .execute(&mut *held)
        .await
        .unwrap();
    let left = accounts.clone();
    let right = accounts.clone();
    let id = a.id;
    let name = tokio::spawn(async move {
        left.update(user, id, Some("Changed"), AliasPatch::Keep, None)
            .await
    });
    let alias = tokio::spawn(async move {
        right
            .update(user, id, None, AliasPatch::Set(Some("Alias".into())), None)
            .await
    });
    wait_for_two_locks(&pool).await;
    held.commit().await.unwrap();
    name.await.unwrap().unwrap();
    alias.await.unwrap().unwrap();
    let final_row = accounts.get(user, id).await.unwrap();
    assert_eq!(final_row.name, "Changed");
    assert_eq!(final_row.alias.as_deref(), Some("Alias"));
    let mut held = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM account WHERE id=$1 FOR UPDATE")
        .bind(id)
        .execute(&mut *held)
        .await
        .unwrap();
    let left = accounts.clone();
    let right = accounts.clone();
    let close = tokio::spawn(async move { left.set_status(user, id, AccountStatus::Closed).await });
    let reactivate =
        tokio::spawn(async move { right.set_status(user, id, AccountStatus::Active).await });
    wait_for_two_locks(&pool).await;
    held.commit().await.unwrap();
    assert_eq!(close.await.unwrap().unwrap().status, AccountStatus::Closed);
    match reactivate.await.unwrap() {
        Ok(v) => assert_eq!(v.status, AccountStatus::Active),
        Err(e) => assert_eq!(e, AccountError::Closed),
    }
    assert_eq!(
        accounts.get(user, id).await.unwrap().status,
        AccountStatus::Closed
    );
    assert_eq!(
        accounts.set_status(user, id, AccountStatus::Active).await,
        Err(AccountError::Closed)
    );
    let currencies = [spendsense_app::account::CurrencySetup::zero(1, true)];
    let (one, two) = tokio::join!(
        accounts.create(user, "One", None, t, &currencies),
        accounts.create(user, "Two", None, t, &currencies)
    );
    assert_eq!(one.unwrap().person_id, two.unwrap().person_id);
    // The port's nullable read uses the same caller scope.
    assert!(
        AccountStore::get(db.as_ref(), i64::MAX, id)
            .await
            .unwrap()
            .is_none()
    );
}

async fn currency_id(pool: &PgPool, code: &str) -> i64 {
    sqlx::query_scalar("SELECT id FROM currency WHERE code=$1")
        .bind(code)
        .fetch_one(pool)
        .await
        .unwrap()
}
fn setup(id: i64, primary: bool, opening: &str) -> spendsense_app::account::CurrencySetup {
    let mut value = spendsense_app::account::CurrencySetup::zero(id, primary);
    value.opening_balance = spendsense_app::account::parse_money(opening).unwrap();
    value
}

#[sqlx::test(migrations = false)]
async fn currencies_openings_and_lifecycle(pool: PgPool) {
    use bigdecimal::{BigDecimal, Zero};
    use spendsense_app::account::CurrencyChange as C;
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    let user = owner(&db, "currency_owner", true).await;
    let other = owner(&db, "currency_other", true).await;
    let kind = type_id(&pool, "savings").await;
    let mxn = currency_id(&pool, "MXN").await;
    let usd = currency_id(&pool, "USD").await;
    let eur = currency_id(&pool, "EUR").await;
    let accounts = Accounts::new(db);
    let mut opening = setup(mxn, true, "1500.00");
    opening.opening_balance_at = Some(
        chrono::DateTime::parse_from_rfc3339("2026-01-01T10:00:00-06:00")
            .unwrap()
            .to_utc(),
    );
    let a = accounts
        .create(
            user,
            "Currencies",
            None,
            kind,
            &[opening, setup(usd, false, "-25")],
        )
        .await
        .unwrap();
    assert_eq!(a.currencies.len(), 2);
    assert_eq!(
        a.currencies
            .iter()
            .find(|c| c.currency_id == mxn)
            .unwrap()
            .balance,
        BigDecimal::from(1500)
    );
    assert_eq!(
        a.currencies
            .iter()
            .find(|c| c.currency_id == usd)
            .unwrap()
            .balance,
        BigDecimal::from(-25)
    );
    let default_date: chrono::DateTime<chrono::Utc> = sqlx::query_scalar(
        "SELECT transaction_date FROM financial_transaction WHERE account_id=$1 AND currency_id=$2",
    )
    .bind(a.id)
    .bind(usd)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!((chrono::Utc::now() - default_date).num_seconds().abs() < 60);
    let entries:Vec<(String,BigDecimal,bool,String)> = sqlx::query_as("SELECT adjustment_direction,amount,is_opening_balance,description FROM financial_transaction WHERE account_id=$1 ORDER BY currency_id")
        .bind(a.id).fetch_all(&pool).await.unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(
        entries[0],
        (
            "increase".into(),
            BigDecimal::from(1500),
            true,
            "Opening balance".into()
        )
    );
    assert_eq!(entries[1].0, "decrease");
    assert_eq!(entries[1].1, BigDecimal::from(25));
    let at: chrono::DateTime<chrono::Utc> = sqlx::query_scalar(
        "SELECT transaction_date FROM financial_transaction WHERE account_id=$1 AND currency_id=$2",
    )
    .bind(a.id)
    .bind(mxn)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(at.to_rfc3339(), "2026-01-01T16:00:00+00:00");
    assert_eq!(
        accounts.currency(user, a.id, C::Deactivate(usd)).await,
        Err(AccountError::NonzeroBalance)
    );
    assert_eq!(
        accounts.currency(user, a.id, C::Deactivate(mxn)).await,
        Err(AccountError::PrimaryCurrency)
    );
    let before = count(&pool).await;
    for currencies in [
        vec![setup(mxn, true, "10"), setup(i64::MAX, false, "1")],
        vec![setup(mxn, true, "10"), setup(usd, false, "0.001")],
    ] {
        assert!(
            accounts
                .create(user, "Rollback", None, kind, &currencies)
                .await
                .is_err()
        );
        assert_eq!(count(&pool).await, before);
    }
    assert_eq!(
        accounts
            .currency(user, a.id, C::Add(setup(usd, false, "2")))
            .await,
        Err(AccountError::CurrencyExists)
    );
    let late = accounts
        .create(user, "Later opening", None, kind, &[setup(mxn, true, "0")])
        .await
        .unwrap();
    let late = accounts
        .currency(user, late.id, C::Add(setup(usd, false, "-10.50")))
        .await
        .unwrap();
    assert_eq!(
        late.currencies
            .iter()
            .find(|v| v.currency_id == usd)
            .unwrap()
            .balance,
        spendsense_app::account::parse_money("-10.5").unwrap()
    );
    assert_eq!(
        accounts
            .currency(user, late.id, C::Add(setup(eur, false, "0.001")))
            .await,
        Err(AccountError::InvalidInput)
    );
    assert_eq!(
        accounts.get(user, late.id).await.unwrap().currencies.len(),
        2
    );
    let a = accounts
        .currency(user, a.id, C::Add(setup(eur, false, "0")))
        .await
        .unwrap();
    assert!(
        a.currencies
            .iter()
            .find(|c| c.currency_id == eur)
            .unwrap()
            .balance
            .is_zero()
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM financial_transaction WHERE account_id=$1"
        )
        .bind(a.id)
        .fetch_one(&pool)
        .await
        .unwrap(),
        2
    );
    accounts
        .currency(user, a.id, C::MakePrimary(eur))
        .await
        .unwrap();
    accounts
        .currency(user, a.id, C::MakePrimary(usd))
        .await
        .unwrap();
    accounts
        .currency(user, a.id, C::Deactivate(eur))
        .await
        .unwrap();
    assert_eq!(
        accounts.currency(user, a.id, C::MakePrimary(eur)).await,
        Err(AccountError::CurrencyInactive)
    );
    let stamp_before = stamp(&pool, a.id).await;
    accounts
        .currency(user, a.id, C::Deactivate(eur))
        .await
        .unwrap();
    assert_eq!(stamp(&pool, a.id).await, stamp_before);
    assert!(
        accounts
            .list(
                user,
                AccountFilter {
                    currency_id: Some(eur),
                    ..Default::default()
                }
            )
            .await
            .unwrap()
            .is_empty()
    );
    let rows = accounts
        .list(
            user,
            AccountFilter {
                currency_id: Some(usd),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(
        rows.iter().find(|v| v.id == a.id).unwrap().currencies.len(),
        3
    );
    // Inactive positions reject new transactions even through direct SQL.
    assert!(sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,adjustment_direction,amount,description) VALUES($1,$2,'adjustment','increase',1,'Invalid')").bind(a.id).bind(eur).execute(&pool).await.is_err());
    sqlx::query("UPDATE currency SET deleted_at=now() WHERE id=$1")
        .bind(eur)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        accounts.currency(user, a.id, C::Reactivate(eur)).await,
        Err(AccountError::InvalidCurrency)
    );
    sqlx::query("UPDATE currency SET deleted_at=NULL WHERE id=$1")
        .bind(eur)
        .execute(&pool)
        .await
        .unwrap();
    accounts
        .set_status(user, a.id, AccountStatus::Inactive)
        .await
        .unwrap();
    accounts
        .currency(user, a.id, C::Reactivate(eur))
        .await
        .unwrap();
    // Simulate a pre-BE09 tombstone to retain the legacy balance/index regression.
    // BE09 rejects new edits to opening entries; its dedicated tests assert that.
    let mut legacy = pool.begin().await.unwrap();
    sqlx::query(
        "ALTER TABLE financial_transaction DISABLE TRIGGER financial_transaction_write_guard",
    )
    .execute(&mut *legacy)
    .await
    .unwrap();
    sqlx::query(
        "UPDATE financial_transaction SET deleted_at=now() WHERE account_id=$1 AND currency_id=$2",
    )
    .bind(a.id)
    .bind(mxn)
    .execute(&mut *legacy)
    .await
    .unwrap();
    sqlx::query(
        "ALTER TABLE financial_transaction ENABLE TRIGGER financial_transaction_write_guard",
    )
    .execute(&mut *legacy)
    .await
    .unwrap();
    legacy.commit().await.unwrap();
    let a = accounts.get(user, a.id).await.unwrap();
    assert!(
        a.currencies
            .iter()
            .find(|c| c.currency_id == mxn)
            .unwrap()
            .balance
            .is_zero()
    );
    accounts
        .currency(user, a.id, C::Deactivate(mxn))
        .await
        .unwrap();
    accounts
        .currency(user, a.id, C::Reactivate(mxn))
        .await
        .unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM financial_transaction WHERE account_id=$1"
        )
        .bind(a.id)
        .fetch_one(&pool)
        .await
        .unwrap(),
        2
    );
    assert!(sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,adjustment_direction,amount,description,is_opening_balance) VALUES($1,$2,'adjustment','increase',1,'Duplicate',true)").bind(a.id).bind(mxn).execute(&pool).await.is_err());
    for account in [a.id, i64::MAX] {
        for change in [
            C::Reactivate(eur),
            C::MakePrimary(eur),
            C::Deactivate(eur),
            C::Add(setup(eur, false, "0")),
        ] {
            assert_eq!(
                accounts.currency(other, account, change).await,
                Err(AccountError::NotFound)
            );
        }
    }
    assert_eq!(
        accounts.currency(user, a.id, C::Reactivate(i64::MAX)).await,
        Err(AccountError::NotFound)
    );
    accounts
        .set_status(user, a.id, AccountStatus::Closed)
        .await
        .unwrap();
    for change in [
        C::Reactivate(eur),
        C::MakePrimary(eur),
        C::Deactivate(eur),
        C::Add(setup(eur, false, "0")),
    ] {
        assert_eq!(
            accounts.currency(user, a.id, change).await,
            Err(AccountError::Closed)
        );
    }
    assert!(sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,adjustment_direction,amount,description) VALUES($1,$2,'adjustment','increase',1,'Closed')").bind(a.id).bind(usd).execute(&pool).await.is_err());
}

#[sqlx::test(migrations = false)]
async fn currency_database_constraints(pool: PgPool) {
    use spendsense_app::account::CurrencyChange as C;
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    let user = owner(&db, "constraints", true).await;
    let kind = type_id(&pool, "savings").await;
    let mxn = currency_id(&pool, "MXN").await;
    let usd = currency_id(&pool, "USD").await;
    let accounts = Accounts::new(db);
    let a = accounts
        .create(user, "Constraints", None, kind, &[setup(mxn, true, "0")])
        .await
        .unwrap();
    assert_eq!(
        accounts.currency(user, a.id, C::Deactivate(mxn)).await,
        Err(AccountError::LastCurrency)
    );
    // A bare account cannot commit, even through direct SQL.
    assert!(
        sqlx::query("INSERT INTO account(name,person_id,account_type_id) VALUES('Bare',$1,$2)")
            .bind(a.person_id)
            .bind(kind)
            .execute(&pool)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("DELETE FROM account_currency WHERE account_id=$1")
            .bind(a.id)
            .execute(&pool)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("UPDATE account_currency SET is_primary=false WHERE account_id=$1")
            .bind(a.id)
            .execute(&pool)
            .await
            .is_err()
    );
    assert!(
        sqlx::query(
            "INSERT INTO account_currency(account_id,currency_id,is_primary) VALUES($1,$2,true)"
        )
        .bind(a.id)
        .bind(usd)
        .execute(&pool)
        .await
        .is_err()
    );
    assert!(
        sqlx::query("UPDATE account_currency SET status='inactive' WHERE account_id=$1")
            .bind(a.id)
            .execute(&pool)
            .await
            .is_err()
    );
    accounts
        .currency(user, a.id, C::Add(setup(usd, false, "0")))
        .await
        .unwrap();
    let b = accounts
        .create(user, "Move target", None, kind, &[setup(usd, true, "0")])
        .await
        .unwrap();
    // Moving the sole primary must validate the old parent as well as the new one.
    assert!(sqlx::query("UPDATE account_currency SET account_id=$2,is_primary=false WHERE account_id=$1 AND currency_id=$3").bind(a.id).bind(b.id).bind(mxn).execute(&pool).await.is_err());
    for amount in ["0", "-1", "0.001", "1000000000000000"] {
        assert!(sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,adjustment_direction,amount,description) VALUES($1,$2,'adjustment','increase',$3::numeric,'Invalid')").bind(a.id).bind(mxn).bind(amount).execute(&pool).await.is_err());
    }
    // Existing metadata-only databases fail the migration without data loss.
    let mut tx = pool.begin().await.unwrap();
    let error = sqlx::raw_sql(include_str!(
        "../migrations/20261112000000_account_currency.sql"
    ))
    .execute(&mut *tx)
    .await
    .unwrap_err();
    assert!(error.to_string().contains("requires a clean database"));
    tx.rollback().await.unwrap();
}

#[sqlx::test(migrations = false)]
async fn concurrent_currency_mutations(pool: PgPool) {
    use spendsense_app::account::CurrencyChange as C;
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    let user = owner(&db, "concurrent_currencies", true).await;
    let kind = type_id(&pool, "savings").await;
    let mxn = currency_id(&pool, "MXN").await;
    let usd = currency_id(&pool, "USD").await;
    let eur = currency_id(&pool, "EUR").await;
    let accounts = Arc::new(Accounts::new(db));
    let a = accounts
        .create(user, "Concurrent", None, kind, &[setup(mxn, true, "0")])
        .await
        .unwrap();
    let (left, right) = tokio::join!(
        accounts.currency(user, a.id, C::Add(setup(usd, false, "0"))),
        accounts.currency(user, a.id, C::Add(setup(usd, false, "1")))
    );
    assert!(matches!(
        (&left, &right),
        (Ok(_), Err(AccountError::CurrencyExists)) | (Err(AccountError::CurrencyExists), Ok(_))
    ));
    accounts
        .currency(user, a.id, C::Add(setup(eur, false, "0")))
        .await
        .unwrap();
    let (left, right) = tokio::join!(
        accounts.currency(user, a.id, C::MakePrimary(usd)),
        accounts.currency(user, a.id, C::MakePrimary(eur))
    );
    left.unwrap();
    right.unwrap();
    let current = accounts.get(user, a.id).await.unwrap();
    assert_eq!(
        current.currencies.iter().filter(|v| v.is_primary).count(),
        1
    );
    // Competing switch/deactivation must either serialize successfully or return
    // the documented domain conflict; neither may leave a missing primary.
    let (left, right) = tokio::join!(
        accounts.currency(user, a.id, C::MakePrimary(mxn)),
        accounts.currency(user, a.id, C::Deactivate(mxn))
    );
    assert!(left.is_ok() || left == Err(AccountError::CurrencyInactive));
    assert!(right.is_ok() || right == Err(AccountError::PrimaryCurrency));
    let (left, right) = tokio::join!(
        accounts.set_status(user, a.id, AccountStatus::Closed),
        accounts.currency(user, a.id, C::Reactivate(mxn))
    );
    left.unwrap();
    assert!(right.is_ok() || right == Err(AccountError::Closed));
    let final_row = accounts.get(user, a.id).await.unwrap();
    assert_eq!(final_row.status, AccountStatus::Closed);
    assert_eq!(
        final_row
            .currencies
            .iter()
            .filter(|v| v.is_primary && v.status == "active")
            .count(),
        1
    );
}

#[sqlx::test(migrations = false)]
async fn transaction_history_cannot_change_inactive_position_balance(pool: PgPool) {
    use spendsense_app::{
        account::{AccountChange, CurrencyChange, CurrencySetup},
        transaction::*,
    };
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    let u = owner(&db, "history", true).await;
    let a = Accounts::new(db.clone())
        .create(
            u,
            "Wallet",
            None,
            1,
            &[CurrencySetup::zero(1, true), CurrencySetup::zero(2, false)],
        )
        .await
        .unwrap();
    let svc = Transactions::new(db.clone());
    let v = |kind| TransactionDraft {
        account_id: a.id,
        currency_id: 2,
        kind,
        category_id: Some(if kind == TransactionType::Income {
            1
        } else {
            5
        }),
        adjustment_direction: None,
        amount: 10.into(),
        transaction_date: chrono::Utc::now(),
        description: "History".into(),
        notes: None,
    };
    let i = svc
        .create(u, "i", v(TransactionType::Income))
        .await
        .unwrap();
    svc.create(u, "e", v(TransactionType::Expense))
        .await
        .unwrap();
    db.change(
        u,
        a.id,
        AccountChange::Currency(CurrencyChange::Deactivate(2)),
    )
    .await
    .unwrap();
    assert_eq!(
        svc.delete(u, i.id).await,
        Err(TransactionError::CurrencyInactive)
    );
    assert_eq!(
        svc.update(
            u,
            i.id,
            TransactionPatch {
                amount: Some(20.into()),
                ..Default::default()
            }
        )
        .await,
        Err(TransactionError::CurrencyInactive)
    );
    db.change(
        u,
        a.id,
        AccountChange::Currency(CurrencyChange::Reactivate(2)),
    )
    .await
    .unwrap();
    svc.delete(u, i.id).await.unwrap();
    assert_eq!(
        db.change(
            u,
            a.id,
            AccountChange::Currency(CurrencyChange::Deactivate(2))
        )
        .await,
        Err(AccountError::NonzeroBalance)
    );
}

#[sqlx::test(migrations = false)]
async fn an_inactive_account_takes_no_opening_balance(pool: PgPool) {
    use spendsense_app::account::{AccountChange, CurrencyChange};
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    let user = owner(&db, "paused", true).await;
    let (mxn, usd, eur) = (
        currency_id(&pool, "MXN").await,
        currency_id(&pool, "USD").await,
        currency_id(&pool, "EUR").await,
    );
    let accounts = Accounts::new(db.clone());
    let account = accounts
        .create(user, "Wallet", None, 1, &[setup(mxn, true, "100")])
        .await
        .unwrap();
    accounts
        .set_status(user, account.id, AccountStatus::Inactive)
        .await
        .unwrap();
    let movements = || async {
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM financial_transaction")
            .fetch_one(&pool)
            .await
            .unwrap()
    };
    let before = movements().await;
    let add = |id, opening| AccountChange::Currency(CurrencyChange::Add(setup(id, false, opening)));
    for opening in ["500", "-0.01"] {
        assert_eq!(
            db.change(user, account.id, add(usd, opening)).await,
            Err(AccountError::Inactive),
            "{opening}"
        );
    }
    let same = accounts.get(user, account.id).await.unwrap();
    assert_eq!(same.currencies.len(), 1);
    assert_eq!(movements().await, before);
    // Without money it is configuration, which an inactive account still allows.
    let configured = db.change(user, account.id, add(eur, "0")).await.unwrap();
    assert_eq!(configured.currencies.len(), 2);
    // Once active again, the opening balance is accepted.
    accounts
        .set_status(user, account.id, AccountStatus::Active)
        .await
        .unwrap();
    db.change(user, account.id, add(usd, "500")).await.unwrap();
}
