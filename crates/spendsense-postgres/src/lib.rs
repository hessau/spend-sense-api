mod account;
mod budget;
mod budget_template;
mod category;
mod credit_card;
mod dashboard;
mod transaction;
mod transfer;

use async_trait::async_trait;
pub use credit_card::open_first_statement;
use spendsense_app::{
    DatabaseHealth, HealthError,
    identity::{CompleteFields, Identity, IdentityError, IdentityLookup, IdentityStore, User},
    reference_data::{AccountType, Currency, ReferenceDataError, ReferenceDataStore},
};
use sqlx::{PgPool, Postgres as PgDatabase, Transaction, postgres::PgPoolOptions};
use std::time::Duration;

pub struct Postgres {
    pool: PgPool,
}

impl Postgres {
    pub async fn connect(
        url: &str,
        max_connections: u32,
        timeout: Duration,
    ) -> Result<Self, sqlx::Error> {
        let pool = PgPoolOptions::new()
            .max_connections(max_connections)
            .acquire_timeout(timeout)
            .connect(url)
            .await?;
        Ok(Self::from_pool(pool))
    }

    pub fn from_pool(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn migrate(&self) -> Result<(), sqlx::migrate::MigrateError> {
        sqlx::migrate!("./migrations").run(&self.pool).await
    }
}

#[async_trait]
impl DatabaseHealth for Postgres {
    async fn check(&self) -> Result<(), HealthError> {
        sqlx::query("SELECT 1")
            .execute(&self.pool)
            .await
            .map(|_| ())
            .map_err(|_| HealthError)
    }
}

#[async_trait]
impl ReferenceDataStore for Postgres {
    async fn currencies(&self) -> Result<Vec<Currency>, ReferenceDataError> {
        let rows: Vec<(i64, String, String, i16)> = sqlx::query_as(
            "SELECT id, name, code, decimal_places FROM currency \
             WHERE deleted_at IS NULL ORDER BY code",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|_| ReferenceDataError)?;
        Ok(rows
            .into_iter()
            .map(|(id, name, code, decimal_places)| Currency {
                id,
                name,
                code,
                decimal_places,
            })
            .collect())
    }

    async fn account_types(&self) -> Result<Vec<AccountType>, ReferenceDataError> {
        let rows: Vec<(i64, String, String)> = sqlx::query_as(
            "SELECT id, name, category FROM account_type \
             WHERE deleted_at IS NULL ORDER BY category, name",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|_| ReferenceDataError)?;
        Ok(rows
            .into_iter()
            .map(|(id, name, category)| AccountType { id, name, category })
            .collect())
    }
}

#[async_trait]
impl IdentityStore for Postgres {
    async fn lookup(&self, identity: &Identity) -> Result<IdentityLookup, IdentityError> {
        let row = find_identity(&self.pool, identity).await?;
        Ok(match row {
            None => IdentityLookup::Unknown,
            Some((false, ..)) => IdentityLookup::Inactive,
            Some(row) => IdentityLookup::Active(as_user(row)),
        })
    }

