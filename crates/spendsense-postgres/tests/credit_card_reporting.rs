use bigdecimal::BigDecimal;
use chrono::{DateTime, Utc};
use spendsense_app::{
    account::{AccountChange, AccountStatus, AccountStore, Accounts, CurrencySetup},
    credit_card::*,
    identity::{CompleteFields, Identity, IdentityStore},
    transaction::*,
    transfer::{TransferDraft, TransferStore},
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
async fn summary(db: &Postgres, u: i64, card: i64) -> CardSummary {
    db.summary(
        u,
        SummaryInput {
            account_id: card,
            currency_id: Some(2),
        },
    )
    .await
    .unwrap()
}
fn window(card: i64, month: &str, months: u8) -> ForecastInput {
    ForecastInput {
        account_id: card,
        currency_id: Some(2),
        from_month: Some(format!("{month}-01").parse().unwrap()),
        months,
    }
}
async fn calendar_card(pool: &PgPool, u: i64, closing: i16, due: i16) -> i64 {
    let mut tx = pool.begin().await.unwrap();
    let id:i64=sqlx::query_scalar("INSERT INTO account(name,account_type_id,person_id) SELECT 'Calendar card',t.id,p.id FROM account_type t CROSS JOIN person p WHERE t.category='credit' AND p.user_id=$1 AND p.is_self RETURNING account.id").bind(u).fetch_one(&mut *tx).await.unwrap();
    sqlx::query(
        "INSERT INTO account_currency(account_id,currency_id,is_primary) VALUES($1,2,true)",
    )
    .bind(id)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query("INSERT INTO credit_card_settings(account_id,closing_day,due_days_after_close,billing_timezone,created_at) VALUES($1,$2,$3,'America/Mexico_City','2025-01-10T18:00:00Z')")
        .bind(id).bind(closing).bind(due).execute(&mut *tx).await.unwrap();
    open_first_statement(&mut tx, u, id).await.unwrap();
    tx.commit().await.unwrap();
    id
}
#[sqlx::test(migrations = false)]
async fn summary_reconciles_mixed_bills_multiple_payments_and_future_principal(pool: PgPool) {
    let (db, u, card, c) = fixture(pool.clone()).await;
    let source = bank(&db, u).await;
    buy(
        &db,
        u,
        "old",
        expense(card, c, 1800, "2024-12-26T12:00:00-06:00", "Old plan"),
        Some(6),
    )
    .await;
    let january = finish(db.as_ref(), u, card).await;
    buy(
        &db,
        u,
        "new",
        expense(card, c, 12000, "2025-02-15T12:00:00-06:00", "New plan"),
        Some(12),
    )
    .await;
    buy(
        &db,
        u,
        "regular",
        expense(
            card,
            c,
            2500,
            "2025-02-16T12:00:00-06:00",
            "Groceries and dinner",
        ),
        None,
    )
    .await;
    let february = finish(db.as_ref(), u, card).await;
    let before = summary(db.as_ref(), u, card).await;
    assert_eq!(before.total_debt, BigDecimal::from(16300));
    assert_eq!(before.signed_balance, BigDecimal::from(-16300));
    assert_eq!(before.unpaid_statement_count, 2);
    assert_eq!(before.unpaid_statement_total, BigDecimal::from(4100));
    assert_eq!(before.overdue_statement_count, 2);
    assert_eq!(before.overdue_statement_total, BigDecimal::from(4100));
    assert_eq!(before.next_payment.unwrap().id, january.id);
    assert_eq!(before.open_installment_total, BigDecimal::from(1300));
    assert_eq!(before.open_regular_total, BigDecimal::from(0));
    assert_eq!(before.unbilled_installment_total, BigDecimal::from(12200));
    assert_eq!(
        before.unpaid_statement_total + before.unbilled_installment_total,
        before.total_debt
    );
    db.pay_statement(u, "january-part", pay(january.id, source, 200))
        .await
        .unwrap();
    db.pay_statement(u, "february-part-1", pay(february.id, source, 1000))
        .await
        .unwrap();
    db.pay_statement(u, "february-part-2", pay(february.id, source, 500))
        .await
        .unwrap();
    let after = summary(db.as_ref(), u, card).await;
    assert_eq!(after.total_debt, BigDecimal::from(14600));
    assert_eq!(after.unpaid_statement_total, BigDecimal::from(2400));
    assert_eq!(
        after.next_payment.unwrap().remaining_payment,
        Some(100.into())
    );
    assert_eq!(after.overdue_statement_total, BigDecimal::from(2400));
    assert_eq!(after.credit_impact.available_credit, Some(5400.into()));
    let forecast = db.forecast(u, window(card, "2025-03", 3)).await.unwrap();
    assert_eq!(
        forecast
            .items
            .iter()
            .map(|m| m.scheduled_principal.clone())
            .collect::<Vec<_>>(),
        vec![
            BigDecimal::from(0),
            BigDecimal::from(1300),
            BigDecimal::from(1300)
        ]
    );
    assert_eq!(
        forecast.items[1].bills[0].period.due_date.to_string(),
        "2025-04-09"
    );
    assert!(forecast.has_more);
    assert_eq!(
        forecast.items[1].bills[0].statement_id,
        after.open_statement.map(|s| s.id)
    );
    let expenses: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM financial_transaction WHERE account_id=$1 AND type='expense'",
    )
    .bind(card)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(expenses, 3);
}
#[sqlx::test(migrations = false)]
async fn empty_no_limit_credit_and_lifecycle_states_are_distinct(pool: PgPool) {
    let (db, u, card, _) = fixture(pool.clone()).await;
    let source = bank(&db, u).await;
    let empty = summary(db.as_ref(), u, card).await;
    assert!(empty.next_payment.is_none());
    assert!(empty.open_statement.is_some());
    assert_eq!(empty.unpaid_statement_total, BigDecimal::from(0));
    assert!(empty.closing_pending);
    assert!(empty.capabilities.record_purchase.allowed);
    assert!(!empty.capabilities.edit_billing_calendar.allowed);
    assert_eq!(
        empty
            .capabilities
            .edit_billing_calendar
            .blocked_reason
            .as_deref(),
        Some("billing_calendar_immutable")
    );
    let f = db.forecast(u, window(card, "2025-01", 24)).await.unwrap();
    assert_eq!(f.items.len(), 24);
    assert!(!f.has_more);
    assert!(
        f.items
            .iter()
            .all(|m| m.bills.is_empty() && m.scheduled_principal == 0)
    );
    finish(db.as_ref(), u, card).await;
    assert!(summary(db.as_ref(), u, card).await.next_payment.is_none());
    db.update_settings(
        u,
        card,
        SettingsChange {
            expected_version: 1,
            credit_limit: NullablePatch::Set(None),
        },
    )
    .await
    .unwrap();
    incoming(&db, u, source, card, 1000, "prepay").await;
    let credit = summary(db.as_ref(), u, card).await;
    assert_eq!(credit.total_debt, BigDecimal::from(0));
    assert_eq!(credit.card_credit, BigDecimal::from(1000));
    assert!(credit.credit_impact.credit_limit.is_none());
    assert!(credit.credit_impact.available_credit.is_none());
    assert_eq!(credit.unallocated_payment_total, BigDecimal::from(1000));
    assert_eq!(credit.unallocated_payment_count, 1);
    assert!(!credit.capabilities.close_card.allowed);
    db.change(u, card, AccountChange::SetStatus(AccountStatus::Inactive))
        .await
        .unwrap();
    let inactive = summary(db.as_ref(), u, card).await;
    assert_eq!(
        inactive
            .capabilities
            .record_payment
            .blocked_reason
            .as_deref(),
        Some("card_inactive")
    );
    let open = inactive.open_statement.unwrap();
    assert!(open.capabilities.close.allowed);
    assert!(!open.capabilities.record_payment.allowed);
    assert_eq!(
        db.summary(
            u + 1000,
            SummaryInput {
                account_id: card,
                currency_id: None
            }
        )
        .await
        .unwrap_err(),
        CardError::NotFound
    );
    assert_eq!(
        db.summary(
            u,
            SummaryInput {
                account_id: card,
                currency_id: Some(1)
            }
        )
        .await
        .unwrap_err(),
        CardError::NotFound
    );
    assert_eq!(
        db.forecast(u + 1000, window(card, "2025-01", 1))
            .await
            .unwrap_err(),
        CardError::NotFound
    );
    assert_eq!(
        db.summary(
            u,
            SummaryInput {
                account_id: source,
                currency_id: None
            }
        )
        .await
        .unwrap_err(),
        CardError::NotFound
    );
    assert!(
        summary(db.as_ref(), u, card).await.calculated_at
            <= Utc::now() + chrono::Duration::seconds(1)
    );
}
#[sqlx::test(migrations = false)]
async fn due_month_forecast_keeps_two_periods_in_one_month_and_excludes_closed_portions(
    pool: PgPool,
) {
    let (db, u, _, c) = fixture(pool.clone()).await;
    let card = calendar_card(&pool, u, 31, 30).await;
    buy(
        &db,
        u,
        "plan",
        expense(card, c, 300, "2025-01-15T12:00:00-06:00", "Three months"),
        Some(3),
    )
    .await;
    let forecast = db.forecast(u, window(card, "2025-03", 2)).await.unwrap();
    assert_eq!(forecast.items[0].scheduled_principal, BigDecimal::from(200));
    assert_eq!(forecast.items[0].bills.len(), 2);
    assert_eq!(
        forecast.items[0].bills[0].period.due_date.to_string(),
        "2025-03-02"
    );
    assert_eq!(
        forecast.items[0].bills[1].period.due_date.to_string(),
        "2025-03-30"
    );
    assert_eq!(forecast.items[1].scheduled_principal, BigDecimal::from(100));
    assert!(!forecast.has_more);
    let first = finish(db.as_ref(), u, card).await;
    assert_eq!(first.statement_total, BigDecimal::from(100));
    let forecast = db.forecast(u, window(card, "2025-03", 1)).await.unwrap();
    assert_eq!(forecast.items[0].bills.len(), 1);
    assert_eq!(forecast.items[0].scheduled_principal, BigDecimal::from(100));
    assert!(forecast.has_more);
    // These remain unallocated commitments even when prepayments eliminate ledger debt.
    let source = bank(&db, u).await;
    incoming(&db, u, source, card, 300, "full-prepay").await;
    assert_eq!(
        summary(db.as_ref(), u, card).await.total_debt,
        BigDecimal::from(0)
    );
    assert_eq!(
        db.forecast(u, window(card, "2025-03", 2))
            .await
            .unwrap()
            .items[0]
            .scheduled_principal,
        BigDecimal::from(100)
    );
}
#[sqlx::test(migrations = false)]
async fn monthly_period_collision_is_rejected_by_preview_and_direct_sql(pool: PgPool) {
    let (db, u, _, c) = fixture(pool.clone()).await;
    let card = calendar_card(&pool, u, 29, 20).await;
    let date = time("2025-01-15T12:00:00-06:00");
    let plan = PlanInput {
        installment_count: 2,
        first_billing_date: Some("2025-01-30".parse().unwrap()),
        expected_settings_version: 1,
    };
    assert_eq!(
        db.installment_preview(
            u,
            InstallmentPreviewInput {
                account_id: card,
                currency_id: 2,
                amount: 100.into(),
                transaction_date: date,
                plan
            }
        )
        .await,
        Err(CardError::InvalidInput)
    );
    let p = buy(
        &db,
        u,
        "regular",
        expense(card, c, 100, "2025-01-15T12:00:00-06:00", "Regular"),
        None,
    )
    .await;
    let mut tx = pool.begin().await.unwrap();
    let id:i64=sqlx::query_scalar("INSERT INTO installment_plan(purchase_transaction_id,installment_count,first_billing_date) VALUES($1,2,'2025-01-30') RETURNING id").bind(p.id).fetch_one(&mut *tx).await.unwrap();
    sqlx::query("INSERT INTO installment(installment_plan_id,installment_number,principal_amount,scheduled_billing_date) VALUES($1,1,50,'2025-01-30'),($1,2,50,'2025-02-28')").bind(id).execute(&mut *tx).await.unwrap();
    let error = tx.commit().await.unwrap_err();
    assert_eq!(
        error.as_database_error().and_then(|e| e.constraint()),
        Some("card_installment_integrity")
    );
    for months in [0, 25] {
        assert_eq!(
            db.forecast(u, window(card, "2025-01", months))
                .await
                .unwrap_err(),
            CardError::InvalidInput
        );
    }
    let mut bad = window(card, "2025-01", 1);
    bad.from_month = Some("2025-01-02".parse().unwrap());
    assert_eq!(
        db.forecast(u, bad).await.unwrap_err(),
        CardError::InvalidInput
    );
    assert_eq!(
        summary(db.as_ref(), u, card).await.open_regular_total,
        BigDecimal::from(100)
    );
}
#[sqlx::test(migrations = false)]
async fn reporting_aggregates_multiple_plans_without_page_or_join_inflation(pool: PgPool) {
    let (db, u, card, c) = fixture(pool.clone()).await;
    for n in 0..20 {
        buy(
            &db,
            u,
            &format!("plan-{n}"),
            expense(
                card,
                c,
                2400,
                "2025-01-15T12:00:00-06:00",
                "Twenty four months",
            ),
            Some(24),
        )
        .await;
    }
    let summary = summary(db.as_ref(), u, card).await;
    assert_eq!(summary.total_debt, BigDecimal::from(48000));
    assert_eq!(summary.open_installment_total, BigDecimal::from(2000));
    assert_eq!(summary.unbilled_installment_total, BigDecimal::from(48000));
    assert!(summary.credit_impact.warns());
    let page = db
        .list_plans(
            u,
            PlanFilter {
                account_id: card,
                currency_id: None,
                status: None,
                limit: 1,
                offset: 0,
            },
        )
        .await
        .unwrap();
    assert!(page.has_more);
    let f = db.forecast(u, window(card, "2025-02", 24)).await.unwrap();
    assert_eq!(f.items.len(), 24);
    assert!(
        f.items
            .iter()
            .all(|m| m.scheduled_principal == 2000 && m.installment_count == 20)
    );
    assert_eq!(
        f.items
            .iter()
            .fold(BigDecimal::from(0), |a, m| a + &m.scheduled_principal),
        BigDecimal::from(48000)
    );
    assert!(!f.has_more);
    let plan:serde_json::Value=sqlx::query_scalar("EXPLAIN (ANALYZE,FORMAT JSON) SELECT sum(i.principal_amount) FROM installment i JOIN installment_plan ip ON ip.id=i.installment_plan_id JOIN financial_transaction ft ON ft.id=ip.purchase_transaction_id WHERE ft.account_id=$1 AND NOT EXISTS(SELECT 1 FROM credit_card_statement_item bi WHERE bi.installment_id=i.id)")
        .bind(card).fetch_one(&pool).await.unwrap();
    assert!(plan[0]["Plan"]["Actual Rows"].is_number());
}

