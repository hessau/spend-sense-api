use crate::{
    AppState,
    auth::AuthenticatedProfile,
    budget_template::RepeatsResponse,
    error::{ApiError, DataEnvelope, ErrorEnvelope, FieldError, RequestId},
    transaction::{Input, Pagination, key, path_id},
    validation::{ValidateInput, ValidatedJson, first_day_of_month},
};
use axum::{
    Extension, Json, Router,
    extract::{Path, Query, rejection::QueryRejection},
    http::{HeaderMap, StatusCode},
    routing::{delete, get, patch, post},
};
use bigdecimal::BigDecimal;
use chrono::NaiveDate;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use spendsense_app::{account::parse_money, budget::*, reference_data::is_available_timezone};
use std::{collections::BTreeSet, sync::Arc};

pub(crate) type Store = Extension<Arc<dyn BudgetStore>>;
pub(crate) type Reply<T> = Result<Json<DataEnvelope<T>>, ApiError>;
pub(crate) type Created<T> = Result<(StatusCode, Json<DataEnvelope<T>>), ApiError>;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/v1/budget-settings", get(settings).post(set_up))
        .route("/v1/budget-outlook", get(outlook))
        .route("/v1/budget-purchase-preview", post(purchase_preview))
        .route("/v1/budgets", get(past_months).post(start_month))
        .route("/v1/budgets/{month}", get(month_budget))
        .route("/v1/budgets/{month}/results", get(past_month))
        .route(
            "/v1/budgets/{month}/accounts/{accountId}",
            patch(set_account_role),
        )
        .route("/v1/budgets/{month}/items", post(add_item))
        .route(
            "/v1/budget-items/{itemId}",
            patch(change_item).delete(remove_item),
        )
        .route("/v1/budgets/{month}/carry-overs", post(carry_over))
        .route("/v1/budget-items/{itemId}/links", post(add_link))
        .route(
            "/v1/budget-items/{itemId}/linkable-transactions",
            get(linkable_transactions),
        )
        .route("/v1/budget-links/{linkId}", delete(remove_link))
        .route(
            "/v1/transactions/{transactionId}/budget-links",
            get(transaction_links),
        )
        .merge(crate::budget_template::routes())
}

#[derive(Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct RoleChoice {
    account_id: i64,
    #[schema(pattern = "^(available|reserve|excluded)$")]
    role: String,
}

#[derive(Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct SetUpBudgets {
    /// One of the IDs in GET /v1/timezones.
    timezone: String,
    /// One for every active account that is not a credit card.
    account_roles: Vec<RoleChoice>,
}

#[derive(Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct StartBudgetMonth {
    /// The current month, as YYYY-MM.
    #[schema(example = "2027-01")]
    month: String,
    /// Needed for accounts without a role last month. Others keep theirs unless listed here.
    #[serde(default)]
    account_roles: Vec<RoleChoice>,
}

#[derive(Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ChangeAccountRole {
    #[schema(pattern = "^(available|reserve|excluded)$")]
    role: String,
    /// The month's version this change is based on.
    #[schema(minimum = 1)]
    expected_version: i64,
}

#[derive(Clone, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct AddBudgetItem {
    #[serde(rename = "type")]
    #[schema(pattern = "^(income|expense)$")]
    kind: String,
    #[schema(min_length = 1, max_length = 100)]
    name: String,
    /// An active category of the same type.
    category_id: i64,
    currency_id: i64,
    /// Above zero, with no more decimals than the currency has.
    #[schema(example = "123.45")]
    amount: String,
    /// A day in the month, as YYYY-MM-DD.
    #[schema(example = "2027-01-15")]
    expected_date: String,
    /// An item that is not included stays listed but counts in no figure.
    #[serde(default = "included")]
    #[schema(default = true)]
    included: bool,
}

fn included() -> bool {
    true
}

/// Send only what changes.
#[derive(Clone, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ChangeBudgetItem {
    /// The item's version this change is based on.
    #[schema(minimum = 1)]
    expected_version: i64,
    #[serde(default, rename = "type")]
    #[schema(value_type = String, required = false, pattern = "^(income|expense)$")]
    kind: Input<String>,
    #[serde(default)]
    #[schema(value_type = String, required = false, min_length = 1, max_length = 100)]
    name: Input<String>,
    #[serde(default)]
    #[schema(value_type = i64, required = false)]
    category_id: Input<i64>,
    #[serde(default)]
    #[schema(value_type = i64, required = false)]
    currency_id: Input<i64>,
    #[serde(default)]
    #[schema(value_type = String, required = false, example = "123.45")]
    amount: Input<String>,
    #[serde(default)]
    #[schema(value_type = String, required = false, example = "2027-01-15")]
    expected_date: Input<String>,
    #[serde(default)]
    #[schema(value_type = bool, required = false)]
    included: Input<bool>,
    /// Also change what it repeats from, with the fields that this request changes. included is
    /// always for this month only.
    #[serde(default)]
    #[schema(default = false)]
    from_now_on: bool,
}

#[derive(Clone, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct PreviewCard {
    /// An active credit card in the same currency.
    account_id: i64,
    /// From today to 24 months from now, as YYYY-MM-DD.
    #[schema(example = "2027-01-15")]
    purchase_date: String,
}

#[derive(Clone, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct PreviewPurchase {
    currency_id: i64,
    /// The whole price: above zero, with no more decimals than the currency has.
    #[schema(example = "12000")]
    amount: String,
    /// To pay with cash or a debit card: the month of the first payment, as YYYY-MM. The current one
    /// or one of the next 24. Send this or card.
    #[serde(default)]
    #[schema(example = "2027-01")]
    first_month: Option<String>,
    /// To pay with a credit card. Send this or first_month.
    #[serde(default)]
    card: Option<PreviewCard>,
    /// One payment each month, without interest.
    #[schema(minimum = 1, maximum = 24)]
    payments: u16,
}

impl PreviewPurchase {
    fn plan(self) -> Result<PurchasePlan, FieldError> {
        Ok(PurchasePlan {
            currency_id: self.currency_id,
            amount: item_amount(&self.amount)?,
            paid_with: match (self.first_month, self.card) {
                (Some(month), None) => PaidWith::Money(
                    parse_month(&month).ok_or_else(|| field("first_month", "Must be YYYY-MM"))?,
                ),
                (None, Some(card)) => PaidWith::CreditCard {
                    account_id: card.account_id,
                    bought: plain_date("purchase_date", &card.purchase_date)?,
                },
                _ => {
                    return Err(field(
                        "first_month",
                        "Send first_month or card, and not both",
                    ));
                }
            },
            payment_count: self.payments,
        })
    }
}

impl ValidateInput for PreviewPurchase {
    fn validate(&self) -> Vec<FieldError> {
        let payments = (!(1..=Purchase::MAX_PAYMENTS).contains(&self.payments))
            .then(|| field("payments", "Must be from 1 to 24"));
        payments
            .into_iter()
            .chain(self.clone().plan().err())
            .collect()
    }
}

#[derive(Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct CarryOverItem {
    #[schema(minimum = 1)]
    id: i64,
    /// The item's version this change is based on.
    #[schema(minimum = 1)]
    expected_version: i64,
}

#[derive(Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct CarryOver {
    /// At least one, and each only once.
    #[schema(min_items = 1)]
    items: Vec<CarryOverItem>,
}

impl ValidateInput for CarryOver {
    fn validate(&self) -> Vec<FieldError> {
        let ids: BTreeSet<_> = self.items.iter().map(|item| item.id).collect();
        let positive = |item: &CarryOverItem| item.id > 0 && item.expected_version > 0;
        let valid =
            !ids.is_empty() && ids.len() == self.items.len() && self.items.iter().all(positive);
        let message = "Send at least one item, each once, with its id and expected_version";
        (!valid)
            .then(|| field("items", message))
            .into_iter()
            .collect()
    }
}

#[derive(Deserialize, utoipa::IntoParams)]
#[serde(deny_unknown_fields)]
pub(crate) struct RemoveItemQuery {
    /// The item's version the removal is based on.
    #[param(minimum = 1)]
    expected_version: i64,
    /// Also stop what it repeats from.
    #[serde(default)]
    #[param(required = false, default = false)]
    from_now_on: bool,
}

fn scope(from_now_on: bool) -> Scope {
    match from_now_on {
        true => Scope::FromNowOn,
        false => Scope::ThisMonth,
    }
}

#[derive(Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct AddBudgetLink {
    /// Income for planned income or an expense for a planned expense, in the same currency.
    transaction_id: i64,
    /// Above zero, and at most what the transaction's other links leave free.
    #[schema(example = "123.45")]
    amount: String,
    /// Nothing more will be paid or received for the item: it becomes paid, also when this is less
    /// than was left.
    #[serde(default)]
    #[schema(default = false)]
    final_payment: bool,
}

impl ValidateInput for AddBudgetLink {
    fn validate(&self) -> Vec<FieldError> {
        let id = (self.transaction_id <= 0).then(|| field("transaction_id", "Must be positive"));
        id.into_iter()
            .chain(item_amount(&self.amount).err())
            .collect()
    }
}

#[derive(Deserialize, utoipa::IntoParams)]
#[serde(deny_unknown_fields)]
#[into_params(parameter_in = Query)]
pub(crate) struct LinkableQuery {
    #[param(minimum = 1, maximum = 100, example = 50)]
    limit: Option<i64>,
    #[param(minimum = 0, example = 0)]
    offset: Option<i64>,
}

pub(crate) fn field(field: &str, message: impl Into<String>) -> FieldError {
    FieldError {
        field: field.into(),
        message: message.into(),
    }
}

fn roles(choices: &[RoleChoice]) -> Result<AccountRoles, FieldError> {
    let mut roles = AccountRoles::new();
    for choice in choices {
        let role = AccountRole::parse(&choice.role);
        let (true, Some(role)) = (choice.account_id > 0, role) else {
            return Err(field(
                "account_roles",
                "Each needs an account ID and a role: available, reserve or excluded",
            ));
        };
        if roles.insert(choice.account_id, role).is_some() {
            return Err(field("account_roles", "List each account once"));
        }
    }
    Ok(roles)
}

pub(crate) fn parse_month(raw: &str) -> Option<BudgetMonth> {
    BudgetMonth::containing(first_day_of_month(raw)?)
}

fn month_text(month: BudgetMonth) -> String {
    month.first_day().format("%Y-%m").to_string()
}

fn path_month(raw: &str, id: &RequestId) -> Result<BudgetMonth, ApiError> {
    parse_month(raw)
        .ok_or_else(|| ApiError::validation(id.clone(), vec![field("month", "Must be YYYY-MM")]))
}

impl ValidateInput for SetUpBudgets {
    fn validate(&self) -> Vec<FieldError> {
        let timezone = (!is_available_timezone(&self.timezone))
            .then(|| field("timezone", "Must be one of the IDs in GET /v1/timezones"));
        timezone
            .into_iter()
            .chain(roles(&self.account_roles).err())
            .collect()
    }
}

impl ValidateInput for StartBudgetMonth {
    fn validate(&self) -> Vec<FieldError> {
        let month = parse_month(&self.month)
            .is_none()
            .then(|| field("month", "Must be YYYY-MM"));
        month
            .into_iter()
            .chain(roles(&self.account_roles).err())
            .collect()
    }
}

impl ValidateInput for ChangeAccountRole {
    fn validate(&self) -> Vec<FieldError> {
        let role = AccountRole::parse(&self.role)
            .is_none()
            .then(|| field("role", "Must be available, reserve or excluded"));
        role.into_iter()
            .chain(positive_version(self.expected_version))
            .collect()
    }
}

pub(crate) fn item_kind(raw: &str) -> Result<ItemKind, FieldError> {
    ItemKind::parse(raw).ok_or_else(|| field("type", "Must be income or expense"))
}

pub(crate) fn item_amount(raw: &str) -> Result<BigDecimal, FieldError> {
    parse_money(raw).map_err(|_| field("amount", "Must be a plain decimal number"))
}

