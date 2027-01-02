use crate::Postgres;
use async_trait::async_trait;
use bigdecimal::{BigDecimal, Zero};
use chrono::Utc;
use spendsense_app::account::{
    Account, AccountChange, AccountCreateOptions, AccountCurrency, AccountError, AccountFilter,
    AccountStatus, AccountStore, AliasPatch, CurrencyChange, CurrencySetup, validate_money,
};
use sqlx::{Postgres as Pg, Transaction};

type Row = (
    i64,
    i64,
    String,
    Option<String>,
    i64,
    String,
    String,
    String,
    Vec<i64>,
    Vec<String>,
    Vec<String>,
    Vec<i16>,
    Vec<String>,
    Vec<bool>,
    Vec<BigDecimal>,
    Option<serde_json::Value>,
);
const SELECT: &str =
    "SELECT a.id,a.person_id,a.name,a.alias,a.account_type_id,t.name,t.category,a.status,
    COALESCE(pos.ids,'{}'),COALESCE(pos.codes,'{}'),COALESCE(pos.names,'{}'),
    COALESCE(pos.places,'{}'),COALESCE(pos.statuses,'{}'),COALESCE(pos.primaries,'{}'),COALESCE(pos.balances,'{}'),
    CASE WHEN cc.account_id IS NULL THEN NULL WHEN cc.due_date_rule='days_after_close' THEN jsonb_build_array(cc.credit_limit::text,cc.closing_day,cc.due_days_after_close,cc.billing_timezone,cc.version)
    ELSE jsonb_build_object('credit_limit',cc.credit_limit::text,'closing_day',cc.closing_day,'due_day_of_month',cc.due_day_of_month,'due_month_offset',cc.due_month_offset,'billing_timezone',cc.billing_timezone,'version',cc.version) END
 FROM account a JOIN person p ON p.id=a.person_id JOIN account_type t ON t.id=a.account_type_id
 LEFT JOIN credit_card_settings cc ON cc.account_id=a.id
 LEFT JOIN LATERAL (
    SELECT array_agg(x.currency_id ORDER BY x.currency_id) ids,
        array_agg(x.code::text ORDER BY x.currency_id) codes,
        array_agg(x.name::text ORDER BY x.currency_id) names,
        array_agg(x.decimal_places ORDER BY x.currency_id) places,
        array_agg(x.status::text ORDER BY x.currency_id) statuses,
        array_agg(x.is_primary ORDER BY x.currency_id) primaries,
        array_agg(x.balance ORDER BY x.currency_id) balances
    FROM (SELECT ac.currency_id,c.code,c.name,c.decimal_places,ac.status,ac.is_primary,
        COALESCE((SELECT SUM(CASE WHEN ft.type IN ('income','transfer_in') THEN ft.amount WHEN ft.type IN ('expense','transfer_out') THEN -ft.amount WHEN ft.type='adjustment' AND ft.adjustment_direction='increase' THEN ft.amount WHEN ft.type='adjustment' AND ft.adjustment_direction='decrease' THEN -ft.amount END)
            FROM financial_transaction ft WHERE ft.account_id=ac.account_id AND ft.currency_id=ac.currency_id
            AND ft.deleted_at IS NULL),0) balance
        FROM account_currency ac JOIN currency c ON c.id=ac.currency_id
        WHERE ac.account_id=a.id AND ac.deleted_at IS NULL) x
 ) pos ON true
 WHERE p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL";
