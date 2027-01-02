use crate::{
    Postgres,
    transaction::{FIELDS, OWNED, Row, decode, storage},
};
use async_trait::async_trait;
use bigdecimal::BigDecimal;
use spendsense_app::{dashboard::*, transaction::*};
use sqlx::{Postgres as Pg, Transaction as Tx};

/// What each account holds now, in each of its active currencies. Closed and deactivated
/// accounts are included and marked, so money is never listed nowhere.
pub(crate) async fn active_balances(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    account: Option<i64>,
    currency: Option<i64>,
) -> Result<Vec<Balance>, TransactionError> {
    let rows:Vec<(i64,i64,String,BigDecimal,String)>=sqlx::query_as("SELECT a.id,ac.currency_id,c.code,COALESCE(SUM(CASE WHEN ft.type IN ('income','transfer_in') OR (ft.type='adjustment' AND ft.adjustment_direction='increase') THEN ft.amount ELSE -ft.amount END),0),a.status
            FROM account a JOIN person p ON p.id=a.person_id JOIN account_currency ac ON ac.account_id=a.id JOIN currency c ON c.id=ac.currency_id
            LEFT JOIN financial_transaction ft ON ft.account_id=a.id AND ft.currency_id=ac.currency_id AND ft.deleted_at IS NULL
            WHERE p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL AND ac.deleted_at IS NULL
            AND ac.status='active' AND ($2::bigint IS NULL OR a.id=$2) AND ($3::bigint IS NULL OR ac.currency_id=$3)
            GROUP BY a.id,ac.currency_id,c.code,a.status ORDER BY a.id,ac.currency_id")
            .bind(owner).bind(account).bind(currency).fetch_all(&mut **tx).await.map_err(storage)?;
    Ok(rows
        .into_iter()
        .map(|r| Balance {
            account_id: r.0,
            currency_id: r.1,
            currency_code: r.2,
            balance: r.3,
            active: r.4 == "active",
        })
        .collect())
}

#[async_trait]
impl DashboardStore for Postgres {
    async fn dashboard(
        &self,
        owner: i64,
        f: TransactionFilter,
    ) -> Result<DashboardSummary, TransactionError> {
        f.validate()?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        let balances = active_balances(&mut tx, owner, f.account_id, f.currency_id).await?;
        let scope = format!(
            "{OWNED} AND ft.deleted_at IS NULL AND ($2::bigint IS NULL OR ft.account_id=$2) AND ($3::bigint IS NULL OR ft.currency_id=$3) AND ($4::timestamptz IS NULL OR ft.transaction_date >= $4) AND ($5::timestamptz IS NULL OR ft.transaction_date < $5)"
        );
        let totals:Vec<(i64,String,BigDecimal,BigDecimal)>=sqlx::query_as(&format!("SELECT ft.currency_id,c.code,COALESCE(SUM(ft.amount) FILTER(WHERE ft.type='income'),0),COALESCE(SUM(ft.amount) FILTER(WHERE ft.type='expense'),0) {} GROUP BY ft.currency_id,c.code ORDER BY ft.currency_id",scope.replace("JOIN account a", "JOIN currency c ON c.id=ft.currency_id JOIN account a")))
            .bind(owner).bind(f.account_id).bind(f.currency_id).bind(f.from).bind(f.to).fetch_all(&mut *tx).await.map_err(storage)?;
        let categories:Vec<(i64,String,i64,BigDecimal)>=sqlx::query_as(&format!("SELECT ft.category_id,c.name,ft.currency_id,SUM(ft.amount) {} AND ft.type='expense' GROUP BY ft.category_id,c.name,ft.currency_id ORDER BY ft.currency_id,ft.category_id",scope.replace("JOIN account a", "JOIN category c ON c.id=ft.category_id JOIN account a")))
            .bind(owner).bind(f.account_id).bind(f.currency_id).bind(f.from).bind(f.to).fetch_all(&mut *tx).await.map_err(storage)?;
        let recent: Vec<Row> = sqlx::query_as(&format!(
            "SELECT {FIELDS} {scope} ORDER BY ft.transaction_date DESC,ft.id DESC LIMIT 10"
        ))
        .bind(owner)
        .bind(f.account_id)
        .bind(f.currency_id)
        .bind(f.from)
        .bind(f.to)
        .fetch_all(&mut *tx)
        .await
        .map_err(storage)?;
        let result = DashboardSummary {
            balances,
            totals: totals
                .into_iter()
                .map(|r| PeriodTotal {
                    currency_id: r.0,
                    currency_code: r.1,
                    income: r.2,
                    expenses: r.3,
                })
                .collect(),
            spending_by_category: categories
                .into_iter()
                .map(|r| CategoryTotal {
                    category_id: r.0,
                    category_name: r.1,
                    currency_id: r.2,
                    amount: r.3,
                })
                .collect(),
            recent_transactions: recent.into_iter().map(decode).collect::<Result<_, _>>()?,
        };
        tx.commit().await.map_err(storage)?;
        Ok(result)
    }
}