fn plain_date(at: &str, raw: &str) -> Result<NaiveDate, FieldError> {
    raw.parse()
        .ok()
        .filter(|date: &NaiveDate| date.to_string() == raw)
        .ok_or_else(|| field(at, "Must be a date as YYYY-MM-DD"))
}

impl AddBudgetItem {
    fn fields(self) -> Result<ItemFields, FieldError> {
        Ok(ItemFields {
            name: self.name,
            category_id: self.category_id,
            expected_date: plain_date("expected_date", &self.expected_date)?,
            planned: PlannedItem {
                currency_id: self.currency_id,
                kind: item_kind(&self.kind)?,
                amount: item_amount(&self.amount)?,
                included: self.included,
            },
        })
    }
}

impl ChangeBudgetItem {
    fn patch(self) -> Result<ItemPatch, FieldError> {
        let text = |value: Input<String>| value.optional();
        let patch = ItemPatch {
            kind: text(self.kind).as_deref().map(item_kind).transpose()?,
            name: text(self.name),
            category_id: self.category_id.optional(),
            currency_id: self.currency_id.optional(),
            amount: text(self.amount).as_deref().map(item_amount).transpose()?,
            expected_date: text(self.expected_date)
                .as_deref()
                .map(|date| plain_date("expected_date", date))
                .transpose()?,
            included: self.included.optional(),
        };
        if patch == ItemPatch::default() {
            return Err(field("input", "Send at least one change"));
        }
        Ok(patch)
    }
}

impl ValidateInput for AddBudgetItem {
    fn validate(&self) -> Vec<FieldError> {
        self.clone().fields().err().into_iter().collect()
    }
}

pub(crate) fn positive_version(version: i64) -> Option<FieldError> {
    (version <= 0).then(|| field("expected_version", "Must be positive"))
}

impl ValidateInput for ChangeBudgetItem {
    fn validate(&self) -> Vec<FieldError> {
        let patch = self.clone().patch().err();
        patch
            .into_iter()
            .chain(positive_version(self.expected_version))
            .collect()
    }
}

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct BudgetSettingsResponse {
    setup_required: bool,
    #[schema(required)]
    timezone: Option<String>,
    /// The month it is now in that time zone, as YYYY-MM.
    #[schema(required, example = "2027-01")]
    current_month: Option<String>,
}

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct SavedMonthResponse {
    #[schema(example = "2027-01")]
    month: String,
    /// Send it back as expected_version when changing a role.
    version: i64,
}

impl From<SavedMonth> for SavedMonthResponse {
    fn from(saved: SavedMonth) -> Self {
        Self {
            month: month_text(saved.month),
            version: saved.version,
        }
    }
}

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct SavedItemResponse {
    id: i64,
    /// Send it back as expected_version when changing or removing the item.
    version: i64,
}

impl From<SavedItem> for SavedItemResponse {
    fn from(SavedItem { id, version }: SavedItem) -> Self {
        Self { id, version }
    }
}

#[derive(Serialize, utoipa::ToSchema)]
struct BudgetFigures {
    currency_id: i64,
    currency_code: String,
    available_now: String,
    /// Shown separately; never part of projected_money_left.
    reserve: String,
    /// What is left to receive of the planned income.
    income_expected: String,
    /// The full plan, also what is already paid, here or in the month an item was carried over from.
    planned_expenses: String,
    /// What is left to pay of the planned expenses.
    unpaid_expenses: String,
    card_payments_due: String,
    /// unpaid_expenses + card_payments_due
    remaining_commitments: String,
    /// available_now + income_expected - remaining_commitments. Can be negative.
    projected_money_left: String,
    /// covered: projected_money_left is not negative. needs_reserve: it is, but the reserve covers
    /// it. short: it is even with the reserve.
    #[schema(pattern = "^(covered|needs_reserve|short)$")]
    health: &'static str,
}

#[derive(Serialize, utoipa::ToSchema)]
struct OutlookFigures {
    currency_id: i64,
    currency_code: String,
    income: String,
    expenses: String,
    card_payments: String,
    /// What the month before leaves, plus income, minus expenses and card_payments. Can be negative.
    money_left: String,
    /// As in the current month's figures, with today's reserve.
    #[schema(pattern = "^(covered|needs_reserve|short)$")]
    health: &'static str,
}

#[derive(Serialize, utoipa::ToSchema)]
struct OutlookMonth {
    #[schema(example = "2027-02")]
    month: String,
    /// One for each currency. Currencies are never added together.
    figures: Vec<OutlookFigures>,
}

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct OutlookResponse {
    /// A card has a bill to close, so its newer purchases are missing from every month.
    closing_pending: bool,
    /// Some account has no role in this month yet, so its money is not counted.
    roles_missing: bool,
    /// The months after the current one, in order.
    months: Vec<OutlookMonth>,
}

#[derive(Serialize, utoipa::ToSchema)]
struct BudgetAccountBalance {
    currency_id: i64,
    currency_code: String,
    balance: String,
}

#[derive(Serialize, utoipa::ToSchema)]
struct BudgetAccountResponse {
    account_id: i64,
    name: String,
    /// available, reserve or excluded. Null means not chosen yet, so its money is not counted.
    #[schema(required)]
    role: Option<&'static str>,
    balances: Vec<BudgetAccountBalance>,
}

#[derive(Serialize, utoipa::ToSchema)]
struct BudgetCardResponse {
    account_id: i64,
    name: String,
    currency_id: i64,
    currency_code: String,
    /// Due this month or overdue, minus payments not yet assigned to a bill.
    payment_due: String,
    /// True when a finished bill still has to be closed. Purchases made since are not in payment_due.
    closing_pending: bool,
}

#[derive(Serialize, utoipa::ToSchema)]
struct BudgetItemLink {
    id: i64,
    transaction_id: i64,
    description: String,
    transaction_date: String,
    /// The part of the transaction that belongs to this item.
    amount: String,
    /// Bought with a credit card, so the card's bill asks for this money.
    on_card: bool,
    /// The user said that nothing more will be paid or received for the item.
    final_payment: bool,
}

#[derive(Serialize, utoipa::ToSchema)]
struct BudgetItemResponse {
    id: i64,
    version: i64,
    /// income or expense
    #[serde(rename = "type")]
    kind: &'static str,
    name: String,
    category_id: i64,
    currency_id: i64,
    currency_code: String,
    amount: String,
    expected_date: String,
    included: bool,
    /// Null when it does not repeat.
    #[schema(required)]
    repeats: Option<RepeatsResponse>,
    /// unpaid, partially_paid or paid. For income, paid means received.
    status: &'static str,
    /// What its links add up to. Can be more than amount.
    linked_amount: String,
    /// The part of linked_amount bought with a credit card.
    on_card_amount: String,
    /// What is still to be paid or received; never below zero.
    unpaid_amount: String,
    links: Vec<BudgetItemLink>,
}

#[derive(Serialize, utoipa::ToSchema)]
struct RepeatingItemResponse {
    /// income or expense
    #[serde(rename = "type")]
    kind: &'static str,
    name: String,
    currency_id: i64,
    currency_code: String,
    amount: String,
    expected_date: String,
}

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct SavedLinkResponse {
    id: i64,
}

#[derive(Serialize, utoipa::ToSchema)]
struct LinkableTransactionResponse {
    id: i64,
    account_name: String,
    description: String,
    transaction_date: String,
    amount: String,
    /// The most that can be linked.
    unlinked_amount: String,
}

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct LinkableTransactionsEnvelope {
    data: Vec<LinkableTransactionResponse>,
    pagination: Pagination,
}

#[derive(Serialize, utoipa::ToSchema)]
struct TransactionLinkResponse {
    id: i64,
    item_id: i64,
    item_name: String,
    /// The item's month, as YYYY-MM. It can be an earlier one.
    #[schema(example = "2027-01")]
    month: String,
    /// The item left its month's plan, but the link still uses the transaction.
    item_removed: bool,
    amount: String,
}

#[derive(Serialize, utoipa::ToSchema)]
struct LinkableItemResponse {
    id: i64,
    name: String,
    #[schema(example = "2027-01")]
    month: String,
    expected_date: String,
}

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct TransactionLinksResponse {
    unlinked_amount: String,
    links: Vec<TransactionLinkResponse>,
    /// The planned items that unlinked_amount can be linked to.
    linkable_items: Vec<LinkableItemResponse>,
}

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct MonthBudgetResponse {
    #[schema(example = "2027-01")]
    month: String,
    timezone: String,
    /// False for a forecast: the month has not started and nothing is stored.
    saved: bool,
    #[schema(required)]
    version: Option<i64>,
    /// One for each currency. Currencies are never added together.
    figures: Vec<BudgetFigures>,
    accounts: Vec<BudgetAccountResponse>,
    cards: Vec<BudgetCardResponse>,
    items: Vec<BudgetItemResponse>,
    /// What the last started month left to pay or receive. They count in no figure until they are
    /// carried over. Empty for a forecast.
    unfinished_items: Vec<BudgetItemResponse>,
    /// What starting this month will add, already in the figures. Empty once it has started.
    repeating_items: Vec<RepeatingItemResponse>,
}

pub(crate) fn money(amount: &BigDecimal) -> String {
    amount.normalized().to_plain_string()
}

#[derive(Serialize, utoipa::ToSchema)]
struct PurchasePreviewMonth {
    #[schema(example = "2027-01")]
    month: String,
    /// What is paid for the purchase in this month. Can be 0.
    payment: String,
    /// Can be negative.
    money_left_without: String,
    /// money_left_without less every payment up to this month. Can be negative.
    money_left_with: String,
    /// Of money_left_with, as in the current month's figures.
    #[schema(pattern = "^(covered|needs_reserve|short)$")]
    health: &'static str,
}

#[derive(Serialize, utoipa::ToSchema)]
struct PurchaseCardResponse {
    account_id: i64,
    name: String,
    /// How much the purchase would pass the credit limit by, with today's balance. 0 when it fits, and
    /// null when the card has no limit saved.
    #[schema(required)]
    over_limit_amount: Option<String>,
}

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct PurchasePreviewResponse {
    currency_id: i64,
    currency_code: String,
    /// The worst of the months with the purchase.
    #[schema(pattern = "^(covered|needs_reserve|short)$")]
    health: &'static str,
    /// The worst of the same months without it.
    #[schema(pattern = "^(covered|needs_reserve|short)$")]
    health_without: &'static str,
    /// Null when it is not paid with a credit card.
    #[schema(required)]
    card: Option<PurchaseCardResponse>,
    /// As in GET /v1/budget-outlook: a card has a bill to close.
    closing_pending: bool,
    /// As in GET /v1/budget-outlook: some account has no role yet.
    roles_missing: bool,
    /// From the current month to the last payment, and never less than six months after this one.
    months: Vec<PurchasePreviewMonth>,
}

impl From<PurchasePreview> for PurchasePreviewResponse {
    fn from(preview: PurchasePreview) -> Self {
        let months = preview.months.iter().map(|month| PurchasePreviewMonth {
            month: month_text(month.month),
            payment: money(&month.payment),
            money_left_without: money(&month.left_without),
            money_left_with: money(&month.left_with),
            health: Health::of(&month.left_with, &preview.reserve).as_str(),
        });
        Self {
            months: months.collect(),
            closing_pending: preview.closing_pending,
            roles_missing: preview.roles_missing,
            health: preview.health_with().as_str(),
            health_without: preview.health_without().as_str(),
            currency_id: preview.currency_id,
            currency_code: preview.currency_code,
            card: preview.card.map(|(card, impact)| PurchaseCardResponse {
                account_id: card.account_id,
                name: card.name,
                over_limit_amount: impact.projected_over_limit_amount.as_ref().map(money),
            }),
        }
    }
}

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct PastMonthResponse {
    #[schema(example = "2026-12")]
    month: String,
}

#[derive(Serialize, utoipa::ToSchema)]
struct ResultTotals {
    currency_id: i64,
    currency_code: String,
    planned_income: String,
    received_income: String,
    planned_expenses: String,
    paid_expenses: String,
}

