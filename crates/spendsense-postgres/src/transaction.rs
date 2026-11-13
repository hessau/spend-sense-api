use crate::Postgres;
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
);
pub(crate) const FIELDS: &str = "ft.id,ft.account_id,ft.currency_id,ft.type,ft.category_id,ft.adjustment_direction,ft.amount,ft.transaction_date,ft.description,ft.notes,ft.is_opening_balance,ft.created_at,ft.updated_at,ft.transfer_id";
pub(crate) const OWNED: &str = "FROM financial_transaction ft JOIN account a ON a.id=ft.account_id JOIN person p ON p.id=a.person_id WHERE p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL";
pub(crate) fn decode(r: Row) -> Result<Transaction, TransactionError> {
    Ok(Transaction {
        id: r.0,
        transfer_id: r.13,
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
async fn category(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    v: &TransactionDraft,
    old: Option<&TransactionDraft>,
) -> Result<(), TransactionError> {
    if let Some(id) = v.category_id {
        let row:Option<(String,String)>=sqlx::query_as("SELECT type,status FROM category WHERE id=$1 AND deleted_at IS NULL AND (is_system OR user_id=$2) FOR SHARE")
            .bind(id).bind(owner).fetch_optional(&mut **tx).await.map_err(storage)?;
        let (kind, state) = row.ok_or(TransactionError::InvalidCategory)?;
        let retained = old.is_some_and(|o| o.category_id == v.category_id && o.kind == v.kind);
        if kind != v.kind.as_str() || (!retained && state != "active") {
            return Err(TransactionError::InvalidCategory);
        }
    }
    Ok(())
}
// All nullable inputs are explicit JSON null; normalized money/time compare semantically.
const REQUEST: &str = "jsonb_build_object('account_id',$3::bigint,'currency_id',$4::bigint,'type',$5::text,'category_id',$6::bigint,'adjustment_direction',$7::text,'amount',$8::text,'transaction_date',$9::text,'description',$10::text,'notes',$11::text)";
async fn reserve(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    key: &str,
    v: &TransactionDraft,
) -> Result<Option<Transaction>, TransactionError> {
    let amount = v.amount.normalized().to_plain_string();
    let date = v.transaction_date.to_rfc3339();
    let inserted=sqlx::query(&format!("INSERT INTO transaction_create_receipt(user_id,key,request) VALUES($1,$2,{REQUEST}) ON CONFLICT(user_id,key) DO NOTHING"))
        .bind(owner).bind(key).bind(v.account_id).bind(v.currency_id).bind(v.kind.as_str()).bind(v.category_id).bind(v.adjustment_direction.map(AdjustmentDirection::as_str)).bind(&amount).bind(&date).bind(&v.description).bind(&v.notes)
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
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    if !same {
        return Err(TransactionError::IdempotencyConflict);
    }
    let r:Row=sqlx::query_as(&format!("SELECT {FIELDS} FROM transaction_create_receipt r CROSS JOIN LATERAL jsonb_populate_record(NULL::financial_transaction,r.snapshot) ft WHERE r.user_id=$1 AND r.key=$2"))
        .bind(owner).bind(key).fetch_one(&mut **tx).await.map_err(storage)?;
    Ok(Some(decode(r)?))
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
        validate_key(key)?;
        let v = normalize_draft(v)?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        if let Some(replay) = reserve(&mut tx, owner, key, &v).await? {
            tx.commit().await.map_err(storage)?;
            return Ok(replay);
        }
        lock_accounts(&mut tx, owner, &[v.account_id]).await?;
        position(&mut tx, &v).await?;
        category(&mut tx, owner, &v, None).await?;
        let r:Row=sqlx::query_as(&format!("INSERT INTO financial_transaction AS ft(account_id,currency_id,type,category_id,adjustment_direction,amount,transaction_date,description,notes) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9) RETURNING {FIELDS}"))
            .bind(v.account_id).bind(v.currency_id).bind(v.kind.as_str()).bind(v.category_id).bind(v.adjustment_direction.map(AdjustmentDirection::as_str)).bind(&v.amount).bind(v.transaction_date).bind(&v.description).bind(&v.notes)
            .fetch_one(&mut *tx).await.map_err(storage)?;
        sqlx::query("UPDATE transaction_create_receipt r SET transaction_id=ft.id,snapshot=to_jsonb(ft) FROM financial_transaction ft WHERE r.user_id=$1 AND r.key=$2 AND ft.id=$3")
            .bind(owner).bind(key).bind(r.0).execute(&mut *tx).await.map_err(storage)?;
        let result = decode(r)?;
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
            position(&mut tx, &current.fields).await?;
            position(&mut tx, &next).await?;
            category(&mut tx, owner, &next, Some(&current.fields)).await?;
            if next == current.fields {
                tx.commit().await.map_err(storage)?;
                return Ok(current);
            }
            let r:Row=sqlx::query_as(&format!("UPDATE financial_transaction ft SET account_id=$2,currency_id=$3,type=$4,category_id=$5,adjustment_direction=$6,amount=$7,transaction_date=$8,description=$9,notes=$10,updated_at=now() WHERE ft.id=$1 RETURNING {FIELDS}"))
                .bind(id).bind(next.account_id).bind(next.currency_id).bind(next.kind.as_str()).bind(next.category_id).bind(next.adjustment_direction.map(AdjustmentDirection::as_str)).bind(next.amount).bind(next.transaction_date).bind(next.description).bind(next.notes)
                .fetch_one(&mut *tx).await.map_err(storage)?;
            let result = decode(r)?;
            tx.commit().await.map_err(storage)?;
            return Ok(result);
        }
        Err(TransactionError::ConcurrentChange)
    }
    async fn delete(&self, owner: i64, id: i64) -> Result<(), TransactionError> {
        for _ in 0..3 {
            let mut tx = self.pool.begin().await.map_err(storage)?;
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
            position(&mut tx, &current.fields).await?;
            sqlx::query(
                "UPDATE financial_transaction SET deleted_at=now(),updated_at=now() WHERE id=$1",
            )
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
            tx.commit().await.map_err(storage)?;
            return Ok(());
        }
        Err(TransactionError::ConcurrentChange)
    }
}