fn storage(e: sqlx::Error) -> AccountError {
    match e.as_database_error().and_then(|e| e.constraint()) {
        Some("card_configuration" | "card_currency_precision" | "card_timezone") => {
            AccountError::CardConfiguration
        }
        Some(
            "card_single_currency" | "card_calendar_immutable" | "card_account_type_immutable",
        ) => AccountError::CardImmutable,
        Some("card_settings_immutable") => AccountError::Closed,
        Some("card_obligations") => AccountError::CardObligations,
        _ => AccountError::Storage,
    }
}
fn decode(r: Row) -> Result<Account, AccountError> {
    let currencies =
        r.8.into_iter()
            .enumerate()
            .map(|(i, currency_id)| AccountCurrency {
                currency_id,
                code: r.9[i].clone(),
                name: r.10[i].clone(),
                decimal_places: r.11[i],
                status: r.12[i].clone(),
                is_primary: r.13[i],
                balance: r.14[i].clone(),
            })
            .collect();
    Ok(Account {
        credit_card_settings: r.15.map(decode_settings_snapshot).transpose()?,
        currencies,
        id: r.0,
        person_id: r.1,
        name: r.2,
        alias: r.3,
        account_type_id: r.4,
        account_type_name: r.5,
        category: r.6,
        status: AccountStatus::parse(&r.7).map_err(|_| AccountError::Storage)?,
    })
}
async fn check_type(tx: &mut Transaction<'_, Pg>, id: i64) -> Result<String, AccountError> {
    sqlx::query_scalar::<_, String>(
        "SELECT category FROM account_type WHERE id=$1 AND deleted_at IS NULL
        AND category IN ('transactional','savings','credit') FOR SHARE",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?
    .ok_or(AccountError::InvalidType)
}
async fn read_tx(
    tx: &mut Transaction<'_, Pg>,
    user: i64,
    id: i64,
) -> Result<Account, AccountError> {
    let r: Row = sqlx::query_as(&format!("{SELECT} AND a.id=$2"))
        .bind(user)
        .bind(id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    decode(r)
}
#[async_trait]
impl AccountStore for Postgres {
    async fn list(&self, user: i64, f: AccountFilter) -> Result<Vec<Account>, AccountError> {
        let rows: Vec<Row> = sqlx::query_as(&format!(
            "{SELECT}
            AND ($2::text IS NULL OR t.category=$2)
            AND ($3::bigint IS NULL OR a.account_type_id=$3)
            AND ($4::text IS NULL OR a.status=$4)
            AND ($5::bigint IS NULL OR EXISTS (SELECT 1 FROM account_currency ac WHERE ac.account_id=a.id
                AND ac.currency_id=$5 AND ac.status='active' AND ac.deleted_at IS NULL)) ORDER BY lower(a.name),a.id"
        ))
        .bind(user)
        .bind(f.category)
        .bind(f.account_type_id)
        .bind(f.status.map(AccountStatus::as_str))
        .bind(f.currency_id)
        .fetch_all(&self.pool)
        .await
        .map_err(storage)?;
        rows.into_iter().map(decode).collect()
    }
    async fn get(&self, user: i64, id: i64) -> Result<Option<Account>, AccountError> {
        let row: Option<Row> = sqlx::query_as(&format!("{SELECT} AND a.id=$2"))
            .bind(user)
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(storage)?;
        row.map(decode).transpose()
    }
    async fn create(
        &self,
        user: i64,
        name: &str,
        alias: Option<&str>,
        type_id: i64,
        currencies: &[CurrencySetup],
    ) -> Result<Account, AccountError> {
        self.create_configured(
            user,
            name,
            alias,
            type_id,
            currencies,
            AccountCreateOptions::default(),
        )
        .await
    }
    async fn create_configured(
        &self,
        user: i64,
        name: &str,
        alias: Option<&str>,
        type_id: i64,
        currencies: &[CurrencySetup],
        options: AccountCreateOptions,
    ) -> Result<Account, AccountError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        if let Some(key) = options.key.as_deref() {
            spendsense_app::transaction::validate_key(key)
                .map_err(|_| AccountError::InvalidInput)?;
            let mut positions: Vec<_> = currencies
                .iter()
                .map(|c| {
                    (
                        c.currency_id,
                        c.is_primary,
                        c.opening_balance.normalized().to_plain_string(),
                        c.opening_balance_at.map(|v| v.to_rfc3339()),
                    )
                })
                .collect();
            positions.sort_by_key(|c| c.0);
            let request = serde_json::json!({"name":name,"alias":alias,"account_type_id":type_id,
                "currencies":positions,"card_settings":options.card_settings.as_ref().map(settings_snapshot)});
            let inserted = sqlx::query("INSERT INTO account_create_receipt(user_id,key,request) VALUES($1,$2,$3) ON CONFLICT DO NOTHING")
                .bind(user).bind(key).bind(&request).execute(&mut *tx).await.map_err(storage)?.rows_affected();
            if inserted == 0 {
                let (saved_request,snapshot): (serde_json::Value,serde_json::Value) = sqlx::query_as(
                    "SELECT request,snapshot FROM account_create_receipt WHERE user_id=$1 AND key=$2")
                    .bind(user).bind(key).fetch_one(&mut *tx).await.map_err(storage)?;
                if saved_request != request {
                    return Err(AccountError::IdempotencyConflict);
                }
                let result = decode_account_snapshot(snapshot)?;
                tx.commit().await.map_err(storage)?;
                return Ok(result);
            }
        }
        let person: i64 = sqlx::query_scalar(
            "SELECT id FROM person WHERE user_id=$1 AND is_self
            AND status='active' AND deleted_at IS NULL FOR SHARE",
        )
        .bind(user)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?
        .ok_or(AccountError::SelfPersonRequired)?;
        let category = check_type(&mut tx, type_id).await?;
        if (category == "credit") != options.card_settings.is_some() {
            return Err(AccountError::CardConfiguration);
        }
        if let Some(settings) = &options.card_settings {
            // Completed receipts above replay historical selections without revalidation.
            if !spendsense_app::reference_data::is_available_timezone(&settings.billing_timezone) {
                return Err(AccountError::BillingTimezoneUnavailable);
            }
            if options.key.is_none()
                || settings.version != 1
                || currencies.len() != 1
                || !currencies[0].opening_balance.is_zero()
            {
                return Err(AccountError::CardConfiguration);
            }
            let places: i16 = sqlx::query_scalar(
                "SELECT decimal_places FROM currency WHERE id=$1 AND deleted_at IS NULL FOR SHARE",
            )
            .bind(currencies[0].currency_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?
            .ok_or(AccountError::InvalidCurrency)?;
            settings
                .validate(places)
                .map_err(|_| AccountError::CardConfiguration)?;
        }
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO account(name,alias,account_type_id,person_id)
            VALUES($1,$2,$3,$4) RETURNING id",
        )
        .bind(name)
        .bind(alias)
        .bind(type_id)
        .bind(person)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        let now = Utc::now();
        for currency in currencies {
            insert_currency(&mut tx, id, currency, now).await?;
        }
        if let Some(settings) = &options.card_settings {
            let (rule, days, day, month) = match settings.due_rule {
                spendsense_app::credit_card::DueRule::DaysAfterClose { days } => {
                    ("days_after_close", Some(days as i16), None, None)
                }
                spendsense_app::credit_card::DueRule::DayOfMonth { day, month_offset } => (
                    "day_of_month",
                    None,
                    Some(day as i16),
                    Some(month_offset as i16),
                ),
            };
            sqlx::query("INSERT INTO credit_card_settings(account_id,credit_limit,closing_day,due_days_after_close,billing_timezone,due_date_rule,due_day_of_month,due_month_offset) VALUES($1,$2,$3,$4,$5,$6,$7,$8)")
                .bind(id).bind(&settings.credit_limit).bind(i16::from(settings.closing_day))
                .bind(days).bind(&settings.billing_timezone).bind(rule).bind(day).bind(month)
                .execute(&mut *tx).await.map_err(storage)?;
            // The settings were validated above, so a failure here is not the user's mistake.
            crate::open_first_statement(&mut tx, user, id)
                .await
                .map_err(|_| AccountError::Storage)?;
        }
        let account = read_tx(&mut tx, user, id).await?;
        if let Some(key) = options.key.as_deref() {
            sqlx::query("UPDATE account_create_receipt SET account_id=$3,snapshot=$4 WHERE user_id=$1 AND key=$2")
                .bind(user).bind(key).bind(id).bind(account_snapshot(&account)?)
                .execute(&mut *tx).await.map_err(storage)?;
        }
        tx.commit().await.map_err(storage)?;
        Ok(account)
    }
    async fn change(
        &self,
        user: i64,
        id: i64,
        change: AccountChange,
    ) -> Result<Account, AccountError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        sqlx::query_scalar::<_, i64>("SELECT a.id FROM account a JOIN person p ON p.id=a.person_id
            WHERE a.id=$2 AND p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL FOR UPDATE OF a")
            .bind(user).bind(id).fetch_optional(&mut *tx).await.map_err(storage)?.ok_or(AccountError::NotFound)?;
        let current = read_tx(&mut tx, user, id).await?;
        if current.status == AccountStatus::Closed {
            match change {
                AccountChange::SetStatus(AccountStatus::Closed) => {
                    tx.commit().await.map_err(storage)?;
                    return Ok(current);
                }
                _ => return Err(AccountError::Closed),
            }
        }
        if let AccountChange::Currency(change) = change {
            if current.category == "credit" && matches!(change, CurrencyChange::Add(_)) {
                return Err(AccountError::CardImmutable);
            }
            // An opening balance is a transaction, and an inactive account takes no new ones.
            if let CurrencyChange::Add(added) = &change
                && current.status != AccountStatus::Active
                && !added.opening_balance.is_zero()
            {
                return Err(AccountError::Inactive);
            }
            change_currency(&mut tx, &current, change).await?;
            let result = read_tx(&mut tx, user, id).await?;
            tx.commit().await.map_err(storage)?;
            return Ok(result);
        }
        let (name, alias, type_id, status) = match change {
            AccountChange::Update {
                name,
                alias,
                account_type_id,
            } => {
                let alias = match alias {
                    AliasPatch::Keep => current.alias.clone(),
                    AliasPatch::Set(v) => v,
                };
                (
                    name.unwrap_or_else(|| current.name.clone()),
                    alias,
                    account_type_id.unwrap_or(current.account_type_id),
                    current.status,
                )
            }
            AccountChange::Currency(_) => unreachable!(),
            AccountChange::SetStatus(status) => (
                current.name.clone(),
                current.alias.clone(),
                current.account_type_id,
                status,
            ),
        };
        if type_id != current.account_type_id {
            let next_category = check_type(&mut tx, type_id).await?;
            if current.category == "credit" || next_category == "credit" {
                return Err(AccountError::CardImmutable);
            }
        }
        if current.category == "credit"
            && status == AccountStatus::Closed
            && current.currencies.iter().any(|c| !c.balance.is_zero())
        {
            return Err(AccountError::NonzeroBalance);
        }
        if current.category == "credit" && status == AccountStatus::Closed {
            let remaining: bool = sqlx::query_scalar("SELECT card_has_obligations($1)")
                .bind(id)
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
            if remaining {
                return Err(AccountError::CardObligations);
            }
        }
        sqlx::query(
            "UPDATE account SET name=$2,alias=$3,account_type_id=$4,status=$5,
            updated_at=CASE WHEN name IS DISTINCT FROM $2 OR alias IS DISTINCT FROM $3
            OR account_type_id IS DISTINCT FROM $4 OR status IS DISTINCT FROM $5
            THEN now() ELSE updated_at END WHERE id=$1",
        )
        .bind(id)
        .bind(name)
        .bind(alias)
        .bind(type_id)
        .bind(status.as_str())
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        let account = read_tx(&mut tx, user, id).await?;
        tx.commit().await.map_err(storage)?;
        Ok(account)
    }
}

async fn available_currency(tx: &mut Transaction<'_, Pg>, id: i64) -> Result<i16, AccountError> {
    sqlx::query_scalar(
        "SELECT decimal_places FROM currency WHERE id=$1 AND deleted_at IS NULL FOR SHARE",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?
    .ok_or(AccountError::InvalidCurrency)
}
async fn insert_currency(
    tx: &mut Transaction<'_, Pg>,
    id: i64,
    value: &CurrencySetup,
    now: chrono::DateTime<Utc>,
) -> Result<(), AccountError> {
    let places = available_currency(tx, value.currency_id).await?;
    validate_money(&value.opening_balance, places)?;
    sqlx::query("INSERT INTO account_currency(account_id,currency_id,is_primary) VALUES($1,$2,$3)")
        .bind(id)
        .bind(value.currency_id)
        .bind(value.is_primary)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    if !value.opening_balance.is_zero() {
        sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,adjustment_direction,amount,transaction_date,description,is_opening_balance)
            VALUES($1,$2,'adjustment',$3,$4,$5,'Opening balance',true)")
            .bind(id).bind(value.currency_id)
            .bind(if value.opening_balance > BigDecimal::zero() { "increase" } else { "decrease" })
            .bind(value.opening_balance.abs()).bind(value.opening_balance_at.unwrap_or(now))
            .execute(&mut **tx).await.map_err(storage)?;
    }
    Ok(())
}
async fn change_currency(
    tx: &mut Transaction<'_, Pg>,
    account: &Account,
    change: CurrencyChange,
) -> Result<(), AccountError> {
    let id = match &change {
        CurrencyChange::Add(v) => v.currency_id,
        CurrencyChange::Reactivate(id)
        | CurrencyChange::MakePrimary(id)
        | CurrencyChange::Deactivate(id) => *id,
    };
    let current = account.currencies.iter().find(|v| v.currency_id == id);
    if let CurrencyChange::Add(value) = change {
        if current.is_some() {
            return Err(AccountError::CurrencyExists);
        }
        insert_currency(tx, account.id, &value, Utc::now()).await?;
    } else {
        let current = current.ok_or(AccountError::NotFound)?;
        match change {
            CurrencyChange::Reactivate(_) => {
                if current.status == "active" {
                    return Ok(());
                }
                available_currency(tx, id).await?;
                sqlx::query("UPDATE account_currency SET status='active',updated_at=now() WHERE account_id=$1 AND currency_id=$2")
                    .bind(account.id).bind(id).execute(&mut **tx).await.map_err(storage)?;
            }
            CurrencyChange::MakePrimary(_) => {
                if current.is_primary {
                    return Ok(());
                }
                if current.status != "active" {
                    return Err(AccountError::CurrencyInactive);
                }
                // Clear first to satisfy the immediate partial unique index.
                sqlx::query("UPDATE account_currency SET is_primary=false,updated_at=now() WHERE account_id=$1 AND is_primary")
                    .bind(account.id).execute(&mut **tx).await.map_err(storage)?;
                sqlx::query("UPDATE account_currency SET is_primary=true,updated_at=now() WHERE account_id=$1 AND currency_id=$2")
                    .bind(account.id).bind(id).execute(&mut **tx).await.map_err(storage)?;
            }
            CurrencyChange::Deactivate(_) => {
                if current.status == "inactive" {
                    return Ok(());
                }
                if account
                    .currencies
                    .iter()
                    .filter(|v| v.status == "active")
                    .count()
                    <= 1
                {
                    return Err(AccountError::LastCurrency);
                }
                if current.is_primary {
                    return Err(AccountError::PrimaryCurrency);
                }
                if !current.balance.is_zero() {
                    return Err(AccountError::NonzeroBalance);
                }
                sqlx::query("UPDATE account_currency SET status='inactive',updated_at=now() WHERE account_id=$1 AND currency_id=$2")
                    .bind(account.id).bind(id).execute(&mut **tx).await.map_err(storage)?;
            }
            CurrencyChange::Add(_) => unreachable!(),
        }
    }
    sqlx::query("UPDATE account SET updated_at=now() WHERE id=$1")
        .bind(account.id)
        .execute(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(())
}

// Snapshot tuples use decimal strings, keeping original create results independent of live state.
type SettingsSnapshot = serde_json::Value;
type CurrencySnapshot = (i64, String, String, i16, String, bool, String);
type AccountSnapshot = (
    i64,
    i64,
    String,
    Option<String>,
    i64,
    String,
    String,
    String,
    Vec<CurrencySnapshot>,
    Option<SettingsSnapshot>,
);
fn settings_snapshot(s: &spendsense_app::credit_card::CardSettings) -> SettingsSnapshot {
    let limit = s
        .credit_limit
        .as_ref()
        .map(|v| v.normalized().to_plain_string());
    match s.due_rule {
        spendsense_app::credit_card::DueRule::DaysAfterClose { days } => {
            serde_json::json!([limit, s.closing_day, days, s.billing_timezone, s.version])
        }
        spendsense_app::credit_card::DueRule::DayOfMonth { day, month_offset } => {
            serde_json::json!({
                "credit_limit":limit,"closing_day":s.closing_day,"due_day_of_month":day,
                "due_month_offset":month_offset,"billing_timezone":s.billing_timezone,"version":s.version
            })
        }
    }
}
fn decode_settings_snapshot(
    value: serde_json::Value,
) -> Result<spendsense_app::credit_card::CardSettings, AccountError> {
    enum Snapshot {
        Legacy((Option<String>, u8, u16, String, i64)),
        Fixed((Option<String>, u8, u8, u8, String, i64)),
    }
    let snapshot = if value.is_array() {
        Snapshot::Legacy(serde_json::from_value(value).map_err(|_| AccountError::Storage)?)
    } else {
        let keys = [
            "credit_limit",
            "closing_day",
            "due_day_of_month",
            "due_month_offset",
            "billing_timezone",
            "version",
        ];
        let values = keys
            .iter()
            .map(|key| value.get(key).cloned().ok_or(AccountError::Storage))
            .collect::<Result<Vec<_>, _>>()?;
        Snapshot::Fixed(
            serde_json::from_value(serde_json::Value::Array(values))
                .map_err(|_| AccountError::Storage)?,
        )
    };
    let (limit, closing_day, due_rule, billing_timezone, version) = match snapshot {
        Snapshot::Legacy((limit, closing, days, timezone, version)) => (
            limit,
            closing,
            spendsense_app::credit_card::DueRule::DaysAfterClose { days },
            timezone,
            version,
        ),
        Snapshot::Fixed((limit, closing, day, month_offset, timezone, version)) => (
            limit,
            closing,
            spendsense_app::credit_card::DueRule::DayOfMonth { day, month_offset },
            timezone,
            version,
        ),
    };
    let settings = spendsense_app::credit_card::CardSettings {
        credit_limit: limit
            .map(|v| spendsense_app::account::parse_money(&v).map_err(|_| AccountError::Storage))
            .transpose()?,
        closing_day,
        due_rule,
        billing_timezone,
        version,
    };
    settings.validate(4).map_err(|_| AccountError::Storage)?;
    Ok(settings)
}
fn account_snapshot(a: &Account) -> Result<serde_json::Value, AccountError> {
    let positions: Vec<CurrencySnapshot> = a
        .currencies
        .iter()
        .map(|c| {
            (
                c.currency_id,
                c.code.clone(),
                c.name.clone(),
                c.decimal_places,
                c.status.clone(),
                c.is_primary,
                c.balance.normalized().to_plain_string(),
            )
        })
        .collect();
    serde_json::to_value((
        a.id,
        a.person_id,
        &a.name,
        &a.alias,
        a.account_type_id,
        &a.account_type_name,
        &a.category,
        a.status.as_str(),
        positions,
        a.credit_card_settings.as_ref().map(settings_snapshot),
    ))
    .map_err(|_| AccountError::Storage)
}
fn decode_account_snapshot(value: serde_json::Value) -> Result<Account, AccountError> {
    let (
        id,
        person_id,
        name,
        alias,
        account_type_id,
        account_type_name,
        category,
        status,
        positions,
        settings,
    ): AccountSnapshot = serde_json::from_value(value).map_err(|_| AccountError::Storage)?;
    let currencies = positions
        .into_iter()
        .map(
            |(currency_id, code, name, decimal_places, status, is_primary, balance)| {
                Ok(AccountCurrency {
                    currency_id,
                    code,
                    name,
                    decimal_places,
                    status,
                    is_primary,
                    balance: spendsense_app::account::parse_money(&balance)
                        .map_err(|_| AccountError::Storage)?,
                })
            },
        )
        .collect::<Result<Vec<_>, AccountError>>()?;
    let credit_card_settings = settings.map(decode_settings_snapshot).transpose()?;
    Ok(Account {
        id,
        person_id,
        name,
        alias,
        account_type_id,
        account_type_name,
        category,
        status: AccountStatus::parse(&status).map_err(|_| AccountError::Storage)?,
        currencies,
        credit_card_settings,
    })
}
