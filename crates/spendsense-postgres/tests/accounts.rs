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
        .create(alice, " Wallet ", Some(" Cash "), transactional)
        .await
        .unwrap();
    assert_eq!(a.name, "Wallet");
    assert_eq!(a.alias.as_deref(), Some("Cash"));
    assert_eq!(a.status, AccountStatus::Active);
    let person:(i64,i64,bool)=sqlx::query_as("SELECT a.person_id,p.user_id,p.is_self FROM account a JOIN person p ON p.id=a.person_id WHERE a.id=$1").bind(a.id).fetch_one(&pool).await.unwrap();
    assert_eq!(person, (a.person_id, alice, true));
    let other = accounts.create(bob, "Wallet", None, savings).await.unwrap();
    let duplicate = accounts
        .create(alice, "Wallet", None, transactional)
        .await
        .unwrap();
    let early = accounts
        .create(alice, "Alpha", None, savings)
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
                    status: None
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
        accounts.create(alice, "Retired", None, savings).await,
        Err(AccountError::InvalidType)
    );
    assert_eq!(
        accounts.create(alice, "Missing", None, i64::MAX).await,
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
        accounts.create(alice, "Unsupported", None, non_mvp).await,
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
            accounts.create(user, "No account", None, t).await,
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
    let a = accounts.create(user, "Original", None, t).await.unwrap();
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
    let (one, two) = tokio::join!(
        accounts.create(user, "One", None, t),
        accounts.create(user, "Two", None, t)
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
