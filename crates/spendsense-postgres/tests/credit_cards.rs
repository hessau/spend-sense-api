use bigdecimal::BigDecimal;
use spendsense_app::{
    account::{AccountStore, Accounts, CurrencySetup},
    identity::{CompleteFields, Identity, IdentityStore},
};
use spendsense_postgres::{Postgres, open_first_statement};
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
        // This name is wrong on purpose, so there is no local date to start from.
        if timezone != "Not/A_Zone" {
            open_first_statement(tx, user, id).await.unwrap();
        }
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
            due_rule: spendsense_app::credit_card::DueRule::DaysAfterClose { days: 20 },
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
        Err(spendsense_app::account::AccountError::BillingTimezoneUnavailable)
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

#[sqlx::test(migrations = false)]
async fn due_rules_are_saved_preserve_replays_and_reject_calendar_edits(pool: PgPool) {
    use spendsense_app::{account::AccountError, credit_card::DueRule};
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
    let mut options = configured_options("fixed-card");
    options.card_settings.as_mut().unwrap().due_rule = DueRule::DayOfMonth {
        day: 31,
        month_offset: 1,
    };
    let created = svc
        .create_configured(user, "Fixed card", None, kind, &positions, options.clone())
        .await
        .unwrap();
    let settings = created.credit_card_settings.as_ref().unwrap();
    assert_eq!(
        settings.due_rule,
        DueRule::DayOfMonth {
            day: 31,
            month_offset: 1
        }
    );
    let stored: (chrono::NaiveDate, chrono::NaiveDate) = sqlx::query_as(
        "SELECT closing_date,due_date FROM credit_card_statement WHERE account_id=$1",
    )
    .bind(created.id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(settings.due_rule.due_date(stored.0).unwrap(), stored.1);
    sqlx::query("UPDATE credit_card_settings SET credit_limit=19000 WHERE account_id=$1")
        .bind(created.id)
        .execute(&pool)
        .await
        .unwrap();
    let replay = svc
        .create_configured(user, "Fixed card", None, kind, &positions, options.clone())
        .await
        .unwrap();
    assert_eq!(
        replay.credit_card_settings.unwrap().credit_limit,
        Some(BigDecimal::from(20000))
    );
    options.card_settings.as_mut().unwrap().due_rule = DueRule::DayOfMonth {
        day: 5,
        month_offset: 1,
    };
    assert!(
        svc.create_configured(user, "Fixed card", None, kind, &positions, options)
            .await
            .is_err()
    );
    let e = sqlx::query("UPDATE credit_card_settings SET due_day_of_month=5 WHERE account_id=$1")
        .bind(created.id)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(constraint(&e), Some("card_calendar_immutable"));
    // Only the application knows which values are allowed. A refused rule saves nothing.
    for (n, due_rule) in [
        DueRule::DaysAfterClose { days: 0 },
        DueRule::DaysAfterClose { days: 91 },
        DueRule::DayOfMonth {
            day: 20,
            month_offset: 0,
        },
        DueRule::DayOfMonth {
            day: 5,
            month_offset: 2,
        },
    ]
    .into_iter()
    .enumerate()
    {
        let mut options = configured_options(&format!("refused-{n}"));
        options.card_settings.as_mut().unwrap().due_rule = due_rule;
        assert_eq!(
            svc.create_configured(user, "Refused", None, kind, &positions, options)
                .await,
            Err(AccountError::CardConfiguration)
        );
    }
    let accounts: i64 = sqlx::query_scalar("SELECT count(*) FROM account")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(accounts, 1);
    // The database still refuses columns that do not belong together.
    for (tag, days, day, offset) in [
        ("unknown", Some(15i16), None, None),
        ("days_after_close", None, None, None),
        ("days_after_close", Some(15), Some(5i16), Some(1i16)),
        ("day_of_month", None, None, Some(1)),
        ("day_of_month", Some(15), Some(5), Some(1)),
        ("day_of_month", None, Some(31), None),
        ("days_after_close", Some(0), None, None),
        ("day_of_month", None, Some(32), Some(1)),
    ] {
        let mut tx = pool.begin().await.unwrap();
        let invalid = insert_card(&mut tx, user, None).await;
        let err = sqlx::query("INSERT INTO credit_card_settings(account_id,closing_day,due_date_rule,due_days_after_close,due_day_of_month,due_month_offset,billing_timezone) VALUES($1,20,$2,$3,$4,$5,'UTC')")
            .bind(invalid).bind(tag).bind(days).bind(day).bind(offset).execute(&mut *tx).await.unwrap_err();
        assert_eq!(constraint(&err), Some("card_due_rule"));
        tx.rollback().await.unwrap();
    }
}

#[sqlx::test(migrations = false)]
async fn offered_timezones_are_authoritative_for_new_cards_but_preserve_history(pool: PgPool) {
    use spendsense_app::{
        account::AccountError, credit_card::CardStore, reference_data::TIMEZONES,
    };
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
    for zone in [
        "Europe/London",
        "UTC",
        "US/Eastern",
        "Invalid/Zone",
        "",
        " America/Mexico_City ",
    ] {
        let mut options = configured_options("rejected-zone");
        options.card_settings.as_mut().unwrap().billing_timezone = zone.into();
        let result = svc
            .create_configured(user, "Rejected", None, kind, &positions, options)
            .await;
        assert!(
            matches!(
                result,
                Err(AccountError::BillingTimezoneUnavailable | AccountError::CardConfiguration)
            ),
            "{zone}: {result:?}"
        );
        let counts: (i64,i64,i64,i64,i64) = sqlx::query_as("SELECT (SELECT count(*) FROM account), (SELECT count(*) FROM account_currency), (SELECT count(*) FROM credit_card_settings), (SELECT count(*) FROM financial_transaction), (SELECT count(*) FROM account_create_receipt)")
            .fetch_one(&pool).await.unwrap();
        assert_eq!(counts, (0, 0, 0, 0, 0), "{zone}");
    }
    // All offered IDs must be accepted by the deployed PostgreSQL timezone database.
    for (index, &(zone, _, _)) in TIMEZONES.iter().enumerate() {
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_timezone_names WHERE name=$1)")
                .bind(zone)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert!(exists, "{zone}");
        let mut options = configured_options(&format!("timezone-{index}"));
        options.card_settings.as_mut().unwrap().billing_timezone = zone.into();
        let card = svc
            .create_configured(user, zone, None, kind, &positions, options.clone())
            .await
            .unwrap();
        assert_eq!(
            card.credit_card_settings.as_ref().unwrap().billing_timezone,
            zone
        );
        assert_eq!(
            svc.create_configured(user, zone, None, kind, &positions, options)
                .await
                .unwrap(),
            card
        );
    }
    // Seed a pre-catalog saved card through the existing schema; API reads retain it.
    let mut tx = pool.begin().await.unwrap();
    let historic = insert_card(&mut tx, user, Some("Europe/London")).await;
    tx.commit().await.unwrap();
    assert_eq!(
        db.get(user, historic)
            .await
            .unwrap()
            .unwrap()
            .credit_card_settings
            .unwrap()
            .billing_timezone,
        "Europe/London"
    );
    assert_eq!(
        db.settings(user, historic).await.unwrap().billing_timezone,
        "Europe/London"
    );
    // A pre-catalog completed receipt is a historical fixture, not a new selection.
    sqlx::query("UPDATE account_create_receipt SET request=replace(request::text,'America/Mexico_City','Europe/London')::jsonb,snapshot=replace(snapshot::text,'America/Mexico_City','Europe/London')::jsonb WHERE user_id=$1 AND key='timezone-0'")
        .bind(user).execute(&pool).await.unwrap();
    let mut historical_options = configured_options("timezone-0");
    historical_options
        .card_settings
        .as_mut()
        .unwrap()
        .billing_timezone = "Europe/London".into();
    let replay = svc
        .create_configured(
            user,
            "Europe/London",
            None,
            kind,
            &positions,
            historical_options,
        )
        .await
        .unwrap();
    assert_eq!(
        replay.credit_card_settings.unwrap().billing_timezone,
        "Europe/London"
    );
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM account")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, TIMEZONES.len() as i64 + 1);
}

