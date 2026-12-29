use crate::Postgres;
use async_trait::async_trait;
use bigdecimal::BigDecimal;
use chrono::Datelike;
use spendsense_app::{credit_card::*, transaction::NullablePatch};
use sqlx::{Postgres as Pg, Transaction};
use std::collections::{BTreeMap, HashMap};

pub(crate) fn storage(e: sqlx::Error) -> CardError {
    match e.as_database_error().and_then(|e| e.constraint()) {
        Some(
            "card_allocation_conflict"
            | "card_allocated_transfer_immutable"
            | "statement_payment_allocation_statement_id_transfer_id_key",
        ) => CardError::AllocationConflict,
        Some("card_statement_not_ready") => CardError::StatementNotReady,
        Some("card_statement_immutable") => CardError::LifecycleConflict,
        Some("card_statement_integrity" | "card_due_rule") => CardError::InvalidInput,
        Some("card_billed_purchase_immutable") => CardError::BilledPurchaseImmutable,
        Some("card_purchase_period") => CardError::ClosedPeriod,
        Some("card_obligations") => CardError::OutstandingObligations,
        Some("card_timezone" | "card_configuration" | "card_currency_precision") => {
            CardError::InvalidInput
        }
        Some("card_settings_immutable" | "card_calendar_immutable") => CardError::LifecycleConflict,
        _ => CardError::Storage,
    }
}

