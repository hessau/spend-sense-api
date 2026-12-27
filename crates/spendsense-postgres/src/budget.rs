use crate::Postgres;
use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use serde_json::{Value, json};
use spendsense_app::{budget::*, reference_data::is_available_timezone};
use sqlx::{Postgres as Pg, Transaction as Tx};
use std::collections::BTreeMap;

fn storage<E>(_: E) -> BudgetError {
    BudgetError::Storage
}

async fn current_month(
    tx: &mut Tx<'_, Pg>,
    timezone: &str,
    now: DateTime<Utc>,
) -> Result<BudgetMonth, BudgetError> {
    let today: NaiveDate = sqlx::query_scalar("SELECT ($1::timestamptz AT TIME ZONE $2)::date")
        .bind(now)
        .bind(timezone)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    BudgetMonth::containing(today).ok_or(BudgetError::Storage)
}

async fn settings(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    now: DateTime<Utc>,
) -> Result<Option<BudgetSettings>, BudgetError> {
    let timezone: Option<String> =
        sqlx::query_scalar("SELECT reporting_timezone FROM app_user WHERE id=$1")
            .bind(owner)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
    let Some(timezone) = timezone else {
        return Ok(None);
    };
    let current_month = current_month(tx, &timezone, now).await?;
    Ok(Some(BudgetSettings {
        timezone,
        current_month,
    }))
}

/// Makes one user's budget changes wait for each other. Read everything else after this.
async fn lock_budget(tx: &mut Tx<'_, Pg>, owner: i64) -> Result<(), BudgetError> {
    sqlx::query("SELECT 1 FROM app_user WHERE id=$1 FOR NO KEY UPDATE")
        .bind(owner)
        .execute(&mut **tx)
        .await
        .map(|_| ())
        .map_err(storage)
}

async fn current(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    settings: Option<&BudgetSettings>,
) -> Result<Option<CurrentMonth>, BudgetError> {
    let Some(settings) = settings else {
        return Ok(None);
    };
    let month = settings.current_month;
    let version =
        sqlx::query_scalar("SELECT version FROM budget_month WHERE user_id=$1 AND month=$2")
            .bind(owner)
            .bind(month.first_day())
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
    Ok(Some(CurrentMonth { month, version }))
}

async fn saved_roles(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    month: BudgetMonth,
) -> Result<AccountRoles, BudgetError> {
    let rows: Vec<(i64, String)> = sqlx::query_as(
        "SELECT r.account_id,r.role FROM budget_account_role r
         JOIN budget_month m ON m.id=r.budget_month_id WHERE m.user_id=$1 AND m.month=$2",
    )
    .bind(owner)
    .bind(month.first_day())
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    rows.into_iter()
        .map(|(id, role)| {
            AccountRole::parse(&role)
                .map(|role| (id, role))
                .ok_or(BudgetError::Storage)
        })
        .collect()
}

async fn last_month_roles(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    month: BudgetMonth,
) -> Result<AccountRoles, BudgetError> {
    match month.previous() {
        Some(previous) => saved_roles(tx, owner, previous).await,
        None => Ok(AccountRoles::new()),
    }
}

/// The user's accounts that can have a role: ID and name.
async fn role_accounts(tx: &mut Tx<'_, Pg>, owner: i64) -> Result<Vec<(i64, String)>, BudgetError> {
    let rows: Vec<(i64, String, bool, bool)> = sqlx::query_as(
        "SELECT a.id,a.name,a.status='active',t.category='credit' FROM account a
         JOIN person p ON p.id=a.person_id JOIN account_type t ON t.id=a.account_type_id
         WHERE p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL ORDER BY a.id",
    )
    .bind(owner)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    Ok(rows
        .into_iter()
        .filter(|(_, _, active, card)| can_have_role(*active, *card))
        .map(|(id, name, _, _)| (id, name))
        .collect())
}

async fn role_account_ids(tx: &mut Tx<'_, Pg>, owner: i64) -> Result<Vec<i64>, BudgetError> {
    let accounts = role_accounts(tx, owner).await?;
    Ok(accounts.into_iter().map(|(id, _)| id).collect())
}

