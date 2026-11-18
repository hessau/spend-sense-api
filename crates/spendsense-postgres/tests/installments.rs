use bigdecimal::BigDecimal;
use chrono::{Duration, Utc};
use spendsense_app::{
    account::{AccountCreateOptions, AccountStore, Accounts, CurrencySetup},
    credit_card::{CardError, CardSettings, CardStore, CardWarning, CreditPreviewInput, PlanInput},
    dashboard::DashboardStore,
    identity::{CompleteFields, Identity, IdentityStore},
    transaction::*,
};
use spendsense_postgres::Postgres;
use sqlx::PgPool;
use std::sync::Arc;

async fn fixture(pool: PgPool) -> (Arc<Postgres>, i64, i64, i64) {
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    let identity = Identity {
        issuer: "https://installments.test/".into(),
        subject: "owner".into(),
    };
    let user = db
        .provision(&identity, "owner@installments.test")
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
    let kind: i64 =
        sqlx::query_scalar("SELECT id FROM account_type WHERE category='credit' LIMIT 1")
            .fetch_one(&pool)
            .await
            .unwrap();
    let card = Accounts::new(db.clone())
        .create_configured(
            user.id,
            "Card",
            None,
            kind,
            &[CurrencySetup::zero(2, true)],
            AccountCreateOptions {
                key: Some("card".into()),
                card_settings: Some(CardSettings {
                    credit_limit: Some(20000.into()),
                    closing_day: 31,
                    due_rule: spendsense_app::credit_card::DueRule::DaysAfterClose { days: 20 },
                    billing_timezone: "America/Mexico_City".into(),
                    version: 1,
                }),
            },
        )
        .await
        .unwrap();
    let category: i64 = sqlx::query_scalar(
        "SELECT id FROM category WHERE type='expense' AND is_system ORDER BY id LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    (db, user.id, card.id, category)
}
async fn purchase(pool: &PgPool, account: i64, category: i64, amount: &str) -> TransactionCreate {
    let transaction_date = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(pool)
        .await
        .unwrap();
    TransactionCreate {
        fields: TransactionDraft {
            account_id: account,
            currency_id: 2,
            kind: TransactionType::Expense,
            category_id: Some(category),
            adjustment_direction: None,
            amount: amount.parse().unwrap(),
            transaction_date,
            description: "Product".into(),
            notes: None,
        },
        installment_plan: Some(PlanInput {
            installment_count: 12,
            first_billing_date: None,
            expected_settings_version: 1,
        }),
    }
}
async fn counts(pool: &PgPool) -> (i64, i64, i64, i64) {
    sqlx::query_as("SELECT (SELECT count(*) FROM financial_transaction),(SELECT count(*) FROM installment_plan),
        (SELECT count(*) FROM installment),(SELECT count(*) FROM transaction_create_receipt)")
        .fetch_one(pool).await.unwrap()
}

#[sqlx::test(migrations = false)]
async fn full_expense_schedule_and_original_metadata_reconcile(pool: PgPool) {
    let (db, user, card, category) = fixture(pool.clone()).await;
    let svc = Transactions::new(db.clone());
    let command = purchase(&pool, card, category, "12000.00").await;
    let created = svc
        .create_with_plan(user, "purchase", command.clone())
        .await
        .unwrap();
    let summary = created.installment_plan.clone().unwrap();
    assert_eq!(summary.installment_count, 12);
    assert_eq!(created.fields.amount, BigDecimal::from(12000));
    assert_eq!(
        created
            .credit_impact
            .as_ref()
            .unwrap()
            .projected_available_credit,
        Some(8000.into())
    );
    assert!(created.warnings.is_empty());
    assert_eq!(counts(&pool).await, (1, 1, 12, 1));
    let parts:Vec<(i16,BigDecimal,chrono::NaiveDate)>=sqlx::query_as("SELECT installment_number,principal_amount,scheduled_billing_date FROM installment ORDER BY installment_number")
        .fetch_all(&pool).await.unwrap();
    assert_eq!(parts[0].0, 1);
    assert_eq!(parts[11].0, 12);
    assert!(parts.iter().all(|p| p.1 == 1000));
    assert_eq!(
        AccountStore::get(db.as_ref(), user, card)
            .await
            .unwrap()
            .unwrap()
            .currencies[0]
            .balance,
        BigDecimal::from(-12000)
    );
    let dashboard = db
        .dashboard(user, TransactionFilter::default())
        .await
        .unwrap();
    assert_eq!(dashboard.totals[0].expenses, BigDecimal::from(12000));
    assert_eq!(
        dashboard.recent_transactions[0].installment_plan,
        Some(summary.clone())
    );
    assert_eq!(
        svc.get(user, created.id).await.unwrap().installment_plan,
        Some(summary.clone())
    );
    assert_eq!(
        svc.list(user, TransactionFilter::default())
            .await
            .unwrap()
            .items[0]
            .installment_plan,
        Some(summary)
    );
    svc.update(
        user,
        created.id,
        TransactionPatch {
            description: Some("Updated label".into()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    sqlx::query("UPDATE credit_card_settings SET credit_limit=100 WHERE account_id=$1")
        .bind(card)
        .execute(&pool)
        .await
        .unwrap();
    let replay = svc
        .create_with_plan(user, "purchase", command.clone())
        .await
        .unwrap();
    assert_eq!(replay, created);
    let mut changed = command;
    changed.installment_plan.as_mut().unwrap().installment_count = 6;
    assert_eq!(
        svc.create_with_plan(user, "purchase", changed).await,
        Err(TransactionError::IdempotencyConflict)
    );
    assert_eq!(counts(&pool).await, (1, 1, 12, 1));
}

#[sqlx::test(migrations = false)]
async fn over_limit_is_nonblocking_and_concurrent_retry_creates_one_schedule(pool: PgPool) {
    let (db, user, card, category) = fixture(pool.clone()).await;
    let svc = Transactions::new(db.clone());
    let command = purchase(&pool, card, category, "21000").await;
    let (a, b) = tokio::join!(
        svc.create_with_plan(user, "same", command.clone()),
        svc.create_with_plan(user, "same", command)
    );
    let a = a.unwrap();
    assert_eq!(a, b.unwrap());
    assert_eq!(a.warnings, vec![CardWarning::CreditLimitExceeded]);
    assert_eq!(
        a.credit_impact.unwrap().projected_over_limit_amount,
        Some(1000.into())
    );
    assert_eq!(counts(&pool).await, (1, 1, 12, 1));
}

#[sqlx::test(migrations = false)]
async fn failed_last_installment_rolls_back_purchase_plan_and_receipt(pool: PgPool) {
    let (db, user, card, category) = fixture(pool.clone()).await;
    let svc = Transactions::new(db.clone());
    sqlx::raw_sql("CREATE FUNCTION fail_last_installment() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.installment_number=12 THEN RAISE EXCEPTION 'Injected last installment failure'; END IF; RETURN NEW; END $$; CREATE TRIGGER aa_fail_last BEFORE INSERT ON installment FOR EACH ROW EXECUTE FUNCTION fail_last_installment();")
        .execute(&pool).await.unwrap();
    let command = purchase(&pool, card, category, "12000").await;
    assert_eq!(
        svc.create_with_plan(user, "retry-after-failure", command.clone())
            .await,
        Err(TransactionError::Storage)
    );
    assert_eq!(counts(&pool).await, (0, 0, 0, 0));
    sqlx::query("DROP TRIGGER aa_fail_last ON installment")
        .execute(&pool)
        .await
        .unwrap();
    svc.create_with_plan(user, "retry-after-failure", command)
        .await
        .unwrap();
    assert_eq!(counts(&pool).await, (1, 1, 12, 1));
}

#[sqlx::test(migrations = false)]
async fn planned_financial_fields_are_immutable_but_labels_can_change(pool: PgPool) {
    let (db, user, card, category) = fixture(pool.clone()).await;
    let svc = Transactions::new(db.clone());
    let created = svc
        .create_with_plan(
            user,
            "planned",
            purchase(&pool, card, category, "12000").await,
        )
        .await
        .unwrap();
    let immutable = TransactionError::Card(CardError::ImmutablePurchase);
    assert_eq!(
        svc.update(
            user,
            created.id,
            TransactionPatch {
                currency_id: Some(3),
                ..Default::default()
            }
        )
        .await,
        Err(immutable.clone())
    );
    assert_eq!(
        svc.update(
            user,
            created.id,
            TransactionPatch {
                amount: Some(13000.into()),
                ..Default::default()
            }
        )
        .await,
        Err(immutable.clone())
    );
    assert_eq!(svc.delete(user, created.id).await, Err(immutable));
    assert_eq!(
        db.credit_preview(
            user,
            CreditPreviewInput {
                account_id: card,
                currency_id: 2,
                amount: 13000.into(),
                transaction_id: Some(created.id)
            }
        )
        .await,
        Err(CardError::ImmutablePurchase)
    );
    let updated = svc
        .update(
            user,
            created.id,
            TransactionPatch {
                description: Some("Correct label".into()),
                notes: NullablePatch::Set(Some("Note".into())),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(updated.fields.description, "Correct label");
    assert_eq!(updated.installment_plan, created.installment_plan);
    for sql in [
        "UPDATE installment_plan SET installment_count=6",
        "DELETE FROM installment",
        "UPDATE financial_transaction SET amount=13000",
    ] {
        let e = sqlx::query(sql).execute(&pool).await.unwrap_err();
        assert_eq!(
            e.as_database_error().and_then(|e| e.constraint()),
            Some("card_planned_purchase_immutable")
        );
    }
}

#[sqlx::test(migrations = false)]
async fn invalid_financing_and_dates_never_leave_partial_records(pool: PgPool) {
    let (db, user, card, category) = fixture(pool.clone()).await;
    let svc = Transactions::new(db.clone());
    let mut stale = purchase(&pool, card, category, "12000").await;
    stale
        .installment_plan
        .as_mut()
        .unwrap()
        .expected_settings_version = 2;
    assert_eq!(
        svc.create_with_plan(user, "stale", stale).await,
        Err(TransactionError::Card(CardError::VersionConflict))
    );
    let mut small = purchase(&pool, card, category, "0.01").await;
    small.installment_plan.as_mut().unwrap().installment_count = 2;
    assert!(svc.create_with_plan(user, "small", small).await.is_err());
    let mut old = purchase(&pool, card, category, "12000").await;
    old.fields.transaction_date = Utc::now() - Duration::days(400);
    assert_eq!(
        svc.create_with_plan(user, "old", old).await,
        Err(TransactionError::Card(CardError::ClosedPeriod))
    );
    let mut future = purchase(&pool, card, category, "12000").await;
    future.fields.transaction_date = Utc::now() + Duration::days(1);
    assert_eq!(
        svc.create_with_plan(user, "future", future).await,
        Err(TransactionError::Card(CardError::ClosedPeriod))
    );
    let cash = Accounts::new(db.clone())
        .create(user, "Cash", None, 1, &[CurrencySetup::zero(2, true)])
        .await
        .unwrap();
    assert_eq!(
        svc.create_with_plan(
            user,
            "not-card",
            purchase(&pool, cash.id, category, "12000").await
        )
        .await,
        Err(TransactionError::InvalidInput)
    );
    assert_eq!(counts(&pool).await, (0, 0, 0, 0));
}

#[sqlx::test(migrations = false)]
async fn database_rejects_incomplete_or_nonconserving_schedules(pool: PgPool) {
    let (db, user, card, category) = fixture(pool.clone()).await;
    let command = purchase(&pool, card, category, "100").await;
    for amounts in [
        vec!["33.34"],
        vec!["33.33", "33.33", "33.33"],
        vec!["33.33", "33.34", "33.33"],
    ] {
        let mut tx = pool.begin().await.unwrap();
        let id:i64=sqlx::query_scalar("INSERT INTO financial_transaction(account_id,currency_id,type,category_id,amount,transaction_date,description) VALUES($1,2,'expense',$2,100,$3,'Invalid schedule') RETURNING id")
            .bind(card).bind(category).bind(command.fields.transaction_date).fetch_one(&mut *tx).await.unwrap();
        let date: chrono::NaiveDate = sqlx::query_scalar(
            "SELECT (clock_timestamp() AT TIME ZONE 'America/Mexico_City')::date",
        )
        .fetch_one(&mut *tx)
        .await
        .unwrap();
        let plan:i64=sqlx::query_scalar("INSERT INTO installment_plan(purchase_transaction_id,installment_count,first_billing_date) VALUES($1,3,$2) RETURNING id")
            .bind(id).bind(date).fetch_one(&mut *tx).await.unwrap();
        for (n, amount) in amounts.into_iter().enumerate() {
            let scheduled = spendsense_app::credit_card::monthly_date(date, n as u32).unwrap();
            sqlx::query("INSERT INTO installment(installment_plan_id,installment_number,principal_amount,scheduled_billing_date) VALUES($1,$2,$3,$4)")
                .bind(plan).bind(n as i16+1).bind(amount.parse::<BigDecimal>().unwrap()).bind(scheduled).execute(&mut *tx).await.unwrap();
        }
        let error = tx.commit().await.unwrap_err();
        assert_eq!(
            error.as_database_error().and_then(|e| e.constraint()),
            Some("card_installment_integrity")
        );
    }
    assert_eq!(counts(&pool).await, (0, 0, 0, 0));
    let normal = Transactions::new(db.clone())
        .create_with_plan(
            user,
            "thirds",
            TransactionCreate {
                fields: command.fields.clone(),
                installment_plan: Some(PlanInput {
                    installment_count: 3,
                    first_billing_date: None,
                    expected_settings_version: 1,
                }),
            },
        )
        .await
        .unwrap();
    let amounts: Vec<BigDecimal> = sqlx::query_scalar("SELECT principal_amount FROM installment WHERE installment_plan_id=$1 ORDER BY installment_number")
        .bind(normal.installment_plan.unwrap().id).fetch_all(&pool).await.unwrap();
    assert_eq!(
        amounts,
        ["33.34", "33.33", "33.33"].map(|v| v.parse::<BigDecimal>().unwrap())
    );
    let normal = Transactions::new(db.clone())
        .create(user, "normal", command.fields.clone())
        .await
        .unwrap();
    assert!(normal.installment_plan.is_none());
    // A pre-feature receipt has no response metadata and must still replay with additive defaults.
    sqlx::query("UPDATE transaction_create_receipt SET response_metadata='{}' WHERE user_id=$1 AND key='normal'")
        .bind(user).execute(&pool).await.unwrap();
    let replay = Transactions::new(db)
        .create(user, "normal", command.fields)
        .await
        .unwrap();
    assert!(replay.installment_plan.is_none());
    assert!(replay.credit_impact.is_none());
    assert!(replay.warnings.is_empty());
    sqlx::query("UPDATE account SET status='inactive' WHERE id=$1")
        .bind(card)
        .execute(&pool)
        .await
        .unwrap();
    let mut tx = pool.begin().await.unwrap();
    let error=sqlx::query("INSERT INTO installment_plan(purchase_transaction_id,installment_count,first_billing_date) VALUES($1,3,CURRENT_DATE)")
        .bind(replay.id).execute(&mut *tx).await.unwrap_err();
    assert_eq!(
        error.as_database_error().and_then(|e| e.constraint()),
        Some("card_installment_integrity")
    );
    tx.rollback().await.unwrap();
}

#[sqlx::test(migrations = false)]
async fn previews_are_read_only_and_plan_reads_are_paged_and_owner_scoped(pool: PgPool) {
    use spendsense_app::credit_card::{InstallmentPreviewInput, PlanFilter, PlanStatus};
    let (db, user, card, category) = fixture(pool.clone()).await;
    let command = purchase(&pool, card, category, "12000").await;
    let preview_input = InstallmentPreviewInput {
        account_id: card,
        currency_id: 2,
        amount: command.fields.amount.clone(),
        transaction_date: command.fields.transaction_date,
        plan: command.installment_plan.clone().unwrap(),
    };
    let preview = db
        .installment_preview(user, preview_input.clone())
        .await
        .unwrap();
    assert_eq!(preview.installments.len(), 12);
    assert_eq!(
        preview.credit_impact.projected_available_credit,
        Some(8000.into())
    );
    assert_eq!(counts(&pool).await, (0, 0, 0, 0));
    let mut stale = preview_input;
    stale.plan.expected_settings_version = 2;
    assert_eq!(
        db.installment_preview(user, stale).await,
        Err(CardError::VersionConflict)
    );
    let created = Transactions::new(db.clone())
        .create_with_plan(user, "previewed", command)
        .await
        .unwrap();
    let summary = created.installment_plan.unwrap();
    let details = db.get_plan(user, summary.id).await.unwrap();
    assert_eq!(details.plan.purchase_amount, BigDecimal::from(12000));
    assert_eq!(details.plan.summary, summary);
    assert_eq!(details.installments.len(), 12);
    for (actual, expected) in details.installments.iter().zip(preview.installments) {
        assert!(actual.id > 0);
        assert_eq!(actual.fields, expected);
        assert_eq!(actual.billed_statement_id, None);
    }
    let filter = |offset| PlanFilter {
        account_id: card,
        currency_id: Some(2),
        status: Some(PlanStatus::Active),
        limit: 1,
        offset,
    };
    let page = db.list_plans(user, filter(0)).await.unwrap();
    assert_eq!(page.items.len(), 1);
    assert!(!page.has_more);
    assert!(
        db.list_plans(user, filter(1))
            .await
            .unwrap()
            .items
            .is_empty()
    );
    let other = db
        .provision(
            &Identity {
                issuer: "https://installments.test/".into(),
                subject: "other".into(),
            },
            "other@installments.test",
        )
        .await
        .unwrap();
    assert_eq!(
        db.get_plan(other.id, summary.id).await,
        Err(CardError::NotFound)
    );
    assert!(matches!(
        db.list_plans(other.id, filter(0)).await,
        Err(CardError::NotFound)
    ));
    sqlx::query("UPDATE account SET status='inactive' WHERE id=$1")
        .bind(card)
        .execute(&pool)
        .await
        .unwrap();
    assert!(db.get_plan(user, summary.id).await.is_ok());
    assert_eq!(db.list_plans(user, filter(0)).await.unwrap().items.len(), 1);
}

#[sqlx::test(migrations = false)]
async fn sql_periods_match_date_only_rust_rules_in_any_connection_timezone(pool: PgPool) {
    let db = Postgres::from_pool(pool.clone());
    db.migrate().await.unwrap();
    for zone in ["UTC", "America/Mexico_City", "Pacific/Kiritimati"] {
        let mut tx = pool.begin().await.unwrap();
        sqlx::query("SELECT set_config('TimeZone',$1,true)")
            .bind(zone)
            .execute(&mut *tx)
            .await
            .unwrap();
        for value in [
            "1994-12-31",
            "2027-01-31",
            "2027-02-28",
            "2028-02-29",
            "2026-11-20",
            "2026-11-21",
        ] {
            let date: chrono::NaiveDate = value.parse().unwrap();
            for cut in [20_u8, 29, 30, 31] {
                let expected = spendsense_app::credit_card::BillingPeriod::containing(
                    date,
                    cut,
                    &spendsense_app::credit_card::DueRule::DaysAfterClose { days: 20 },
                )
                .unwrap();
                let (start,close):(chrono::NaiveDate,chrono::NaiveDate)=sqlx::query_as("SELECT card_period_start($1::date,$2::smallint),card_period_close($1::date,$2::smallint)")
                    .bind(date).bind(i16::from(cut)).fetch_one(&mut *tx).await.unwrap();
                assert_eq!(
                    (start, close),
                    (expected.period_start, expected.closing_date),
                    "{zone} {value} {cut}"
                );
            }
        }
        tx.rollback().await.unwrap();
    }
}

#[sqlx::test(migrations = false)]
async fn concurrent_independent_purchases_can_exceed_limit_with_committed_impacts(pool: PgPool) {
    let (db, u, card, c) = fixture(pool.clone()).await;
    let command = purchase(&pool, card, c, "15000").await;
    let svc = Transactions::new(db.clone());
    let preview = db
        .installment_preview(
            u,
            spendsense_app::credit_card::InstallmentPreviewInput {
                account_id: card,
                currency_id: 2,
                amount: 15000.into(),
                transaction_date: command.fields.transaction_date,
                plan: command.installment_plan.clone().unwrap(),
            },
        )
        .await
        .unwrap();
    assert!(!preview.credit_impact.warns());
    let (a, b) = tokio::join!(
        svc.create_with_plan(u, "separate-a", command.clone()),
        svc.create_with_plan(u, "separate-b", command)
    );
    let a = a.unwrap();
    let b = b.unwrap();
    assert_ne!(a.id, b.id);
    assert_eq!(
        usize::from(!a.warnings.is_empty()) + usize::from(!b.warnings.is_empty()),
        1
    );
    let summary = db
        .summary(
            u,
            spendsense_app::credit_card::SummaryInput {
                account_id: card,
                currency_id: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(summary.total_debt, BigDecimal::from(30000));
    assert_eq!(
        summary.credit_impact.projected_over_limit_amount,
        Some(10000.into())
    );
    assert_eq!(counts(&pool).await, (2, 2, 24, 2));
}