pub(crate) async fn read_settings(
    tx: &mut Transaction<'_, Pg>,
    owner: i64,
    account: i64,
) -> Result<CardSettings, CardError> {
    if account <= 0 {
        return Err(CardError::InvalidInput);
    }
    type SettingsRow = (
        Option<BigDecimal>,
        i16,
        Option<i16>,
        String,
        i64,
        String,
        Option<i16>,
        Option<i16>,
    );
    let row: Option<SettingsRow> = sqlx::query_as(
        "SELECT cc.credit_limit,cc.closing_day,cc.due_days_after_close,cc.billing_timezone,cc.version,cc.due_date_rule,cc.due_day_of_month,cc.due_month_offset
        FROM credit_card_settings cc JOIN account a ON a.id=cc.account_id
        JOIN person p ON p.id=a.person_id
        WHERE cc.account_id=$2 AND p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL")
        .bind(owner).bind(account).fetch_optional(&mut **tx).await.map_err(storage)?;
    let (credit_limit, day, due, billing_timezone, version, rule, fixed_day, month) =
        row.ok_or(CardError::NotFound)?;
    Ok(CardSettings {
        credit_limit,
        closing_day: day.try_into().map_err(|_| CardError::Storage)?,
        due_rule: match (rule.as_str(), due, fixed_day, month) {
            ("days_after_close", Some(days), None, None) => DueRule::DaysAfterClose {
                days: days.try_into().map_err(|_| CardError::Storage)?,
            },
            ("day_of_month", None, Some(day), Some(month)) => DueRule::DayOfMonth {
                day: day.try_into().map_err(|_| CardError::Storage)?,
                month_offset: month.try_into().map_err(|_| CardError::Storage)?,
            },
            _ => return Err(CardError::Storage),
        },
        billing_timezone,
        version,
    })
}

async fn insert_statement(
    tx: &mut Transaction<'_, Pg>,
    account: i64,
    currency: i64,
    period: &BillingPeriod,
    timezone: &str,
) -> Result<(), CardError> {
    sqlx::query("INSERT INTO credit_card_statement(account_id,currency_id,period_start,period_end_exclusive,closing_date,due_date,billing_timezone) VALUES($1,$2,$3,$4,$5,$6,$7)")
        .bind(account).bind(currency).bind(period.period_start).bind(period.period_end_exclusive).bind(period.closing_date)
        .bind(period.due_date).bind(timezone).execute(&mut **tx).await.map_err(storage)?;
    Ok(())
}

/// Opens a new card's first statement: the period with the day the card was created, in the card's
/// timezone. Call it in the transaction that creates the card, after its currency and settings.
/// Public so that database tests can create cards with an old creation date.
pub async fn open_first_statement(
    tx: &mut Transaction<'_, Pg>,
    owner: i64,
    account: i64,
) -> Result<(), CardError> {
    let settings = read_settings(tx, owner, account).await?;
    let (created_on, currency): (chrono::NaiveDate, i64) = sqlx::query_as(
        "SELECT (cc.created_at AT TIME ZONE cc.billing_timezone)::date,ac.currency_id
        FROM credit_card_settings cc JOIN account_currency ac ON ac.account_id=cc.account_id
        WHERE cc.account_id=$1 AND ac.deleted_at IS NULL",
    )
    .bind(account)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    let period = BillingPeriod::containing(created_on, settings.closing_day, &settings.due_rule)?;
    insert_statement(tx, account, currency, &period, &settings.billing_timezone).await
}

/// Payments that reached the card but are not assigned to a bill: their total and how many.
pub(crate) async fn unassigned_payments(
    tx: &mut Transaction<'_, Pg>,
    account: i64,
    currency: i64,
) -> Result<(BigDecimal, i64), CardError> {
    sqlx::query_as("SELECT COALESCE(sum(available),0),count(*) FILTER(WHERE available>0) FROM (SELECT t.destination_amount-COALESCE((SELECT sum(amount) FROM statement_payment_allocation WHERE transfer_id=t.id),0) AS available FROM transfer t WHERE t.destination_account_id=$1 AND t.destination_currency_id=$2 AND t.deleted_at IS NULL) incoming")
        .bind(account).bind(currency).fetch_one(&mut **tx).await.map_err(storage)
}

/// The bills that the installments not billed yet will be in, by period. One of them can be the
/// open bill, whose estimate already contains its installments.
pub(crate) async fn installment_bills(
    tx: &mut Transaction<'_, Pg>,
    owner: i64,
    account_id: i64,
    currency_id: i64,
) -> Result<Vec<ForecastBill>, CardError> {
    let settings = read_settings(tx, owner, account_id).await?;
    let scheduled: Vec<(chrono::NaiveDate, BigDecimal, i64)> = sqlx::query_as(
        "SELECT i.scheduled_billing_date,sum(i.principal_amount),count(*)
        FROM installment i JOIN installment_plan ip ON ip.id=i.installment_plan_id JOIN financial_transaction ft ON ft.id=ip.purchase_transaction_id
        WHERE ft.account_id=$1 AND ft.currency_id=$2
        AND NOT EXISTS(SELECT 1 FROM credit_card_statement_item bi WHERE bi.installment_id=i.id)
        GROUP BY i.scheduled_billing_date ORDER BY i.scheduled_billing_date")
        .bind(account_id).bind(currency_id).fetch_all(&mut **tx).await.map_err(storage)?;
    let statements: HashMap<chrono::NaiveDate, i64> = sqlx::query_as(
        "SELECT period_start,id FROM credit_card_statement WHERE account_id=$1 AND currency_id=$2",
    )
    .bind(account_id)
    .bind(currency_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?
    .into_iter()
    .collect();
    // Two dates of the same period share a bill. A later period never has an earlier due date.
    let mut bills: BTreeMap<chrono::NaiveDate, ForecastBill> = BTreeMap::new();
    for (date, principal, count) in scheduled {
        let period = BillingPeriod::containing(date, settings.closing_day, &settings.due_rule)?;
        let bill = bills
            .entry(period.period_start)
            .or_insert_with(|| ForecastBill {
                statement_id: statements.get(&period.period_start).copied(),
                period,
                scheduled_principal: 0.into(),
                installment_count: 0,
            });
        bill.scheduled_principal += principal;
        bill.installment_count += count;
    }
    Ok(bills.into_values().collect())
}

/// The user's open bills and the closed ones that are not fully paid.
pub(crate) async fn unpaid_statements(
    tx: &mut Transaction<'_, Pg>,
    owner: i64,
) -> Result<Vec<Statement>, CardError> {
    let rows: Vec<StatementRow> = sqlx::query_as(&format!("SELECT * FROM (SELECT {STATEMENT_FIELDS} {STATEMENT_SCOPE}) bills WHERE status='draft' OR statement_total>allocated_payments"))
        .bind(owner).fetch_all(&mut **tx).await.map_err(storage)?;
    rows.into_iter().map(StatementRow::model).collect()
}

#[async_trait]
impl CardStore for Postgres {
    async fn summary(&self, owner: i64, input: SummaryInput) -> Result<CardSummary, CardError> {
        if input.account_id <= 0 || input.currency_id.is_some_and(|id| id <= 0) {
            return Err(CardError::InvalidInput);
        }
        let mut tx = self.pool.begin().await.map_err(storage)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        let context = report_context(&mut tx, owner, input.account_id, input.currency_id).await?;
        let balance = card_balance(&mut tx, input.account_id, context.currency_id).await?;
        let (unpaid_statement_count,unpaid_statement_total,overdue_statement_count,overdue_statement_total):(i64,BigDecimal,i64,BigDecimal)=sqlx::query_as(
            "SELECT count(*) FILTER(WHERE remaining>0),COALESCE(sum(remaining),0),count(*) FILTER(WHERE remaining>0 AND due_date<$3),COALESCE(sum(remaining) FILTER(WHERE due_date<$3),0)
            FROM (SELECT s.due_date,GREATEST(COALESCE((SELECT sum(billed_amount) FROM credit_card_statement_item WHERE statement_id=s.id),0)-COALESCE((SELECT sum(amount) FROM statement_payment_allocation WHERE statement_id=s.id),0),0) AS remaining
            FROM credit_card_statement s WHERE s.account_id=$1 AND s.currency_id=$2 AND s.status='closed') bills")
            .bind(input.account_id).bind(context.currency_id).bind(context.local_today).fetch_one(&mut *tx).await.map_err(storage)?;
        let next:Option<StatementRow>=sqlx::query_as(&format!("SELECT * FROM (SELECT {STATEMENT_FIELDS} {STATEMENT_SCOPE} AND s.account_id=$2 AND s.currency_id=$3 AND s.status='closed') bills WHERE statement_total>allocated_payments ORDER BY due_date,id LIMIT 1"))
            .bind(owner).bind(input.account_id).bind(context.currency_id).fetch_optional(&mut *tx).await.map_err(storage)?;
        let open:Option<StatementRow>=sqlx::query_as(&format!("SELECT {STATEMENT_FIELDS} {STATEMENT_SCOPE} AND s.account_id=$2 AND s.currency_id=$3 AND s.status='draft'"))
            .bind(owner).bind(input.account_id).bind(context.currency_id).fetch_optional(&mut *tx).await.map_err(storage)?;
        let next_payment = next.map(StatementRow::model).transpose()?;
        let open_statement = open.map(StatementRow::model).transpose()?;
        let (open_regular_total, open_installment_total) = if let Some(s) = &open_statement {
            sqlx::query_as::<_,(BigDecimal,BigDecimal)>("SELECT COALESCE(sum(billed_amount) FILTER(WHERE installment_id IS NULL),0),COALESCE(sum(billed_amount) FILTER(WHERE installment_id IS NOT NULL),0) FROM card_statement_sources($1)")
                .bind(s.id).fetch_one(&mut *tx).await.map_err(storage)?
        } else {
            (0.into(), 0.into())
        };
        let unbilled_installment_total:BigDecimal=sqlx::query_scalar("SELECT COALESCE(sum(i.principal_amount),0) FROM installment i JOIN installment_plan ip ON ip.id=i.installment_plan_id JOIN financial_transaction ft ON ft.id=ip.purchase_transaction_id WHERE ft.account_id=$1 AND ft.currency_id=$2 AND NOT EXISTS(SELECT 1 FROM credit_card_statement_item bi WHERE bi.installment_id=i.id)")
            .bind(input.account_id).bind(context.currency_id).fetch_one(&mut *tx).await.map_err(storage)?;
        let (unallocated_payment_total, unallocated_payment_count) =
            unassigned_payments(&mut tx, input.account_id, context.currency_id).await?;
        let obligations: bool = sqlx::query_scalar("SELECT card_has_obligations($1)")
            .bind(input.account_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
        let closing_pending = open_statement
            .as_ref()
            .is_some_and(|s| context.local_today >= s.period.period_end_exclusive);
        let writable = context.write_reason();
        let capabilities = CardCapabilities {
            record_purchase: ActionCapability::from_reason(writable),
            record_payment: ActionCapability::from_reason(writable),
            allocate_payment: ActionCapability::from_reason(writable),
            edit_credit_limit: ActionCapability::from_reason(
                if context.account_status == "closed" {
                    Some("card_closed")
                } else {
                    None
                },
            ),
            edit_billing_calendar: ActionCapability::from_reason(Some(
                "billing_calendar_immutable",
            )),
            close_card: ActionCapability::from_reason(if context.account_status == "closed" {
                Some("card_closed")
            } else if obligations {
                Some("card_obligations")
            } else {
                None
            }),
        };
        let credit_impact = credit_impact(context.credit_limit.as_ref(), &balance, &balance);
        let result = CardSummary {
            account_id: input.account_id,
            currency_id: context.currency_id,
            currency_code: context.currency_code,
            total_debt: (-&balance).max(0.into()),
            card_credit: balance.clone().max(0.into()),
            signed_balance: balance,
            credit_impact,
            unpaid_statement_count,
            unpaid_statement_total,
            overdue_statement_count,
            overdue_statement_total,
            next_payment,
            open_statement,
            open_regular_total,
            open_installment_total,
            unbilled_installment_total,
            unallocated_payment_total,
            unallocated_payment_count,
            closing_pending,
            capabilities,
            calculated_at: context.calculated_at,
        };
        tx.commit().await.map_err(storage)?;
        Ok(result)
    }
    async fn forecast(
        &self,
        owner: i64,
        input: ForecastInput,
    ) -> Result<InstallmentForecast, CardError> {
        input.validate()?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        let context = report_context(&mut tx, owner, input.account_id, input.currency_id).await?;
        let from = input.from_month.unwrap_or(
            context
                .local_today
                .with_day(1)
                .ok_or(CardError::InvalidInput)?,
        );
        let end = from
            .checked_add_months(chrono::Months::new(u32::from(input.months)))
            .ok_or(CardError::InvalidInput)?;
        let bills =
            installment_bills(&mut tx, owner, input.account_id, context.currency_id).await?;
        let has_more = bills.iter().any(|bill| bill.period.due_date >= end);
        let mut items = Vec::with_capacity(input.months as usize);
        for n in 0..input.months {
            items.push(ForecastMonth {
                month: from
                    .checked_add_months(chrono::Months::new(u32::from(n)))
                    .ok_or(CardError::InvalidInput)?,
                scheduled_principal: 0.into(),
                installment_count: 0,
                bills: vec![],
            });
        }
        for bill in bills {
            let due_date = bill.period.due_date;
            if due_date < from || due_date >= end {
                continue;
            }
            let month = due_date.with_day(1).ok_or(CardError::Storage)?;
            let bucket = items
                .iter_mut()
                .find(|v| v.month == month)
                .ok_or(CardError::Storage)?;
            bucket.scheduled_principal += &bill.scheduled_principal;
            bucket.installment_count += bill.installment_count;
            bucket.bills.push(bill);
        }
        tx.commit().await.map_err(storage)?;
        Ok(InstallmentForecast {
            account_id: input.account_id,
            currency_id: context.currency_id,
            currency_code: context.currency_code,
            from_month: from,
            months: input.months,
            items,
            has_more,
            calculated_at: context.calculated_at,
        })
    }

    async fn payment_preview(
        &self,
        owner: i64,
        input: PaymentPreviewInput,
    ) -> Result<PaymentPreview, CardError> {
        if input.statement_id <= 0 || input.source_account_id <= 0 {
            return Err(CardError::InvalidInput);
        }
        let mut tx = self.pool.begin().await.map_err(storage)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        let bill = read_statement(&mut tx, owner, input.statement_id).await?;
        if bill.account_id == input.source_account_id {
            return Err(CardError::InvalidInput);
        }
        let context =
            report_context(&mut tx, owner, bill.account_id, Some(bill.currency_id)).await?;
        if context.write_reason().is_some() {
            return Err(CardError::LifecycleConflict);
        }
        let source: Option<(String, String, bool, String, bool, i16)> = sqlx::query_as(
            "SELECT a.status,p.status,p.is_self,t.category,
                EXISTS(SELECT 1 FROM account_currency ac WHERE ac.account_id=a.id AND ac.currency_id=$3 AND ac.status='active' AND ac.deleted_at IS NULL),c.decimal_places
             FROM account a JOIN person p ON p.id=a.person_id JOIN account_type t ON t.id=a.account_type_id
             JOIN currency c ON c.id=$3
             WHERE a.id=$2 AND p.user_id=$1 AND a.deleted_at IS NULL AND p.deleted_at IS NULL")
            .bind(owner).bind(input.source_account_id).bind(bill.currency_id)
            .fetch_optional(&mut *tx).await.map_err(storage)?;
        let (account_status, person_status, is_self, category, active_currency, places) =
            source.ok_or(CardError::NotFound)?;
        if account_status != "active" || person_status != "active" || !is_self || !active_currency {
            return Err(CardError::LifecycleConflict);
        }
        if category == "credit" {
            return Err(CardError::InvalidInput);
        }
        let card_active: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM account_currency WHERE account_id=$1 AND currency_id=$2 AND status='active' AND deleted_at IS NULL)")
            .bind(bill.account_id).bind(bill.currency_id).fetch_one(&mut *tx).await.map_err(storage)?;
        if !card_active {
            return Err(CardError::LifecycleConflict);
        }
        spendsense_app::transaction::validate_amount(&input.amount, places)
            .map_err(payment_error)?;
        let remaining = bill
            .remaining_payment
            .as_ref()
            .ok_or(CardError::AllocationConflict)?;
        if bill.status != StatementStatus::Closed || &input.amount > remaining {
            return Err(CardError::AllocationConflict);
        }
        // Cash sources can contain income, expenses, both adjustment directions
        // and transfers. The card-only balance helper is valid only for cards.
        let source_balance: BigDecimal = sqlx::query_scalar(
            "SELECT COALESCE(SUM(CASE
                WHEN type IN ('income','transfer_in') THEN amount
                WHEN type IN ('expense','transfer_out') THEN -amount
                WHEN type='adjustment' AND adjustment_direction='increase' THEN amount
                WHEN type='adjustment' AND adjustment_direction='decrease' THEN -amount
             END),0) FROM financial_transaction
             WHERE account_id=$1 AND currency_id=$2 AND deleted_at IS NULL",
        )
        .bind(input.source_account_id)
        .bind(bill.currency_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        let destination_balance = card_balance(&mut tx, bill.account_id, bill.currency_id).await?;
        let result = PaymentPreview {
            source_account_id: input.source_account_id,
            destination_account_id: bill.account_id,
            currency_id: bill.currency_id,
            currency_code: bill.currency_code,
            decimal_places: places,
            source_balance_after: source_balance - &input.amount,
            destination_balance_after: destination_balance + &input.amount,
            remaining_payment_after: remaining - &input.amount,
            allocation_amount: input.amount,
            statement_version: bill.version,
            calculated_at: context.calculated_at,
        };
        tx.commit().await.map_err(storage)?;
        Ok(result)
    }
    async fn pay_statement(
        &self,
        owner: i64,
        key: &str,
        mut input: PayStatement,
    ) -> Result<PaymentResult, CardError> {
        payment_input(key, input.statement_id, &input.amount)?;
        if input.source_account_id <= 0 {
            return Err(CardError::InvalidInput);
        }
        input.description = input
            .description
            .map(|s| {
                spendsense_app::account::normalize_text(&s, 300)
                    .map_err(|_| CardError::InvalidInput)
            })
            .transpose()?;
        if input
            .notes
            .as_ref()
            .is_some_and(|n| n.chars().count() > 4000 || n.contains('\0'))
        {
            return Err(CardError::InvalidInput);
        }
        let request = serde_json::json!({"statement_id":input.statement_id,"source_account_id":input.source_account_id,
            "amount":input.amount.normalized().to_plain_string(),"transfer_date":input.transfer_date.to_rfc3339(),"description":input.description,"notes":input.notes});
        let mut tx = self.pool.begin().await.map_err(storage)?;
        if let Some(result) =
            reserve_payment(&mut tx, owner, "pay_statement", key, &request).await?
        {
            tx.commit().await.map_err(storage)?;
            return Ok(result);
        }
        let discovered = read_statement(&mut tx, owner, input.statement_id).await?;
        if discovered.account_id == input.source_account_id {
            return Err(CardError::InvalidInput);
        }
        crate::transaction::lock_accounts(
            &mut tx,
            owner,
            &[input.source_account_id, discovered.account_id],
        )
        .await
        .map_err(payment_error)?;
        lock_payment_statement(&mut tx, input.statement_id).await?;
        let s = read_statement(&mut tx, owner, input.statement_id).await?;
        if s.status != StatementStatus::Closed
            || s.remaining_payment
                .as_ref()
                .is_none_or(|r| &input.amount > r)
        {
            return Err(CardError::AllocationConflict);
        }
        let before = card_balance(&mut tx, s.account_id, s.currency_id).await?;
        let v = spendsense_app::transfer::TransferDraft {
            source_account_id: input.source_account_id,
            source_currency_id: s.currency_id,
            source_amount: input.amount.clone(),
            destination_account_id: s.account_id,
            destination_currency_id: s.currency_id,
            destination_amount: input.amount.clone(),
            exchange_rate: 1.into(),
            transfer_date: input.transfer_date,
            description: input.description,
            notes: input.notes,
        }
        .normalize()
        .map_err(payment_error)?;
        let transfer = crate::transfer::insert_transfer_locked(&mut tx, owner, &v)
            .await
            .map_err(payment_error)?;
        let result = insert_allocation(
            &mut tx,
            owner,
            input.statement_id,
            transfer.id,
            &input.amount,
            &before,
        )
        .await?;
        save_payment(&mut tx, owner, "pay_statement", key, &result).await?;
        tx.commit().await.map_err(storage)?;
        Ok(result)
    }
    async fn allocate_payment(
        &self,
        owner: i64,
        key: &str,
        input: AllocatePayment,
    ) -> Result<PaymentResult, CardError> {
        payment_input(key, input.statement_id, &input.amount)?;
        if input.transfer_id <= 0 {
            return Err(CardError::InvalidInput);
        }
        let request = serde_json::json!({"statement_id":input.statement_id,"transfer_id":input.transfer_id,"amount":input.amount.normalized().to_plain_string()});
        let mut tx = self.pool.begin().await.map_err(storage)?;
        if let Some(result) =
            reserve_payment(&mut tx, owner, "allocate_payment", key, &request).await?
        {
            tx.commit().await.map_err(storage)?;
            return Ok(result);
        }
        let positions:Option<(i64,i64)>=sqlx::query_as("SELECT source_account_id,destination_account_id FROM transfer WHERE id=$2 AND user_id=$1 AND deleted_at IS NULL FOR UPDATE")
            .bind(owner).bind(input.transfer_id).fetch_optional(&mut *tx).await.map_err(storage)?;
        let (source, destination) = positions.ok_or(CardError::NotFound)?;
        crate::transaction::lock_accounts(&mut tx, owner, &[source, destination])
            .await
            .map_err(payment_error)?;
        lock_payment_statement(&mut tx, input.statement_id).await?;
        let s = read_statement(&mut tx, owner, input.statement_id).await?;
        if s.account_id != destination {
            return Err(CardError::AllocationConflict);
        }
        let before = card_balance(&mut tx, s.account_id, s.currency_id).await?;
        let result = insert_allocation(
            &mut tx,
            owner,
            s.id,
            input.transfer_id,
            &input.amount,
            &before,
        )
        .await?;
        save_payment(&mut tx, owner, "allocate_payment", key, &result).await?;
        tx.commit().await.map_err(storage)?;
        Ok(result)
    }
    async fn payments(
        &self,
        owner: i64,
        id: i64,
        limit: i64,
        offset: i64,
    ) -> Result<PaymentPage, CardError> {
        payment_page(limit, offset)?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        read_statement(&mut tx, owner, id).await?;
        let mut rows:Vec<(i64,i64,i64,BigDecimal,chrono::DateTime<chrono::Utc>)>=sqlx::query_as("SELECT id,statement_id,transfer_id,amount,created_at FROM statement_payment_allocation WHERE statement_id=$1 ORDER BY id DESC LIMIT $2 OFFSET $3")
            .bind(id).bind(limit+1).bind(offset).fetch_all(&mut *tx).await.map_err(storage)?;
        let has_more = rows.len() > limit as usize;
        rows.truncate(limit as usize);
        let items = rows
            .into_iter()
            .map(
                |(id, statement_id, transfer_id, amount, created_at)| PaymentAllocation {
                    id,
                    statement_id,
                    transfer_id,
                    amount,
                    created_at,
                },
            )
            .collect();
        tx.commit().await.map_err(storage)?;
        Ok(PaymentPage {
            items,
            limit,
            offset,
            has_more,
        })
    }
    async fn unallocated_payments(
        &self,
        owner: i64,
        account: i64,
        limit: i64,
        offset: i64,
    ) -> Result<UnallocatedPaymentPage, CardError> {
        payment_page(limit, offset)?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        read_settings(&mut tx, owner, account).await?;
        let mut rows:Vec<(i64,i64,i64,BigDecimal,BigDecimal,chrono::DateTime<chrono::Utc>)>=sqlx::query_as("SELECT t.id,t.source_account_id,t.destination_currency_id,t.destination_amount,COALESCE(a.paid,0),t.transfer_date FROM transfer t LEFT JOIN LATERAL (SELECT SUM(amount) AS paid FROM statement_payment_allocation WHERE transfer_id=t.id) a ON true WHERE t.user_id=$1 AND t.destination_account_id=$2 AND t.deleted_at IS NULL AND t.destination_amount>COALESCE(a.paid,0) ORDER BY t.id DESC LIMIT $3 OFFSET $4")
            .bind(owner).bind(account).bind(limit+1).bind(offset).fetch_all(&mut *tx).await.map_err(storage)?;
        let has_more = rows.len() > limit as usize;
        rows.truncate(limit as usize);
        let items = rows
            .into_iter()
            .map(
                |(
                    transfer_id,
                    source_account_id,
                    currency_id,
                    destination_amount,
                    allocated_amount,
                    transfer_date,
                )| UnallocatedPayment {
                    unallocated_amount: &destination_amount - &allocated_amount,
                    transfer_id,
                    source_account_id,
                    currency_id,
                    destination_amount,
                    allocated_amount,
                    transfer_date,
                },
            )
            .collect();
        tx.commit().await.map_err(storage)?;
        Ok(UnallocatedPaymentPage {
            items,
            limit,
            offset,
            has_more,
        })
    }

    async fn statements(
        &self,
        owner: i64,
        filter: StatementFilter,
    ) -> Result<StatementPage, CardError> {
        filter.validate()?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        read_settings(&mut tx, owner, filter.account_id).await?;
        let rows: Vec<StatementRow> = sqlx::query_as(&format!(
            "SELECT {STATEMENT_FIELDS} {STATEMENT_SCOPE} AND s.account_id=$2
            AND ($3::bigint IS NULL OR s.currency_id=$3) AND ($4::text IS NULL OR s.status=$4)
            ORDER BY s.period_start DESC,s.id DESC LIMIT $5 OFFSET $6"
        ))
        .bind(owner)
        .bind(filter.account_id)
        .bind(filter.currency_id)
        .bind(filter.status.map(StatementStatus::as_str))
        .bind(filter.limit + 1)
        .bind(filter.offset)
        .fetch_all(&mut *tx)
        .await
        .map_err(storage)?;
        let mut items = rows
            .into_iter()
            .map(StatementRow::model)
            .collect::<Result<Vec<_>, _>>()?;
        let has_more = items.len() > filter.limit as usize;
        items.truncate(filter.limit as usize);
        tx.commit().await.map_err(storage)?;
        Ok(StatementPage {
            items,
            limit: filter.limit,
            offset: filter.offset,
            has_more,
        })
    }
    async fn statement(&self, owner: i64, id: i64) -> Result<Statement, CardError> {
        if id <= 0 {
            return Err(CardError::InvalidInput);
        }
        let mut tx = self.pool.begin().await.map_err(storage)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        let result = read_statement(&mut tx, owner, id).await?;
        tx.commit().await.map_err(storage)?;
        Ok(result)
    }
    async fn statement_items(
        &self,
        owner: i64,
        id: i64,
        limit: i64,
        offset: i64,
    ) -> Result<StatementItemPage, CardError> {
        if id <= 0 || !(1..=100).contains(&limit) || offset < 0 {
            return Err(CardError::InvalidInput);
        }
        let mut tx = self.pool.begin().await.map_err(storage)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        let statement = read_statement(&mut tx, owner, id).await?;
        let query = if statement.status == StatementStatus::Draft {
            "SELECT NULL::bigint AS id,$1::bigint AS statement_id,v.* FROM card_statement_sources($1) v
                ORDER BY purchase_transaction_id,installment_id NULLS FIRST LIMIT $2 OFFSET $3"
        } else {
            "SELECT bi.id,bi.statement_id,ft.id AS purchase_transaction_id,bi.installment_id,ip.id AS plan_id,
                bi.billed_amount,ft.amount AS purchase_amount,bi.description_snapshot::text AS description,
                bi.installment_number,bi.installment_count,i.scheduled_billing_date
             FROM credit_card_statement_item bi LEFT JOIN installment i ON i.id=bi.installment_id
             LEFT JOIN installment_plan ip ON ip.id=i.installment_plan_id
             JOIN financial_transaction ft ON ft.id=COALESCE(bi.transaction_id,ip.purchase_transaction_id)
             WHERE bi.statement_id=$1 ORDER BY ft.id,bi.installment_id NULLS FIRST LIMIT $2 OFFSET $3"
        };
        let rows: Vec<StatementItemRow> = sqlx::query_as(query)
            .bind(id)
            .bind(limit + 1)
            .bind(offset)
            .fetch_all(&mut *tx)
            .await
            .map_err(storage)?;
        let mut items = rows
            .into_iter()
            .map(StatementItemRow::model)
            .collect::<Result<Vec<_>, _>>()?;
        let has_more = items.len() > limit as usize;
        items.truncate(limit as usize);
        tx.commit().await.map_err(storage)?;
        Ok(StatementItemPage {
            statement_id: id,
            statement_version: statement.version,
            items,
            limit,
            offset,
            has_more,
        })
    }
    async fn close_statement(
        &self,
        owner: i64,
        id: i64,
        expected_version: i64,
    ) -> Result<Statement, CardError> {
        if id <= 0 || expected_version <= 0 {
            return Err(CardError::InvalidInput);
        }
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let account: Option<i64> = sqlx::query_scalar(&format!(
            "SELECT s.account_id {STATEMENT_SCOPE} AND s.id=$2"
        ))
        .bind(owner)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?;
        let account = account.ok_or(CardError::NotFound)?;
        let state:Option<String>=sqlx::query_scalar("SELECT a.status FROM account a JOIN person p ON p.id=a.person_id
            WHERE a.id=$2 AND p.user_id=$1 AND a.deleted_at IS NULL AND p.deleted_at IS NULL FOR UPDATE OF a")
            .bind(owner).bind(account).fetch_optional(&mut *tx).await.map_err(storage)?;
        let state = state.ok_or(CardError::NotFound)?;
        sqlx::query("SELECT id FROM credit_card_statement WHERE id=$1 FOR UPDATE")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        let current = read_statement(&mut tx, owner, id).await?;
        if current.status == StatementStatus::Closed {
            tx.commit().await.map_err(storage)?;
            return Ok(current);
        }
        if state == "closed" {
            return Err(CardError::LifecycleConflict);
        }
        if current.version != expected_version {
            return Err(CardError::StatementVersionConflict);
        }
        if !current.can_close {
            return Err(CardError::StatementNotReady);
        }
        sqlx::query("INSERT INTO credit_card_statement_item(statement_id,transaction_id,installment_id,billed_amount,description_snapshot,installment_number,installment_count)
            SELECT $1,transaction_id,installment_id,billed_amount,description,installment_number,installment_count FROM card_statement_sources($1)")
            .bind(id).execute(&mut *tx).await.map_err(storage)?;
        sqlx::query("UPDATE credit_card_statement SET status='closed',closed_at=clock_timestamp() WHERE id=$1")
            .bind(id).execute(&mut *tx).await.map_err(storage)?;
        let settings = read_settings(&mut tx, owner, account).await?;
        let next = BillingPeriod::containing(
            current.period.period_end_exclusive,
            settings.closing_day,
            &settings.due_rule,
        )?;
        insert_statement(
            &mut tx,
            account,
            current.currency_id,
            &next,
            &current.billing_timezone,
        )
        .await?;
        let result = read_statement(&mut tx, owner, id).await?;
        tx.commit().await.map_err(storage)?;
        Ok(result)
    }

    async fn installment_preview(
        &self,
        owner: i64,
        input: InstallmentPreviewInput,
    ) -> Result<InstallmentPreview, CardError> {
        if input.account_id <= 0 || input.currency_id <= 0 {
            return Err(CardError::InvalidInput);
        }
        let mut tx = self.pool.begin().await.map_err(storage)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        let settings = read_settings(&mut tx, owner, input.account_id).await?;
        let row:Option<(String,i16,bool,BigDecimal,chrono::NaiveDate,chrono::NaiveDate,bool)>=sqlx::query_as(
            "SELECT c.code,c.decimal_places,(a.status='active' AND p.status='active' AND p.is_self AND ac.status='active'),
                COALESCE((SELECT SUM(CASE WHEN ft.type='transfer_in' THEN ft.amount ELSE -ft.amount END)
                    FROM financial_transaction ft WHERE ft.account_id=a.id AND ft.currency_id=c.id AND ft.deleted_at IS NULL),0),
                ($4::timestamptz AT TIME ZONE cc.billing_timezone)::date,
                (SELECT min(s.period_start) FROM credit_card_statement s WHERE s.account_id=cc.account_id),
                $4::timestamptz>clock_timestamp()
            FROM account a JOIN person p ON p.id=a.person_id JOIN credit_card_settings cc ON cc.account_id=a.id
            JOIN account_currency ac ON ac.account_id=a.id JOIN currency c ON c.id=ac.currency_id
            WHERE a.id=$2 AND p.user_id=$1 AND ac.currency_id=$3 AND a.deleted_at IS NULL AND p.deleted_at IS NULL AND ac.deleted_at IS NULL")
            .bind(owner).bind(input.account_id).bind(input.currency_id).bind(input.transaction_date)
            .fetch_optional(&mut *tx).await.map_err(storage)?;
        let (currency_code, places, writable, balance, local_date, tracked_start, future) =
            row.ok_or(CardError::NotFound)?;
        if !writable {
            return Err(CardError::LifecycleConflict);
        }
        if future || local_date < tracked_start {
            return Err(CardError::ClosedPeriod);
        }
        let closed:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM credit_card_statement WHERE account_id=$1 AND currency_id=$2 AND status='closed' AND $3::date>=period_start AND $3::date<period_end_exclusive)")
            .bind(input.account_id).bind(input.currency_id).bind(local_date).fetch_one(&mut *tx).await.map_err(storage)?;
        if closed {
            return Err(CardError::ClosedPeriod);
        }
        let period =
            BillingPeriod::containing(local_date, settings.closing_day, &settings.due_rule)?;
        let installments = build_schedule(
            &input.amount,
            places,
            &input.plan,
            &settings,
            local_date,
            &period,
        )?;
        let credit_impact = credit_impact(
            settings.credit_limit.as_ref(),
            &balance,
            &(&balance - &input.amount),
        );
        tx.commit().await.map_err(storage)?;
        Ok(InstallmentPreview {
            account_id: input.account_id,
            currency_id: input.currency_id,
            currency_code,
            purchase_amount: input.amount,
            settings,
            installments,
            credit_impact,
        })
    }
    async fn get_plan(&self, owner: i64, id: i64) -> Result<PlanDetails, CardError> {
        if id <= 0 {
            return Err(CardError::InvalidInput);
        }
        let mut tx = self.pool.begin().await.map_err(storage)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        let row: Option<PlanRow> =
            sqlx::query_as(&format!("SELECT {PLAN_FIELDS} {PLAN_SCOPE} AND ip.id=$2"))
                .bind(owner)
                .bind(id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage)?;
        let plan = decode_plan_row(row.ok_or(CardError::NotFound)?)?;
        let settings = read_settings(&mut tx, owner, plan.account_id).await?;
        let rows:Vec<(i64,i16,BigDecimal,chrono::NaiveDate,Option<i64>)>=sqlx::query_as("SELECT i.id,i.installment_number,i.principal_amount,i.scheduled_billing_date,(SELECT bi.statement_id FROM credit_card_statement_item bi JOIN credit_card_statement bs ON bs.id=bi.statement_id AND bs.status='closed' WHERE bi.installment_id=i.id) FROM installment i WHERE i.installment_plan_id=$1 ORDER BY i.installment_number")
            .bind(id).fetch_all(&mut *tx).await.map_err(storage)?;
        let installments = rows
            .into_iter()
            .map(
                |(id, n, principal_amount, scheduled_billing_date, billed)| {
                    Ok(InstallmentRecord {
                        id,
                        fields: InstallmentDraft {
                            installment_number: n.try_into().map_err(|_| CardError::Storage)?,
                            principal_amount,
                            scheduled_billing_date,
                        },
                        billed_statement_id: billed,
                    })
                },
            )
            .collect::<Result<Vec<_>, CardError>>()?;
        tx.commit().await.map_err(storage)?;
        Ok(PlanDetails {
            plan,
            settings,
            installments,
        })
    }
    async fn list_plans(&self, owner: i64, filter: PlanFilter) -> Result<PlanPage, CardError> {
        filter.validate()?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        read_settings(&mut tx, owner, filter.account_id).await?;
        let rows:Vec<PlanRow>=sqlx::query_as(&format!("SELECT {PLAN_FIELDS} {PLAN_SCOPE} AND ft.account_id=$2
            AND ($3::bigint IS NULL OR ft.currency_id=$3) AND ($4::text IS NULL OR ($4='fully_billed')=billing.fully_billed) ORDER BY ip.id DESC LIMIT $5 OFFSET $6"))
            .bind(owner).bind(filter.account_id).bind(filter.currency_id).bind(filter.status.map(PlanStatus::as_str))
            .bind(filter.limit+1).bind(filter.offset).fetch_all(&mut *tx).await.map_err(storage)?;
        let mut items = rows
            .into_iter()
            .map(decode_plan_row)
            .collect::<Result<Vec<_>, _>>()?;
        let has_more = items.len() > filter.limit as usize;
        items.truncate(filter.limit as usize);
        tx.commit().await.map_err(storage)?;
        Ok(PlanPage {
            items,
            limit: filter.limit,
            offset: filter.offset,
            has_more,
        })
    }

    async fn settings(&self, owner: i64, account: i64) -> Result<CardSettings, CardError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        read_settings(&mut tx, owner, account).await
    }

    async fn update_settings(
        &self,
        owner: i64,
        account: i64,
        change: SettingsChange,
    ) -> Result<CardSettings, CardError> {
        if account <= 0
            || change.expected_version <= 0
            || matches!(change.credit_limit, NullablePatch::Keep)
        {
            return Err(CardError::InvalidInput);
        }
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let state: Option<String> = sqlx::query_scalar("SELECT a.status FROM account a JOIN person p ON p.id=a.person_id
            WHERE a.id=$2 AND p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL FOR UPDATE OF a")
            .bind(owner).bind(account).fetch_optional(&mut *tx).await.map_err(storage)?;
        let state = state.ok_or(CardError::NotFound)?;
        let mut settings = read_settings(&mut tx, owner, account).await?;
        if state == "closed" {
            return Err(CardError::LifecycleConflict);
        }
        if settings.version != change.expected_version {
            return Err(CardError::VersionConflict);
        }
        let places: i16=sqlx::query_scalar("SELECT c.decimal_places FROM account_currency ac JOIN currency c ON c.id=ac.currency_id WHERE ac.account_id=$1 AND ac.deleted_at IS NULL")
            .bind(account).fetch_one(&mut *tx).await.map_err(storage)?;
        if let NullablePatch::Set(limit) = change.credit_limit {
            settings.credit_limit = limit;
        }
        settings.validate(places)?;
        sqlx::query("UPDATE credit_card_settings SET credit_limit=$2 WHERE account_id=$1")
            .bind(account)
            .bind(&settings.credit_limit)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        let result = read_settings(&mut tx, owner, account).await?;
        tx.commit().await.map_err(storage)?;
        Ok(result)
    }

    async fn credit_preview(
        &self,
        owner: i64,
        input: CreditPreviewInput,
    ) -> Result<CreditPreview, CardError> {
        if input.account_id <= 0
            || input.currency_id <= 0
            || input.transaction_id.is_some_and(|id| id <= 0)
        {
            return Err(CardError::InvalidInput);
        }
        let mut tx = self.pool.begin().await.map_err(storage)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        let settings = read_settings(&mut tx, owner, input.account_id).await?;
        let row: Option<(String,i16,bool,BigDecimal)>=sqlx::query_as("SELECT c.code,c.decimal_places,
            (a.status='active' AND p.status='active' AND p.is_self AND ac.status='active'),
            COALESCE((SELECT SUM(CASE WHEN ft.type IN ('income','transfer_in') OR
                (ft.type='adjustment' AND ft.adjustment_direction='increase') THEN ft.amount ELSE -ft.amount END)
                FROM financial_transaction ft WHERE ft.account_id=a.id AND ft.currency_id=c.id AND ft.deleted_at IS NULL),0)
            FROM account a JOIN person p ON p.id=a.person_id JOIN account_currency ac ON ac.account_id=a.id
            JOIN currency c ON c.id=ac.currency_id
            WHERE a.id=$2 AND p.user_id=$1 AND ac.currency_id=$3 AND a.deleted_at IS NULL AND p.deleted_at IS NULL AND ac.deleted_at IS NULL")
            .bind(owner).bind(input.account_id).bind(input.currency_id).fetch_optional(&mut *tx).await.map_err(storage)?;
        let (currency_code, places, writable, balance) = row.ok_or(CardError::NotFound)?;
        if !writable {
            return Err(CardError::LifecycleConflict);
        }
        spendsense_app::transaction::validate_amount(&input.amount, places)
            .map_err(|_| CardError::InvalidInput)?;
        let old_amount = if let Some(id) = input.transaction_id {
            let (amount,planned,billed):(BigDecimal,bool,bool)=sqlx::query_as("SELECT ft.amount,EXISTS(SELECT 1 FROM installment_plan p WHERE p.purchase_transaction_id=ft.id),EXISTS(SELECT 1 FROM credit_card_statement_item bi WHERE bi.transaction_id=ft.id) FROM financial_transaction ft WHERE ft.id=$1 AND ft.account_id=$2 AND ft.currency_id=$3 AND ft.type='expense' AND NOT ft.is_opening_balance AND ft.deleted_at IS NULL")
                .bind(id).bind(input.account_id).bind(input.currency_id).fetch_optional(&mut *tx).await.map_err(storage)?
                .ok_or(CardError::NotFound)?;
            if planned {
                return Err(CardError::ImmutablePurchase);
            }
            if billed {
                return Err(CardError::BilledPurchaseImmutable);
            }
            amount
        } else {
            BigDecimal::from(0)
        };
        let projected = &balance + old_amount - &input.amount;
        let credit_impact = credit_impact(settings.credit_limit.as_ref(), &balance, &projected);
        tx.commit().await.map_err(storage)?;
        Ok(CreditPreview {
            account_id: input.account_id,
            currency_id: input.currency_id,
            currency_code,
            credit_impact,
        })
    }
}

type PlanRow = (
    i64,
    i64,
    i64,
    i64,
    String,
    BigDecimal,
    String,
    i16,
    chrono::NaiveDate,
    bool,
);
const PLAN_FIELDS: &str = "ip.id,ft.id,ft.account_id,ft.currency_id,c.code,ft.amount,ft.description,ip.installment_count,ip.first_billing_date,billing.fully_billed";
const PLAN_SCOPE:&str="FROM installment_plan ip JOIN financial_transaction ft ON ft.id=ip.purchase_transaction_id
    JOIN account a ON a.id=ft.account_id JOIN person p ON p.id=a.person_id JOIN currency c ON c.id=ft.currency_id
    JOIN LATERAL (SELECT NOT EXISTS(SELECT 1 FROM installment i WHERE i.installment_plan_id=ip.id AND NOT EXISTS(
        SELECT 1 FROM credit_card_statement_item bi JOIN credit_card_statement bs ON bs.id=bi.statement_id AND bs.status='closed' WHERE bi.installment_id=i.id)) AS fully_billed) billing ON true
    WHERE p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL AND ft.deleted_at IS NULL";
fn decode_plan_row(r: PlanRow) -> Result<PlanListItem, CardError> {
    Ok(PlanListItem {
        summary: PlanSummary {
            id: r.0,
            installment_count: r.7.try_into().map_err(|_| CardError::Storage)?,
            first_billing_date: r.8,
        },
        purchase_transaction_id: r.1,
        account_id: r.2,
        currency_id: r.3,
        currency_code: r.4,
        purchase_amount: r.5,
        description: r.6,
        status: if r.9 {
            PlanStatus::FullyBilled
        } else {
            PlanStatus::Active
        },
    })
}

#[derive(sqlx::FromRow)]
struct StatementRow {
    id: i64,
    account_id: i64,
    currency_id: i64,
    currency_code: String,
    period_start: chrono::NaiveDate,
    period_end_exclusive: chrono::NaiveDate,
    closing_date: chrono::NaiveDate,
    due_date: chrono::NaiveDate,
    billing_timezone: String,
    status: String,
    version: i64,
    closed_at: Option<chrono::DateTime<chrono::Utc>>,
    statement_total: BigDecimal,
    allocated_payments: BigDecimal,
    item_count: i64,
    local_today: chrono::NaiveDate,
    account_status: String,
    person_status: String,
    person_is_self: bool,
    calculated_at: chrono::DateTime<chrono::Utc>,
}
impl StatementRow {
    fn model(self) -> Result<Statement, CardError> {
        let status = StatementStatus::parse(&self.status).map_err(|_| CardError::Storage)?;
        let period = BillingPeriod {
            period_start: self.period_start,
            period_end_exclusive: self.period_end_exclusive,
            closing_date: self.closing_date,
            due_date: self.due_date,
        };
        let remaining_payment = (status == StatementStatus::Closed)
            .then(|| (&self.statement_total - &self.allocated_payments).max(0.into()));
        let payment_status = remaining_payment.as_ref().map(|r| {
            if r == &BigDecimal::from(0) {
                "paid".into()
            } else if self.allocated_payments > 0 {
                "partially_paid".into()
            } else {
                "unpaid".into()
            }
        });
        let is_overdue = remaining_payment
            .as_ref()
            .is_some_and(|r| period.is_overdue(self.local_today, r));
        let close_reason = if status == StatementStatus::Closed {
            Some("statement_closed")
        } else if self.account_status == "closed" {
            Some("card_closed")
        } else if self.local_today < period.period_end_exclusive {
            Some("period_not_ended")
        } else {
            None
        };
        let payment_reason = if self.account_status == "closed" {
            Some("card_closed")
        } else if self.account_status != "active" {
            Some("card_inactive")
        } else if self.person_status != "active" || !self.person_is_self {
            Some("self_person_required")
        } else if status != StatementStatus::Closed {
            Some("statement_not_closed")
        } else if remaining_payment
            .as_ref()
            .is_none_or(|v| v <= &BigDecimal::from(0))
        {
            Some("statement_paid")
        } else {
            None
        };
        let capabilities = StatementCapabilities {
            close: ActionCapability::from_reason(close_reason),
            record_payment: ActionCapability::from_reason(payment_reason),
            allocate_payment: ActionCapability::from_reason(payment_reason),
        };
        Ok(Statement {
            capabilities,
            id: self.id,
            account_id: self.account_id,
            currency_id: self.currency_id,
            currency_code: self.currency_code,
            can_close: status == StatementStatus::Draft
                && self.account_status != "closed"
                && self.local_today >= period.period_end_exclusive,
            period,
            billing_timezone: self.billing_timezone,
            status,
            version: self.version,
            closed_at: self.closed_at,
            statement_total: self.statement_total,
            allocated_payments: self.allocated_payments,
            remaining_payment,
            payment_status,
            is_overdue,
            item_count: self.item_count,
            calculated_at: self.calculated_at,
        })
    }
}
const STATEMENT_FIELDS:&str="s.*,c.code AS currency_code,a.status AS account_status,p.status AS person_status,p.is_self AS person_is_self,
    (clock_timestamp() AT TIME ZONE s.billing_timezone)::date AS local_today,clock_timestamp() AS calculated_at,
    COALESCE((SELECT SUM(amount) FROM statement_payment_allocation WHERE statement_id=s.id),0) AS allocated_payments,
    CASE WHEN s.status='closed' THEN COALESCE((SELECT SUM(billed_amount) FROM credit_card_statement_item WHERE statement_id=s.id),0)
        ELSE COALESCE((SELECT SUM(billed_amount) FROM card_statement_sources(s.id)),0) END AS statement_total,
    CASE WHEN s.status='closed' THEN (SELECT count(*) FROM credit_card_statement_item WHERE statement_id=s.id)
        ELSE (SELECT count(*) FROM card_statement_sources(s.id)) END AS item_count";
const STATEMENT_SCOPE:&str="FROM credit_card_statement s JOIN account a ON a.id=s.account_id JOIN person p ON p.id=a.person_id
    JOIN currency c ON c.id=s.currency_id WHERE p.user_id=$1 AND a.deleted_at IS NULL AND p.deleted_at IS NULL";
pub(crate) async fn read_statement(
    tx: &mut Transaction<'_, Pg>,
    owner: i64,
    id: i64,
) -> Result<Statement, CardError> {
    let row: Option<StatementRow> = sqlx::query_as(&format!(
        "SELECT {STATEMENT_FIELDS} {STATEMENT_SCOPE} AND s.id=$2"
    ))
    .bind(owner)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    row.ok_or(CardError::NotFound)?.model()
}
#[derive(sqlx::FromRow)]
struct StatementItemRow {
    id: Option<i64>,
    statement_id: i64,
    purchase_transaction_id: i64,
    installment_id: Option<i64>,
    plan_id: Option<i64>,
    billed_amount: BigDecimal,
    purchase_amount: BigDecimal,
    description: String,
    installment_number: Option<i16>,
    installment_count: Option<i16>,
    scheduled_billing_date: Option<chrono::NaiveDate>,
}
impl StatementItemRow {
    fn model(self) -> Result<StatementItem, CardError> {
        Ok(StatementItem {
            id: self.id,
            statement_id: self.statement_id,
            purchase_transaction_id: self.purchase_transaction_id,
            installment_id: self.installment_id,
            installment_plan_id: self.plan_id,
            billed_amount: self.billed_amount,
            purchase_amount: self.purchase_amount,
            description: self.description,
            installment_number: self
                .installment_number
                .map(u16::try_from)
                .transpose()
                .map_err(|_| CardError::Storage)?,
            installment_count: self
                .installment_count
                .map(u16::try_from)
                .transpose()
                .map_err(|_| CardError::Storage)?,
            scheduled_billing_date: self.scheduled_billing_date,
        })
    }
}

fn payment_error(e: spendsense_app::transaction::TransactionError) -> CardError {
    use spendsense_app::transaction::TransactionError as E;
    match e {
        E::Card(e) => e,
        E::Storage => CardError::Storage,
        E::NotFound => CardError::NotFound,
        E::InvalidInput | E::InvalidCategory => CardError::InvalidInput,
        E::IdempotencyConflict => CardError::IdempotencyConflict,
        _ => CardError::LifecycleConflict,
    }
}
fn payment_page(limit: i64, offset: i64) -> Result<(), CardError> {
    if !(1..=100).contains(&limit) || offset < 0 {
        Err(CardError::InvalidInput)
    } else {
        Ok(())
    }
}
fn payment_input(key: &str, id: i64, amount: &BigDecimal) -> Result<(), CardError> {
    spendsense_app::transaction::validate_key(key).map_err(payment_error)?;
    spendsense_app::transaction::validate_amount(amount, 4).map_err(payment_error)?;
    if id <= 0 {
        return Err(CardError::InvalidInput);
    }
    Ok(())
}
async fn lock_payment_statement(tx: &mut Transaction<'_, Pg>, id: i64) -> Result<(), CardError> {
    sqlx::query("SELECT id FROM credit_card_statement WHERE id=$1 FOR UPDATE")
        .bind(id)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(())
}
pub(crate) async fn card_balance(
    tx: &mut Transaction<'_, Pg>,
    account: i64,
    currency: i64,
) -> Result<BigDecimal, CardError> {
    sqlx::query_scalar("SELECT COALESCE(SUM(CASE WHEN type='transfer_in' THEN amount ELSE -amount END),0) FROM financial_transaction WHERE account_id=$1 AND currency_id=$2 AND deleted_at IS NULL")
        .bind(account).bind(currency).fetch_one(&mut **tx).await.map_err(storage)
}
// Stable primitive snapshot values preserve the original result independently of later payments/limits.
type PaymentSnapshot = (
    i64,
    i64,
    i64,
    String,
    String,
    String,
    String,
    String,
    String,
    Option<String>,
    String,
    String,
);
fn payment_snapshot(r: &PaymentResult) -> PaymentSnapshot {
    (
        r.allocation.id,
        r.allocation.statement_id,
        r.allocation.transfer_id,
        r.allocation.amount.normalized().to_plain_string(),
        r.allocation.created_at.to_rfc3339(),
        r.statement_total.normalized().to_plain_string(),
        r.allocated_payments.normalized().to_plain_string(),
        r.remaining_payment.normalized().to_plain_string(),
        r.payment_status.clone(),
        r.credit_impact
            .credit_limit
            .as_ref()
            .map(|n| n.normalized().to_plain_string()),
        r.credit_impact
            .current_balance
            .normalized()
            .to_plain_string(),
        r.credit_impact
            .projected_balance
            .normalized()
            .to_plain_string(),
    )
}
fn decode_payment(value: serde_json::Value) -> Result<PaymentResult, CardError> {
    let (
        id,
        statement_id,
        transfer_id,
        amount,
        created_at,
        total,
        allocated,
        remaining,
        payment_status,
        limit,
        before,
        after,
    ): PaymentSnapshot = serde_json::from_value(value).map_err(|_| CardError::Storage)?;
    let money = |v: String| v.parse::<BigDecimal>().map_err(|_| CardError::Storage);
    let limit = limit.map(money).transpose()?;
    let before = money(before)?;
    let after = money(after)?;
    Ok(PaymentResult {
        allocation: PaymentAllocation {
            id,
            statement_id,
            transfer_id,
            amount: money(amount)?,
            created_at: chrono::DateTime::parse_from_rfc3339(&created_at)
                .map_err(|_| CardError::Storage)?
                .to_utc(),
        },
        statement_total: money(total)?,
        allocated_payments: money(allocated)?,
        remaining_payment: money(remaining)?,
        payment_status,
        credit_impact: credit_impact(limit.as_ref(), &before, &after),
    })
}
async fn reserve_payment(
    tx: &mut Transaction<'_, Pg>,
    owner: i64,
    operation: &str,
    key: &str,
    request: &serde_json::Value,
) -> Result<Option<PaymentResult>, CardError> {
    let inserted=sqlx::query("INSERT INTO card_operation_receipt(user_id,operation,key,request) VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING")
        .bind(owner).bind(operation).bind(key).bind(request).execute(&mut **tx).await.map_err(storage)?.rows_affected();
    if inserted == 1 {
        return Ok(None);
    }
    let (same,snapshot):(bool,serde_json::Value)=sqlx::query_as("SELECT request=$4,snapshot FROM card_operation_receipt WHERE user_id=$1 AND operation=$2 AND key=$3")
        .bind(owner).bind(operation).bind(key).bind(request).fetch_one(&mut **tx).await.map_err(storage)?;
    if !same {
        return Err(CardError::IdempotencyConflict);
    }
    Ok(Some(decode_payment(snapshot)?))
}
async fn save_payment(
    tx: &mut Transaction<'_, Pg>,
    owner: i64,
    operation: &str,
    key: &str,
    result: &PaymentResult,
) -> Result<(), CardError> {
    let snapshot =
        serde_json::to_value(payment_snapshot(result)).map_err(|_| CardError::Storage)?;
    sqlx::query("UPDATE card_operation_receipt SET allocation_id=$4,snapshot=$5 WHERE user_id=$1 AND operation=$2 AND key=$3")
        .bind(owner).bind(operation).bind(key).bind(result.allocation.id).bind(snapshot).execute(&mut **tx).await.map_err(storage)?;
    Ok(())
}
async fn insert_allocation(
    tx: &mut Transaction<'_, Pg>,
    owner: i64,
    statement: i64,
    transfer: i64,
    amount: &BigDecimal,
    before: &BigDecimal,
) -> Result<PaymentResult, CardError> {
    let (id,created_at):(i64,chrono::DateTime<chrono::Utc>)=sqlx::query_as("INSERT INTO statement_payment_allocation(statement_id,transfer_id,amount) VALUES($1,$2,$3) RETURNING id,created_at")
        .bind(statement).bind(transfer).bind(amount).fetch_one(&mut **tx).await.map_err(storage)?;
    let s = read_statement(tx, owner, statement).await?;
    let limit = read_settings(tx, owner, s.account_id).await?.credit_limit;
    let after = card_balance(tx, s.account_id, s.currency_id).await?;
    Ok(PaymentResult {
        allocation: PaymentAllocation {
            id,
            statement_id: statement,
            transfer_id: transfer,
            amount: amount.clone(),
            created_at,
        },
        statement_total: s.statement_total,
        allocated_payments: s.allocated_payments,
        remaining_payment: s.remaining_payment.ok_or(CardError::Storage)?,
        payment_status: s.payment_status.ok_or(CardError::Storage)?,
        credit_impact: credit_impact(limit.as_ref(), before, &after),
    })
}

#[derive(sqlx::FromRow)]
struct ReportContext {
    currency_id: i64,
    currency_code: String,
    credit_limit: Option<BigDecimal>,
    account_status: String,
    person_status: String,
    person_is_self: bool,
    local_today: chrono::NaiveDate,
    calculated_at: chrono::DateTime<chrono::Utc>,
}
impl ReportContext {
    fn write_reason(&self) -> Option<&str> {
        if self.account_status == "closed" {
            Some("card_closed")
        } else if self.account_status != "active" {
            Some("card_inactive")
        } else if self.person_status != "active" || !self.person_is_self {
            Some("self_person_required")
        } else {
            None
        }
    }
}
async fn report_context(
    tx: &mut Transaction<'_, Pg>,
    owner: i64,
    account: i64,
    currency: Option<i64>,
) -> Result<ReportContext, CardError> {
    sqlx::query_as("SELECT ac.currency_id,c.code AS currency_code,cc.credit_limit,a.status AS account_status,p.status AS person_status,p.is_self AS person_is_self,
        (transaction_timestamp() AT TIME ZONE cc.billing_timezone)::date AS local_today,transaction_timestamp() AS calculated_at
        FROM account a JOIN person p ON p.id=a.person_id JOIN credit_card_settings cc ON cc.account_id=a.id
        JOIN account_currency ac ON ac.account_id=a.id AND ac.deleted_at IS NULL JOIN currency c ON c.id=ac.currency_id
        WHERE a.id=$2 AND p.user_id=$1 AND a.deleted_at IS NULL AND p.deleted_at IS NULL AND ($3::bigint IS NULL OR ac.currency_id=$3)")
        .bind(owner).bind(account).bind(currency).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(CardError::NotFound)
}