/// What a create request asked for. The same key with different content is refused.
fn request_content(start: &StartMonth, chosen: &AccountRoles) -> (&'static str, Value) {
    let roles: BTreeMap<_, _> = chosen.iter().map(|(id, r)| (id, r.as_str())).collect();
    match start {
        StartMonth::Setup { timezone } => (
            "setup",
            json!({"timezone": timezone, "account_roles": roles}),
        ),
        StartMonth::Current(month) => (
            "month",
            json!({"month": month.first_day(), "account_roles": roles}),
        ),
    }
}

async fn replay(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    operation: &str,
    key: &str,
    request: &Value,
) -> Result<Option<SavedMonth>, BudgetError> {
    let row: Option<(Value, Value)> = sqlx::query_as(
        "SELECT request,response FROM budget_create_receipt WHERE user_id=$1 AND operation=$2 AND key=$3",
    )
    .bind(owner)
    .bind(operation)
    .bind(key)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    let Some((first_request, response)) = row else {
        return Ok(None);
    };
    if &first_request != request {
        return Err(BudgetError::IdempotencyConflict);
    }
    let month = response["month"]
        .as_str()
        .and_then(|day| day.parse().ok())
        .and_then(BudgetMonth::containing);
    match (month, response["version"].as_i64()) {
        (Some(month), Some(version)) => Ok(Some(SavedMonth { month, version })),
        _ => Err(BudgetError::Storage),
    }
}

#[async_trait]
impl BudgetStore for Postgres {
    async fn budget_settings(
        &self,
        owner: i64,
        now: DateTime<Utc>,
    ) -> Result<Option<BudgetSettings>, BudgetError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        settings(&mut tx, owner, now).await
    }

    async fn start_month(
        &self,
        owner: i64,
        key: &str,
        start: StartMonth,
        chosen: AccountRoles,
        now: DateTime<Utc>,
    ) -> Result<SavedMonth, BudgetError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        lock_budget(&mut tx, owner).await?;
        let (operation, request) = request_content(&start, &chosen);
        if let Some(first) = replay(&mut tx, owner, operation, key, &request).await? {
            return Ok(first);
        }
        let settings = settings(&mut tx, owner, now).await?;
        let current = current(&mut tx, owner, settings.as_ref()).await?;
        let month = match start {
            StartMonth::Setup { timezone } => {
                allow_setup(current)?;
                if !is_available_timezone(&timezone) {
                    return Err(BudgetError::InvalidInput);
                }
                sqlx::query(
                    "UPDATE app_user SET reporting_timezone=$2,updated_at=now() WHERE id=$1",
                )
                .bind(owner)
                .bind(&timezone)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
                current_month(&mut tx, &timezone, now).await?
            }
            StartMonth::Current(asked) => {
                require_current(current, asked)?.allow_start()?;
                asked
            }
        };
        let accounts = role_account_ids(&mut tx, owner).await?;
        let last_month = last_month_roles(&mut tx, owner, month).await?;
        let roles = starting_roles(&accounts, &last_month, &chosen)?;
        let (id, version): (i64, i64) = sqlx::query_as(
            "INSERT INTO budget_month(user_id,month) VALUES($1,$2) RETURNING id,version",
        )
        .bind(owner)
        .bind(month.first_day())
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        let (ids, names): (Vec<i64>, Vec<&str>) =
            roles.iter().map(|(id, role)| (*id, role.as_str())).unzip();
        sqlx::query(
            "INSERT INTO budget_account_role(budget_month_id,account_id,role)
             SELECT $1,* FROM unnest($2::bigint[],$3::text[])",
        )
        .bind(id)
        .bind(ids)
        .bind(names)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        sqlx::query("INSERT INTO budget_create_receipt(user_id,operation,key,request,response) VALUES($1,$2,$3,$4,$5)")
            .bind(owner)
            .bind(operation)
            .bind(key)
            .bind(request)
            .bind(json!({"month": month.first_day(), "version": version}))
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(SavedMonth { month, version })
    }
}
