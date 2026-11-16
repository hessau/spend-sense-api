use bigdecimal::BigDecimal;
use spendsense_app::{
    account::{AccountStore, Accounts, CurrencySetup},
    identity::{CompleteFields, Identity, IdentityStore},
};
use spendsense_postgres::Postgres;
use sqlx::{PgPool, Postgres as Pg, Transaction};
use std::sync::Arc;

async fn owner(db: &Postgres) -> i64 {
    let identity = Identity {
        issuer: "https://cards.test/".into(),
        subject: "owner".into(),
    };
    let user = db.provision(&identity, "owner@cards.test").await.unwrap();
    db.complete(
        &identity,
        &CompleteFields {
            username: "cardowner".into(),
            first_name: "Card".into(),
            last_name: "Owner".into(),
        },
    )
    .await
    .unwrap();
    user.id
}

async fn insert_card(tx: &mut Transaction<'_, Pg>, user: i64, timezone: Option<&str>) -> i64 {
    let id: i64 = sqlx::query_scalar("INSERT INTO account(name,account_type_id,person_id) SELECT 'Card',t.id,p.id FROM account_type t CROSS JOIN person p WHERE t.category='credit' AND p.user_id=$1 AND p.is_self RETURNING account.id")
        .bind(user).fetch_one(&mut **tx).await.unwrap();
    sqlx::query(
        "INSERT INTO account_currency(account_id,currency_id,is_primary) VALUES($1,2,true)",
    )
    .bind(id)
    .execute(&mut **tx)
    .await
    .unwrap();
    if let Some(timezone) = timezone {
        sqlx::query("INSERT INTO credit_card_settings(account_id,credit_limit,closing_day,due_days_after_close,billing_timezone) VALUES($1,20000,20,20,$2)")
            .bind(id).bind(timezone).execute(&mut **tx).await.unwrap();
    }
    id
}

fn constraint(error: &sqlx::Error) -> Option<&str> {
    error.as_database_error().and_then(|e| e.constraint())
}

#[sqlx::test(migrations = false)]
async fn card_configuration_is_atomic_and_rejects_missing_or_invalid_settings(pool: PgPool) {
    let db = Postgres::from_pool(pool.clone());
    db.migrate().await.unwrap();
    let user = owner(&db).await;
    for (timezone, expected) in [
        (None, "card_configuration"),
        (Some("Not/A_Zone"), "card_timezone"),
    ] {
        let mut tx = pool.begin().await.unwrap();
        insert_card(&mut tx, user, timezone).await;
        assert_eq!(constraint(&tx.commit().await.unwrap_err()), Some(expected));
    }
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM account")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    let mut tx = pool.begin().await.unwrap();
    let card = insert_card(&mut tx, user, Some("America/Mexico_City")).await;
    tx.commit().await.unwrap();
    assert_eq!(
        db.get(user, card).await.unwrap().unwrap().category,
        "credit"
    );
    let error =
        sqlx::query("UPDATE credit_card_settings SET credit_limit=1.001 WHERE account_id=$1")
            .bind(card)
            .execute(&pool)
            .await
            .unwrap_err();
    assert_eq!(constraint(&error), Some("card_currency_precision"));
    let stored: BigDecimal =
        sqlx::query_scalar("SELECT credit_limit FROM credit_card_settings WHERE account_id=$1")
            .bind(card)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(stored, BigDecimal::from(20000));
}