#[sqlx::test(migrations = false)]
async fn delayed_first_installment_keeps_full_debt_and_empty_earlier_bills(pool: PgPool) {
    let (db, u, card, c) = fixture(pool.clone()).await;
    let purchase = Transactions::new(db.clone())
        .create_with_plan(
            u,
            "delayed",
            TransactionCreate {
                budget_item_id: None,
                final_payment: false,
                fields: expense(card, c, 1200, "2025-01-15T12:00:00-06:00", "Delayed"),
                installment_plan: Some(PlanInput {
                    installment_count: 3,
                    first_billing_date: Some("2025-03-20".parse().unwrap()),
                    expected_settings_version: 1,
                }),
            },
        )
        .await
        .unwrap();
    assert_eq!(purchase.fields.amount, BigDecimal::from(1200));
    let before = summary(db.as_ref(), u, card).await;
    assert_eq!(before.total_debt, BigDecimal::from(1200));
    assert_eq!(before.open_installment_total, BigDecimal::from(0));
    assert_eq!(
        finish(db.as_ref(), u, card).await.statement_total,
        BigDecimal::from(0)
    );
    assert_eq!(
        finish(db.as_ref(), u, card).await.statement_total,
        BigDecimal::from(0)
    );
    let bill = finish(db.as_ref(), u, card).await;
    assert_eq!(bill.statement_total, BigDecimal::from(400));
    assert_eq!(bill.period.due_date.to_string(), "2025-04-09");
    let after = summary(db.as_ref(), u, card).await;
    assert_eq!(after.total_debt, BigDecimal::from(1200));
    assert_eq!(after.unbilled_installment_total, BigDecimal::from(800));
    assert_eq!(after.next_payment.unwrap().id, bill.id);
}

