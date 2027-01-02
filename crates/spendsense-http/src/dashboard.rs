use crate::{
    AppState,
    auth::AuthenticatedProfile,
    error::{ApiError, DataEnvelope, FieldError, RequestId},
    transaction::{TransactionResponse, date, explain_filter, map_error},
};
use axum::{
    Extension, Json, Router,
    extract::{Query, State, rejection::QueryRejection},
    routing::get,
};
use serde::{Deserialize, Serialize};
use spendsense_app::{
    dashboard::*,
    transaction::{TransactionError, TransactionFilter},
};
use std::{collections::BTreeMap, sync::Arc};
#[derive(Deserialize, utoipa::IntoParams)]
#[serde(deny_unknown_fields)]
pub(crate) struct SummaryQuery {
    account_id: Option<i64>,
    currency_id: Option<i64>,
    from: Option<String>,
    to: Option<String>,
}
impl SummaryQuery {
    fn filter(self) -> Result<TransactionFilter, Vec<FieldError>> {
        let valid = || {
            let f = TransactionFilter {
                account_id: self.account_id,
                currency_id: self.currency_id,
                from: self.from.as_deref().map(date).transpose()?,
                to: self.to.as_deref().map(date).transpose()?,
                ..Default::default()
            };
            f.validate()?;
            Ok::<_, TransactionError>(f)
        };
        valid().map_err(|_| {
            let ids = [
                ("account_id", self.account_id),
                ("currency_id", self.currency_id),
                ("category_id", None),
            ];
            explain_filter(self.from.as_deref(), self.to.as_deref(), ids).done()
        })
    }
}
#[derive(Serialize, utoipa::ToSchema)]
struct AccountBalance {
    account_id: i64,
    currency_id: i64,
    currency_code: String,
    balance: String,
    /// False for a closed or deactivated account. Its money is listed but not summed into
    /// `balances_by_currency`, which stays the money that can still be spent.
    active: bool,
}
#[derive(Serialize, utoipa::ToSchema)]
struct CurrencyBalance {
    currency_id: i64,
    currency_code: String,
    balance: String,
}
#[derive(Serialize, utoipa::ToSchema)]
struct Totals {
    currency_id: i64,
    currency_code: String,
    income: String,
    expenses: String,
}
#[derive(Serialize, utoipa::ToSchema)]
struct Spending {
    category_id: i64,
    category_name: String,
    currency_id: i64,
    amount: String,
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct SummaryResponse {
    timezone: &'static str,
    account_balances: Vec<AccountBalance>,
    balances_by_currency: Vec<CurrencyBalance>,
    period_totals: Vec<Totals>,
    spending_by_category: Vec<Spending>,
    recent_transactions: Vec<TransactionResponse>,
}
impl From<DashboardSummary> for SummaryResponse {
    fn from(v: DashboardSummary) -> Self {
        let mut grouped = BTreeMap::<i64, (String, bigdecimal::BigDecimal)>::new();
        for b in v.balances.iter().filter(|b| b.active) {
            let entry = grouped
                .entry(b.currency_id)
                .or_insert_with(|| (b.currency_code.clone(), 0.into()));
            entry.1 += &b.balance;
        }
        Self {
            timezone: "UTC",
            account_balances: v
                .balances
                .into_iter()
                .map(|b| AccountBalance {
                    account_id: b.account_id,
                    currency_id: b.currency_id,
                    currency_code: b.currency_code,
                    balance: b.balance.normalized().to_plain_string(),
                    active: b.active,
                })
                .collect(),
            balances_by_currency: grouped
                .into_iter()
                .map(|(currency_id, (currency_code, balance))| CurrencyBalance {
                    currency_id,
                    currency_code,
                    balance: balance.normalized().to_plain_string(),
                })
                .collect(),
            period_totals: v
                .totals
                .into_iter()
                .map(|t| Totals {
                    currency_id: t.currency_id,
                    currency_code: t.currency_code,
                    income: t.income.normalized().to_plain_string(),
                    expenses: t.expenses.normalized().to_plain_string(),
                })
                .collect(),
            spending_by_category: v
                .spending_by_category
                .into_iter()
                .map(|t| Spending {
                    category_id: t.category_id,
                    category_name: t.category_name,
                    currency_id: t.currency_id,
                    amount: t.amount.normalized().to_plain_string(),
                })
                .collect(),
            recent_transactions: v.recent_transactions.into_iter().map(Into::into).collect(),
        }
    }
}
pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new().route("/v1/dashboard/summary", get(summary))
}
#[utoipa::path(get,path="/v1/dashboard/summary",tag="Dashboard",security(("bearer_auth"=[])),params(SummaryQuery),responses((status=200,description="Current active account/currency balances, period totals and ten recent transactions. UTC; RFC3339 from inclusive/to exclusive affect period totals, category spending and recent history. Historical inactive/closed accounts included in period data. No cross-currency conversion.",body=DataEnvelope<SummaryResponse>),(status=400,description="Invalid filters",body=crate::error::ErrorEnvelope),(status=401,description="Bearer required",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=500,description="Internal error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn summary(
    State(s): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(p): Extension<AuthenticatedProfile>,
    q: Result<Query<SummaryQuery>, QueryRejection>,
) -> Result<Json<DataEnvelope<SummaryResponse>>, ApiError> {
    let Query(q) = q.map_err(|_| map_error(TransactionError::InvalidInput, id.clone()))?;
    let f = q
        .filter()
        .map_err(|fields| ApiError::validation(id.clone(), fields))?;
    let v = s
        .dashboard
        .as_ref()
        .expect("dashboard service")
        .dashboard(p.user.id, f)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope { data: v.into() }))
}