#[sqlx::test(migrations = false)]
async fn card_limits_are_informational_and_identity_is_preserved(pool: PgPool) {
    let db = Postgres::from_pool(pool.clone());
    db.migrate().await.unwrap();
    let user = owner(&db).await;
    let mut tx = pool.begin().await.unwrap();
    let card = insert_card(&mut tx, user, Some("America/Mexico_City")).await;
    tx.commit().await.unwrap();
    sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,category_id,amount,transaction_date,description) SELECT $1,2,'expense',id,20500,now(),'Over limit' FROM category WHERE type='expense' AND is_system ORDER BY id LIMIT 1")
        .bind(card).execute(&pool).await.unwrap();
    let version: i64 = sqlx::query_scalar(
        "UPDATE credit_card_settings SET credit_limit=19000 WHERE account_id=$1 RETURNING version",
    )
    .bind(card)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(version, 2);
    let account = db.get(user, card).await.unwrap().unwrap();
    assert_eq!(account.currencies[0].balance, BigDecimal::from(-20500));
    let same_version: i64 = sqlx::query_scalar(
        "UPDATE credit_card_settings SET credit_limit=19000 WHERE account_id=$1 RETURNING version",
    )
    .bind(card)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(same_version, version);
    let cleared: Option<BigDecimal> = sqlx::query_scalar("UPDATE credit_card_settings SET credit_limit=NULL WHERE account_id=$1 RETURNING credit_limit")
        .bind(card).fetch_one(&pool).await.unwrap();
    assert_eq!(cleared, None);
    for (sql, expected) in [
        (
            "UPDATE credit_card_settings SET closing_day=21 WHERE account_id=$1",
            "card_calendar_immutable",
        ),
        (
            "DELETE FROM credit_card_settings WHERE account_id=$1",
            "card_settings_immutable",
        ),
        (
            "INSERT INTO account_currency(account_id,currency_id) VALUES($1,3)",
            "card_single_currency",
        ),
        (
            "UPDATE account SET account_type_id=(SELECT id FROM account_type WHERE category='savings' LIMIT 1) WHERE id=$1",
            "card_account_type_immutable",
        ),
    ] {
        let error = sqlx::query(sql)
            .bind(card)
            .execute(&pool)
            .await
            .unwrap_err();
        assert_eq!(constraint(&error), Some(expected));
    }
    for kind in ["income", "adjustment"] {
        let (category, direction) = if kind == "income" {
            (Some(1_i64), None)
        } else {
            (None, Some("increase"))
        };
        let error = sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,category_id,adjustment_direction,amount,transaction_date,description) VALUES($1,2,$2,$3,$4,1,now(),'Unsupported')")
            .bind(card).bind(kind).bind(category).bind(direction).execute(&pool).await.unwrap_err();
        assert_eq!(constraint(&error), Some("card_movement_type"));
    }
    sqlx::query("UPDATE financial_transaction SET deleted_at=now() WHERE account_id=$1")
        .bind(card)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE account SET status='closed' WHERE id=$1")
        .bind(card)
        .execute(&pool)
        .await
        .unwrap();
    let error =
        sqlx::query("UPDATE credit_card_settings SET credit_limit=25000 WHERE account_id=$1")
            .bind(card)
            .execute(&pool)
            .await
            .unwrap_err();
    assert_eq!(constraint(&error), Some("card_settings_immutable"));
}

#[sqlx::test(migrations = false)]
async fn incomplete_account_receipts_cannot_commit(pool: PgPool) {
    let db = Postgres::from_pool(pool.clone());
    db.migrate().await.unwrap();
    let user = owner(&db).await;
    let error = sqlx::query(
        "INSERT INTO account_create_receipt(user_id,key,request) VALUES($1,'unfinished','{}')",
    )
    .bind(user)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(constraint(&error), Some("account_receipt_incomplete"));
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM account_create_receipt")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
}