#[derive(Serialize, utoipa::ToSchema)]
struct ResultItem {
    id: i64,
    /// income or expense
    #[serde(rename = "type")]
    kind: &'static str,
    name: String,
    category_id: i64,
    currency_id: i64,
    currency_code: String,
    expected_date: String,
    /// An item that is not included counts in no total.
    included: bool,
    /// unpaid, partially_paid or paid. For income, paid means received.
    status: &'static str,
    /// What was planned for this month. For an item carried over to it, what was still left then.
    planned_amount: String,
    /// What was paid or received for it in this month. Can be more than planned.
    linked_amount: String,
    /// What was left moved to a later month.
    carried_over: bool,
}

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct MonthResultsResponse {
    #[schema(example = "2026-12")]
    month: String,
    /// One for each currency. Currencies are never added together.
    totals: Vec<ResultTotals>,
    items: Vec<ResultItem>,
}

impl From<PastMonth> for MonthResultsResponse {
    fn from(past: PastMonth) -> Self {
        let code = |id: &i64| past.currency_codes.get(id).cloned().unwrap_or_default();
        let totals = past.results();
        Self {
            month: month_text(past.month),
            totals: totals
                .iter()
                .map(|(id, results)| ResultTotals {
                    currency_id: *id,
                    currency_code: code(id),
                    planned_income: money(&results.planned_income),
                    received_income: money(&results.received),
                    planned_expenses: money(&results.planned_expenses),
                    paid_expenses: money(&results.paid),
                })
                .collect(),
            items: past
                .items
                .iter()
                .map(|item| (item, &item.progress.planned))
                .map(|(item, planned)| ResultItem {
                    id: item.id,
                    kind: planned.kind.as_str(),
                    name: item.name.clone(),
                    category_id: item.category_id,
                    currency_id: planned.currency_id,
                    currency_code: code(&planned.currency_id),
                    expected_date: item.expected_date.to_string(),
                    included: planned.included,
                    status: item.progress.status().as_str(),
                    planned_amount: money(&planned.amount),
                    linked_amount: money(&item.progress.linked),
                    carried_over: item.carried_over,
                })
                .collect(),
        }
    }
}

fn outlook_months(outlook: &Outlook, months: &[MonthAhead]) -> Vec<OutlookMonth> {
    let codes = &outlook.current.currency_codes;
    let now = outlook.current.figures();
    let reserve = |id| now.get(id).map(|f| f.reserve.clone()).unwrap_or_default();
    months
        .iter()
        .map(|ahead| OutlookMonth {
            month: month_text(ahead.month),
            figures: ahead
                .figures
                .iter()
                .map(|(id, figures)| OutlookFigures {
                    currency_id: *id,
                    currency_code: codes.get(id).cloned().unwrap_or_default(),
                    income: money(&figures.income),
                    expenses: money(&figures.expenses),
                    card_payments: money(&figures.card_payments),
                    money_left: money(&figures.money_left),
                    health: Health::of(&figures.money_left, &reserve(id)).as_str(),
                })
                .collect(),
        })
        .collect()
}

impl From<MonthBudget> for MonthBudgetResponse {
    fn from(budget: MonthBudget) -> Self {
        let code = |id: &i64| budget.currency_codes.get(id).cloned().unwrap_or_default();
        let item = |item: &BudgetItem| {
            let progress = item.progress();
            BudgetItemResponse {
                id: item.id,
                version: item.version,
                kind: item.fields.planned.kind.as_str(),
                name: item.fields.name.clone(),
                category_id: item.fields.category_id,
                currency_id: item.fields.planned.currency_id,
                currency_code: code(&item.fields.planned.currency_id),
                amount: money(&item.fields.planned.amount),
                expected_date: item.fields.expected_date.to_string(),
                included: item.fields.planned.included,
                repeats: item.template.map(RepeatsResponse::from),
                status: progress.status().as_str(),
                unpaid_amount: money(&progress.left()),
                linked_amount: money(&progress.linked),
                on_card_amount: money(&item.bought_on_card()),
                links: item
                    .links
                    .iter()
                    .map(|link| BudgetItemLink {
                        id: link.id,
                        transaction_id: link.transaction_id,
                        description: link.description.clone(),
                        transaction_date: link.transaction_date.to_rfc3339(),
                        amount: money(&link.amount),
                        on_card: link.on_card,
                        final_payment: link.final_payment,
                    })
                    .collect(),
            }
        };
        Self {
            month: month_text(budget.month),
            saved: budget.version.is_some(),
            version: budget.version,
            figures: budget
                .figures()
                .iter()
                .map(|(id, figures)| BudgetFigures {
                    currency_id: *id,
                    currency_code: code(id),
                    available_now: money(&figures.available_now),
                    reserve: money(&figures.reserve),
                    income_expected: money(&figures.income_expected),
                    planned_expenses: money(&figures.planned_expenses),
                    unpaid_expenses: money(&figures.unpaid_expenses),
                    card_payments_due: money(&figures.card_payments_due),
                    remaining_commitments: money(&figures.remaining_commitments()),
                    projected_money_left: money(&figures.projected_money_left()),
                    health: figures.health().as_str(),
                })
                .collect(),
            accounts: budget
                .accounts
                .iter()
                .map(|account| BudgetAccountResponse {
                    account_id: account.id,
                    name: account.name.clone(),
                    role: account.role.map(AccountRole::as_str),
                    balances: account
                        .balances
                        .iter()
                        .map(|(id, balance)| BudgetAccountBalance {
                            currency_id: *id,
                            currency_code: code(id),
                            balance: money(balance),
                        })
                        .collect(),
                })
                .collect(),
            cards: budget
                .cards
                .iter()
                .map(|card| BudgetCardResponse {
                    account_id: card.account_id,
                    name: card.name.clone(),
                    currency_id: card.bills.currency_id,
                    currency_code: code(&card.bills.currency_id),
                    payment_due: money(&card.bills.due_in(budget.month)),
                    closing_pending: card.closing_pending,
                })
                .collect(),
            items: budget.items.iter().map(item).collect(),
            unfinished_items: budget.unfinished.iter().map(item).collect(),
            repeating_items: budget
                .repeating
                .iter()
                .map(|item| RepeatingItemResponse {
                    kind: item.planned.kind.as_str(),
                    name: item.name.clone(),
                    currency_id: item.planned.currency_id,
                    currency_code: code(&item.planned.currency_id),
                    amount: money(&item.planned.amount),
                    expected_date: item.expected_date.to_string(),
                })
                .collect(),
            timezone: budget.timezone,
        }
    }
}

pub(crate) fn map_error(error: BudgetError, id: RequestId) -> ApiError {
    let conflict = |code, message| ApiError::new(StatusCode::CONFLICT, code, message, id.clone());
    let refusal = match error {
        BudgetError::Refused(refusal) => refusal,
        BudgetError::Storage => {
            tracing::warn!("budget request failed");
            return ApiError::internal(id);
        }
        BudgetError::InvalidInput => {
            return ApiError::validation(
                id,
                vec![field(
                    "input",
                    "Invalid name, currency, time zone, or amount for that currency",
                )],
            );
        }
        BudgetError::IdempotencyConflict => {
            return conflict(
                "idempotency_conflict",
                "Key was already used for different content",
            );
        }
    };
    match refusal {
        BudgetRefusal::AccountNotFound => ApiError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "Account not found, or it cannot be used for this",
            id,
        ),
        BudgetRefusal::ItemNotFound => {
            ApiError::new(StatusCode::NOT_FOUND, "not_found", "Item not found", id)
        }
        BudgetRefusal::PurchaseMonthOutOfRange => ApiError::validation(
            id,
            vec![field(
                "first_month",
                "Must be the current month or one of the next 24",
            )],
        ),
        BudgetRefusal::PurchaseDateOutOfRange => ApiError::validation(
            id,
            vec![field(
                "purchase_date",
                "Must be from today to 24 months from now",
            )],
        ),
        BudgetRefusal::PurchasePaymentsOutOfRange => {
            ApiError::validation(id, vec![field("payments", "Must be from 1 to 24")])
        }
        BudgetRefusal::PastMonthNotFound => ApiError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "No earlier month with a budget",
            id,
        ),
        BudgetRefusal::NothingToCarryOver => conflict(
            "budget_nothing_to_carry_over",
            "Only an unfinished item of an earlier month can be carried over",
        ),
        BudgetRefusal::TemplateNotFound => ApiError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "Repeating item not found",
            id,
        ),
        BudgetRefusal::DoesNotRepeat => conflict(
            "budget_item_does_not_repeat",
            "This item does not repeat, so it can only change in its month",
        ),
        BudgetRefusal::DateOutsideMonth => ApiError::validation(
            id,
            vec![field("expected_date", "Must be in the item's month")],
        ),
        BudgetRefusal::CategoryUnavailable => ApiError::new(
            StatusCode::BAD_REQUEST,
            "category_unavailable",
            "Category is unavailable or of the other type",
            id,
        ),
        BudgetRefusal::SetupRequired => conflict("budget_setup_required", "Set up budgets first"),
        BudgetRefusal::AlreadySetUp => {
            conflict("budget_already_set_up", "Budgets are already set up")
        }
        BudgetRefusal::MonthNotCurrent => conflict(
            "budget_month_not_current",
            "Only the current month's budget is available",
        ),
        BudgetRefusal::MonthExists => {
            conflict("budget_month_exists", "This month has already started")
        }
        BudgetRefusal::MonthNotStarted => {
            conflict("budget_month_not_started", "Start this month first")
        }
        BudgetRefusal::RolesRequired(accounts) => conflict(
            "budget_roles_required",
            "Choose a role for every account that has none",
        )
        .with_fields(
            accounts
                .iter()
                .map(|account| field("account_roles", format!("Account {account} needs a role")))
                .collect(),
        ),
        BudgetRefusal::VersionConflict => conflict(
            "budget_version_conflict",
            "The budget changed; refresh and review",
        ),
        BudgetRefusal::TransactionNotFound => ApiError::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "Transaction not found",
            id,
        ),
        BudgetRefusal::LinkNotFound => {
            ApiError::new(StatusCode::NOT_FOUND, "not_found", "Link not found", id)
        }
        BudgetRefusal::LinkNotPositive => {
            ApiError::validation(id, vec![field("amount", "Must be above zero")])
        }
        BudgetRefusal::LinkMismatch => conflict(
            "budget_link_mismatch",
            "The transaction and the item need the same type and currency",
        ),
        BudgetRefusal::AlreadyLinked => conflict(
            "budget_already_linked",
            "The transaction is already linked to this item",
        ),
        BudgetRefusal::LinkTooLarge => conflict(
            "budget_link_too_large",
            "The transaction does not have that much left to link",
        ),
        BudgetRefusal::HasLinks => conflict(
            "budget_has_links",
            "Remove its budget links before changing the type or currency",
        ),
        BudgetRefusal::AmountBelowLinks => conflict(
            "budget_amount_below_links",
            "The amount is lower than what is linked; remove a link first",
        ),
    }
}

#[utoipa::path(get, path = "/v1/budget-settings", tag = "Budgets", security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "The budget time zone, or that setup is required", body = DataEnvelope<BudgetSettingsResponse>),
        (status = 401, description = "Bearer required", body = ErrorEnvelope),
        (status = 403, description = "profile_required", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope)))]
pub(crate) async fn settings(
    Extension(store): Store,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
) -> Reply<BudgetSettingsResponse> {
    let settings = store
        .budget_settings(profile.user.id, Utc::now())
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope {
        data: BudgetSettingsResponse {
            setup_required: settings.is_none(),
            current_month: settings.as_ref().map(|s| month_text(s.current_month)),
            timezone: settings.map(|s| s.timezone),
        },
    }))
}

async fn start(
    store: Arc<dyn BudgetStore>,
    id: RequestId,
    profile: AuthenticatedProfile,
    headers: HeaderMap,
    start: StartMonth,
    choices: &[RoleChoice],
) -> Created<SavedMonthResponse> {
    let key = key(&headers, id.clone())?;
    let chosen = roles(choices).map_err(|e| ApiError::validation(id.clone(), vec![e]))?;
    let saved = store
        .start_month(profile.user.id, key, start, chosen, Utc::now())
        .await
        .map_err(|e| map_error(e, id))?;
    Ok((
        StatusCode::CREATED,
        Json(DataEnvelope { data: saved.into() }),
    ))
}

