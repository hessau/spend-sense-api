use crate::{
    Postgres,
    budget::{change_links, link_new_transaction, lock_links, remove_links},
};
use async_trait::async_trait;
use bigdecimal::BigDecimal;
use chrono::{DateTime, Utc};
use spendsense_app::transaction::*;
use sqlx::{Postgres as Pg, Transaction as Tx};

pub(crate) type Row = (
    i64,
    i64,
    i64,
    String,
    Option<i64>,
    Option<String>,
    BigDecimal,
    DateTime<Utc>,
    String,
    Option<String>,
    bool,
    DateTime<Utc>,
    DateTime<Utc>,
    Option<i64>,
    Option<serde_json::Value>,
);
pub(crate) const FIELDS: &str = "ft.id,ft.account_id,ft.currency_id,ft.type,ft.category_id,ft.adjustment_direction,ft.amount,ft.transaction_date,ft.description,ft.notes,ft.is_opening_balance,ft.created_at,ft.updated_at,ft.transfer_id,(SELECT jsonb_build_array(cp.id,cp.installment_count,cp.first_billing_date) FROM installment_plan cp WHERE cp.purchase_transaction_id=ft.id)";
pub(crate) const OWNED: &str = "FROM financial_transaction ft JOIN account a ON a.id=ft.account_id JOIN person p ON p.id=a.person_id WHERE p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL";
pub(crate) fn decode(r: Row) -> Result<Transaction, TransactionError> {
    Ok(Transaction {
        id: r.0,
        transfer_id: r.13,
        installment_plan: decode_plan(r.14)?,
        credit_impact: None,
        warnings: vec![],
        fields: TransactionDraft {
            account_id: r.1,
            currency_id: r.2,
            kind: TransactionType::parse_stored(&r.3).map_err(|_| TransactionError::Storage)?,
            category_id: r.4,
            adjustment_direction: r
                .5
                .as_deref()
                .map(AdjustmentDirection::parse)
                .transpose()
                .map_err(|_| TransactionError::Storage)?,
            amount: r.6,
            transaction_date: r.7,
            description: r.8,
            notes: r.9,
        },
        is_opening_balance: r.10,
        created_at: r.11,
        updated_at: r.12,
    })
}
pub(crate) fn storage(e: sqlx::Error) -> TransactionError {
    match e.as_database_error().and_then(|e| e.constraint()) {
        Some("card_allocated_transfer_immutable") => {
            TransactionError::Card(spendsense_app::credit_card::CardError::AllocationConflict)
        }
        Some("card_billed_purchase_immutable") => {
            TransactionError::Card(spendsense_app::credit_card::CardError::BilledPurchaseImmutable)
        }
        Some("card_purchase_period") => {
            TransactionError::Card(spendsense_app::credit_card::CardError::ClosedPeriod)
        }
        Some("card_planned_purchase_immutable") => {
            TransactionError::Card(spendsense_app::credit_card::CardError::ImmutablePurchase)
        }
        Some("card_installment_integrity" | "card_movement_type") => TransactionError::InvalidInput,
        Some("transfer_integrity" | "transfer_immutable") => TransactionError::TransferImmutable,
        Some("transfer_rate" | "transfer_shape") => TransactionError::InvalidInput,
        Some("transaction_opening_immutable") => TransactionError::OpeningImmutable,
        Some("transaction_currency_state") => TransactionError::CurrencyInactive,
        Some("transaction_category_unavailable") => TransactionError::InvalidCategory,
        Some(
            "transaction_precision" | "transaction_category_shape" | "transaction_direction_shape",
        ) => TransactionError::InvalidInput,
        Some("transaction_account_state") => TransactionError::AccountInactive,
        _ => TransactionError::Storage,
    }
}
pub(crate) async fn lock_accounts(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    ids: &[i64],
) -> Result<(), TransactionError> {
    let mut ids = ids.to_vec();
    ids.sort_unstable();
    ids.dedup();
    for id in ids {
        let state:Option<String>=sqlx::query_scalar("SELECT a.status FROM account a JOIN person p ON p.id=a.person_id WHERE a.id=$2 AND p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL FOR UPDATE OF a")
            .bind(owner).bind(id).fetch_optional(&mut **tx).await.map_err(storage)?;
        match state.as_deref() {
            None => return Err(TransactionError::NotFound),
            Some("closed") => return Err(TransactionError::AccountClosed),
            Some("active") => {}
            _ => return Err(TransactionError::AccountInactive),
        }
        let active:Option<i64>=sqlx::query_scalar("SELECT p.id FROM person p JOIN account a ON a.person_id=p.id WHERE a.id=$1 AND p.is_self AND p.status='active' AND p.deleted_at IS NULL FOR SHARE OF p")
            .bind(id).fetch_optional(&mut **tx).await.map_err(storage)?;
        active.ok_or(TransactionError::SelfPersonRequired)?;
    }
    Ok(())
}
pub(crate) async fn position(
    tx: &mut Tx<'_, Pg>,
    v: &TransactionDraft,
) -> Result<(), TransactionError> {
    let places:Option<i16>=sqlx::query_scalar("SELECT c.decimal_places FROM account_currency ac JOIN currency c ON c.id=ac.currency_id WHERE ac.account_id=$1 AND ac.currency_id=$2 AND ac.status='active' AND ac.deleted_at IS NULL FOR SHARE OF c")
        .bind(v.account_id).bind(v.currency_id).fetch_optional(&mut **tx).await.map_err(storage)?;
    validate_amount(&v.amount, places.ok_or(TransactionError::CurrencyInactive)?)
}
/// Whether the user can put something of this kind in a category. It must be active, unless it
/// was already chosen before.
pub(crate) async fn can_use_category(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    id: i64,
    kind: &str,
    already_chosen: bool,
) -> sqlx::Result<bool> {
    let row:Option<(String,String)>=sqlx::query_as("SELECT type,status FROM category WHERE id=$1 AND deleted_at IS NULL AND (is_system OR user_id=$2) FOR SHARE")
        .bind(id).bind(owner).fetch_optional(&mut **tx).await?;
    Ok(row
        .is_some_and(|(own_kind, state)| own_kind == kind && (already_chosen || state == "active")))
}
async fn category(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    v: &TransactionDraft,
    old: Option<&TransactionDraft>,
) -> Result<(), TransactionError> {
    if let Some(id) = v.category_id {
        let retained = old.is_some_and(|o| o.category_id == v.category_id && o.kind == v.kind);
        if !can_use_category(tx, owner, id, v.kind.as_str(), retained)
            .await
            .map_err(storage)?
        {
            return Err(TransactionError::InvalidCategory);
        }
    }
    Ok(())
}
// All nullable inputs are explicit JSON null; normalized money/time compare semantically.
const REQUEST: &str = "jsonb_build_object('account_id',$3::bigint,'currency_id',$4::bigint,'type',$5::text,'category_id',$6::bigint,'adjustment_direction',$7::text,'amount',$8::text,'transaction_date',$9::text,'description',$10::text,'notes',$11::text) || CASE WHEN $12::jsonb IS NULL THEN '{}'::jsonb ELSE jsonb_build_object('installment_plan',$12::jsonb) END || CASE WHEN $13::bigint IS NULL THEN '{}'::jsonb ELSE jsonb_build_object('budget_item_id',$13::bigint) END || CASE WHEN $14 THEN jsonb_build_object('final_payment',true) ELSE '{}'::jsonb END";
async fn reserve(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    key: &str,
    v: &TransactionDraft,
    plan: Option<&spendsense_app::credit_card::PlanInput>,
    budget_item: Option<i64>,
    final_payment: bool,
) -> Result<Option<Transaction>, TransactionError> {
    let plan_json=plan.map(|p|serde_json::json!({"installment_count":p.installment_count,
        "first_billing_date":p.first_billing_date,"expected_settings_version":p.expected_settings_version}));
    let amount = v.amount.normalized().to_plain_string();
    let date = v.transaction_date.to_rfc3339();
    let inserted=sqlx::query(&format!("INSERT INTO transaction_create_receipt(user_id,key,request) VALUES($1,$2,{REQUEST}) ON CONFLICT(user_id,key) DO NOTHING"))
        .bind(owner).bind(key).bind(v.account_id).bind(v.currency_id).bind(v.kind.as_str()).bind(v.category_id).bind(v.adjustment_direction.map(AdjustmentDirection::as_str)).bind(&amount).bind(&date).bind(&v.description).bind(&v.notes).bind(&plan_json).bind(budget_item).bind(final_payment)
        .execute(&mut **tx).await.map_err(storage)?.rows_affected();
    if inserted == 1 {
        return Ok(None);
    }
    let same: bool = sqlx::query_scalar(&format!(
        "SELECT request={REQUEST} FROM transaction_create_receipt WHERE user_id=$1 AND key=$2"
    ))
    .bind(owner)
    .bind(key)
    .bind(v.account_id)
    .bind(v.currency_id)
    .bind(v.kind.as_str())
    .bind(v.category_id)
    .bind(v.adjustment_direction.map(AdjustmentDirection::as_str))
    .bind(amount)
    .bind(date)
    .bind(&v.description)
    .bind(&v.notes)
    .bind(&plan_json)
    .bind(budget_item)
    .bind(final_payment)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if !same {
        return Err(TransactionError::IdempotencyConflict);
    }
    let r:Row=sqlx::query_as(&format!("SELECT {FIELDS} FROM transaction_create_receipt r CROSS JOIN LATERAL jsonb_populate_record(NULL::financial_transaction,r.snapshot) ft WHERE r.user_id=$1 AND r.key=$2"))
        .bind(owner).bind(key).fetch_one(&mut **tx).await.map_err(storage)?;
    let metadata: serde_json::Value = sqlx::query_scalar(
        "SELECT response_metadata FROM transaction_create_receipt WHERE user_id=$1 AND key=$2",
    )
    .bind(owner)
    .bind(key)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    let mut result = decode(r)?;
    restore_metadata(&mut result, metadata)?;
    Ok(Some(result))
}
#[async_trait]
impl TransactionStore for Postgres {
    async fn list(
        &self,
        owner: i64,
        f: TransactionFilter,
    ) -> Result<TransactionPage, TransactionError> {
        f.validate()?;
        let sort = match f.sort {
            DateSort::Desc => "DESC",
            DateSort::Asc => "ASC",
        };
        let rows:Vec<Row>=sqlx::query_as(&format!("SELECT {FIELDS} {OWNED} AND ft.deleted_at IS NULL
            AND ($2::bigint IS NULL OR ft.account_id=$2) AND ($3::bigint IS NULL OR ft.currency_id=$3)
            AND ($4::bigint IS NULL OR ft.category_id=$4) AND ($5::text IS NULL OR ft.type=$5)
            AND ($6::timestamptz IS NULL OR ft.transaction_date >= $6) AND ($7::timestamptz IS NULL OR ft.transaction_date < $7)
            ORDER BY ft.transaction_date {sort},ft.id {sort} LIMIT $8 OFFSET $9"))
            .bind(owner).bind(f.account_id).bind(f.currency_id).bind(f.category_id).bind(f.kind.map(TransactionType::as_str)).bind(f.from).bind(f.to).bind(f.limit+1).bind(f.offset)
            .fetch_all(&self.pool).await.map_err(storage)?;
        let mut items: Vec<_> = rows.into_iter().map(decode).collect::<Result<_, _>>()?;
        let has_more = items.len() > f.limit as usize;
        items.truncate(f.limit as usize);
        Ok(TransactionPage {
            items,
            limit: f.limit,
            offset: f.offset,
            has_more,
        })
    }
    async fn get(&self, owner: i64, id: i64) -> Result<Option<Transaction>, TransactionError> {
        let r: Option<Row> = sqlx::query_as(&format!(
            "SELECT {FIELDS} {OWNED} AND ft.id=$2 AND ft.deleted_at IS NULL"
        ))
        .bind(owner)
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(storage)?;
        r.map(decode).transpose()
    }
    async fn create(
        &self,
        owner: i64,
        key: &str,
        v: TransactionDraft,
    ) -> Result<Transaction, TransactionError> {
        self.create_with_plan(
            owner,
            key,
            TransactionCreate {
                fields: v,
                installment_plan: None,
                budget_item_id: None,
                final_payment: false,
            },
        )
        .await
    }
    async fn create_with_plan(
        &self,
        owner: i64,
        key: &str,
        command: TransactionCreate,
    ) -> Result<Transaction, TransactionError> {
        validate_key(key)?;
        let v = normalize_draft(command.fields)?;
        let plan = command.installment_plan;
        if plan.is_some() && v.kind != TransactionType::Expense {
            return Err(TransactionError::InvalidInput);
        }
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let item = command.budget_item_id;
        let is_final = command.final_payment;
        if is_final && item.is_none() {
            return Err(TransactionError::InvalidInput);
        }
        if let Some(replay) =
            reserve(&mut tx, owner, key, &v, plan.as_ref(), item, is_final).await?
        {
            tx.commit().await.map_err(storage)?;
            return Ok(replay);
        }
        // Without an item there is no link to protect.
        if item.is_some() {
            lock_links(&mut tx, owner).await?;
        }
        lock_accounts(&mut tx, owner, &[v.account_id]).await?;
        position(&mut tx, &v).await?;
        category(&mut tx, owner, &v, None).await?;
        let is_card: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM credit_card_settings WHERE account_id=$1)",
        )
        .bind(v.account_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if plan.is_some() && !is_card {
            return Err(TransactionError::InvalidInput);
        }
        let mut schedule = Vec::new();
        let mut impact = None;
        if is_card {
            if v.kind != TransactionType::Expense {
                return Err(TransactionError::InvalidInput);
            }
            let settings = crate::credit_card::read_settings(&mut tx, owner, v.account_id)
                .await
                .map_err(TransactionError::Card)?;
            let (balance,places,local_date,tracked_start):(BigDecimal,i16,chrono::NaiveDate,chrono::NaiveDate)=sqlx::query_as(
                "SELECT COALESCE((SELECT SUM(CASE WHEN ft.type IN ('income','transfer_in') OR
                    (ft.type='adjustment' AND ft.adjustment_direction='increase') THEN ft.amount ELSE -ft.amount END)
                    FROM financial_transaction ft WHERE ft.account_id=cc.account_id AND ft.currency_id=$2 AND ft.deleted_at IS NULL),0),
                    c.decimal_places,($3::timestamptz AT TIME ZONE cc.billing_timezone)::date,
                    (SELECT min(s.period_start) FROM credit_card_statement s WHERE s.account_id=cc.account_id)
                FROM credit_card_settings cc JOIN currency c ON c.id=$2 WHERE cc.account_id=$1")
                .bind(v.account_id).bind(v.currency_id).bind(v.transaction_date).fetch_one(&mut *tx).await.map_err(storage)?;
            if local_date < tracked_start {
                return Err(TransactionError::Card(
                    spendsense_app::credit_card::CardError::ClosedPeriod,
                ));
            }
            if let Some(input) = &plan {
                let period = spendsense_app::credit_card::BillingPeriod::containing(
                    local_date,
                    settings.closing_day,
                    &settings.due_rule,
                )
                .map_err(|e| TransactionError::Card(e.into()))?;
                schedule = spendsense_app::credit_card::build_schedule(
                    &v.amount, places, input, &settings, local_date, &period,
                )
                .map_err(TransactionError::Card)?;
            }
            impact = Some(spendsense_app::credit_card::credit_impact(
                settings.credit_limit.as_ref(),
                &balance,
                &(&balance - &v.amount),
            ));
        }
        let r:Row=sqlx::query_as(&format!("INSERT INTO financial_transaction AS ft(account_id,currency_id,type,category_id,adjustment_direction,amount,transaction_date,description,notes) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9) RETURNING {FIELDS}"))
            .bind(v.account_id).bind(v.currency_id).bind(v.kind.as_str()).bind(v.category_id).bind(v.adjustment_direction.map(AdjustmentDirection::as_str)).bind(&v.amount).bind(v.transaction_date).bind(&v.description).bind(&v.notes)
            .fetch_one(&mut *tx).await.map_err(storage)?;
        let mut result = decode(r)?;
        if let Some(input) = &plan {
            let first = schedule
                .first()
                .ok_or(TransactionError::InvalidInput)?
                .scheduled_billing_date;
            let id:i64=sqlx::query_scalar("INSERT INTO installment_plan(purchase_transaction_id,installment_count,first_billing_date) VALUES($1,$2,$3) RETURNING id")
                .bind(result.id).bind(i16::try_from(input.installment_count).map_err(|_|TransactionError::InvalidInput)?)
                .bind(first).fetch_one(&mut *tx).await.map_err(storage)?;
            for row in schedule {
                sqlx::query("INSERT INTO installment(installment_plan_id,installment_number,principal_amount,scheduled_billing_date) VALUES($1,$2,$3,$4)")
                    .bind(id).bind(i16::try_from(row.installment_number).map_err(|_|TransactionError::InvalidInput)?)
                    .bind(row.principal_amount).bind(row.scheduled_billing_date).execute(&mut *tx).await.map_err(storage)?;
            }
            result.installment_plan = Some(spendsense_app::credit_card::PlanSummary {
                id,
                installment_count: input.installment_count,
                first_billing_date: first,
            });
        }
        if let Some(item) = item {
            link_new_transaction(&mut tx, owner, &result, item, is_final).await?;
        }
        result.credit_impact = impact;
        if result.credit_impact.as_ref().is_some_and(|v| v.warns()) {
            result
                .warnings
                .push(spendsense_app::credit_card::CardWarning::CreditLimitExceeded);
        }
        sqlx::query("UPDATE transaction_create_receipt r SET transaction_id=ft.id,snapshot=to_jsonb(ft),response_metadata=$4 FROM financial_transaction ft WHERE r.user_id=$1 AND r.key=$2 AND ft.id=$3")
            .bind(owner).bind(key).bind(result.id).bind(response_metadata(&result)).execute(&mut *tx).await.map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(result)
    }

    async fn update(
        &self,
        owner: i64,
        id: i64,
        p: TransactionPatch,
    ) -> Result<Transaction, TransactionError> {
        p.validate()?;
        for _ in 0..3 {
            let mut tx = self.pool.begin().await.map_err(storage)?;
            lock_links(&mut tx, owner).await?;
            let discovered: Option<i64> = sqlx::query_scalar(&format!(
                "SELECT ft.account_id {OWNED} AND ft.id=$2 AND ft.deleted_at IS NULL"
            ))
            .bind(owner)
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?;
            let source = discovered.ok_or(TransactionError::NotFound)?;
            lock_accounts(&mut tx, owner, &[source, p.account_id.unwrap_or(source)]).await?;
            let r: Option<Row> = sqlx::query_as(&format!(
                "SELECT {FIELDS} {OWNED} AND ft.id=$2 AND ft.deleted_at IS NULL FOR UPDATE OF ft"
            ))
            .bind(owner)
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?;
            let current = decode(r.ok_or(TransactionError::NotFound)?)?;
            if current.fields.account_id != source {
                tx.rollback().await.map_err(storage)?;
                continue;
            }
            if matches!(
                current.fields.kind,
                TransactionType::TransferIn | TransactionType::TransferOut
            ) {
                return Err(TransactionError::TransferImmutable);
            }
            if current.is_opening_balance {
                return Err(TransactionError::OpeningImmutable);
            }
            let next = p.clone().apply_to(current.fields.clone())?;
            if current.installment_plan.is_some() {
                let mut allowed = current.fields.clone();
                allowed.description = next.description.clone();
                allowed.notes = next.notes.clone();
                if next != allowed {
                    return Err(TransactionError::Card(
                        spendsense_app::credit_card::CardError::ImmutablePurchase,
                    ));
                }
            }
            position(&mut tx, &current.fields).await?;
            position(&mut tx, &next).await?;
            category(&mut tx, owner, &next, Some(&current.fields)).await?;
            if next == current.fields {
                tx.commit().await.map_err(storage)?;
                return Ok(current);
            }
            change_links(&mut tx, owner, id, &next).await?;
            let impact = expense_impact(&mut tx, &next, Some(&current.fields)).await?;
            let r:Row=sqlx::query_as(&format!("UPDATE financial_transaction ft SET account_id=$2,currency_id=$3,type=$4,category_id=$5,adjustment_direction=$6,amount=$7,transaction_date=$8,description=$9,notes=$10,updated_at=now() WHERE ft.id=$1 RETURNING {FIELDS}"))
                .bind(id).bind(next.account_id).bind(next.currency_id).bind(next.kind.as_str()).bind(next.category_id).bind(next.adjustment_direction.map(AdjustmentDirection::as_str)).bind(next.amount).bind(next.transaction_date).bind(next.description).bind(next.notes)
                .fetch_one(&mut *tx).await.map_err(storage)?;
            let mut result = decode(r)?;
            set_impact(&mut result, impact);
            tx.commit().await.map_err(storage)?;
            return Ok(result);
        }
        Err(TransactionError::ConcurrentChange)
    }
    async fn delete(&self, owner: i64, id: i64) -> Result<(), TransactionError> {
        for _ in 0..3 {
            let mut tx = self.pool.begin().await.map_err(storage)?;
            lock_links(&mut tx, owner).await?;
            let discovery: Option<(i64, bool)> = sqlx::query_as(&format!(
                "SELECT ft.account_id,ft.deleted_at IS NOT NULL {OWNED} AND ft.id=$2"
            ))
            .bind(owner)
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?;
            let (source, deleted) = discovery.ok_or(TransactionError::NotFound)?;
            if deleted {
                tx.commit().await.map_err(storage)?;
                return Ok(());
            }
            // Lock parents even if no longer active, then recheck tombstone before lifecycle.
            let found:Option<i64>=sqlx::query_scalar("SELECT a.id FROM account a JOIN person p ON p.id=a.person_id WHERE a.id=$2 AND p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL FOR UPDATE OF a")
                .bind(owner).bind(source).fetch_optional(&mut *tx).await.map_err(storage)?;
            found.ok_or(TransactionError::NotFound)?;
            let r:Option<(i64,bool)>=sqlx::query_as(&format!("SELECT ft.account_id,ft.deleted_at IS NOT NULL {OWNED} AND ft.id=$2 FOR UPDATE OF ft"))
                .bind(owner).bind(id).fetch_optional(&mut *tx).await.map_err(storage)?;
            let (actual, deleted) = r.ok_or(TransactionError::NotFound)?;
            if actual != source {
                tx.rollback().await.map_err(storage)?;
                continue;
            }
            if deleted {
                tx.commit().await.map_err(storage)?;
                return Ok(());
            }
            lock_accounts(&mut tx, owner, &[source]).await?;
            let row: Row = sqlx::query_as(&format!(
                "SELECT {FIELDS} FROM financial_transaction ft WHERE ft.id=$1"
            ))
            .bind(id)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
            let current = decode(row)?;
            if matches!(
                current.fields.kind,
                TransactionType::TransferIn | TransactionType::TransferOut
            ) {
                return Err(TransactionError::TransferImmutable);
            }
            if current.is_opening_balance {
                return Err(TransactionError::OpeningImmutable);
            }
            if current.installment_plan.is_some() {
                return Err(TransactionError::Card(
                    spendsense_app::credit_card::CardError::ImmutablePurchase,
                ));
            }
            position(&mut tx, &current.fields).await?;
            sqlx::query(
                "UPDATE financial_transaction SET deleted_at=now(),updated_at=now() WHERE id=$1",
            )
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
            remove_links(&mut tx, id).await?;
            tx.commit().await.map_err(storage)?;
            return Ok(());
        }
        Err(TransactionError::ConcurrentChange)
    }
}