#[sqlx::test(migrations = false)]
async fn credit_foundation_preserves_populated_ledger_and_legacy_receipts(pool: PgPool) {
    let all = sqlx::migrate!("./migrations");
    let previous = sqlx::migrate::Migrator {
        migrations: std::borrow::Cow::Owned(
            all.iter()
                .filter(|m| m.version < 20261115000000)
                .cloned()
                .collect(),
        ),
        ..sqlx::migrate::Migrator::DEFAULT
    };
    previous.run(&pool).await.unwrap();
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    let user = owner(&db).await;
    // Build the old-schema fixture using only columns that existed then.
    let mut tx = pool.begin().await.unwrap();
    let account: i64 = sqlx::query_scalar("INSERT INTO account(name,account_type_id,person_id) SELECT 'Legacy',1,id FROM person WHERE user_id=$1 AND is_self RETURNING account.id")
        .bind(user).fetch_one(&mut *tx).await.unwrap();
    sqlx::query(
        "INSERT INTO account_currency(account_id,currency_id,is_primary) VALUES($1,2,true)",
    )
    .bind(account)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,adjustment_direction,amount,transaction_date,description,is_opening_balance) VALUES($1,2,'adjustment','increase',123,now(),'Opening balance',true)")
        .bind(account).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    let before: String = sqlx::query_scalar(
        "SELECT row_to_json(ft)::text FROM financial_transaction ft WHERE account_id=$1",
    )
    .bind(account)
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO transaction_create_receipt(user_id,key,request,transaction_id,snapshot) SELECT $1,'legacy','{}',id,to_jsonb(ft) FROM financial_transaction ft WHERE account_id=$2")
        .bind(user).bind(account).execute(&pool).await.unwrap();
    let receipt: String = sqlx::query_scalar(
        "SELECT snapshot::text FROM transaction_create_receipt WHERE user_id=$1 AND key='legacy'",
    )
    .bind(user)
    .fetch_one(&pool)
    .await
    .unwrap();
    all.run(&pool).await.unwrap();
    all.run(&pool).await.unwrap();
    let after: String = sqlx::query_scalar(
        "SELECT row_to_json(ft)::text FROM financial_transaction ft WHERE account_id=$1",
    )
    .bind(account)
    .fetch_one(&pool)
    .await
    .unwrap();
    let after_receipt: String = sqlx::query_scalar(
        "SELECT snapshot::text FROM transaction_create_receipt WHERE user_id=$1 AND key='legacy'",
    )
    .bind(user)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(before, after);
    assert_eq!(receipt, after_receipt);
    assert_eq!(
        db.get(user, account).await.unwrap().unwrap().currencies[0].balance,
        BigDecimal::from(123)
    );
}

fn configured_options(key: &str) -> spendsense_app::account::AccountCreateOptions {
    spendsense_app::account::AccountCreateOptions {
        key: Some(key.into()),
        card_settings: Some(spendsense_app::credit_card::CardSettings {
            credit_limit: Some(BigDecimal::from(20000)),
            closing_day: 20,
            due_days_after_close: 20,
            billing_timezone: "America/Mexico_City".into(),
            version: 1,
        }),
    }
}

#[sqlx::test(migrations = false)]
async fn configured_create_replays_original_settings_and_rolls_back_failed_intents(pool: PgPool) {
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    let user = owner(&db).await;
    let kind: i64 =
        sqlx::query_scalar("SELECT id FROM account_type WHERE category='credit' LIMIT 1")
            .fetch_one(&pool)
            .await
            .unwrap();
    let svc = Accounts::new(db.clone());
    let positions = [CurrencySetup::zero(2, true)];
    let created = svc
        .create_configured(
            user,
            "  Travel  ",
            None,
            kind,
            &positions,
            configured_options("original"),
        )
        .await
        .unwrap();
    assert_eq!(created.name, "Travel");
    assert_eq!(created.credit_card_settings.as_ref().unwrap().version, 1);
    svc.update(
        user,
        created.id,
        Some("Updated name"),
        spendsense_app::account::AliasPatch::Keep,
        None,
    )
    .await
    .unwrap();
    sqlx::query("UPDATE credit_card_settings SET credit_limit=100 WHERE account_id=$1")
        .bind(created.id)
        .execute(&pool)
        .await
        .unwrap();
    let replay = svc
        .create_configured(
            user,
            "Travel",
            None,
            kind,
            &positions,
            configured_options("original"),
        )
        .await
        .unwrap();
    assert_eq!(replay, created);
    let live = db.get(user, created.id).await.unwrap().unwrap();
    assert_eq!(live.name, "Updated name");
    assert_eq!(
        live.credit_card_settings.unwrap().credit_limit,
        Some(BigDecimal::from(100))
    );
    assert_eq!(
        svc.create_configured(
            user,
            "Different",
            None,
            kind,
            &positions,
            configured_options("original")
        )
        .await,
        Err(spendsense_app::account::AccountError::IdempotencyConflict)
    );
    let mut invalid = configured_options("invalid-zone");
    invalid.card_settings.as_mut().unwrap().billing_timezone = "Not/A_Zone".into();
    assert_eq!(
        svc.create_configured(user, "Invalid", None, kind, &positions, invalid)
            .await,
        Err(spendsense_app::account::AccountError::CardConfiguration)
    );
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM account_create_receipt WHERE user_id=$1")
            .bind(user)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(count, 1);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM account")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
    assert_eq!(
        svc.create(user, "Missing settings", None, kind, &positions)
            .await,
        Err(spendsense_app::account::AccountError::CardConfiguration)
    );
    let foreign = db
        .provision(
            &Identity {
                issuer: "https://cards.test/".into(),
                subject: "other".into(),
            },
            "other@cards.test",
        )
        .await
        .unwrap();
    assert_eq!(db.get(foreign.id, created.id).await.unwrap(), None);
}