#[utoipa::path(post, path = "/v1/budget-settings", tag = "Budgets", security(("bearer_auth" = [])),
    params(("Idempotency-Key" = String, Header, description = "Required, 1-128 characters. Reuse it only to retry the same request.")),
    request_body = SetUpBudgets,
    responses(
        (status = 201, description = "Budgets are set up and the current month has started. A retry returns the first answer.", body = DataEnvelope<SavedMonthResponse>),
        (status = 400, description = "Invalid input", body = ErrorEnvelope),
        (status = 401, description = "Bearer required", body = ErrorEnvelope),
        (status = 403, description = "profile_required", body = ErrorEnvelope),
        (status = 404, description = "An account was not found or cannot have a role", body = ErrorEnvelope),
        (status = 409, description = "budget_already_set_up, budget_roles_required or idempotency_conflict", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope)))]
pub(crate) async fn set_up(
    Extension(store): Store,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    headers: HeaderMap,
    ValidatedJson(input): ValidatedJson<SetUpBudgets>,
) -> Created<SavedMonthResponse> {
    let setup = StartMonth::Setup {
        timezone: input.timezone,
    };
    start(store, id, profile, headers, setup, &input.account_roles).await
}

#[utoipa::path(post, path = "/v1/budgets", tag = "Budgets", security(("bearer_auth" = [])),
    params(("Idempotency-Key" = String, Header, description = "Required, 1-128 characters. Reuse it only to retry the same request.")),
    request_body = StartBudgetMonth,
    responses(
        (status = 201, description = "The month has started with last month's roles, the ones sent and the items that repeat. A retry returns the first answer.", body = DataEnvelope<SavedMonthResponse>),
        (status = 400, description = "Invalid input", body = ErrorEnvelope),
        (status = 401, description = "Bearer required", body = ErrorEnvelope),
        (status = 403, description = "profile_required", body = ErrorEnvelope),
        (status = 404, description = "An account was not found or cannot have a role", body = ErrorEnvelope),
        (status = 409, description = "budget_setup_required, budget_month_not_current, budget_month_exists, budget_roles_required or idempotency_conflict", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope)))]
pub(crate) async fn start_month(
    Extension(store): Store,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    headers: HeaderMap,
    ValidatedJson(input): ValidatedJson<StartBudgetMonth>,
) -> Created<SavedMonthResponse> {
    let month = StartMonth::Current(path_month(&input.month, &id)?);
    start(store, id, profile, headers, month, &input.account_roles).await
}

#[utoipa::path(get, path = "/v1/budgets/{month}", tag = "Budgets", security(("bearer_auth" = [])),
    params(("month" = String, Path, description = "The current month, as YYYY-MM")),
    responses(
        (status = 200, description = "Figures, account roles, card payments and items. Reading never saves. saved is false when the month has not started.", body = DataEnvelope<MonthBudgetResponse>),
        (status = 400, description = "Invalid month", body = ErrorEnvelope),
        (status = 401, description = "Bearer required", body = ErrorEnvelope),
        (status = 403, description = "profile_required", body = ErrorEnvelope),
        (status = 409, description = "budget_setup_required or budget_month_not_current", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope)))]
pub(crate) async fn month_budget(
    Extension(store): Store,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(month): Path<String>,
) -> Reply<MonthBudgetResponse> {
    let month = path_month(&month, &id)?;
    let budget = store
        .month_budget(profile.user.id, month, Utc::now())
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope {
        data: budget.into(),
    }))
}

#[utoipa::path(get, path = "/v1/budgets", tag = "Budgets", security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "The months before the current one that were started, newest first", body = DataEnvelope<Vec<PastMonthResponse>>),
        (status = 401, description = "Bearer required", body = ErrorEnvelope),
        (status = 403, description = "profile_required", body = ErrorEnvelope),
        (status = 409, description = "budget_setup_required", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope)))]
pub(crate) async fn past_months(
    Extension(store): Store,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
) -> Reply<Vec<PastMonthResponse>> {
    let months = store
        .past_months(profile.user.id, Utc::now())
        .await
        .map_err(|e| map_error(e, id))?;
    let months = months.into_iter().map(month_text);
    Ok(Json(DataEnvelope {
        data: months.map(|month| PastMonthResponse { month }).collect(),
    }))
}

#[utoipa::path(get, path = "/v1/budgets/{month}/results", tag = "Budgets", security(("bearer_auth" = [])),
    params(("month" = String, Path, description = "A month before the current one, as YYYY-MM")),
    responses(
        (status = 200, description = "What was planned in an earlier month, and what was paid or received for it", body = DataEnvelope<MonthResultsResponse>),
        (status = 400, description = "Invalid month", body = ErrorEnvelope),
        (status = 401, description = "Bearer required", body = ErrorEnvelope),
        (status = 403, description = "profile_required", body = ErrorEnvelope),
        (status = 404, description = "It is not an earlier month, or it was never started", body = ErrorEnvelope),
        (status = 409, description = "budget_setup_required", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope)))]
pub(crate) async fn past_month(
    Extension(store): Store,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(month): Path<String>,
) -> Reply<MonthResultsResponse> {
    let month = path_month(&month, &id)?;
    let past = store
        .past_month(profile.user.id, month, Utc::now())
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope { data: past.into() }))
}

#[utoipa::path(get, path = "/v1/budget-outlook", tag = "Budgets", security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "The six months after the current one: repeating items and the card payments already known, with their installments. Later card purchases are not in it. Reading never saves.", body = DataEnvelope<OutlookResponse>),
        (status = 401, description = "Bearer required", body = ErrorEnvelope),
        (status = 403, description = "profile_required", body = ErrorEnvelope),
        (status = 409, description = "budget_setup_required", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope)))]
pub(crate) async fn outlook(
    Extension(store): Store,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
) -> Reply<OutlookResponse> {
    let outlook = store
        .outlook(profile.user.id, Utc::now())
        .await
        .map_err(|e| map_error(e, id))?;
    let months = outlook_months(&outlook, &outlook.months(OUTLOOK_MONTHS));
    Ok(Json(DataEnvelope {
        data: OutlookResponse {
            closing_pending: outlook.closing_pending(),
            roles_missing: outlook.roles_missing(),
            months,
        },
    }))
}

#[utoipa::path(post, path = "/v1/budget-purchase-preview", tag = "Budgets", security(("bearer_auth" = [])),
    request_body = PreviewPurchase,
    responses(
        (status = 200, description = "What each month would have left with and without the purchase. Nothing is saved.", body = DataEnvelope<PurchasePreviewResponse>),
        (status = 400, description = "Invalid input, or a first month or purchase date out of range", body = ErrorEnvelope),
        (status = 401, description = "Bearer required", body = ErrorEnvelope),
        (status = 403, description = "profile_required", body = ErrorEnvelope),
        (status = 404, description = "The card was not found or is not active", body = ErrorEnvelope),
        (status = 409, description = "budget_setup_required", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope)))]
pub(crate) async fn purchase_preview(
    Extension(store): Store,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    ValidatedJson(input): ValidatedJson<PreviewPurchase>,
) -> Reply<PurchasePreviewResponse> {
    let plan = input
        .plan()
        .map_err(|e| ApiError::validation(id.clone(), vec![e]))?;
    let preview = preview_purchase(store.as_ref(), profile.user.id, plan, Utc::now())
        .await
        .map_err(|e| match e {
            // The general message names fields a purchase does not have.
            BudgetError::InvalidInput => {
                let message = "The price must be above zero, with no more decimals than its \
                               currency has, and enough for every payment to be at least the \
                               currency's smallest amount. A card must use the same currency";
                ApiError::validation(id, vec![field("input", message)])
            }
            e => map_error(e, id),
        })?;
    Ok(Json(DataEnvelope {
        data: preview.into(),
    }))
}

#[utoipa::path(patch, path = "/v1/budgets/{month}/accounts/{accountId}", tag = "Budgets", security(("bearer_auth" = [])),
    params(("month" = String, Path, description = "The current month, as YYYY-MM"), ("accountId" = i64, Path)),
    request_body = ChangeAccountRole,
    responses(
        (status = 200, description = "The role changed for this month only, and the month has a new version", body = DataEnvelope<SavedMonthResponse>),
        (status = 400, description = "Invalid input", body = ErrorEnvelope),
        (status = 401, description = "Bearer required", body = ErrorEnvelope),
        (status = 403, description = "profile_required", body = ErrorEnvelope),
        (status = 404, description = "The account was not found or cannot have a role", body = ErrorEnvelope),
        (status = 409, description = "budget_setup_required, budget_month_not_current, budget_month_not_started or budget_version_conflict", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope)))]
pub(crate) async fn set_account_role(
    Extension(store): Store,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path((month, account)): Path<(String, String)>,
    ValidatedJson(input): ValidatedJson<ChangeAccountRole>,
) -> Reply<SavedMonthResponse> {
    let saved = SavedMonth {
        month: path_month(&month, &id)?,
        version: input.expected_version,
    };
    let account = path_id(&account, id.clone())?;
    let role = AccountRole::parse(&input.role)
        .ok_or_else(|| map_error(BudgetError::InvalidInput, id.clone()))?;
    let saved = store
        .set_account_role(profile.user.id, saved, account, role, Utc::now())
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope { data: saved.into() }))
}

#[utoipa::path(post, path = "/v1/budgets/{month}/items", tag = "Budgets", security(("bearer_auth" = [])),
    params(("month" = String, Path, description = "The current month, as YYYY-MM"),
        ("Idempotency-Key" = String, Header, description = "Required, 1-128 characters. Reuse it only to retry the same request.")),
    request_body = AddBudgetItem,
    responses(
        (status = 201, description = "The item is planned. No balance changes. A retry returns the first answer.", body = DataEnvelope<SavedItemResponse>),
        (status = 400, description = "Invalid input, a date outside the month, or category_unavailable", body = ErrorEnvelope),
        (status = 401, description = "Bearer required", body = ErrorEnvelope),
        (status = 403, description = "profile_required", body = ErrorEnvelope),
        (status = 409, description = "budget_setup_required, budget_month_not_current, budget_month_not_started or idempotency_conflict", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope)))]
pub(crate) async fn add_item(
    Extension(store): Store,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(month): Path<String>,
    headers: HeaderMap,
    ValidatedJson(input): ValidatedJson<AddBudgetItem>,
) -> Created<SavedItemResponse> {
    let month = path_month(&month, &id)?;
    let key = key(&headers, id.clone())?;
    let fields = input
        .fields()
        .map_err(|e| ApiError::validation(id.clone(), vec![e]))?;
    let item = store
        .add_item(profile.user.id, key, month, fields, Utc::now())
        .await
        .map_err(|e| map_error(e, id))?;
    Ok((
        StatusCode::CREATED,
        Json(DataEnvelope { data: item.into() }),
    ))
}

#[utoipa::path(patch, path = "/v1/budget-items/{itemId}", tag = "Budgets", security(("bearer_auth" = [])),
    params(("itemId" = i64, Path)),
    request_body = ChangeBudgetItem,
    responses(
        (status = 200, description = "The item changed and has a new version. No balance changes.", body = DataEnvelope<SavedItemResponse>),
        (status = 400, description = "Invalid input, a date outside the month, or category_unavailable", body = ErrorEnvelope),
        (status = 401, description = "Bearer required", body = ErrorEnvelope),
        (status = 403, description = "profile_required", body = ErrorEnvelope),
        (status = 404, description = "The item was not found or is removed", body = ErrorEnvelope),
        (status = 409, description = "budget_month_not_current, budget_version_conflict, budget_has_links or budget_item_does_not_repeat", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope)))]