pub(crate) fn decode_plan(
    value: Option<serde_json::Value>,
) -> Result<Option<spendsense_app::credit_card::PlanSummary>, TransactionError> {
    value
        .map(|v| {
            let (id, installment_count, first_billing_date): (i64, u16, chrono::NaiveDate) =
                serde_json::from_value(v).map_err(|_| TransactionError::Storage)?;
            Ok(spendsense_app::credit_card::PlanSummary {
                id,
                installment_count,
                first_billing_date,
            })
        })
        .transpose()
}
fn response_metadata(v: &Transaction) -> serde_json::Value {
    let plan = v
        .installment_plan
        .as_ref()
        .map(|p| (p.id, p.installment_count, p.first_billing_date));
    let impact = v.credit_impact.as_ref().map(|c| {
        (
            c.credit_limit
                .as_ref()
                .map(|v| v.normalized().to_plain_string()),
            c.current_balance.normalized().to_plain_string(),
            c.projected_balance.normalized().to_plain_string(),
            c.available_credit
                .as_ref()
                .map(|v| v.normalized().to_plain_string()),
            c.projected_available_credit
                .as_ref()
                .map(|v| v.normalized().to_plain_string()),
            c.projected_over_limit_amount
                .as_ref()
                .map(|v| v.normalized().to_plain_string()),
        )
    });
    serde_json::json!({"installment_plan":plan,"credit_impact":impact,"warnings":v.warnings.iter().map(|w|w.as_str()).collect::<Vec<_>>()})
}
fn restore_metadata(
    v: &mut Transaction,
    metadata: serde_json::Value,
) -> Result<(), TransactionError> {
    v.installment_plan = decode_plan(
        metadata
            .get("installment_plan")
            .filter(|x| !x.is_null())
            .cloned(),
    )?;
    type Snapshot = (
        Option<String>,
        String,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
    );
    let parse = |value: String| {
        value
            .parse::<BigDecimal>()
            .map_err(|_| TransactionError::Storage)
    };
    v.credit_impact = metadata
        .get("credit_impact")
        .filter(|x| !x.is_null())
        .map(|x| {
            let (limit, current, projected, available, projected_available, excess): Snapshot =
                serde_json::from_value(x.clone()).map_err(|_| TransactionError::Storage)?;
            Ok::<_, TransactionError>(spendsense_app::credit_card::CreditImpact {
                credit_limit: limit.map(parse).transpose()?,
                current_balance: parse(current)?,
                projected_balance: parse(projected)?,
                available_credit: available.map(parse).transpose()?,
                projected_available_credit: projected_available.map(parse).transpose()?,
                projected_over_limit_amount: excess.map(parse).transpose()?,
            })
        })
        .transpose()?;
    let warnings: Vec<String> = metadata
        .get("warnings")
        .map(|x| serde_json::from_value(x.clone()))
        .transpose()
        .map_err(|_| TransactionError::Storage)?
        .unwrap_or_default();
    v.warnings = warnings
        .into_iter()
        .map(|w| match w.as_str() {
            "credit_limit_exceeded" => {
                Ok(spendsense_app::credit_card::CardWarning::CreditLimitExceeded)
            }
            _ => Err(TransactionError::Storage),
        })
        .collect::<Result<_, _>>()?;
    Ok(())
}

