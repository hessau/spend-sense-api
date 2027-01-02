use crate::transaction::{Transaction, TransactionError, TransactionFilter};
use async_trait::async_trait;
use bigdecimal::BigDecimal;

#[derive(Clone, Debug)]
pub struct Balance {
    pub account_id: i64,
    pub currency_id: i64,
    pub currency_code: String,
    pub balance: BigDecimal,
    /// A closed or deactivated account still holds what it held. Only active money is summed
    /// into the per-currency totals; this says which rows those are.
    pub active: bool,
}
#[derive(Clone, Debug)]
pub struct PeriodTotal {
    pub currency_id: i64,
    pub currency_code: String,
    pub income: BigDecimal,
    pub expenses: BigDecimal,
}
#[derive(Clone, Debug)]
pub struct CategoryTotal {
    pub category_id: i64,
    pub category_name: String,
    pub currency_id: i64,
    pub amount: BigDecimal,
}
pub struct DashboardSummary {
    pub balances: Vec<Balance>,
    pub totals: Vec<PeriodTotal>,
    pub spending_by_category: Vec<CategoryTotal>,
    pub recent_transactions: Vec<Transaction>,
}
#[async_trait]
pub trait DashboardStore: Send + Sync {
    async fn dashboard(
        &self,
        owner: i64,
        filter: TransactionFilter,
    ) -> Result<DashboardSummary, TransactionError>;
}