#[sqlx::test(migrations = false)]
async fn fixed_day_forecast_groups_by_payment_month_and_reports_more(pool: PgPool) {
    let (db, u, _, c) = fixture(pool.clone()).await;
    let mut tx = pool.begin().await.unwrap();
    let card:i64=sqlx::query_scalar("INSERT INTO account(name,account_type_id,person_id) SELECT 'Fixed forecast',t.id,p.id FROM account_type t CROSS JOIN person p WHERE t.category='credit' AND p.user_id=$1 AND p.is_self RETURNING account.id").bind(u).fetch_one(&mut *tx).await.unwrap();
    sqlx::query(
        "INSERT INTO account_currency(account_id,currency_id,is_primary) VALUES($1,2,true)",
    )
    .bind(card)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query("INSERT INTO credit_card_settings(account_id,closing_day,due_date_rule,due_day_of_month,due_month_offset,billing_timezone,created_at) VALUES($1,20,'day_of_month',31,1,'America/Mexico_City','2025-01-10T18:00:00Z')").bind(card).execute(&mut *tx).await.unwrap();
    open_first_statement(&mut tx, u, card).await.unwrap();
    tx.commit().await.unwrap();
    buy(
        &db,
        u,
        "fixed-forecast",
        expense(card, c, 300, "2025-01-15T12:00:00-06:00", "Three portions"),
        Some(3),
    )
    .await;
    let f = db.forecast(u, window(card, "2025-02", 1)).await.unwrap();
    assert_eq!(f.items[0].scheduled_principal, BigDecimal::from(100));
    assert_eq!(
        f.items[0].bills[0].period.due_date.to_string(),
        "2025-02-28"
    );
    assert!(f.has_more);
    let all = db.forecast(u, window(card, "2025-02", 3)).await.unwrap();
    assert_eq!(
        all.items
            .iter()
            .map(|m| m.scheduled_principal.clone())
            .collect::<Vec<_>>(),
        vec![BigDecimal::from(100); 3]
    );
    assert_eq!(
        all.items[1].bills[0].period.due_date.to_string(),
        "2025-03-31"
    );
    assert!(!all.has_more);
}

