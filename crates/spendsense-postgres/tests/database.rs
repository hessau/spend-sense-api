use spendsense_app::{
    DatabaseHealth,
    identity::{CompleteFields, Identity, IdentityError, IdentityLookup, IdentityStore},
};
use spendsense_postgres::Postgres;
use sqlx::PgPool;
use std::time::{SystemTime, UNIX_EPOCH};

#[sqlx::test(migrations = false)]
async fn connects_runs_migrations_and_enforces_identity_mapping(pool: PgPool) {
    let database = Postgres::from_pool(pool.clone());
    database.migrate().await.unwrap();
    database.check().await.unwrap();
    database.migrate().await.unwrap();

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let identity = Identity {
        issuer: "https://test.example/".into(),
        subject: format!("test-{nonce}"),
    };
    let email = format!("user-{nonce}@example.com");
    let username = format!("u{:x}", nonce % (1_u128 << 96));
    assert_eq!(
        database.lookup(&identity).await.unwrap(),
        IdentityLookup::Unknown
    );
    let (a, b) = tokio::join!(
        database.provision(&identity, &email),
        database.provision(&identity, &email)
    );
    let pending = a.unwrap();
    assert_eq!(pending, b.unwrap());
    assert_eq!(
        pending.missing_fields(),
        vec!["username", "first_name", "last_name"]
    );
    assert_eq!(
        database.lookup(&identity).await.unwrap(),
        IdentityLookup::Active(pending.clone())
    );
    assert_eq!(
        database
            .provision(&identity, "changed@example.com")
            .await
            .unwrap(),
        pending
    );

    let fields = CompleteFields {
        username: username.clone(),
        first_name: "Alice".into(),
        last_name: "Smith".into(),
    };
    let (a, b) = tokio::join!(
        database.complete(&identity, &fields),
        database.complete(&identity, &fields)
    );
    let completed = a.unwrap();
    assert_eq!(completed, b.unwrap());
    assert!(completed.is_complete());
    assert_eq!(
        database.complete(&identity, &fields).await.unwrap(),
        completed
    );
    let self_people: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM person WHERE user_id = $1 AND is_self AND deleted_at IS NULL",
    )
    .bind(pending.id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(self_people, 1);
    let self_names: (String, String) = sqlx::query_as("SELECT first_name, last_name FROM person WHERE user_id = $1 AND is_self AND deleted_at IS NULL")
        .bind(pending.id).fetch_one(&pool).await.unwrap();
    assert_eq!(self_names, ("Alice".into(), "Smith".into()));

    let other = Identity {
        issuer: identity.issuer.clone(),
        subject: format!("other-{nonce}"),
    };
    assert_eq!(
        database.provision(&other, &email.to_uppercase()).await,
        Err(IdentityError::EmailTaken)
    );
    assert_eq!(
        database.lookup(&other).await.unwrap(),
        IdentityLookup::Unknown
    );
    let other_pending = database
        .provision(&other, &format!("other-{nonce}@example.com"))
        .await
        .unwrap();
    let duplicate_username = CompleteFields {
        username: username.to_uppercase(),
        first_name: "Bob".into(),
        last_name: "Jones".into(),
    };
    assert_eq!(
        database.complete(&other, &duplicate_username).await,
        Err(IdentityError::UsernameTaken)
    );
    assert_eq!(
        database.lookup(&other).await.unwrap(),
        IdentityLookup::Active(other_pending.clone())
    );
    let other_self_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM person WHERE user_id = $1 AND is_self")
            .bind(other_pending.id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(other_self_count, 0);

    let legacy = Identity {
        issuer: identity.issuer.clone(),
        subject: format!("legacy-{nonce}"),
    };
    let legacy_user: (i64,) =
        sqlx::query_as("INSERT INTO app_user (email, username) VALUES ($1, $2) RETURNING id")
            .bind(format!("legacy-{nonce}@example.com"))
            .bind(format!("legacy{:x}", nonce % (1_u128 << 80)))
            .fetch_one(&pool)
            .await
            .unwrap();
    sqlx::query("INSERT INTO user_identity (user_id, issuer, subject) VALUES ($1, $2, $3)")
        .bind(legacy_user.0)
        .bind(&legacy.issuer)
        .bind(&legacy.subject)
        .execute(&pool)
        .await
        .unwrap();
    let old = match database.lookup(&legacy).await.unwrap() {
        IdentityLookup::Active(user) => user,
        _ => panic!("missing legacy user"),
    };
    assert_eq!(old.missing_fields(), vec!["first_name", "last_name"]);
    let legacy_completed = database
        .complete(
            &legacy,
            &CompleteFields {
                username: "ignored".into(),
                first_name: "Old".into(),
                last_name: "User".into(),
            },
        )
        .await
        .unwrap();
    assert_eq!(legacy_completed.username, old.username);
    let legacy_self_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM person WHERE user_id = $1 AND is_self")
            .bind(legacy_user.0)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(legacy_self_count, 1);

    assert!(
        sqlx::query("INSERT INTO person (user_id, first_name, last_name) VALUES ($1, ' ', 'X')")
            .bind(pending.id)
            .execute(&pool)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("INSERT INTO person (user_id, first_name, last_name) VALUES ($1, 'X', ' ')")
            .bind(pending.id)
            .execute(&pool)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("INSERT INTO person (user_id, first_name, last_name) VALUES ($1, 'X', 'Y')")
            .bind(i64::MAX)
            .execute(&pool)
            .await
            .is_err()
    );
    assert!(sqlx::query("INSERT INTO person (user_id, first_name, last_name, is_self) VALUES ($1, 'X', 'Y', true)")
        .bind(pending.id).execute(&pool).await.is_err());

    sqlx::query("UPDATE user_identity SET is_active = false WHERE issuer = $1 AND subject = $2")
        .bind(&identity.issuer)
        .bind(&identity.subject)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        database.lookup(&identity).await.unwrap(),
        IdentityLookup::Inactive
    );
    assert_eq!(
        database.provision(&identity, &email).await,
        Err(IdentityError::Inactive)
    );
    assert_eq!(
        database.complete(&identity, &fields).await,
        Err(IdentityError::Inactive)
    );
    drop(database);
    pool.close().await;
}