pub(crate) async fn change_item(
    Extension(store): Store,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(item): Path<String>,
    ValidatedJson(input): ValidatedJson<ChangeBudgetItem>,
) -> Reply<SavedItemResponse> {
    let item = SavedItem {
        id: path_id(&item, id.clone())?,
        version: input.expected_version,
    };
    let scope = scope(input.from_now_on);
    let patch = input
        .patch()
        .map_err(|e| ApiError::validation(id.clone(), vec![e]))?;
    let item = store
        .change_item(profile.user.id, item, patch, scope, Utc::now())
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope { data: item.into() }))
}

#[utoipa::path(delete, path = "/v1/budget-items/{itemId}", tag = "Budgets", security(("bearer_auth" = [])),
    params(("itemId" = i64, Path), RemoveItemQuery),
    responses(
        (status = 204, description = "The item is no longer planned. Removing it again also succeeds."),
        (status = 400, description = "Invalid input", body = ErrorEnvelope),
        (status = 401, description = "Bearer required", body = ErrorEnvelope),
        (status = 403, description = "profile_required", body = ErrorEnvelope),
        (status = 404, description = "The item was not found", body = ErrorEnvelope),
        (status = 409, description = "budget_month_not_current, budget_version_conflict or budget_item_does_not_repeat", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope)))]
pub(crate) async fn remove_item(
    Extension(store): Store,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(item): Path<String>,
    query: Result<Query<RemoveItemQuery>, QueryRejection>,
) -> Result<StatusCode, ApiError> {
    let query = query.ok().map(|Query(query)| query);
    let query = query.filter(|query| query.expected_version > 0);
    let query = query.ok_or_else(|| {
        let error = field("expected_version", "Send the item's version, once");
        ApiError::validation(id.clone(), vec![error])
    })?;
    let item = SavedItem {
        id: path_id(&item, id.clone())?,
        version: query.expected_version,
    };
    let scope = scope(query.from_now_on);
    store
        .remove_item(profile.user.id, item, scope, Utc::now())
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(post, path = "/v1/budgets/{month}/carry-overs", tag = "Budgets", security(("bearer_auth" = [])),
    params(("month" = String, Path, description = "The current month, as YYYY-MM")),
    request_body = CarryOver,
    responses(
        (status = 200, description = "All the items are in the current month with their links, expected today, and no longer repeat. No balance changes.", body = DataEnvelope<Vec<SavedItemResponse>>),
        (status = 400, description = "Invalid input", body = ErrorEnvelope),
        (status = 401, description = "Bearer required", body = ErrorEnvelope),
        (status = 403, description = "profile_required", body = ErrorEnvelope),
        (status = 404, description = "An item was not found or is removed. None moved.", body = ErrorEnvelope),
        (status = 409, description = "budget_setup_required, budget_month_not_current, budget_month_not_started, budget_version_conflict or budget_nothing_to_carry_over. None moved.", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope)))]
pub(crate) async fn carry_over(
    Extension(store): Store,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(month): Path<String>,
    ValidatedJson(input): ValidatedJson<CarryOver>,
) -> Reply<Vec<SavedItemResponse>> {
    let month = path_month(&month, &id)?;
    let items = input.items.iter().map(|item| SavedItem {
        id: item.id,
        version: item.expected_version,
    });
    let items = store
        .carry_over(profile.user.id, month, items.collect(), Utc::now())
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope {
        data: items.into_iter().map(SavedItemResponse::from).collect(),
    }))
}

#[utoipa::path(post, path = "/v1/budget-items/{itemId}/links", tag = "Budgets", security(("bearer_auth" = [])),
    params(("itemId" = i64, Path),
        ("Idempotency-Key" = String, Header, description = "Required, 1-128 characters. Reuse it only to retry the same request.")),
    request_body = AddBudgetLink,
    responses(
        (status = 201, description = "That part of the transaction belongs to the item. No balance changes. A retry returns the first answer.", body = DataEnvelope<SavedLinkResponse>),
        (status = 400, description = "Invalid input", body = ErrorEnvelope),
        (status = 401, description = "Bearer required", body = ErrorEnvelope),
        (status = 403, description = "profile_required", body = ErrorEnvelope),
        (status = 404, description = "The item or the transaction was not found", body = ErrorEnvelope),
        (status = 409, description = "budget_link_mismatch, budget_already_linked, budget_link_too_large or idempotency_conflict", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope)))]
pub(crate) async fn add_link(
    Extension(store): Store,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(item): Path<String>,
    headers: HeaderMap,
    ValidatedJson(input): ValidatedJson<AddBudgetLink>,
) -> Created<SavedLinkResponse> {
    let link = Link {
        item_id: path_id(&item, id.clone())?,
        amount: item_amount(&input.amount)
            .map_err(|e| ApiError::validation(id.clone(), vec![e]))?,
    };
    let key = key(&headers, id.clone())?;
    let link = store
        .add_link(
            profile.user.id,
            key,
            input.transaction_id,
            link,
            input.final_payment,
        )
        .await
        .map_err(|e| map_error(e, id))?;
    Ok((
        StatusCode::CREATED,
        Json(DataEnvelope {
            data: SavedLinkResponse { id: link },
        }),
    ))
}

#[utoipa::path(delete, path = "/v1/budget-links/{linkId}", tag = "Budgets", security(("bearer_auth" = [])),
    params(("linkId" = i64, Path)),
    responses(
        (status = 204, description = "The link is removed, in any month. The transaction and the item stay. Removing it again also succeeds."),
        (status = 400, description = "Invalid input", body = ErrorEnvelope),
        (status = 401, description = "Bearer required", body = ErrorEnvelope),
        (status = 403, description = "profile_required", body = ErrorEnvelope),
        (status = 404, description = "The link was not found", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope)))]
pub(crate) async fn remove_link(
    Extension(store): Store,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(link): Path<String>,
) -> Result<StatusCode, ApiError> {
    let link = path_id(&link, id.clone())?;
    store
        .remove_link(profile.user.id, link)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/v1/budget-items/{itemId}/linkable-transactions", tag = "Budgets", security(("bearer_auth" = [])),
    params(("itemId" = i64, Path), LinkableQuery),
    responses(
        (status = 200, description = "Transactions of the item's type and currency, not yet linked to it, that still have an amount to link. Newest first; default limit 50.", body = LinkableTransactionsEnvelope),
        (status = 400, description = "Invalid input", body = ErrorEnvelope),
        (status = 401, description = "Bearer required", body = ErrorEnvelope),
        (status = 403, description = "profile_required", body = ErrorEnvelope),
        (status = 404, description = "The item was not found or is removed", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope)))]
pub(crate) async fn linkable_transactions(
    Extension(store): Store,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(item): Path<String>,
    query: Result<Query<LinkableQuery>, QueryRejection>,
) -> Result<Json<LinkableTransactionsEnvelope>, ApiError> {
    let page = query.ok().map(|Query(query)| Page {
        limit: query.limit.unwrap_or(50),
        offset: query.offset.unwrap_or(0),
    });
    let page = page
        .filter(|page| (1..=100).contains(&page.limit) && page.offset >= 0)
        .ok_or_else(|| {
            let error = field("limit", "Send a limit from 1 to 100 and an offset from 0");
            ApiError::validation(id.clone(), vec![error])
        })?;
    let item = path_id(&item, id.clone())?;
    let found = store
        .linkable_transactions(profile.user.id, item, page)
        .await
        .map_err(|e| map_error(e, id))?;
    let transactions = found.transactions.into_iter();
    Ok(Json(LinkableTransactionsEnvelope {
        data: transactions
            .map(|t| LinkableTransactionResponse {
                id: t.id,
                account_name: t.account_name,
                description: t.description,
                transaction_date: t.transaction_date.to_rfc3339(),
                amount: money(&t.amount),
                unlinked_amount: money(&t.unlinked),
            })
            .collect(),
        pagination: Pagination {
            limit: page.limit,
            offset: page.offset,
            has_more: found.has_more,
        },
    }))
}

#[utoipa::path(get, path = "/v1/transactions/{transactionId}/budget-links", tag = "Budgets", security(("bearer_auth" = [])),
    params(("transactionId" = i64, Path)),
    responses(
        (status = 200, description = "The items this transaction pays for, in any month, and the amount that is not linked", body = DataEnvelope<TransactionLinksResponse>),
        (status = 400, description = "Invalid input", body = ErrorEnvelope),
        (status = 401, description = "Bearer required", body = ErrorEnvelope),
        (status = 403, description = "profile_required", body = ErrorEnvelope),
        (status = 404, description = "The transaction was not found", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope)))]