/// Statement, period start, closing date, due date, principal and number of installments.
type Bill = (
    Option<i64>,
    chrono::NaiveDate,
    chrono::NaiveDate,
    chrono::NaiveDate,
    BigDecimal,
    i64,
);
const WINDOWS: [(&str, u8); 3] = [("2025-01", 1), ("2025-03", 2), ("2025-02", 24)];
async fn forecasts(db: &Postgres, user: i64, card: i64) -> Vec<(Vec<Bill>, bool)> {
    let mut result = Vec::new();
    for (from, months) in WINDOWS {
        let forecast = db.forecast(user, window(card, from, months)).await.unwrap();
        let mut bills = Vec::new();
        for month in &forecast.items {
            let total = month
                .bills
                .iter()
                .fold(BigDecimal::from(0), |sum, b| sum + &b.scheduled_principal);
            assert_eq!(month.scheduled_principal, total);
            for b in &month.bills {
                let due_month = chrono::Datelike::with_day(&b.period.due_date, 1);
                assert_eq!(due_month, Some(month.month));
                let after_close = b.period.closing_date.succ_opt().unwrap();
                assert_eq!(b.period.period_end_exclusive, after_close);
                bills.push((
                    b.statement_id,
                    b.period.period_start,
                    b.period.closing_date,
                    b.period.due_date,
                    b.scheduled_principal.clone(),
                    b.installment_count,
                ));
            }
        }
        result.push((bills, forecast.has_more));
    }
    result
}
/// What the forecasts should have said, given the statements that were really closed later.
/// Only the statement that was open at the time already had an id.
fn expected_forecasts(open: i64, closed: &[Bill]) -> Vec<(Vec<Bill>, bool)> {
    WINDOWS
        .iter()
        .map(|(from, months)| {
            let start: chrono::NaiveDate = format!("{from}-01").parse().unwrap();
            let end = start
                .checked_add_months(chrono::Months::new(u32::from(*months)))
                .unwrap();
            let bills = closed
                .iter()
                .filter(|b| start <= b.3 && b.3 < end)
                .cloned()
                .map(|mut b| {
                    b.0 = b.0.filter(|id| *id == open);
                    b
                })
                .collect();
            (bills, closed.iter().any(|b| b.3 >= end))
        })
        .collect()
}
#[sqlx::test(migrations = false)]
async fn forecast_matches_the_statements_that_follow_for_every_kind_of_schedule(pool: PgPool) {
    let (db, u, _, c) = fixture(pool.clone()).await;
    // Rule, days after closing, day of the month, month offset.
    let rules = [
        ("days_after_close", Some(1i16), None, None),
        ("days_after_close", Some(30), None, None),
        ("days_after_close", Some(90), None, None),
        ("day_of_month", None, Some(5i16), Some(1i16)),
        ("day_of_month", None, Some(31), Some(1)),
        ("day_of_month", None, Some(31), Some(0)),
    ];
    let mut cards = 0;
    for closing_day in [1i16, 15, 27, 28, 30, 31] {
        for (rule, days, day, offset) in rules {
            if offset == Some(0) && closing_day > 27 {
                continue;
            }
            let mut tx = pool.begin().await.unwrap();
            let card: i64 = sqlx::query_scalar("INSERT INTO account(name,account_type_id,person_id) SELECT $2,t.id,p.id FROM account_type t CROSS JOIN person p WHERE t.category='credit' AND p.user_id=$1 AND p.is_self RETURNING account.id")
                .bind(u).bind(format!("Card {cards}")).fetch_one(&mut *tx).await.unwrap();
            sqlx::query(
                "INSERT INTO account_currency(account_id,currency_id,is_primary) VALUES($1,2,true)",
            )
            .bind(card)
            .execute(&mut *tx)
            .await
            .unwrap();
            sqlx::query("INSERT INTO credit_card_settings(account_id,closing_day,due_date_rule,due_days_after_close,due_day_of_month,due_month_offset,billing_timezone,created_at) VALUES($1,$2,$3,$4,$5,$6,'America/Mexico_City','2025-01-10T18:00:00Z')")
                .bind(card).bind(closing_day).bind(rule).bind(days).bind(day).bind(offset)
                .execute(&mut *tx).await.unwrap();
            open_first_statement(&mut tx, u, card).await.unwrap();
            tx.commit().await.unwrap();
            // Amounts that do not divide evenly, billed on two different days of the same period.
            for (key, amount, count, first_billing_date) in [
                ("long", 1000, 14, None),
                ("short", 100, 3, Some("2025-01-13".parse().unwrap())),
            ] {
                Transactions::new(db.clone())
                    .create_with_plan(
                        u,
                        &format!("{key}-{card}"),
                        TransactionCreate {
                            budget_item_id: None,
                            final_payment: false,
                            fields: expense(card, c, amount, "2025-01-11T12:00:00-06:00", key),
                            installment_plan: Some(PlanInput {
                                installment_count: count,
                                first_billing_date,
                                expected_settings_version: 1,
                            }),
                        },
                    )
                    .await
                    .unwrap();
            }
            let first = forecasts(&db, u, card).await;
            let mut second = None;
            let mut closed: Vec<Bill> = Vec::new();
            // Close every statement that has an installment, 14 in all.
            for _ in 0..14 {
                let s = finish(&db, u, card).await;
                closed.push((
                    Some(s.id),
                    s.period.period_start,
                    s.period.closing_date,
                    s.period.due_date,
                    s.statement_total,
                    s.item_count,
                ));
                if second.is_none() {
                    second = Some(forecasts(&db, u, card).await);
                }
            }
            let billed = closed.iter().fold(BigDecimal::from(0), |sum, b| sum + &b.4);
            assert_eq!(billed, BigDecimal::from(1100));
            let label = format!("closing day {closing_day}, {rule} {days:?} {day:?} {offset:?}");
            let first_open = closed[0].0.unwrap();
            assert_eq!(first, expected_forecasts(first_open, &closed), "{label}");
            let next_open = closed[1].0.unwrap();
            let expected = expected_forecasts(next_open, &closed[1..]);
            assert_eq!(second.unwrap(), expected, "{label}");
            cards += 1;
        }
    }
    assert_eq!(cards, 33);
}