#[sqlx::test(migrations = false)]
async fn concurrent_configured_create_commits_one_card_and_snapshot(pool: PgPool) {
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    let user = owner(&db).await;
    let kind: i64 =
        sqlx::query_scalar("SELECT id FROM account_type WHERE category='credit' LIMIT 1")
            .fetch_one(&pool)
            .await
            .unwrap();
    let svc = Accounts::new(db.clone());
    let positions = [CurrencySetup::zero(2, true)];
    let (first, second) = tokio::join!(
        svc.create_configured(
            user,
            "Concurrent",
            None,
            kind,
            &positions,
            configured_options("same-key")
        ),
        svc.create_configured(
            user,
            "Concurrent",
            None,
            kind,
            &positions,
            configured_options("same-key")
        ),
    );
    assert_eq!(first.unwrap(), second.unwrap());
    let counts: (i64,i64,i64) = sqlx::query_as("SELECT (SELECT count(*) FROM account),(SELECT count(*) FROM credit_card_settings),(SELECT count(*) FROM account_create_receipt)")
        .fetch_one(&pool).await.unwrap();
    assert_eq!(counts, (1, 1, 1));
}

#[sqlx::test(migrations = false)]
async fn settings_and_credit_preview_are_owned_exact_and_read_only(pool: PgPool) {
    use spendsense_app::{credit_card::*, transaction::NullablePatch};
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    let user = owner(&db).await;
    let mut tx = pool.begin().await.unwrap();
    let card = insert_card(&mut tx, user, Some("America/Mexico_City")).await;
    tx.commit().await.unwrap();
    let expense: i64=sqlx::query_scalar("INSERT INTO financial_transaction(account_id,currency_id,type,category_id,amount,transaction_date,description) SELECT $1,2,'expense',id,19500,now(),'Purchase' FROM category WHERE type='expense' AND is_system ORDER BY id LIMIT 1 RETURNING financial_transaction.id")
        .bind(card).fetch_one(&pool).await.unwrap();
    let preview = |amount: i64, transaction_id| CreditPreviewInput {
        account_id: card,
        currency_id: 2,
        amount: BigDecimal::from(amount),
        transaction_id,
    };
    let v = db.credit_preview(user, preview(1000, None)).await.unwrap();
    assert_eq!(v.currency_code, "MXN");
    assert_eq!(
        v.credit_impact.projected_over_limit_amount,
        Some(BigDecimal::from(500))
    );
    assert!(v.credit_impact.warns());
    let edit = db
        .credit_preview(user, preview(20000, Some(expense)))
        .await
        .unwrap();
    assert_eq!(
        edit.credit_impact.projected_balance,
        BigDecimal::from(-20000)
    );
    assert!(!edit.credit_impact.warns());
    let before = db.settings(user, card).await.unwrap();
    let reduced = db
        .update_settings(
            user,
            card,
            SettingsChange {
                expected_version: before.version,
                credit_limit: NullablePatch::Set(Some(BigDecimal::from(100))),
            },
        )
        .await
        .unwrap();
    assert_eq!(reduced.version, 2);
    assert_eq!(
        db.get(user, card).await.unwrap().unwrap().currencies[0].balance,
        BigDecimal::from(-19500)
    );
    assert_eq!(
        db.update_settings(
            user,
            card,
            SettingsChange {
                expected_version: 1,
                credit_limit: NullablePatch::Set(None)
            }
        )
        .await,
        Err(CardError::VersionConflict)
    );
    let same = db
        .update_settings(
            user,
            card,
            SettingsChange {
                expected_version: 2,
                credit_limit: NullablePatch::Set(Some(BigDecimal::from(100))),
            },
        )
        .await
        .unwrap();
    assert_eq!(same.version, 2);
    assert_eq!(
        db.update_settings(
            user,
            card,
            SettingsChange {
                expected_version: 2,
                credit_limit: NullablePatch::Set(Some("1.001".parse().unwrap()))
            }
        )
        .await,
        Err(CardError::InvalidInput)
    );
    let cleared = db
        .update_settings(
            user,
            card,
            SettingsChange {
                expected_version: 2,
                credit_limit: NullablePatch::Set(None),
            },
        )
        .await
        .unwrap();
    assert_eq!(cleared.credit_limit, None);
    assert_eq!(cleared.version, 3);
    let no_limit = db.credit_preview(user, preview(1000, None)).await.unwrap();
    assert_eq!(no_limit.credit_impact.projected_available_credit, None);
    assert!(!no_limit.credit_impact.warns());
    let other = db
        .provision(
            &Identity {
                issuer: "https://cards.test/".into(),
                subject: "foreign".into(),
            },
            "foreign@cards.test",
        )
        .await
        .unwrap();
    assert_eq!(db.settings(other.id, card).await, Err(CardError::NotFound));
    assert_eq!(
        db.credit_preview(other.id, preview(1, None)).await,
        Err(CardError::NotFound)
    );
    assert_eq!(
        db.update_settings(
            other.id,
            card,
            SettingsChange {
                expected_version: 3,
                credit_limit: NullablePatch::Set(None)
            }
        )
        .await,
        Err(CardError::NotFound)
    );
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM financial_transaction WHERE account_id=$1")
            .bind(card)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(count, 1);
    sqlx::query("UPDATE account SET status='inactive' WHERE id=$1")
        .bind(card)
        .execute(&pool)
        .await
        .unwrap();
    assert!(db.settings(user, card).await.is_ok());
    assert_eq!(
        db.credit_preview(user, preview(1, None)).await,
        Err(CardError::LifecycleConflict)
    );
}