async fn expense_impact(
    tx: &mut Tx<'_, Pg>,
    next: &TransactionDraft,
    previous: Option<&TransactionDraft>,
) -> Result<Option<spendsense_app::credit_card::CreditImpact>, TransactionError> {
    if next.kind != TransactionType::Expense {
        return Ok(None);
    }
    let row:Option<(Option<BigDecimal>,BigDecimal)>=sqlx::query_as("SELECT cc.credit_limit,
        COALESCE((SELECT SUM(CASE WHEN ft.type IN ('income','transfer_in') OR (ft.type='adjustment' AND ft.adjustment_direction='increase') THEN ft.amount ELSE -ft.amount END)
        FROM financial_transaction ft WHERE ft.account_id=cc.account_id AND ft.currency_id=$2 AND ft.deleted_at IS NULL),0)
        FROM credit_card_settings cc WHERE cc.account_id=$1")
        .bind(next.account_id).bind(next.currency_id).fetch_optional(&mut **tx).await.map_err(storage)?;
    Ok(row.map(|(limit, balance)| {
        let old = previous
            .filter(|p| {
                p.account_id == next.account_id
                    && p.currency_id == next.currency_id
                    && p.kind == TransactionType::Expense
            })
            .map(|p| p.amount.clone())
            .unwrap_or_else(|| BigDecimal::from(0));
        let projected = &balance + old - &next.amount;
        spendsense_app::credit_card::credit_impact(limit.as_ref(), &balance, &projected)
    }))
}
fn set_impact(v: &mut Transaction, impact: Option<spendsense_app::credit_card::CreditImpact>) {
    v.credit_impact = impact;
    v.warnings = if v.credit_impact.as_ref().is_some_and(|v| v.warns()) {
        vec![spendsense_app::credit_card::CardWarning::CreditLimitExceeded]
    } else {
        vec![]
    };
}