#[sqlx::test(migrations = false)]
async fn a_new_card_and_its_first_statement_are_saved_together(pool: PgPool) {
    use spendsense_app::account::AccountError;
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
    let create = || {
        svc.create_configured(
            user,
            "Card",
            None,
            kind,
            &positions,
            configured_options("first"),
        )
    };
    let saved = || async {
        sqlx::query_as::<_, (i64, i64, i64)>("SELECT (SELECT count(*) FROM account),(SELECT count(*) FROM credit_card_statement),(SELECT count(*) FROM account_create_receipt)")
            .fetch_one(&pool).await.unwrap()
    };

    // A failure while saving the statement saves nothing at all.
    sqlx::raw_sql("CREATE FUNCTION fail_statement() RETURNS trigger LANGUAGE plpgsql AS 'BEGIN RAISE EXCEPTION ''broken''; END'; CREATE TRIGGER a_fail BEFORE INSERT ON credit_card_statement FOR EACH ROW EXECUTE FUNCTION fail_statement()")
        .execute(&pool).await.unwrap();
    assert_eq!(create().await, Err(AccountError::Storage));
    assert_eq!(saved().await, (0, 0, 0));
    sqlx::raw_sql("DROP TRIGGER a_fail ON credit_card_statement")
        .execute(&pool)
        .await
        .unwrap();

    // The same request then works, and repeating it adds nothing.
    let card = create().await.unwrap();
    assert_eq!(create().await.unwrap(), card);
    assert_eq!(saved().await, (1, 1, 1));
    let covers_creation: bool = sqlx::query_scalar("SELECT s.status='draft' AND s.currency_id=2 AND (cc.created_at AT TIME ZONE cc.billing_timezone)::date BETWEEN s.period_start AND s.closing_date FROM credit_card_statement s JOIN credit_card_settings cc USING(account_id) WHERE s.account_id=$1")
        .bind(card.id).fetch_one(&pool).await.unwrap();
    assert!(covers_creation);

    // The database refuses a card that has no statement.
    let mut tx = pool.begin().await.unwrap();
    let bare = insert_card(&mut tx, user, None).await;
    sqlx::query("INSERT INTO credit_card_settings(account_id,closing_day,due_days_after_close,billing_timezone) VALUES($1,20,20,'UTC')")
        .bind(bare).execute(&mut *tx).await.unwrap();
    let error = tx.commit().await.unwrap_err();
    assert_eq!(constraint(&error), Some("card_first_statement"));

    // It also refuses a first statement that starts after the day the card was created.
    let mut tx = pool.begin().await.unwrap();
    let late = insert_card(&mut tx, user, None).await;
    sqlx::query("INSERT INTO credit_card_settings(account_id,closing_day,due_days_after_close,billing_timezone,created_at) VALUES($1,20,20,'UTC','2025-01-10T12:00:00Z')")
        .bind(late).execute(&mut *tx).await.unwrap();
    let error = sqlx::query("INSERT INTO credit_card_statement(account_id,currency_id,period_start,period_end_exclusive,closing_date,due_date,billing_timezone) VALUES($1,2,'2025-01-21','2025-02-21','2025-02-20','2025-03-12','UTC')")
        .bind(late).execute(&mut *tx).await.unwrap_err();
    assert_eq!(constraint(&error), Some("card_statement_integrity"));
    tx.rollback().await.unwrap();
    assert_eq!(saved().await, (1, 1, 1));
}