pub(crate) async fn transaction_links(
    Extension(store): Store,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(transaction): Path<String>,
) -> Reply<TransactionLinksResponse> {
    let transaction = path_id(&transaction, id.clone())?;
    let found = store
        .transaction_links(profile.user.id, transaction, Utc::now())
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope {
        data: TransactionLinksResponse {
            unlinked_amount: money(&found.unlinked),
            links: found
                .links
                .into_iter()
                .map(|link| TransactionLinkResponse {
                    id: link.id,
                    item_id: link.item_id,
                    item_name: link.item_name,
                    month: month_text(link.month),
                    item_removed: link.item_removed,
                    amount: money(&link.amount),
                })
                .collect(),
            linkable_items: found
                .linkable
                .into_iter()
                .map(|item| LinkableItemResponse {
                    id: item.id,
                    name: item.name,
                    month: month_text(item.month),
                    expected_date: item.expected_date.to_string(),
                })
                .collect(),
        },
    }))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use async_trait::async_trait;
    use axum::{body::Body, http::Request};
    use chrono::DateTime;
    use http_body_util::BodyExt;
    use serde_json::{Value, json};
    use spendsense_app::{
        DatabaseHealth, HealthError, Readiness,
        identity::{Identity, User},
    };
    use std::collections::BTreeMap;
    use tower::ServiceExt;

    /// January 2027 has started with version 3. March is a forecast without roles. Account 7 is the only one that can have a role.
    pub(crate) struct TestStore;

    fn january() -> BudgetMonth {
        parse_month("2027-01").unwrap()
    }

    fn link(id: i64, transaction_id: i64, amount: &str, on_card: bool) -> ItemLink {
        ItemLink {
            id,
            transaction_id,
            description: "January rent".into(),
            transaction_date: "2026-12-30T18:00:00Z".parse().unwrap(),
            amount: amount.parse().unwrap(),
            on_card,
            final_payment: false,
        }
    }

    #[async_trait]
    impl DatabaseHealth for TestStore {
        async fn check(&self) -> Result<(), HealthError> {
            Ok(())
        }
    }

    #[async_trait]
    impl BudgetStore for TestStore {
        async fn budget_settings(
            &self,
            owner: i64,
            _: DateTime<Utc>,
        ) -> Result<Option<BudgetSettings>, BudgetError> {
            assert_eq!(owner, 42);
            Ok(None)
        }
        async fn month_budget(
            &self,
            owner: i64,
            month: BudgetMonth,
            _: DateTime<Utc>,
        ) -> Result<MonthBudget, BudgetError> {
            assert_eq!(owner, 42);
            let forecast = month == parse_month("2027-03").unwrap();
            if month != january() && !forecast {
                return Err(BudgetRefusal::MonthNotCurrent.into());
            }
            let day = |text: &str| text.parse().unwrap();
            let salary = ItemFields {
                name: "Salary".into(),
                category_id: 3,
                expected_date: day("2027-03-31"),
                planned: PlannedItem {
                    currency_id: 1,
                    kind: ItemKind::Income,
                    amount: 700.into(),
                    included: true,
                },
            };
            let phone = BudgetItem {
                id: 6,
                version: 2,
                fields: ItemFields {
                    name: "Phone".into(),
                    category_id: 9,
                    expected_date: day("2026-12-20"),
                    planned: PlannedItem {
                        currency_id: 1,
                        kind: ItemKind::Expense,
                        amount: 30.into(),
                        included: true,
                    },
                },
                template: None,
                links: vec![],
            };
            Ok(MonthBudget {
                unfinished: (!forecast).then_some(phone).into_iter().collect(),
                repeating: forecast.then_some(salary).into_iter().collect(),
                month,
                timezone: "America/Mexico_City".into(),
                version: (!forecast).then_some(3),
                accounts: vec![BudgetAccount {
                    id: 7,
                    name: "Bank".into(),
                    role: (!forecast).then_some(AccountRole::Available),
                    balances: BTreeMap::from([(1, "100.5000".parse().unwrap())]),
                }],
                cards: vec![BudgetCard {
                    account_id: 8,
                    name: "Card".into(),
                    closing_pending: true,
                    bills: CardBills {
                        currency_id: 1,
                        bills: vec![CardBill {
                            due_date: day("2027-01-20"),
                            amount: 150.into(),
                        }],
                        unassigned_payments: 30.into(),
                    },
                }],
                items: vec![BudgetItem {
                    id: 5,
                    version: 1,
                    fields: ItemFields {
                        name: "Rent".into(),
                        category_id: 9,
                        expected_date: day("2027-01-05"),
                        planned: PlannedItem {
                            currency_id: 1,
                            kind: ItemKind::Expense,
                            amount: 40.into(),
                            included: true,
                        },
                    },
                    template: Some(ItemTemplate {
                        id: 31,
                        schedule: Schedule::from_parts("half_month", 5, Some(20), None).unwrap(),
                    }),
                    links: vec![link(21, 11, "15.0000", false), link(22, 12, "5", true)],
                }],
                currency_codes: BTreeMap::from([(1, "MXN".into())]),
            })
        }
        /// Card 8 closes on the 20th and has 80 left of its limit of 200.
        async fn purchase_card(
            &self,
            owner: i64,
            account_id: i64,
        ) -> Result<PurchaseCard, BudgetError> {
            assert_eq!(owner, 42);
            if account_id != 8 {
                return Err(BudgetRefusal::AccountNotFound.into());
            }
            Ok(PurchaseCard {
                account_id,
                name: "Card".into(),
                currency_id: 1,
                settings: spendsense_app::credit_card::CardSettings {
                    credit_limit: Some(200.into()),
                    closing_day: 20,
                    due_rule: spendsense_app::credit_card::DueRule::DaysAfterClose { days: 20 },
                    billing_timezone: "America/Mexico_City".into(),
                    version: 1,
                },
                balance: (-120).into(),
            })
        }
        async fn currency_places(&self, currency_id: i64) -> Result<i16, BudgetError> {
            match currency_id {
                1 | 2 => Ok(2),
                _ => Err(BudgetError::InvalidInput),
            }
        }
        async fn past_months(
            &self,
            owner: i64,
            _: DateTime<Utc>,
        ) -> Result<Vec<BudgetMonth>, BudgetError> {
            assert_eq!(owner, 42);
            Ok(["2026-12", "2026-10"]
                .iter()
                .filter_map(|m| parse_month(m))
                .collect())
        }
        /// The phone of 30 with 12 paid, whose rest was carried over.
        async fn past_month(
            &self,
            owner: i64,
            month: BudgetMonth,
            now: DateTime<Utc>,
        ) -> Result<PastMonth, BudgetError> {
            if !self.past_months(owner, now).await?.contains(&month) {
                return Err(BudgetRefusal::PastMonthNotFound.into());
            }
            Ok(PastMonth {
                month,
                items: vec![PastItem {
                    id: 6,
                    name: "Phone".into(),
                    category_id: 9,
                    expected_date: "2026-12-20".parse().unwrap(),
                    progress: ItemProgress {
                        planned: PlannedItem {
                            currency_id: 1,
                            kind: ItemKind::Expense,
                            amount: "30.00".parse().unwrap(),
                            included: true,
                        },
                        linked: "12.5000".parse().unwrap(),
                        settled: false,
                    },
                    carried_over: true,
                }],
                currency_codes: BTreeMap::from([(1, "MXN".into())]),
            })
        }
        /// January, whose rent repeats, and an installment of 10 due in February.
        async fn outlook(&self, owner: i64, now: DateTime<Utc>) -> Result<Outlook, BudgetError> {
            let current = self.month_budget(owner, january(), now).await?;
            let mut bills = current.cards[0].bills.clone();
            bills.bills.push(CardBill {
                due_date: "2027-02-20".parse().unwrap(),
                amount: 10.into(),
            });
            Ok(Outlook {
                today: "2027-01-10".parse().unwrap(),
                templates: vec![TemplateFields {
                    name: "Rent".into(),
                    category_id: 9,
                    currency_id: 1,
                    kind: ItemKind::Expense,
                    amount: 40.into(),
                    schedule: Schedule::from_parts("month", 5, None, None).unwrap(),
                }],
                cards: vec![bills],
                current,
            })
        }
        async fn start_month(
            &self,
            owner: i64,
            key: &str,
            start: StartMonth,
            chosen: AccountRoles,
            _: DateTime<Utc>,
        ) -> Result<SavedMonth, BudgetError> {
            assert_eq!((owner, key), (42, "k1"));
            if let StartMonth::Current(month) = start {
                assert_eq!(month, january());
            }
            if !chosen.contains_key(&7) {
                return Err(BudgetRefusal::RolesRequired(vec![7]).into());
            }
            Ok(SavedMonth {
                month: january(),
                version: 1,
            })
        }
        async fn set_account_role(
            &self,
            owner: i64,
            saved: SavedMonth,
            account_id: i64,
            role: AccountRole,
            _: DateTime<Utc>,
        ) -> Result<SavedMonth, BudgetError> {
            assert_eq!((owner, role), (42, AccountRole::Reserve));
            match (account_id, saved.version) {
                (7, 3) => Ok(SavedMonth {
                    version: 4,
                    ..saved
                }),
                (7, _) => Err(BudgetRefusal::VersionConflict.into()),
                _ => Err(BudgetRefusal::AccountNotFound.into()),
            }
        }
        async fn add_item(
            &self,
            owner: i64,
            key: &str,
            month: BudgetMonth,
            fields: ItemFields,
            _: DateTime<Utc>,
        ) -> Result<SavedItem, BudgetError> {
            assert_eq!((owner, key, month), (42, "k1", january()));
            // Included unless the request says otherwise.
            assert_eq!(fields.planned.included, fields.name != "Left out");
            assert_eq!(fields.planned.amount, "40.5".parse::<BigDecimal>().unwrap());
            if fields.category_id != 9 {
                return Err(BudgetRefusal::CategoryUnavailable.into());
            }
            if !month.contains(fields.expected_date) {
                return Err(BudgetRefusal::DateOutsideMonth.into());
            }
            Ok(SavedItem { id: 5, version: 1 })
        }
        async fn change_item(
            &self,
            owner: i64,
            item: SavedItem,
            patch: ItemPatch,
            scope: Scope,
            _: DateTime<Utc>,
        ) -> Result<SavedItem, BudgetError> {
            assert_eq!(owner, 42);
            let only_excluded = ItemPatch {
                included: Some(false),
                ..Default::default()
            };
            let everything = ItemPatch {
                kind: Some(ItemKind::Income),
                name: Some("Salary".into()),
                category_id: Some(3),
                currency_id: Some(2),
                amount: Some(700.into()),
                expected_date: Some("2027-01-31".parse().unwrap()),
                included: Some(true),
            };
            assert!(patch == only_excluded || patch == everything, "{patch:?}");
            if scope == Scope::FromNowOn && patch == only_excluded {
                return Err(BudgetRefusal::DoesNotRepeat.into());
            }
            match (item.id, item.version) {
                (5, 1) => Ok(SavedItem { id: 5, version: 2 }),
                (5, _) => Err(BudgetRefusal::VersionConflict.into()),
                _ => Err(BudgetRefusal::ItemNotFound.into()),
            }
        }
        async fn remove_item(
            &self,
            owner: i64,
            item: SavedItem,
            scope: Scope,
            _: DateTime<Utc>,
        ) -> Result<(), BudgetError> {
            assert_eq!(owner, 42);
            match (item.id, item.version) {
                (5, 1) if scope == Scope::FromNowOn => Err(BudgetRefusal::DoesNotRepeat.into()),
                (5, 1) => Ok(()),
                (5, _) => Err(BudgetRefusal::VersionConflict.into()),
                _ => Err(BudgetRefusal::ItemNotFound.into()),
            }
        }
        async fn carry_over(
            &self,
            owner: i64,
            month: BudgetMonth,
            items: Vec<SavedItem>,
            _: DateTime<Utc>,
        ) -> Result<Vec<SavedItem>, BudgetError> {
            assert_eq!(owner, 42);
            if month != parse_month("2027-01").unwrap() {
                return Err(BudgetRefusal::MonthNotCurrent.into());
            }
            let moved = items.into_iter().map(|item| match (item.id, item.version) {
                (6 | 8, 2) => Ok(SavedItem { version: 3, ..item }),
                (6, _) => Err(BudgetRefusal::VersionConflict.into()),
                (5, _) => Err(BudgetRefusal::NothingToCarryOver.into()),
                _ => Err(BudgetRefusal::ItemNotFound.into()),
            });
            moved.collect()
        }
        /// Transaction 11 has 25.5 left to link, and one link to item 5 with ID 21.
        async fn add_link(
            &self,
            owner: i64,
            key: &str,
            transaction_id: i64,
            link: Link,
            final_payment: bool,
        ) -> Result<i64, BudgetError> {
            assert_eq!((owner, key), (42, "k1"));
            match (link.item_id, transaction_id) {
                (5, 11) if final_payment => Ok(23),
                (5, 11) if link.amount > "25.5".parse::<BigDecimal>().unwrap() => {
                    Err(BudgetRefusal::LinkTooLarge.into())
                }
                (5, 11) => Ok(21),
                (5, _) => Err(BudgetRefusal::TransactionNotFound.into()),
                _ => Err(BudgetRefusal::ItemNotFound.into()),
            }
        }
        async fn remove_link(&self, owner: i64, link_id: i64) -> Result<(), BudgetError> {
            assert_eq!(owner, 42);
            match link_id {
                21 => Ok(()),
                _ => Err(BudgetRefusal::LinkNotFound.into()),
            }
        }
        async fn linkable_transactions(
            &self,
            owner: i64,
            item_id: i64,
            page: Page,
        ) -> Result<LinkablePage, BudgetError> {
            assert_eq!((owner, item_id), (42, 5));
            Ok(LinkablePage {
                transactions: vec![LinkableTransaction {
                    id: 11,
                    account_name: "Bank".into(),
                    description: "January rent".into(),
                    transaction_date: "2026-12-30T18:00:00Z".parse().unwrap(),
                    amount: "40.5000".parse().unwrap(),
                    unlinked: "25.5000".parse().unwrap(),
                }],
                // The only page with more after it is the first one of a single row.
                has_more: (page.limit, page.offset) == (1, 0),
            })
        }
        async fn transaction_links(
            &self,
            owner: i64,
            transaction_id: i64,
            _: DateTime<Utc>,
        ) -> Result<TransactionLinks, BudgetError> {
            assert_eq!(owner, 42);
            if transaction_id != 11 {
                return Err(BudgetRefusal::TransactionNotFound.into());
            }
            Ok(TransactionLinks {
                unlinked: "25.5000".parse().unwrap(),
                links: vec![TransactionLink {
                    id: 21,
                    item_id: 5,
                    item_name: "Rent".into(),
                    month: january(),
                    item_removed: false,
                    amount: 15.into(),
                }],
                linkable: vec![LinkableItem {
                    id: 6,
                    name: "Food".into(),
                    month: january(),
                    expected_date: "2027-01-31".parse().unwrap(),
                }],
            })
        }
    }

    pub(crate) async fn request(method: &str, uri: &str, body: Value) -> (u16, Value) {
        let state = Arc::new(AppState {
            readiness: Arc::new(Readiness::new(Arc::new(TestStore))),
            profiles: None,
            oidc: None,
            categories: None,
            reference_data: None,
            accounts: None,
            transactions: None,
            transfers: None,
            dashboard: None,
        });
        let profile = AuthenticatedProfile {
            identity: Identity {
                issuer: "https://budgets.test/".into(),
                subject: "alice".into(),
            },
            user: User {
                id: 42,
                email: "alice@example.com".into(),
                username: Some("alice".into()),
                first_name: Some("Alice".into()),
                last_name: Some("Test".into()),
            },
        };
        let store: Arc<dyn BudgetStore> = Arc::new(TestStore);
        let routes = routes().layer(Extension(store)).layer(Extension(profile));
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json")
            .header("idempotency-key", "k1")
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = crate::build_router(state, routes)
            .oneshot(request)
            .await
            .unwrap();
        let status = response.status().as_u16();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        // Only an answer without content has an empty body.
        let body = match body.is_empty() {
            true => Value::Null,
            false => serde_json::from_slice(&body).unwrap(),
        };
        (status, body)
    }

    #[tokio::test]
    async fn a_month_shows_exact_amounts_and_its_figures() {
        let (status, body) = request("GET", "/v1/budgets/2027-01", Value::Null).await;
        assert_eq!(status, 200);
        assert_eq!(
            body["data"],
            json!({
                "month": "2027-01", "timezone": "America/Mexico_City", "saved": true, "version": 3,
                "figures": [{
                    "currency_id": 1, "currency_code": "MXN", "available_now": "100.5", "reserve": "0",
                    "income_expected": "0", "planned_expenses": "40", "unpaid_expenses": "20",
                    "card_payments_due": "120", "remaining_commitments": "140",
                    "projected_money_left": "-39.5", "health": "short"
                }],
                "accounts": [{"account_id": 7, "name": "Bank", "role": "available",
                    "balances": [{"currency_id": 1, "currency_code": "MXN", "balance": "100.5"}]}],
                "cards": [{"account_id": 8, "name": "Card", "currency_id": 1, "currency_code": "MXN",
                    "payment_due": "120", "closing_pending": true}],
                "items": [{"id": 5, "version": 1, "type": "expense", "name": "Rent", "category_id": 9,
                    "currency_id": 1, "currency_code": "MXN", "amount": "40",
                    "expected_date": "2027-01-05", "included": true, "status": "partially_paid",
                    "repeats": {"template_id": 31, "every": "half_month", "day": 5, "second_day": 20, "month": null},
                    "linked_amount": "20", "on_card_amount": "5", "unpaid_amount": "20",
                    "links": [
                        {"id": 21, "transaction_id": 11, "description": "January rent",
                            "transaction_date": "2026-12-30T18:00:00+00:00", "amount": "15", "on_card": false, "final_payment": false},
                        {"id": 22, "transaction_id": 12, "description": "January rent",
                            "transaction_date": "2026-12-30T18:00:00+00:00", "amount": "5", "on_card": true, "final_payment": false}
                    ]}],
                "unfinished_items": [{"id": 6, "version": 2, "type": "expense", "name": "Phone",
                    "category_id": 9, "currency_id": 1, "currency_code": "MXN", "amount": "30",
                    "expected_date": "2026-12-20", "included": true, "repeats": null, "status": "unpaid",
                    "linked_amount": "0", "on_card_amount": "0", "unpaid_amount": "30", "links": []}],
                "repeating_items": []
            })
        );
    }

    #[tokio::test]
    async fn a_forecast_is_not_saved_and_leaves_out_accounts_without_a_role() {
        let (status, body) = request("GET", "/v1/budgets/2027-03", Value::Null).await;
        assert_eq!(status, 200);
        let data = &body["data"];
        assert_eq!(data["saved"], json!(false));
        // Present and null, not missing.
        assert_eq!(data.get("version"), Some(&Value::Null));
        assert_eq!(data["accounts"][0].get("role"), Some(&Value::Null));
        assert_eq!(data["accounts"][0]["balances"][0]["balance"], "100.5");
        assert_eq!(data["figures"][0]["available_now"], "0");
        assert_eq!(data["figures"][0]["income_expected"], "700");
        assert_eq!(
            data["repeating_items"],
            json!([{"type": "income", "name": "Salary", "currency_id": 1, "currency_code": "MXN",
                "amount": "700", "expected_date": "2027-03-31"}])
        );
    }

    #[tokio::test]
    async fn earlier_months_are_listed_and_show_their_results() {
        let (status, body) = request("GET", "/v1/budgets", Value::Null).await;
        assert_eq!(status, 200);
        assert_eq!(
            body["data"],
            json!([{"month": "2026-12"}, {"month": "2026-10"}])
        );
        let (status, body) = request("GET", "/v1/budgets/2026-12/results", Value::Null).await;
        assert_eq!(status, 200);
        assert_eq!(
            body["data"],
            json!({"month": "2026-12",
                "totals": [{"currency_id": 1, "currency_code": "MXN", "planned_income": "0",
                    "received_income": "0", "planned_expenses": "30", "paid_expenses": "12.5"}],
                "items": [{"id": 6, "type": "expense", "name": "Phone", "category_id": 9,
                    "currency_id": 1, "currency_code": "MXN", "expected_date": "2026-12-20",
                    "included": true, "status": "partially_paid", "planned_amount": "30",
                    "linked_amount": "12.5", "carried_over": true}]})
        );
        for (month, status) in [("2026-11", 404), ("2027-01", 404), ("2026-1", 400)] {
            let uri = format!("/v1/budgets/{month}/results");
            assert_eq!(request("GET", &uri, Value::Null).await.0, status, "{month}");
        }
    }

    #[tokio::test]
    async fn a_purchase_shows_each_month_with_and_without_it() {
        let uri = "/v1/budget-purchase-preview";
        let body = |change: Value| {
            let mut body = json!({"currency_id": 1, "amount": "100", "first_month": "2027-02",
                "payments": 3});
            let change = change.as_object().unwrap().clone();
            body.as_object_mut().unwrap().extend(change);
            body
        };
        let (status, answer) = request("POST", uri, body(json!({}))).await;
        assert_eq!(status, 200);
        let data = &answer["data"];
        assert_eq!(data["months"].as_array().unwrap().len(), 7);
        assert_eq!(data["closing_pending"], true);
        assert_eq!(data["roles_missing"], false);
        assert_eq!(
            json!([
                data["currency_code"],
                data["health"],
                data["health_without"]
            ]),
            json!(["MXN", "short", "short"])
        );
        for (i, month, payment, without, with) in [
            (0, "2027-01", "0", "-39.5", "-39.5"),
            (1, "2027-02", "33.34", "-89.5", "-122.84"),
            (2, "2027-03", "33.33", "-129.5", "-196.17"),
        ] {
            let expected = json!({"month": month, "payment": payment, "health": "short",
                "money_left_without": without, "money_left_with": with});
            assert_eq!(data["months"][i], expected);
        }
        assert_eq!(data.get("card"), Some(&Value::Null));
        // With a card, each part is paid when its bill is due: closed on the 20th, due 20 days later.
        let on = |day: &str| json!({"first_month": null, "card": {"account_id": 8, "purchase_date": day}});
        for (day, first) in [("2027-01-20", 1), ("2027-01-21", 2)] {
            let (status, answer) = request("POST", uri, body(on(day))).await;
            assert_eq!(status, 200, "{answer}");
            let data = &answer["data"];
            assert_eq!(data["months"][first - 1]["payment"], "0", "{day}");
            assert_eq!(data["months"][first]["payment"], "33.34", "{day}");
            let card = json!({"account_id": 8, "name": "Card", "over_limit_amount": "20"});
            assert_eq!(data["card"], card);
        }
        let long = body(json!({"payments": 24, "amount": "2400"}));
        let (_, answer) = request("POST", uri, long).await;
        assert_eq!(answer["data"]["months"].as_array().unwrap().len(), 25);
        for (change, field) in [
            (on("2027-01-09"), "purchase_date"),
            (on("2029-01-11"), "purchase_date"),
            (on("2027-1-20"), "purchase_date"),
            (json!({"first_month": null}), "first_month"),
            (
                json!({"card": {"account_id": 8, "purchase_date": "2027-01-20"}}),
                "first_month",
            ),
            (json!({"payments": 0}), "payments"),
            (json!({"payments": 25}), "payments"),
            (json!({"first_month": "2027-2"}), "first_month"),
            (json!({"first_month": "2026-12"}), "first_month"),
            (json!({"first_month": "2029-02"}), "first_month"),
            (json!({"amount": "1e3"}), "amount"),
            (json!({"amount": "0"}), "input"),
            (json!({"amount": "0.02"}), "input"),
            (json!({"amount": "1.001", "payments": 1}), "input"),
            (json!({"currency_id": 9}), "input"),
            // The card has another currency.
            (
                json!({"currency_id": 2, "first_month": null, "card": {"account_id": 8, "purchase_date": "2027-01-20"}}),
                "input",
            ),
        ] {
            let (status, answer) = request("POST", uri, body(change.clone())).await;
            assert_eq!(status, 400, "{change}");
            let text = answer.to_string();
            assert!(text.contains(&format!("\"{field}\"")), "{change}: {text}");
        }
        let other =
            json!({"first_month": null, "card": {"account_id": 7, "purchase_date": "2027-01-20"}});
        let (status, _) = request("POST", uri, body(other)).await;
        assert_eq!(status, 404);
    }

    #[tokio::test]
    async fn the_outlook_shows_six_months_with_their_health() {
        let (status, body) = request("GET", "/v1/budget-outlook", Value::Null).await;
        assert_eq!(status, 200);
        assert_eq!(body["data"]["closing_pending"], true);
        assert_eq!(body["data"]["roles_missing"], false);
        let months = body["data"]["months"].as_array().unwrap();
        assert_eq!(months.len(), 6);
        let figures = |payments: &str, left: &str| {
            json!([{"currency_id": 1, "currency_code": "MXN", "income": "0", "expenses": "40",
                "card_payments": payments, "money_left": left, "health": "short"}])
        };
        let first = json!({"month": "2027-02", "figures": figures("10", "-89.5")});
        assert_eq!(months[0], first);
        let second = json!({"month": "2027-03", "figures": figures("0", "-129.5")});
        assert_eq!(months[1], second);
    }

    #[tokio::test]
    async fn unfinished_items_are_carried_over_from_their_versions() {
        let one = |id: i64, version: i64| json!([{"id": id, "expected_version": version}]);
        let two = json!([{"id": 6, "expected_version": 2}, {"id": 8, "expected_version": 2}]);
        let twice = json!([{"id": 6, "expected_version": 2}, {"id": 6, "expected_version": 2}]);
        let moved = json!([{"id": 6, "version": 3}, {"id": 8, "version": 3}]);
        for (month, items, status, answer) in [
            ("2027-01", two.clone(), 200, moved),
            ("2027-02", two, 409, json!("budget_month_not_current")),
            ("2027-1", one(6, 2), 400, json!("validation_error")),
            ("2027-01", one(6, 1), 409, json!("budget_version_conflict")),
            (
                "2027-01",
                one(5, 1),
                409,
                json!("budget_nothing_to_carry_over"),
            ),
            ("2027-01", one(7, 1), 404, json!("not_found")),
            ("2027-01", one(6, 0), 400, json!("validation_error")),
            ("2027-01", twice, 400, json!("validation_error")),
            ("2027-01", json!([]), 400, json!("validation_error")),
        ] {
            let uri = format!("/v1/budgets/{month}/carry-overs");
            let sent = json!({"items": items});
            let (actual, body) = request("POST", &uri, sent.clone()).await;
            let shown = match actual {
                200 => &body["data"],
                _ => &body["error"]["code"],
            };
            assert_eq!((actual, shown), (status, &answer), "{month} {sent}");
        }
    }

    #[tokio::test]
    async fn settings_say_that_setup_is_required() {
        let (status, body) = request("GET", "/v1/budget-settings", Value::Null).await;
        assert_eq!(status, 200);
        assert_eq!(
            body["data"],
            json!({"setup_required": true, "timezone": null, "current_month": null})
        );
    }

    #[tokio::test]
    async fn changes_answer_with_the_month_and_its_version() {
        let roles = json!([{"account_id": 7, "role": "available"}]);
        let setup = json!({"timezone": "America/Mexico_City", "account_roles": roles});
        let started = json!({"month": "2027-01", "version": 1});
        let (status, body) = request("POST", "/v1/budget-settings", setup).await;
        assert_eq!((status, &body["data"]), (201, &started));
        let month = json!({"month": "2027-01", "account_roles": roles});
        let (status, body) = request("POST", "/v1/budgets", month).await;
        assert_eq!((status, &body["data"]), (201, &started));
        let change = json!({"role": "reserve", "expected_version": 3});
        let (status, body) = request("PATCH", "/v1/budgets/2027-01/accounts/7", change).await;
        assert_eq!(status, 200);
        assert_eq!(body["data"], json!({"month": "2027-01", "version": 4}));
    }

    #[tokio::test]
    async fn refused_requests_say_why() {
        let role = "/v1/budgets/2027-01/accounts/7";
        let other_account = "/v1/budgets/2027-01/accounts/8";
        let choice = |id: i64, role: &str| json!({"account_id": id, "role": role});
        let start = |roles: Value| json!({"month": "2027-01", "account_roles": roles});
        let setup = |zone: &str| json!({"timezone": zone, "account_roles": []});
        let change = |role: &str, version: i64| json!({"role": role, "expected_version": version});
        for (method, uri, body, status, code) in [
            (
                "GET",
                "/v1/budgets/2027-02",
                Value::Null,
                409,
                "budget_month_not_current",
            ),
            (
                "GET",
                "/v1/budgets/2027-13",
                Value::Null,
                400,
                "validation_error",
            ),
            (
                "GET",
                "/v1/budgets/2027-1",
                Value::Null,
                400,
                "validation_error",
            ),
            (
                "GET",
                "/v1/budgets/+027-01",
                Value::Null,
                400,
                "validation_error",
            ),
            (
                "POST",
                "/v1/budget-settings",
                setup("UTC"),
                400,
                "validation_error",
            ),
            (
                "POST",
                "/v1/budgets",
                json!({"month": "2027-01"}),
                409,
                "budget_roles_required",
            ),
            (
                "POST",
                "/v1/budgets",
                start(json!([choice(7, "savings")])),
                400,
                "validation_error",
            ),
            (
                "POST",
                "/v1/budgets",
                start(json!([choice(0, "reserve")])),
                400,
                "validation_error",
            ),
            (
                "POST",
                "/v1/budgets",
                start(json!([choice(7, "reserve"), choice(7, "excluded")])),
                400,
                "validation_error",
            ),
            ("PATCH", role, change("savings", 3), 400, "validation_error"),
            ("PATCH", role, change("reserve", 0), 400, "validation_error"),
            (
                "PATCH",
                role,
                json!({"role": "reserve"}),
                400,
                "validation_error",
            ),
            (
                "PATCH",
                role,
                change("reserve", 2),
                409,
                "budget_version_conflict",
            ),
            (
                "PATCH",
                other_account,
                change("reserve", 3),
                404,
                "not_found",
            ),
        ] {
            let (actual, answer) = request(method, uri, body).await;
            assert_eq!(
                (actual, &answer["error"]["code"]),
                (status, &json!(code)),
                "{method} {uri}"
            );
        }
        let (_, answer) = request("POST", "/v1/budgets", start(json!([]))).await;
        assert_eq!(
            answer["error"]["fields"],
            json!([{"field": "account_roles", "message": "Account 7 needs a role"}])
        );
    }

    fn rent() -> Value {
        json!({"type": "expense", "name": "Rent", "category_id": 9, "currency_id": 1,
            "amount": "40.50", "expected_date": "2027-01-05"})
    }

    /// `body` with one field replaced or added.
    fn with(mut body: Value, name: &str, value: Value) -> Value {
        body[name] = value;
        body
    }

    #[tokio::test]
    async fn items_are_added_changed_and_removed() {
        let items = "/v1/budgets/2027-01/items";
        let left_out = with(
            with(rent(), "included", json!(false)),
            "name",
            json!("Left out"),
        );
        for body in [rent(), left_out] {
            let (status, body) = request("POST", items, body).await;
            assert_eq!(
                (status, &body["data"]),
                (201, &json!({"id": 5, "version": 1}))
            );
        }
        let exclude = json!({"included": false, "expected_version": 1});
        let everything = json!({"type": "income", "name": "Salary", "category_id": 3, "currency_id": 2,
            "amount": "700", "expected_date": "2027-01-31", "included": true, "from_now_on": true, "expected_version": 1});
        for body in [exclude, everything] {
            let (status, body) = request("PATCH", "/v1/budget-items/5", body).await;
            assert_eq!(
                (status, &body["data"]),
                (200, &json!({"id": 5, "version": 2}))
            );
        }
        let uri = "/v1/budget-items/5?expected_version=1";
        assert_eq!(
            request("DELETE", uri, Value::Null).await,
            (204, Value::Null)
        );
    }

    #[tokio::test]
    async fn refused_item_requests_say_why() {
        let items = "/v1/budgets/2027-01/items";
        let item = "/v1/budget-items/5";
        let change = |name: &str, value: Value| with(json!({"expected_version": 1}), name, value);
        let exclude = |version: i64| json!({"included": false, "expected_version": version});
        let mut unnamed = rent();
        unnamed.as_object_mut().unwrap().remove("name");
        for (method, uri, body, status, code, at) in [
            // Valid JSON that leaves a required field out now names that field.
            (
                "POST",
                items,
                unnamed,
                400,
                "validation_error",
                Some("name"),
            ),
            (
                "POST",
                items,
                with(rent(), "note", json!("x")),
                400,
                "invalid_json",
                None,
            ),
            (
                "POST",
                items,
                with(rent(), "type", json!("transfer")),
                400,
                "validation_error",
                Some("type"),
            ),
            (
                "POST",
                items,
                with(rent(), "amount", json!("1e3")),
                400,
                "validation_error",
                Some("amount"),
            ),
            (
                "POST",
                items,
                with(rent(), "expected_date", json!("2027-1-5")),
                400,
                "validation_error",
                Some("expected_date"),
            ),
            (
                "POST",
                items,
                with(rent(), "expected_date", json!("2027-02-01")),
                400,
                "validation_error",
                Some("expected_date"),
            ),
            (
                "POST",
                items,
                with(rent(), "category_id", json!(8)),
                400,
                "category_unavailable",
                None,
            ),
            (
                "POST",
                "/v1/budgets/2027-1/items",
                rent(),
                400,
                "validation_error",
                Some("month"),
            ),
            (
                "PATCH",
                item,
                json!({"included": false}),
                400,
                "validation_error",
                Some("expected_version"),
            ),
            (
                "PATCH",
                item,
                json!({"expected_version": 1}),
                400,
                "validation_error",
                Some("input"),
            ),
            (
                "PATCH",
                item,
                change("name", Value::Null),
                400,
                "invalid_json",
                None,
            ),
            (
                "PATCH",
                item,
                change("amount", json!("x")),
                400,
                "validation_error",
                Some("amount"),
            ),
            (
                "PATCH",
                item,
                exclude(0),
                400,
                "validation_error",
                Some("expected_version"),
            ),
            (
                "PATCH",
                item,
                exclude(2),
                409,
                "budget_version_conflict",
                None,
            ),
            (
                "PATCH",
                "/v1/budget-items/6",
                exclude(1),
                404,
                "not_found",
                None,
            ),
            (
                "DELETE",
                item,
                Value::Null,
                400,
                "validation_error",
                Some("expected_version"),
            ),
            (
                "DELETE",
                "/v1/budget-items/5?expected_version=0",
                Value::Null,
                400,
                "validation_error",
                Some("expected_version"),
            ),
            (
                "DELETE",
                "/v1/budget-items/5?expected_version=2",
                Value::Null,
                409,
                "budget_version_conflict",
                None,
            ),
            (
                "PATCH",
                item,
                with(exclude(1), "from_now_on", json!(true)),
                409,
                "budget_item_does_not_repeat",
                None,
            ),
            (
                "DELETE",
                "/v1/budget-items/5?expected_version=1&from_now_on=true",
                Value::Null,
                409,
                "budget_item_does_not_repeat",
                None,
            ),
            (
                "DELETE",
                "/v1/budget-items/6?expected_version=1",
                Value::Null,
                404,
                "not_found",
                None,
            ),
        ] {
            let sent = format!("{method} {uri} {body}");
            let (actual, answer) = request(method, uri, body).await;
            let error = &answer["error"];
            assert_eq!((actual, &error["code"]), (status, &json!(code)), "{sent}");
            assert_eq!(error["fields"][0]["field"].as_str(), at, "{sent}");
        }
    }

    #[tokio::test]
    async fn links_are_added_listed_and_removed() {
        let links = "/v1/budget-items/5/links";
        let body = json!({"transaction_id": 11, "amount": "25.50"});
        let (status, body) = request("POST", links, body).await;
        assert_eq!((status, &body["data"]), (201, &json!({"id": 21})));
        let last = json!({"transaction_id": 11, "amount": "25.50", "final_payment": true});
        let (status, body) = request("POST", links, last).await;
        assert_eq!((status, &body["data"]), (201, &json!({"id": 23})));
        let uri = "/v1/transactions/11/budget-links";
        let (status, body) = request("GET", uri, Value::Null).await;
        assert_eq!(status, 200);
        assert_eq!(
            body["data"],
            json!({"unlinked_amount": "25.5", "links": [{"id": 21, "item_id": 5, "item_name": "Rent",
                "month": "2027-01", "item_removed": false, "amount": "15"}],
                "linkable_items": [{"id": 6, "name": "Food", "month": "2027-01", "expected_date": "2027-01-31"}]})
        );
        let uri = "/v1/budget-items/5/linkable-transactions";
        let (status, body) = request("GET", uri, Value::Null).await;
        assert_eq!(status, 200);
        assert_eq!(
            body,
            json!({"data": [{"id": 11, "account_name": "Bank", "description": "January rent",
                    "transaction_date": "2026-12-30T18:00:00+00:00", "amount": "40.5", "unlinked_amount": "25.5"}],
                "pagination": {"limit": 50, "offset": 0, "has_more": false}})
        );
        let (_, body) = request("GET", &format!("{uri}?limit=1"), Value::Null).await;
        assert_eq!(body["pagination"]["has_more"], json!(true));
        let removed = request("DELETE", "/v1/budget-links/21", Value::Null).await;
        assert_eq!(removed, (204, Value::Null));
    }

    #[tokio::test]
    async fn refused_link_requests_say_why() {
        let link = |transaction: i64, amount: &str| json!({"transaction_id": transaction, "amount": amount});
        let list = "/v1/budget-items/5/linkable-transactions";
        for (method, uri, body, status, code) in [
            (
                "POST",
                "5/links",
                link(11, "25.51"),
                409,
                "budget_link_too_large",
            ),
            ("POST", "5/links", link(12, "1"), 404, "not_found"),
            ("POST", "6/links", link(11, "1"), 404, "not_found"),
            ("POST", "5/links", link(0, "1"), 400, "validation_error"),
            ("POST", "5/links", link(11, "1e3"), 400, "validation_error"),
            (
                "POST",
                "5/links",
                json!({"transaction_id": 11}),
                400,
                "validation_error",
            ),
            ("POST", "x/links", link(11, "1"), 400, "validation_error"),
        ] {
            let (actual, answer) = request(method, &format!("/v1/budget-items/{uri}"), body).await;
            assert_eq!(
                (actual, &answer["error"]["code"]),
                (status, &json!(code)),
                "{uri}"
            );
        }
        for (method, uri, status) in [
            ("GET", format!("{list}?limit=0"), 400),
            ("GET", format!("{list}?limit=101"), 400),
            ("GET", format!("{list}?offset=-1"), 400),
            ("GET", format!("{list}?sort=x"), 400),
            ("GET", "/v1/transactions/12/budget-links".into(), 404),
            ("DELETE", "/v1/budget-links/22".into(), 404),
        ] {
            let (actual, _) = request(method, &uri, Value::Null).await;
            assert_eq!(actual, status, "{method} {uri}");
        }
    }
}