    async fn provision(&self, identity: &Identity, email: &str) -> Result<User, IdentityError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| IdentityError::Storage)?;
        lock_identity(&mut tx, identity).await?;
        if let Some(row) = find_identity(&mut *tx, identity).await? {
            return if row.0 {
                Ok(as_user(row))
            } else {
                Err(IdentityError::Inactive)
            };
        }
        let row: (i64, String, Option<String>, Option<String>, Option<String>) = sqlx::query_as(
            "INSERT INTO app_user (email) VALUES ($1) RETURNING id, email, username, first_name, last_name"
        ).bind(email).fetch_one(&mut *tx).await.map_err(map_identity_insert_error)?;
        sqlx::query("INSERT INTO user_identity (user_id, issuer, subject) VALUES ($1, $2, $3)")
            .bind(row.0)
            .bind(&identity.issuer)
            .bind(&identity.subject)
            .execute(&mut *tx)
            .await
            .map_err(|_| IdentityError::Storage)?;
        tx.commit().await.map_err(|_| IdentityError::Storage)?;
        Ok(User {
            id: row.0,
            email: row.1,
            username: row.2,
            first_name: row.3,
            last_name: row.4,
        })
    }

    async fn complete(
        &self,
        identity: &Identity,
        fields: &CompleteFields,
    ) -> Result<User, IdentityError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| IdentityError::Storage)?;
        lock_identity(&mut tx, identity).await?;
        let row = find_identity(&mut *tx, identity)
            .await?
            .ok_or(IdentityError::Storage)?;
        if !row.0 {
            return Err(IdentityError::Inactive);
        }
        let existing = as_user(row);
        if existing.is_complete() {
            ensure_self_person(&mut tx, &existing).await?;
            tx.commit().await.map_err(|_| IdentityError::Storage)?;
            return Ok(existing);
        }
        let row: (i64, String, Option<String>, Option<String>, Option<String>) = sqlx::query_as(
            "UPDATE app_user SET username = COALESCE(username, $1), \
             first_name = COALESCE(first_name, $2), last_name = COALESCE(last_name, $3), \
             updated_at = now() WHERE id = $4 \
             RETURNING id, email, username, first_name, last_name",
        )
        .bind(&fields.username)
        .bind(&fields.first_name)
        .bind(&fields.last_name)
        .bind(existing.id)
        .fetch_one(&mut *tx)
        .await
        .map_err(map_identity_insert_error)?;
        let completed = User {
            id: row.0,
            email: row.1,
            username: row.2,
            first_name: row.3,
            last_name: row.4,
        };
        ensure_self_person(&mut tx, &completed).await?;
        tx.commit().await.map_err(|_| IdentityError::Storage)?;
        Ok(completed)
    }
}

type IdentityRow = (
    bool,
    i64,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
);

async fn find_identity<'e, E>(
    executor: E,
    identity: &Identity,
) -> Result<Option<IdentityRow>, IdentityError>
where
    E: sqlx::Executor<'e, Database = PgDatabase>,
{
    sqlx::query_as(
        "SELECT i.is_active, u.id, u.email, u.username, u.first_name, u.last_name \
         FROM user_identity i JOIN app_user u ON u.id = i.user_id \
         WHERE i.issuer = $1 AND i.subject = $2",
    )
    .bind(&identity.issuer)
    .bind(&identity.subject)
    .fetch_optional(executor)
    .await
    .map_err(|_| IdentityError::Storage)
}

fn as_user(row: IdentityRow) -> User {
    User {
        id: row.1,
        email: row.2,
        username: row.3,
        first_name: row.4,
        last_name: row.5,
    }
}

async fn lock_identity(
    tx: &mut Transaction<'_, PgDatabase>,
    identity: &Identity,
) -> Result<(), IdentityError> {
    sqlx::query(
        "SELECT pg_advisory_xact_lock(hashtextextended(length($1)::text || ':' || $1 || $2, 0))",
    )
    .bind(&identity.issuer)
    .bind(&identity.subject)
    .execute(&mut **tx)
    .await
    .map_err(|_| IdentityError::Storage)?;
    Ok(())
}

async fn ensure_self_person(
    tx: &mut Transaction<'_, PgDatabase>,
    user: &User,
) -> Result<(), IdentityError> {
    let first_name = user.first_name.as_deref().ok_or(IdentityError::Storage)?;
    let last_name = user.last_name.as_deref().ok_or(IdentityError::Storage)?;
    sqlx::query(
        "INSERT INTO person (user_id, first_name, last_name, is_self) \
         VALUES ($1, $2, $3, true) \
         ON CONFLICT (user_id) WHERE is_self AND deleted_at IS NULL DO NOTHING",
    )
    .bind(user.id)
    .bind(first_name)
    .bind(last_name)
    .execute(&mut **tx)
    .await
    .map_err(|_| IdentityError::Storage)?;
    Ok(())
}

fn map_identity_insert_error(error: sqlx::Error) -> spendsense_app::identity::IdentityError {
    use spendsense_app::identity::IdentityError;
    match error
        .as_database_error()
        .and_then(|error| error.constraint())
    {
        Some("app_user_email_unique") => IdentityError::EmailTaken,
        Some("app_user_username_unique") => IdentityError::UsernameTaken,
        _ => IdentityError::Storage,
    }
}