#[sqlx::test(migrations = false)]
async fn first_statement_dates_do_not_depend_on_the_connection_timezone(pool: PgPool) {
    let db = Postgres::from_pool(pool.clone());
    db.migrate().await.unwrap();
    let user = owner(&db).await;
    for zone in ["UTC", "America/Mexico_City", "Pacific/Kiritimati"] {
        let mut tx = pool.begin().await.unwrap();
        sqlx::query("SELECT set_config('TimeZone',$1,true)")
            .bind(zone)
            .execute(&mut *tx)
            .await
            .unwrap();
        let card = insert_card(&mut tx, user, None).await;
        // Half an hour before the card's closing day ends in Mexico City.
        sqlx::query("INSERT INTO credit_card_settings(account_id,closing_day,due_days_after_close,billing_timezone,created_at) VALUES($1,20,20,'America/Mexico_City','2025-01-21T05:30:00Z')")
            .bind(card).execute(&mut *tx).await.unwrap();
        open_first_statement(&mut tx, user, card).await.unwrap();
        let dates: [chrono::NaiveDate; 3] = sqlx::query_as::<_, (_, _, _)>("SELECT period_start,closing_date,due_date FROM credit_card_statement WHERE account_id=$1")
            .bind(card).fetch_one(&mut *tx).await.unwrap().into();
        assert_eq!(
            dates.map(|d| d.to_string()),
            ["2024-12-21", "2025-01-20", "2025-02-09"],
            "{zone}"
        );
        tx.rollback().await.unwrap();
    }
}