#[sqlx::test(migrations = false)]
async fn concurrent_settings_updates_use_expected_version(pool: PgPool) {
    use spendsense_app::{credit_card::*, transaction::NullablePatch};
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    let user = owner(&db).await;
    let mut tx = pool.begin().await.unwrap();
    let card = insert_card(&mut tx, user, Some("America/Mexico_City")).await;
    tx.commit().await.unwrap();
    let (a, b) = tokio::join!(
        db.update_settings(
            user,
            card,
            SettingsChange {
                expected_version: 1,
                credit_limit: NullablePatch::Set(Some(BigDecimal::from(100)))
            }
        ),
        db.update_settings(
            user,
            card,
            SettingsChange {
                expected_version: 1,
                credit_limit: NullablePatch::Set(Some(BigDecimal::from(200)))
            }
        ),
    );
    assert_eq!(usize::from(a.is_ok()) + usize::from(b.is_ok()), 1);
    let failure = if a.is_err() {
        a.unwrap_err()
    } else {
        b.unwrap_err()
    };
    assert_eq!(failure, CardError::VersionConflict);
    assert_eq!(db.settings(user, card).await.unwrap().version, 2);
}

#[sqlx::test(migrations = false)]
async fn all_card_migrations_preserve_populated_transfers_tombstones_and_receipts(pool: PgPool) {
    use spendsense_app::transfer::{TransferDraft, TransferStore};
    let all = sqlx::migrate!("./migrations");
    let old = sqlx::migrate::Migrator {
        migrations: std::borrow::Cow::Owned(
            all.iter()
                .filter(|m| m.version < 20261115000000)
                .cloned()
                .collect(),
        ),
        ..sqlx::migrate::Migrator::DEFAULT
    };
    old.run(&pool).await.unwrap();
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    let u = owner(db.as_ref()).await;
    let mut tx = pool.begin().await.unwrap();
    let mut accounts = vec![];
    for name in ["Legacy source", "Legacy destination"] {
        let id:i64=sqlx::query_scalar("INSERT INTO account(name,account_type_id,person_id) SELECT $2,1,id FROM person WHERE user_id=$1 AND is_self RETURNING account.id").bind(u).bind(name).fetch_one(&mut *tx).await.unwrap();
        sqlx::query(
            "INSERT INTO account_currency(account_id,currency_id,is_primary) VALUES($1,2,true)",
        )
        .bind(id)
        .execute(&mut *tx)
        .await
        .unwrap();
        accounts.push(id);
    }
    sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,adjustment_direction,amount,transaction_date,description,is_opening_balance) VALUES($1,2,'adjustment','increase',123,now(),'Opening',true)").bind(accounts[0]).execute(&mut *tx).await.unwrap();
    let category: i64 =
        sqlx::query_scalar("SELECT id FROM category WHERE type='expense' AND is_system LIMIT 1")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
    sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,category_id,amount,transaction_date,description) VALUES($1,2,'expense',$2,7,now(),'Live'),($1,2,'expense',$2,11,now(),'Tombstone')").bind(accounts[0]).bind(category).execute(&mut *tx).await.unwrap();
    sqlx::query("UPDATE financial_transaction SET deleted_at=now() WHERE description='Tombstone'")
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO transaction_create_receipt(user_id,key,request,transaction_id,snapshot) SELECT $1,'old-expense','{}',id,to_jsonb(ft) FROM financial_transaction ft WHERE description='Tombstone'").bind(u).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    let movement = |amount: i64| TransferDraft {
        source_account_id: accounts[0],
        source_currency_id: 2,
        source_amount: amount.into(),
        destination_account_id: accounts[1],
        destination_currency_id: 2,
        destination_amount: amount.into(),
        exchange_rate: 1.into(),
        transfer_date: "2026-01-01T12:00:00Z".parse().unwrap(),
        description: Some("Legacy transfer".into()),
        notes: None,
    };
    let live = db
        .create_transfer(u, "old-live", movement(20))
        .await
        .unwrap();
    let deleted = db
        .create_transfer(u, "old-deleted", movement(3))
        .await
        .unwrap();
    db.delete_transfer(u, deleted.id).await.unwrap();
    let snapshot_sql = "SELECT jsonb_build_object('ledger',(SELECT jsonb_agg(to_jsonb(ft) ORDER BY id) FROM financial_transaction ft),'transfers',(SELECT jsonb_agg(to_jsonb(t) ORDER BY id) FROM transfer t),'transfer_receipts',(SELECT jsonb_agg(to_jsonb(r) ORDER BY key) FROM transfer_create_receipt r),'transaction_snapshots',(SELECT jsonb_agg(snapshot ORDER BY key) FROM transaction_create_receipt))";
    let before: serde_json::Value = sqlx::query_scalar(snapshot_sql)
        .fetch_one(&pool)
        .await
        .unwrap();
    all.run(&pool).await.unwrap();
    all.run(&pool).await.unwrap();
    let after: serde_json::Value = sqlx::query_scalar(snapshot_sql)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(before, after);
    assert_eq!(
        db.create_transfer(u, "old-live", movement(20))
            .await
            .unwrap(),
        live
    );
    assert_eq!(
        db.create_transfer(u, "old-deleted", movement(3))
            .await
            .unwrap(),
        deleted
    );
    assert_eq!(
        AccountStore::get(db.as_ref(), u, accounts[0])
            .await
            .unwrap()
            .unwrap()
            .currencies[0]
            .balance,
        BigDecimal::from(96)
    );
    assert_eq!(
        AccountStore::get(db.as_ref(), u, accounts[1])
            .await
            .unwrap()
            .unwrap()
            .currencies[0]
            .balance,
        BigDecimal::from(20)
    );
}
