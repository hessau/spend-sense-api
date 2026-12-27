use crate::{Postgres, credit_card, dashboard::active_balances};
use async_trait::async_trait;
use bigdecimal::BigDecimal;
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

/// The month's ID and version, if it has started.
async fn saved_month(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    month: BudgetMonth,
) -> Result<Option<(i64, i64)>, BudgetError> {
    sqlx::query_as("SELECT id,version FROM budget_month WHERE user_id=$1 AND month=$2")
        .bind(owner)
        .bind(month.first_day())
        .fetch_optional(&mut **tx)
        .await
        .map_err(storage)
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

/// The user's active accounts that are not credit cards: the ones that have a role.
async fn role_accounts(tx: &mut Tx<'_, Pg>, owner: i64) -> Result<Vec<(i64, String)>, BudgetError> {
    sqlx::query_as(
        "SELECT a.id,a.name FROM account a JOIN person p ON p.id=a.person_id
         JOIN account_type t ON t.id=a.account_type_id
         WHERE p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL
         AND a.status='active' AND t.category<>'credit' ORDER BY a.id",
    )
    .bind(owner)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)
}

async fn accounts(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    roles: &AccountRoles,
) -> Result<Vec<BudgetAccount>, BudgetError> {
    let mut balances: BTreeMap<i64, BTreeMap<i64, BigDecimal>> = BTreeMap::new();
    for row in active_balances(tx, owner, None, None)
        .await
        .map_err(storage)?
    {
        balances
            .entry(row.account_id)
            .or_default()
            .insert(row.currency_id, row.balance);
    }
    let accounts = role_accounts(tx, owner).await?;
    Ok(accounts
        .into_iter()
        .map(|(id, name)| BudgetAccount {
            id,
            name,
            role: roles.get(&id).copied(),
            balances: balances.remove(&id).unwrap_or_default(),
        })
        .collect())
}

/// Every card that is not closed, also an inactive one: its bills must still be paid.
async fn cards(tx: &mut Tx<'_, Pg>, owner: i64) -> Result<Vec<BudgetCard>, BudgetError> {
    let rows: Vec<(i64, String, i64)> = sqlx::query_as(
        "SELECT a.id,a.name,ac.currency_id FROM credit_card_settings cc
         JOIN account a ON a.id=cc.account_id JOIN person p ON p.id=a.person_id
         JOIN account_currency ac ON ac.account_id=a.id AND ac.deleted_at IS NULL
         WHERE p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL
         AND a.status<>'closed' ORDER BY a.id",
    )
    .bind(owner)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    let statements = credit_card::unpaid_statements(tx, owner)
        .await
        .map_err(storage)?;
    let mut cards = Vec::with_capacity(rows.len());
    for (account_id, name, currency_id) in rows {
        let (unassigned_payments, _) =
            credit_card::unassigned_payments(tx, account_id, currency_id)
                .await
                .map_err(storage)?;
        let own = || statements.iter().filter(|s| s.account_id == account_id);
        cards.push(BudgetCard {
            account_id,
            name,
            closing_pending: own().any(|s| s.can_close),
            bills: CardBills {
                currency_id,
                unassigned_payments,
                bills: own()
                    .map(|s| CardBill {
                        due_date: s.period.due_date,
                        amount: s
                            .remaining_payment
                            .as_ref()
                            .unwrap_or(&s.statement_total)
                            .clone(),
                    })
                    .collect(),
            },
        });
    }
    Ok(cards)
}

type ItemRow = (
    i64,
    i64,
    String,
    i64,
    NaiveDate,
    i64,
    String,
    BigDecimal,
    bool,
);

