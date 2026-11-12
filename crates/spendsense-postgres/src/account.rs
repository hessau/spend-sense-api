use crate::Postgres;
use async_trait::async_trait;
use spendsense_app::account::{
    Account, AccountChange, AccountError, AccountFilter, AccountStatus, AccountStore, AliasPatch,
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
);
const SELECT: &str =
    "SELECT a.id,a.person_id,a.name,a.alias,a.account_type_id,t.name,t.category,a.status
 FROM account a JOIN person p ON p.id=a.person_id JOIN account_type t ON t.id=a.account_type_id
 WHERE p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL";
fn storage(_: sqlx::Error) -> AccountError {
    AccountError::Storage
}
fn decode(r: Row) -> Result<Account, AccountError> {
    Ok(Account {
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
async fn check_type(tx: &mut Transaction<'_, Pg>, id: i64) -> Result<(), AccountError> {
    sqlx::query_scalar::<_, i64>(
        "SELECT id FROM account_type WHERE id=$1 AND deleted_at IS NULL
        AND category IN ('transactional','savings') FOR SHARE",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?
    .ok_or(AccountError::InvalidType)?;
    Ok(())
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
            AND ($4::text IS NULL OR a.status=$4) ORDER BY lower(a.name),a.id"
        ))
        .bind(user)
        .bind(f.category)
        .bind(f.account_type_id)
        .bind(f.status.map(AccountStatus::as_str))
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
    ) -> Result<Account, AccountError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let person: i64 = sqlx::query_scalar(
            "SELECT id FROM person WHERE user_id=$1 AND is_self
            AND status='active' AND deleted_at IS NULL FOR SHARE",
        )
        .bind(user)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?
        .ok_or(AccountError::SelfPersonRequired)?;
        check_type(&mut tx, type_id).await?;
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
        let account = read_tx(&mut tx, user, id).await?;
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
        let row: Option<Row> = sqlx::query_as(&format!("{SELECT} AND a.id=$2 FOR UPDATE OF a"))
            .bind(user)
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?;
        let current = decode(row.ok_or(AccountError::NotFound)?)?;
        if current.status == AccountStatus::Closed {
            match change {
                AccountChange::SetStatus(AccountStatus::Closed) => {
                    tx.commit().await.map_err(storage)?;
                    return Ok(current);
                }
                _ => return Err(AccountError::Closed),
            }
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
            AccountChange::SetStatus(status) => (
                current.name.clone(),
                current.alias.clone(),
                current.account_type_id,
                status,
            ),
        };
        if type_id != current.account_type_id {
            check_type(&mut tx, type_id).await?;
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
