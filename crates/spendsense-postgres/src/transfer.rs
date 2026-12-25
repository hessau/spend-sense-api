use crate::{
    Postgres,
    transaction::{lock_accounts, position, storage},
};
use async_trait::async_trait;
use bigdecimal::{BigDecimal, RoundingMode};
use chrono::{DateTime, Utc};
use spendsense_app::{transaction::*, transfer::*};
use sqlx::{Postgres as Pg, Transaction as Tx};

type Row = (
    i64,
    i64,
    i64,
    BigDecimal,
    i64,
    i64,
    BigDecimal,
    BigDecimal,
    DateTime<Utc>,
    Option<String>,
    Option<String>,
    i64,
    i64,
    DateTime<Utc>,
    DateTime<Utc>,
);
const FIELDS: &str = "t.id,t.source_account_id,t.source_currency_id,t.source_amount,t.destination_account_id,t.destination_currency_id,t.destination_amount,t.exchange_rate,t.transfer_date,t.description,t.notes,t.source_transaction_id,t.destination_transaction_id,t.created_at,t.updated_at";
fn decode(r: Row) -> Transfer {
    Transfer {
        id: r.0,
        fields: TransferDraft {
            source_account_id: r.1,
            source_currency_id: r.2,
            source_amount: r.3,
            destination_account_id: r.4,
            destination_currency_id: r.5,
            destination_amount: r.6,
            exchange_rate: r.7,
            transfer_date: r.8,
            description: r.9,
            notes: r.10,
        },
        source_transaction_id: r.11,
        destination_transaction_id: r.12,
        created_at: r.13,
        updated_at: r.14,
    }
}
fn movement(v: &TransferDraft, source: bool) -> TransactionDraft {
    TransactionDraft {
        account_id: if source {
            v.source_account_id
        } else {
            v.destination_account_id
        },
        currency_id: if source {
            v.source_currency_id
        } else {
            v.destination_currency_id
        },
        kind: if source {
            TransactionType::TransferOut
        } else {
            TransactionType::TransferIn
        },
        category_id: None,
        adjustment_direction: None,
        amount: if source {
            v.source_amount.clone()
        } else {
            v.destination_amount.clone()
        },
        transaction_date: v.transfer_date,
        description: v.description.clone().unwrap_or_else(|| "Transfer".into()),
        notes: v.notes.clone(),
    }
}
async fn validate(tx: &mut Tx<'_, Pg>, v: &TransferDraft) -> Result<(), TransactionError> {
    position(tx, &movement(v, true)).await?;
    position(tx, &movement(v, false)).await?;
    let places: i16 = sqlx::query_scalar("SELECT decimal_places FROM currency WHERE id=$1")
        .bind(v.destination_currency_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    if (&v.source_amount * &v.exchange_rate)
        .with_scale_round(i64::from(places), RoundingMode::HalfUp)
        != v.destination_amount
    {
        return Err(TransactionError::InvalidInput);
    }
    Ok(())
}
fn request(v: &TransferDraft) -> String {
    serde_json::json!({"source_account_id":v.source_account_id,"source_currency_id":v.source_currency_id,"source_amount":v.source_amount.normalized().to_plain_string(),"destination_account_id":v.destination_account_id,"destination_currency_id":v.destination_currency_id,"destination_amount":v.destination_amount.normalized().to_plain_string(),"exchange_rate":v.exchange_rate.normalized().to_plain_string(),"transfer_date":v.transfer_date.to_rfc3339(),"description":v.description,"notes":v.notes}).to_string()
}
async fn fetch(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    id: i64,
    lock: bool,
    deleted: bool,
) -> Result<Transfer, TransactionError> {
    let row: Option<Row> = sqlx::query_as(&format!(
        "SELECT {FIELDS} FROM transfer t WHERE t.user_id=$1 AND t.id=$2 {} {}",
        if deleted {
            ""
        } else {
            "AND t.deleted_at IS NULL"
        },
        if lock { "FOR UPDATE" } else { "" }
    ))
    .bind(owner)
    .bind(id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    row.map(decode).ok_or(TransactionError::NotFound)
}
async fn write_movements(
    tx: &mut Tx<'_, Pg>,
    id: i64,
    v: &TransferDraft,
    create: bool,
) -> Result<(i64, i64), TransactionError> {
    let mut ids = Vec::new();
    for source in [true, false] {
        let m = movement(v, source);
        let query = if create {
            "INSERT INTO financial_transaction(account_id,currency_id,type,amount,transaction_date,description,notes,transfer_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8) RETURNING id"
        } else {
            "UPDATE financial_transaction SET account_id=$1,currency_id=$2,type=$3,amount=$4,transaction_date=$5,description=$6,notes=$7,updated_at=now() WHERE transfer_id=$8 AND type=$3 RETURNING id"
        };
        let row: i64 = sqlx::query_scalar(query)
            .bind(m.account_id)
            .bind(m.currency_id)
            .bind(m.kind.as_str())
            .bind(m.amount)
            .bind(m.transaction_date)
            .bind(m.description)
            .bind(m.notes)
            .bind(id)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
        ids.push(row);
    }
    Ok((ids[0], ids[1]))
}
// The caller owns the transaction and must already hold sorted parent account locks.
// No ordinary transfer receipt is reserved here: payment operations have their own scope.
pub(crate) async fn insert_transfer_locked(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    v: &TransferDraft,
) -> Result<Transfer, TransactionError> {
    validate(tx, v).await?;
    let id:i64=sqlx::query_scalar("INSERT INTO transfer(user_id,source_account_id,source_currency_id,source_amount,destination_account_id,destination_currency_id,destination_amount,exchange_rate,transfer_date,description,notes) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11) RETURNING id")
        .bind(owner).bind(v.source_account_id).bind(v.source_currency_id).bind(&v.source_amount).bind(v.destination_account_id).bind(v.destination_currency_id).bind(&v.destination_amount).bind(&v.exchange_rate).bind(v.transfer_date).bind(&v.description).bind(&v.notes).fetch_one(&mut **tx).await.map_err(storage)?;
    let (outbound, inbound) = write_movements(tx, id, v, true).await?;
    sqlx::query(
        "UPDATE transfer SET source_transaction_id=$2,destination_transaction_id=$3 WHERE id=$1",
    )
    .bind(id)
    .bind(outbound)
    .bind(inbound)
    .execute(&mut **tx)
    .await
    .map_err(storage)?;
    fetch(tx, owner, id, false, false).await
}

#[async_trait]
impl TransferStore for Postgres {
    async fn create_transfer(
        &self,
        owner: i64,
        key: &str,
        v: TransferDraft,
    ) -> Result<Transfer, TransactionError> {
        validate_key(key)?;
        let v = v.normalize()?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let req = request(&v);
        let inserted=sqlx::query("INSERT INTO transfer_create_receipt(user_id,key,request) VALUES($1,$2,$3::jsonb) ON CONFLICT DO NOTHING").bind(owner).bind(key).bind(&req).execute(&mut *tx).await.map_err(storage)?.rows_affected();
        if inserted == 0 {
            let same: bool = sqlx::query_scalar(
                "SELECT request=$3::jsonb FROM transfer_create_receipt WHERE user_id=$1 AND key=$2",
            )
            .bind(owner)
            .bind(key)
            .bind(req)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
            if !same {
                return Err(TransactionError::IdempotencyConflict);
            }
            let row:Row=sqlx::query_as(&format!("SELECT {FIELDS} FROM transfer_create_receipt r CROSS JOIN LATERAL jsonb_populate_record(NULL::transfer,r.snapshot) t WHERE r.user_id=$1 AND r.key=$2")).bind(owner).bind(key).fetch_one(&mut *tx).await.map_err(storage)?;
            tx.commit().await.map_err(storage)?;
            return Ok(decode(row));
        }
        lock_accounts(
            &mut tx,
            owner,
            &[v.source_account_id, v.destination_account_id],
        )
        .await?;
        let result = insert_transfer_locked(&mut tx, owner, &v).await?;
        let id = result.id;
        sqlx::query("UPDATE transfer_create_receipt r SET snapshot=to_jsonb(t) FROM transfer t WHERE r.user_id=$1 AND r.key=$2 AND t.id=$3").bind(owner).bind(key).bind(id).execute(&mut *tx).await.map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(result)
    }
    async fn get_transfer(&self, owner: i64, id: i64) -> Result<Transfer, TransactionError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        fetch(&mut tx, owner, id, false, false).await
    }
    async fn update_transfer(
        &self,
        owner: i64,
        id: i64,
        p: TransferPatch,
    ) -> Result<Transfer, TransactionError> {
        // The sorted account locks below already make changes to one transfer wait for each other.
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let current = fetch(&mut tx, owner, id, false, false).await?;
        let v = p.apply(current.fields.clone())?;
        lock_accounts(
            &mut tx,
            owner,
            &[
                current.fields.source_account_id,
                current.fields.destination_account_id,
                v.source_account_id,
                v.destination_account_id,
            ],
        )
        .await?;
        validate(&mut tx, &current.fields).await?;
        validate(&mut tx, &v).await?;
        write_movements(&mut tx, id, &v, false).await?;
        sqlx::query("UPDATE transfer SET source_account_id=$2,source_currency_id=$3,source_amount=$4,destination_account_id=$5,destination_currency_id=$6,destination_amount=$7,exchange_rate=$8,transfer_date=$9,description=$10,notes=$11,updated_at=now() WHERE id=$1")
            .bind(id).bind(v.source_account_id).bind(v.source_currency_id).bind(&v.source_amount).bind(v.destination_account_id).bind(v.destination_currency_id).bind(&v.destination_amount).bind(&v.exchange_rate).bind(v.transfer_date).bind(&v.description).bind(&v.notes).execute(&mut *tx).await.map_err(storage)?;
        let result = fetch(&mut tx, owner, id, false, false).await?;
        tx.commit().await.map_err(storage)?;
        Ok(result)
    }
    async fn delete_transfer(&self, owner: i64, id: i64) -> Result<(), TransactionError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let current = fetch(&mut tx, owner, id, true, true).await?;
        let deleted: bool =
            sqlx::query_scalar("SELECT deleted_at IS NOT NULL FROM transfer WHERE id=$1")
                .bind(id)
                .fetch_one(&mut *tx)
                .await
                .map_err(storage)?;
        if deleted {
            return Ok(());
        }
        lock_accounts(
            &mut tx,
            owner,
            &[
                current.fields.source_account_id,
                current.fields.destination_account_id,
            ],
        )
        .await?;
        validate(&mut tx, &current.fields).await?;
        sqlx::query("UPDATE financial_transaction SET deleted_at=now(),updated_at=now() WHERE transfer_id=$1").bind(id).execute(&mut *tx).await.map_err(storage)?;
        sqlx::query("UPDATE transfer SET deleted_at=now(),updated_at=now() WHERE id=$1")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(())
    }
}