async fn items(tx: &mut Tx<'_, Pg>, month_id: i64) -> Result<Vec<BudgetItem>, BudgetError> {
    let rows: Vec<ItemRow> = sqlx::query_as(
        "SELECT id,version,name,category_id,expected_date,currency_id,kind,amount,included
         FROM budget_item WHERE budget_month_id=$1 AND removed_at IS NULL ORDER BY expected_date,id",
    )
    .bind(month_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    rows.into_iter()
        .map(|r| {
            Ok(BudgetItem {
                id: r.0,
                version: r.1,
                name: r.2,
                category_id: r.3,
                expected_date: r.4,
                planned: PlannedItem {
                    currency_id: r.5,
                    kind: ItemKind::parse(&r.6).ok_or(BudgetError::Storage)?,
                    amount: r.7,
                    included: r.8,
                },
            })
        })
        .collect()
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

    async fn month_budget(
        &self,
        owner: i64,
        month: BudgetMonth,
        now: DateTime<Utc>,
    ) -> Result<MonthBudget, BudgetError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        let settings = settings(&mut tx, owner, now)
            .await?
            .ok_or(BudgetError::SetupRequired)?;
        if month != settings.current_month {
            return Err(BudgetError::MonthNotCurrent);
        }
        let saved = saved_month(&mut tx, owner, month).await?;
        let (roles, items) = match saved {
            Some((id, _)) => (
                saved_roles(&mut tx, owner, month).await?,
                items(&mut tx, id).await?,
            ),
            None => (last_month_roles(&mut tx, owner, month).await?, vec![]),
        };
        let currency_codes: Vec<(i64, String)> = sqlx::query_as("SELECT id,code FROM currency")
            .fetch_all(&mut *tx)
            .await
            .map_err(storage)?;
        Ok(MonthBudget {
            month,
            timezone: settings.timezone,
            version: saved.map(|(_, version)| version),
            accounts: accounts(&mut tx, owner, &roles).await?,
            cards: cards(&mut tx, owner).await?,
            items,
            currency_codes: currency_codes.into_iter().collect(),
        })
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
        let month = match (start, settings) {
            (StartMonth::Setup { .. }, Some(_)) => return Err(BudgetError::AlreadySetUp),
            (StartMonth::Setup { timezone }, None) => {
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
            (StartMonth::Current(_), None) => return Err(BudgetError::SetupRequired),
            (StartMonth::Current(month), Some(s)) if month != s.current_month => {
                return Err(BudgetError::MonthNotCurrent);
            }
            (StartMonth::Current(month), Some(_)) => month,
        };
        if saved_month(&mut tx, owner, month).await?.is_some() {
            return Err(BudgetError::MonthExists);
        }
        let accounts: Vec<i64> = role_accounts(&mut tx, owner)
            .await?
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        let last_month = last_month_roles(&mut tx, owner, month).await?;
        let roles = starting_roles(&accounts, &last_month, &chosen).map_err(|e| match e {
            RoleProblem::UnknownAccount => BudgetError::AccountNotFound,
            RoleProblem::Missing(ids) => BudgetError::RolesRequired(ids),
        })?;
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

    async fn set_account_role(
        &self,
        owner: i64,
        saved: SavedMonth,
        account_id: i64,
        role: AccountRole,
        now: DateTime<Utc>,
    ) -> Result<SavedMonth, BudgetError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        lock_budget(&mut tx, owner).await?;
        let settings = settings(&mut tx, owner, now)
            .await?
            .ok_or(BudgetError::SetupRequired)?;
        if saved.month != settings.current_month {
            return Err(BudgetError::MonthNotCurrent);
        }
        let (id, version) = saved_month(&mut tx, owner, saved.month)
            .await?
            .ok_or(BudgetError::MonthNotStarted)?;
        let accounts = role_accounts(&mut tx, owner).await?;
        if !accounts.iter().any(|(id, _)| *id == account_id) {
            return Err(BudgetError::AccountNotFound);
        }
        if version != saved.version {
            return Err(BudgetError::VersionConflict);
        }
        sqlx::query(
            "INSERT INTO budget_account_role(budget_month_id,account_id,role) VALUES($1,$2,$3)
             ON CONFLICT(budget_month_id,account_id) DO UPDATE SET role=excluded.role",
        )
        .bind(id)
        .bind(account_id)
        .bind(role.as_str())
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        let version: i64 = sqlx::query_scalar(
            "UPDATE budget_month SET version=version+1,updated_at=now() WHERE id=$1 RETURNING version",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(SavedMonth {
            month: saved.month,
            version,
        })
    }
}
