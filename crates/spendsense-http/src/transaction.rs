use crate::{
    AppState,
    auth::AuthenticatedProfile,
    error::{ApiError, DataEnvelope, FieldError, RequestId},
    validation::{ValidateInput, ValidatedJson},
};
use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State, rejection::QueryRejection},
    http::{HeaderMap, StatusCode},
    routing::get,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize};
use spendsense_app::{account::parse_money, transaction::*};
use std::sync::Arc;

fn kind_schema() -> utoipa::openapi::schema::Object {
    use utoipa::openapi::schema::{ObjectBuilder, Type};
    ObjectBuilder::new()
        .schema_type(Type::String)
        .enum_values(Some(["income", "expense", "adjustment"]))
        .build()
}
fn history_kind_schema() -> utoipa::openapi::schema::Object {
    use utoipa::openapi::schema::{ObjectBuilder, Type};
    ObjectBuilder::new()
        .schema_type(Type::String)
        .enum_values(Some([
            "income",
            "expense",
            "adjustment",
            "transfer_in",
            "transfer_out",
        ]))
        .build()
}
fn direction_schema() -> utoipa::openapi::schema::Object {
    use utoipa::openapi::schema::{ObjectBuilder, SchemaType, Type};
    ObjectBuilder::new()
        .schema_type(SchemaType::Array(vec![Type::String, Type::Null]))
        .enum_values(Some([
            serde_json::json!("increase"),
            serde_json::json!("decrease"),
            serde_json::Value::Null,
        ]))
        .build()
}
fn sort_schema() -> utoipa::openapi::schema::Object {
    use utoipa::openapi::schema::{ObjectBuilder, Type};
    ObjectBuilder::new()
        .schema_type(Type::String)
        .enum_values(Some(["date_desc", "date_asc"]))
        .build()
}

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/v1/transactions", get(list).post(create))
        .route(
            "/v1/transactions/{transactionId}",
            get(detail).patch(update).delete(delete),
        )
}
#[derive(Clone, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct CreateTransaction {
    account_id: i64,
    currency_id: i64,
    #[serde(rename = "type")]
    #[schema(schema_with=kind_schema)]
    kind: String,
    category_id: Option<i64>,
    #[schema(schema_with=direction_schema)]
    adjustment_direction: Option<String>,
    #[schema(example = "123.45")]
    amount: String,
    #[schema(example = "2026-11-12T10:00:00-06:00")]
    transaction_date: String,
    description: String,
    notes: Option<String>,
    installment_plan: Option<crate::credit_card::InstallmentPlanInput>,
    /// Links the whole transaction to this item, in any month. If either fails, nothing is saved.
    #[schema(minimum = 1)]
    budget_item_id: Option<i64>,
    /// Only with budget_item_id: nothing more will be paid or received for that item. It becomes paid,
    /// also when this is less than was left.
    #[serde(default)]
    #[schema(default = false)]
    final_payment: bool,
}
pub(crate) fn date(s: &str) -> Result<DateTime<Utc>, TransactionError> {
    DateTime::parse_from_rfc3339(s)
        .map(|d| d.to_utc())
        .map_err(|_| TransactionError::InvalidInput)
}
impl CreateTransaction {
    fn draft(&self) -> Result<TransactionDraft, TransactionError> {
        normalize_draft(TransactionDraft {
            account_id: self.account_id,
            currency_id: self.currency_id,
            kind: TransactionType::parse(&self.kind)?,
            category_id: self.category_id,
            adjustment_direction: self
                .adjustment_direction
                .as_deref()
                .map(AdjustmentDirection::parse)
                .transpose()?,
            amount: parse_money(&self.amount).map_err(|_| TransactionError::InvalidInput)?,
            transaction_date: date(&self.transaction_date)?,
            description: self.description.clone(),
            notes: self.notes.clone(),
        })
    }
}
pub(crate) fn field(name: &str, message: &str) -> FieldError {
    FieldError {
        field: name.into(),
        message: message.into(),
    }
}
/// For a refusal that no single field explains.
fn fields() -> Vec<FieldError> {
    vec![field(
        "input",
        "Some of these values cannot be used together",
    )]
}
pub(crate) const AMOUNT: &str =
    "Must be a plain number above zero, with at most 4 decimals and 15 digits before them";
pub(crate) const DATE: &str = "Must be a date and time with its time zone";
pub(crate) const DESCRIPTION: &str = "Must have 1 to 300 characters";
pub(crate) const NOTES: &str = "Must have at most 4000 characters";
pub(crate) const ID: &str = "Must be a positive whole number";

/// Says which fields a refused request got wrong. It never decides whether the request is valid:
/// `draft`, `patch` and `filter` do, with the rules of the app. This only names the field.
#[derive(Default)]
pub(crate) struct Explain(pub(crate) Vec<FieldError>);
impl Explain {
    pub(crate) fn check(&mut self, ok: bool, name: &str, message: &str) {
        if !ok && !self.0.iter().any(|e| e.field == name) {
            self.0.push(field(name, message));
        }
    }
    pub(crate) fn id(&mut self, name: &str, value: Option<i64>) {
        self.check(value.is_none_or(|v| valid_id(v).is_ok()), name, ID);
    }
    pub(crate) fn amount(&mut self, name: &str, value: Option<&str>) {
        let ok = value.is_none_or(|v| parse_money(v).is_ok_and(|v| validate_amount(&v, 4).is_ok()));
        self.check(ok, name, AMOUNT);
    }
    pub(crate) fn date(&mut self, name: &str, value: Option<&str>) {
        self.check(value.is_none_or(|v| date(v).is_ok()), name, DATE);
    }
    pub(crate) fn description(&mut self, value: Option<&str>) {
        let ok = value.is_none_or(|v| spendsense_app::account::normalize_text(v, 300).is_ok());
        self.check(ok, "description", DESCRIPTION);
    }
    pub(crate) fn notes(&mut self, value: Option<&str>) {
        let ok = value.is_none_or(|v| validate_notes(v).is_ok());
        self.check(ok, "notes", NOTES);
    }
    /// The fields found, or the general message when none of them explains the refusal.
    pub(crate) fn done(self) -> Vec<FieldError> {
        if self.0.is_empty() { fields() } else { self.0 }
    }
}
const KIND: &str = "Must be income, expense or adjustment";
const DIRECTION: &str = "Must be increase or decrease";
impl ValidateInput for CreateTransaction {
    fn validate(&self) -> Vec<FieldError> {
        let plan_fits = self
            .installment_plan
            .as_ref()
            .is_none_or(|p| self.kind == "expense" && p.input().is_ok());
        let item = self.budget_item_id.is_none_or(|id| valid_id(id).is_ok());
        if self.draft().is_ok() && item && plan_fits {
            return vec![];
        }
        let mut found = Explain::default();
        found.id("account_id", Some(self.account_id));
        found.id("currency_id", Some(self.currency_id));
        found.id("category_id", self.category_id);
        found.id("budget_item_id", self.budget_item_id);
        let kind = TransactionType::parse(&self.kind).ok();
        found.check(kind.is_some(), "type", KIND);
        let direction = self.adjustment_direction.as_deref();
        let known = direction.is_none_or(|d| AdjustmentDirection::parse(d).is_ok());
        found.check(known, "adjustment_direction", DIRECTION);
        match kind {
            Some(TransactionType::Adjustment) => {
                let message = "An adjustment has no category";
                found.check(self.category_id.is_none(), "category_id", message);
                let message = "An adjustment needs a direction";
                found.check(direction.is_some(), "adjustment_direction", message);
            }
            Some(_) => {
                let message = "Income and expenses need a category";
                found.check(self.category_id.is_some(), "category_id", message);
                let message = "Only an adjustment has a direction";
                found.check(direction.is_none(), "adjustment_direction", message);
            }
            None => {}
        }
        found.amount("amount", Some(&self.amount));
        found.date("transaction_date", Some(&self.transaction_date));
        found.description(Some(&self.description));
        found.notes(self.notes.as_deref());
        let message = "Only an expense can be paid in installments, with a valid plan";
        found.check(plan_fits, "installment_plan", message);
        found.done()
    }
}
// Deserialization runs only for present keys: explicit null is accepted only if T is Option.
#[derive(Clone, Debug, Default)]
pub(crate) enum Input<T> {
    #[default]
    Missing,
    Value(T),
}
impl<'de, T: Deserialize<'de>> Deserialize<'de> for Input<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        T::deserialize(d).map(Self::Value)
    }
}
impl<T> Input<T> {
    pub(crate) fn optional(self) -> Option<T> {
        match self {
            Self::Missing => None,
            Self::Value(v) => Some(v),
        }
    }
}
impl<T> Input<Option<T>> {
    pub(crate) fn nullable(self) -> NullablePatch<T> {
        match self {
            Self::Missing => NullablePatch::Keep,
            Self::Value(v) => NullablePatch::Set(v),
        }
    }
}
#[derive(Clone, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct PatchTransaction {
    #[serde(default)]
    #[schema(value_type=i64,required=false)]
    account_id: Input<i64>,
    #[serde(default)]
    #[schema(value_type=i64,required=false)]
    currency_id: Input<i64>,
    #[serde(default, rename = "type")]
    #[schema(schema_with=kind_schema,required=false)]
    kind: Input<String>,
    #[serde(default)]
    #[schema(value_type=Option<i64>)]
    category_id: Input<Option<i64>>,
    #[serde(default)]
    #[schema(schema_with=direction_schema,required=false)]
    adjustment_direction: Input<Option<String>>,
    #[serde(default)]
    #[schema(value_type=String,required=false)]
    amount: Input<String>,
    #[serde(default)]
    #[schema(value_type=String,required=false)]
    transaction_date: Input<String>,
    #[serde(default)]
    #[schema(value_type=String,required=false)]
    description: Input<String>,
    #[serde(default)]
    #[schema(value_type=Option<String>)]
    notes: Input<Option<String>>,
}
impl PatchTransaction {
    fn patch(self) -> Result<TransactionPatch, TransactionError> {
        let direction = match self.adjustment_direction.nullable() {
            NullablePatch::Keep => NullablePatch::Keep,
            NullablePatch::Set(v) => {
                NullablePatch::Set(v.as_deref().map(AdjustmentDirection::parse).transpose()?)
            }
        };
        let p = TransactionPatch {
            account_id: self.account_id.optional(),
            currency_id: self.currency_id.optional(),
            kind: self
                .kind
                .optional()
                .as_deref()
                .map(TransactionType::parse)
                .transpose()?,
            category_id: self.category_id.nullable(),
            adjustment_direction: direction,
            amount: self
                .amount
                .optional()
                .as_deref()
                .map(parse_money)
                .transpose()
                .map_err(|_| TransactionError::InvalidInput)?,
            transaction_date: self
                .transaction_date
                .optional()
                .as_deref()
                .map(date)
                .transpose()?,
            description: self.description.optional(),
            notes: self.notes.nullable(),
        };
        p.validate()?;
        Ok(p)
    }
}
impl ValidateInput for PatchTransaction {
    fn validate(&self) -> Vec<FieldError> {
        let v = self.clone();
        if v.clone().patch().is_ok() {
            return vec![];
        }
        let mut found = Explain::default();
        found.id("account_id", v.account_id.optional());
        found.id("currency_id", v.currency_id.optional());
        found.id("category_id", v.category_id.optional().flatten());
        let kind = v.kind.optional();
        let known = kind.is_none_or(|k| TransactionType::parse(&k).is_ok());
        found.check(known, "type", KIND);
        let direction = v.adjustment_direction.optional().flatten();
        let known = direction.is_none_or(|d| AdjustmentDirection::parse(&d).is_ok());
        found.check(known, "adjustment_direction", DIRECTION);
        found.amount("amount", v.amount.optional().as_deref());
        found.date("transaction_date", v.transaction_date.optional().as_deref());
        found.description(v.description.optional().as_deref());
        found.notes(v.notes.optional().flatten().as_deref());
        if found.0.is_empty() {
            return vec![field("input", "Send at least one change")];
        }
        found.done()
    }
}
#[derive(Deserialize, utoipa::IntoParams)]
#[serde(deny_unknown_fields)]
pub(crate) struct ListQuery {
    account_id: Option<i64>,
    currency_id: Option<i64>,
    category_id: Option<i64>,
    #[serde(rename = "type")]
    #[param(rename="type",schema_with=history_kind_schema)]
    kind: Option<String>,
    from: Option<String>,
    to: Option<String>,
    #[param(minimum = 1, maximum = 100, example = 50)]
    limit: Option<i64>,
    #[param(minimum = 0, example = 0)]
    offset: Option<i64>,
    #[param(schema_with=sort_schema)]
    sort: Option<String>,
}
/// Names what is wrong with a period or a page of a list.
pub(crate) fn explain_filter(
    from: Option<&str>,
    to: Option<&str>,
    ids: [(&str, Option<i64>); 3],
) -> Explain {
    let mut found = Explain::default();
    for (name, value) in ids {
        found.id(name, value);
    }
    found.date("from", from);
    found.date("to", to);
    if let (Some(Ok(from)), Some(Ok(to))) = (from.map(date), to.map(date)) {
        found.check(from < to, "to", "Must be after from");
    }
    found
}
impl ListQuery {
    fn filter(self) -> Result<TransactionFilter, Vec<FieldError>> {
        let sort = match self.sort.as_deref().unwrap_or("date_desc") {
            "date_desc" => Some(DateSort::Desc),
            "date_asc" => Some(DateSort::Asc),
            _ => None,
        };
        let kind = self.kind.as_deref().map(TransactionType::parse_stored);
        let valid = || {
            let f = TransactionFilter {
                account_id: self.account_id,
                currency_id: self.currency_id,
                category_id: self.category_id,
                kind: kind.clone().transpose()?,
                from: self.from.as_deref().map(date).transpose()?,
                to: self.to.as_deref().map(date).transpose()?,
                limit: self.limit.unwrap_or(50),
                offset: self.offset.unwrap_or(0),
                sort: sort.ok_or(TransactionError::InvalidInput)?,
            };
            f.validate()?;
            Ok::<_, TransactionError>(f)
        };
        valid().map_err(|_| {
            let ids = [
                ("account_id", self.account_id),
                ("currency_id", self.currency_id),
                ("category_id", self.category_id),
            ];
            let mut found = explain_filter(self.from.as_deref(), self.to.as_deref(), ids);
            let message = "Must be income, expense, adjustment, transfer_in or transfer_out";
            found.check(kind.is_none_or(|k| k.is_ok()), "type", message);
            let limit = self.limit.is_none_or(valid_limit);
            found.check(limit, "limit", "Must be from 1 to 100");
            found.check(
                self.offset.is_none_or(valid_offset),
                "offset",
                "Must not be negative",
            );
            found.check(sort.is_some(), "sort", "Must be date_desc or date_asc");
            found.done()
        })
    }
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct TransactionResponse {
    id: i64,
    #[schema(required = true)]
    installment_plan: Option<crate::credit_card::PlanSummaryResponse>,
    #[schema(required = true)]
    credit_impact: Option<crate::credit_card::CreditImpactResponse>,
    warnings: Vec<crate::credit_card::WarningResponse>,
    #[schema(required = true)]
    transfer_id: Option<i64>,
    account_id: i64,
    currency_id: i64,
    #[serde(rename = "type")]
    #[schema(schema_with=history_kind_schema)]
    kind: String,
    #[schema(required = true)]
    category_id: Option<i64>,
    #[schema(required = true)]
    adjustment_direction: Option<String>,
    #[schema(example = "123.45")]
    amount: String,
    transaction_date: String,
    description: String,
    #[schema(required = true)]
    notes: Option<String>,
    is_opening_balance: bool,
    created_at: String,
    updated_at: String,
}
impl From<Transaction> for TransactionResponse {
    fn from(t: Transaction) -> Self {
        let v = t.fields;
        Self {
            id: t.id,
            installment_plan: t.installment_plan.map(Into::into),
            credit_impact: t.credit_impact.map(Into::into),
            warnings: t
                .warnings
                .into_iter()
                .map(|w| crate::credit_card::WarningResponse {
                    code: w.as_str(),
                    blocking: false,
                })
                .collect(),
            transfer_id: t.transfer_id,
            account_id: v.account_id,
            currency_id: v.currency_id,
            kind: v.kind.as_str().into(),
            category_id: v.category_id,
            adjustment_direction: v.adjustment_direction.map(|d| d.as_str().into()),
            amount: v.amount.normalized().to_plain_string(),
            transaction_date: v.transaction_date.to_rfc3339(),
            description: v.description,
            notes: v.notes,
            is_opening_balance: t.is_opening_balance,
            created_at: t.created_at.to_rfc3339(),
            updated_at: t.updated_at.to_rfc3339(),
        }
    }
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct Pagination {
    pub(crate) limit: i64,
    pub(crate) offset: i64,
    pub(crate) has_more: bool,
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct TransactionListEnvelope {
    data: Vec<TransactionResponse>,
    pagination: Pagination,
}
fn service(state: &AppState) -> &Transactions {
    state
        .transactions
        .as_ref()
        .expect("transaction router has a service")
}
pub(crate) fn invalid(id: RequestId) -> ApiError {
    ApiError::validation(id, fields())
}
pub(crate) fn path_id(raw: &str, id: RequestId) -> Result<i64, ApiError> {
    raw.parse::<i64>()
        .ok()
        .filter(|i| *i > 0)
        .ok_or_else(|| invalid(id))
}
pub(crate) fn key(headers: &HeaderMap, id: RequestId) -> Result<&str, ApiError> {
    if headers.get_all("idempotency-key").iter().count() != 1 {
        return Err(invalid(id));
    }
    let key = headers
        .get("idempotency-key")
        .and_then(|h| h.to_str().ok())
        .ok_or_else(|| invalid(id.clone()))?;
    validate_key(key).map_err(|_| invalid(id))?;
    Ok(key)
}
pub(crate) fn map_error(e: TransactionError, id: RequestId) -> ApiError {
    tracing::warn!(error = ?e, "financial request failed");
    let (status, code, message) = match e {
        TransactionError::Card(e) => return crate::credit_card::map_error(e, id),
        TransactionError::Budget(e) => return crate::budget::map_error(e.into(), id),
        TransactionError::InvalidInput => return invalid(id),
        TransactionError::Storage => return ApiError::internal(id),
        TransactionError::NotFound => (
            StatusCode::NOT_FOUND,
            "not_found",
            "Transaction or account not found",
        ),
        TransactionError::InvalidCategory => (
            StatusCode::BAD_REQUEST,
            "category_unavailable",
            "Category is unavailable or incompatible",
        ),
        TransactionError::AccountInactive => (
            StatusCode::CONFLICT,
            "account_inactive",
            "Account is inactive",
        ),
        TransactionError::AccountClosed => {
            (StatusCode::CONFLICT, "account_closed", "Account is closed")
        }
        TransactionError::SelfPersonRequired => (
            StatusCode::CONFLICT,
            "self_person_required",
            "An active self Person is required",
        ),
        TransactionError::CurrencyInactive => (
            StatusCode::CONFLICT,
            "currency_inactive",
            "Account currency is not active",
        ),
        TransactionError::TransferImmutable => (
            StatusCode::CONFLICT,
            "transfer_immutable",
            "Use the transfer endpoint to change both movements",
        ),
        TransactionError::OpeningImmutable => (
            StatusCode::CONFLICT,
            "opening_balance_immutable",
            "Opening entries are read-only",
        ),
        TransactionError::IdempotencyConflict => (
            StatusCode::CONFLICT,
            "idempotency_conflict",
            "Key was already used for different content",
        ),
        TransactionError::ConcurrentChange => (
            StatusCode::CONFLICT,
            "concurrent_change",
            "Transaction moved concurrently; retry the request",
        ),
    };
    ApiError::new(status, code, message, id)
}

#[utoipa::path(get,path="/v1/transactions",tag="Transactions",security(("bearer_auth"=[])),params(ListQuery),responses((status=200,description="Filtered history; default limit 50, newest first. from inclusive, to exclusive. Offset pages may shift during writes.",body=TransactionListEnvelope),(status=400,description="Invalid input or unavailable category",body=crate::error::ErrorEnvelope),(status=401,description="Bearer access token required",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=500,description="Internal error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn list(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    query: Result<Query<ListQuery>, QueryRejection>,
) -> Result<Json<TransactionListEnvelope>, ApiError> {
    let Query(q) = query.map_err(|_| invalid(id.clone()))?;
    let f = q
        .filter()
        .map_err(|fields| ApiError::validation(id.clone(), fields))?;
    let page = service(&state)
        .list(profile.user.id, f)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(TransactionListEnvelope {
        data: page.items.into_iter().map(Into::into).collect(),
        pagination: Pagination {
            limit: page.limit,
            offset: page.offset,
            has_more: page.has_more,
        },
    }))
}

#[utoipa::path(post,path="/v1/transactions",tag="Transactions",security(("bearer_auth"=[])),params(("Idempotency-Key"=String,Header,description="Required 1-128 ASCII letters/digits or -_.:; reuse for retries of the same create")),request_body(content=CreateTransaction,example=json!({"account_id":1,"currency_id":1,"type":"income","category_id":1,"amount":"1250.00","transaction_date":"2026-11-12T10:00:00-06:00","description":"Salary"})),responses((status=201,description="Created or original creation snapshot replayed. Keys retained indefinitely per user; normalized amounts and UTC instants compare equally.",body=DataEnvelope<TransactionResponse>,example=json!({"data":{"id":7,"transfer_id":null,"installment_plan":null,"credit_impact":null,"warnings":[],"account_id":1,"currency_id":1,"type":"income","category_id":1,"adjustment_direction":null,"amount":"1250","transaction_date":"2026-11-12T16:00:00+00:00","description":"Salary","notes":null,"is_opening_balance":false,"created_at":"2026-11-12T16:00:00+00:00","updated_at":"2026-11-12T16:00:00+00:00"}})),(status=400,description="Invalid input or unavailable category",body=crate::error::ErrorEnvelope),(status=401,description="Bearer access token required",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=500,description="Internal error",body=crate::error::ErrorEnvelope),(status=404,description="Missing or foreign account or budget item",body=crate::error::ErrorEnvelope),(status=409,description="Lifecycle, opening, idempotency or concurrent-change conflict, or with budget_item_id: budget_link_mismatch",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn create(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    headers: HeaderMap,
    ValidatedJson(body): ValidatedJson<CreateTransaction>,
) -> Result<(StatusCode, Json<DataEnvelope<TransactionResponse>>), ApiError> {
    let k = key(&headers, id.clone())?;
    let v = body.draft().map_err(|e| map_error(e, id.clone()))?;
    let installment_plan = body
        .installment_plan
        .as_ref()
        .map(|p| p.input())
        .transpose()
        .map_err(|e| crate::credit_card::map_error(e, id.clone()))?;
    let t = service(&state)
        .create_with_plan(
            profile.user.id,
            k,
            TransactionCreate {
                budget_item_id: body.budget_item_id,
                final_payment: body.final_payment,
                fields: v,
                installment_plan,
            },
        )
        .await
        .map_err(|e| map_error(e, id))?;
    Ok((StatusCode::CREATED, Json(DataEnvelope { data: t.into() })))
}

#[utoipa::path(get,path="/v1/transactions/{transactionId}",tag="Transactions",security(("bearer_auth"=[])),params(("transactionId"=i64,Path,description="Positive transaction ID")),responses((status=200,description="Transaction",body=DataEnvelope<TransactionResponse>),(status=400,description="Invalid input or unavailable category",body=crate::error::ErrorEnvelope),(status=401,description="Bearer access token required",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=500,description="Internal error",body=crate::error::ErrorEnvelope),(status=404,description="Missing or foreign resource",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn detail(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
) -> Result<Json<DataEnvelope<TransactionResponse>>, ApiError> {
    let t = service(&state)
        .get(profile.user.id, path_id(&raw, id.clone())?)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope { data: t.into() }))
}

#[utoipa::path(patch,path="/v1/transactions/{transactionId}",tag="Transactions",security(("bearer_auth"=[])),params(("transactionId"=i64,Path,description="Positive transaction ID")),request_body(content=PatchTransaction,example=json!({"type":"adjustment","category_id":null,"adjustment_direction":"decrease"})),responses((status=200,description="Transaction",body=DataEnvelope<TransactionResponse>),(status=400,description="Invalid input or unavailable category",body=crate::error::ErrorEnvelope),(status=401,description="Bearer access token required",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=500,description="Internal error",body=crate::error::ErrorEnvelope),(status=404,description="Missing or foreign resource",body=crate::error::ErrorEnvelope),(status=409,description="Lifecycle, opening or concurrent-change conflict, budget_has_links or budget_amount_below_links",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn update(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
    ValidatedJson(body): ValidatedJson<PatchTransaction>,
) -> Result<Json<DataEnvelope<TransactionResponse>>, ApiError> {
    let p = body.patch().map_err(|e| map_error(e, id.clone()))?;
    let t = service(&state)
        .update(profile.user.id, path_id(&raw, id.clone())?, p)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope { data: t.into() }))
}

#[utoipa::path(delete,path="/v1/transactions/{transactionId}",tag="Transactions",security(("bearer_auth"=[])),params(("transactionId"=i64,Path,description="Positive transaction ID")),responses((status=204,description="Soft deleted; repeated owned deletion succeeds with no content"),(status=400,description="Invalid input or unavailable category",body=crate::error::ErrorEnvelope),(status=401,description="Bearer access token required",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=500,description="Internal error",body=crate::error::ErrorEnvelope),(status=404,description="Missing or foreign resource",body=crate::error::ErrorEnvelope),(status=409,description="Lifecycle, opening, idempotency or concurrent-change conflict",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn delete(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
) -> Result<StatusCode, ApiError> {
    service(&state)
        .delete(profile.user.id, path_id(&raw, id.clone())?)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use axum::{body::Body, http::Request};
    use http_body_util::BodyExt;
    use spendsense_app::{
        DatabaseHealth, HealthError, Readiness,
        identity::{Identity, User},
    };
    use tower::ServiceExt;
    struct Ready;
    #[async_trait]
    impl DatabaseHealth for Ready {
        async fn check(&self) -> Result<(), HealthError> {
            Ok(())
        }
    }
    struct Store;
    fn row() -> Transaction {
        let d = CreateTransaction {
            account_id: 1,
            currency_id: 1,
            kind: "income".into(),
            category_id: Some(1),
            adjustment_direction: None,
            amount: "10.00".into(),
            transaction_date: "2026-11-12T16:00:00Z".into(),
            description: "Income".into(),
            notes: None,
            installment_plan: None,
            budget_item_id: None,
            final_payment: false,
        }
        .draft()
        .unwrap();
        Transaction {
            transfer_id: None,
            installment_plan: None,
            credit_impact: None,
            warnings: vec![],
            id: 7,
            fields: d,
            is_opening_balance: false,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }
    fn failure(id: i64) -> Result<(), TransactionError> {
        match id {
            404 => Err(TransactionError::NotFound),
            409 => Err(TransactionError::OpeningImmutable),
            _ => Ok(()),
        }
    }
    #[async_trait]
    impl TransactionStore for Store {
        async fn create_with_plan(
            &self,
            u: i64,
            key: &str,
            command: TransactionCreate,
        ) -> Result<Transaction, TransactionError> {
            if let Some(plan) = command.installment_plan {
                assert_eq!((u, key), (42, "test-key"));
                if plan.expected_settings_version != 1 {
                    return Err(TransactionError::Card(
                        spendsense_app::credit_card::CardError::VersionConflict,
                    ));
                }
                let mut v = row();
                v.fields = command.fields;
                let period = spendsense_app::credit_card::BillingPeriod::containing(
                    v.fields.transaction_date.date_naive(),
                    20,
                    &spendsense_app::credit_card::DueRule::DaysAfterClose { days: 20 },
                )
                .unwrap();
                v.installment_plan = Some(spendsense_app::credit_card::PlanSummary {
                    id: 51,
                    installment_count: plan.installment_count,
                    first_billing_date: plan.first_billing_date.unwrap_or(period.closing_date),
                });
                let impact = spendsense_app::credit_card::credit_impact(
                    Some(&20000.into()),
                    &0.into(),
                    &(-&v.fields.amount),
                );
                if impact.warns() {
                    v.warnings
                        .push(spendsense_app::credit_card::CardWarning::CreditLimitExceeded);
                }
                v.credit_impact = Some(impact);
                Ok(v)
            } else if command.budget_item_id.is_some_and(|id| id != 5) {
                Err(TransactionError::Budget(
                    spendsense_app::budget::BudgetRefusal::ItemNotFound,
                ))
            } else {
                self.create(u, key, command.fields).await
            }
        }

        async fn list(
            &self,
            u: i64,
            f: TransactionFilter,
        ) -> Result<TransactionPage, TransactionError> {
            assert_eq!(u, 42);
            Ok(TransactionPage {
                items: vec![row()],
                limit: f.limit,
                offset: f.offset,
                has_more: false,
            })
        }
        async fn get(&self, u: i64, id: i64) -> Result<Option<Transaction>, TransactionError> {
            assert_eq!(u, 42);
            failure(id)?;
            Ok(Some(row()))
        }
        async fn create(
            &self,
            u: i64,
            k: &str,
            d: TransactionDraft,
        ) -> Result<Transaction, TransactionError> {
            assert_eq!(u, 42);
            assert_eq!(k, "test-key");
            let mut t = row();
            t.fields = d;
            Ok(t)
        }
        async fn update(
            &self,
            u: i64,
            id: i64,
            p: TransactionPatch,
        ) -> Result<Transaction, TransactionError> {
            assert_eq!(u, 42);
            failure(id)?;
            let mut t = row();
            t.fields = p.apply_to(t.fields)?;
            Ok(t)
        }
        async fn delete(&self, u: i64, id: i64) -> Result<(), TransactionError> {
            assert_eq!(u, 42);
            failure(id)
        }
    }
    fn app() -> Router {
        let state = Arc::new(AppState {
            readiness: Arc::new(Readiness::new(Arc::new(Ready))),
            profiles: None,
            oidc: None,
            categories: None,
            reference_data: None,
            accounts: None,
            transactions: Some(Arc::new(Transactions::new(Arc::new(Store)))),
            transfers: None,
            dashboard: None,
        });
        let profile = AuthenticatedProfile {
            identity: Identity {
                issuer: "https://test.example/".into(),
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
        crate::build_router(state, routes().layer(Extension(profile)))
    }
    async fn request(
        method: &str,
        uri: &str,
        body: &str,
        with_key: bool,
    ) -> (StatusCode, serde_json::Value) {
        let mut req = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json");
        if with_key {
            req = req.header("Idempotency-Key", "test-key");
        }
        let res = app()
            .oneshot(req.body(Body::from(body.to_owned())).unwrap())
            .await
            .unwrap();
        let status = res.status();
        assert!(res.headers().contains_key("x-request-id"));
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let json = if bytes.is_empty() {
            serde_json::Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap()
        };
        (status, json)
    }
    const CREATE: &str = r#"{"account_id":1,"currency_id":1,"type":"income","category_id":1,"amount":"10.00","transaction_date":"2026-11-12T10:00:00-06:00","description":" Income "}"#;
    #[tokio::test]
    async fn financed_create_preserves_full_price_and_returns_schedule_identity() {
        let body = r#"{"account_id":1,"currency_id":1,"type":"expense","category_id":1,"amount":"12000.00","transaction_date":"2026-11-15T12:00:00-06:00","description":"Product","installment_plan":{"installment_count":12,"expected_settings_version":1}}"#;
        let (status, v) = request("POST", "/v1/transactions", body, true).await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(v["data"]["amount"], "12000");
        assert_eq!(v["data"]["installment_plan"]["id"], 51);
        assert_eq!(v["data"]["installment_plan"]["installment_count"], 12);
        assert_eq!(
            v["data"]["credit_impact"]["projected_available_credit"],
            "8000"
        );
        let (status, v) = request(
            "POST",
            "/v1/transactions",
            &body.replace("12000.00", "21000.00"),
            true,
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(v["data"]["warnings"][0]["code"], "credit_limit_exceeded");
        assert_eq!(v["data"]["warnings"][0]["blocking"], false);
        for invalid in [
            body.replace(":12,", ":121,"),
            body.replace("\"expense\"", "\"income\""),
            body.replace(
                "\"expected_settings_version\":1",
                "\"expected_settings_version\":0",
            ),
        ] {
            assert_eq!(
                request("POST", "/v1/transactions", &invalid, true).await.0,
                StatusCode::BAD_REQUEST
            );
        }
    }
    #[tokio::test]
    async fn routed_contract() {
        let (s, j) = request("POST", "/v1/transactions", CREATE, true).await;
        assert_eq!(s, 201);
        assert_eq!(j["data"]["amount"], "10");
        assert_eq!(j["data"]["description"], "Income");
        assert_eq!(j["data"]["transaction_date"], "2026-11-12T16:00:00+00:00");
        assert_eq!(
            request("POST", "/v1/transactions", CREATE, false).await.0,
            400
        );
        let (s,j)=request("GET","/v1/transactions?limit=2&sort=date_asc&account_id=1&currency_id=1&type=income&category_id=1&from=2026-11-12T00%3A00%3A00Z&to=2026-11-13T00%3A00%3A00Z","",false).await;
        assert_eq!(s, 200);
        assert_eq!(j["pagination"]["limit"], 2);
        assert_eq!(j["pagination"]["has_more"], false);
        for q in [
            "limit=0",
            "limit=101",
            "offset=-1",
            "sort=amount",
            "from=2026-11-12",
            "from=2026-11-13T00:00:00Z&to=2026-11-12T00:00:00Z",
            "unknown=x",
            "account_id=-1",
        ] {
            assert_eq!(
                request("GET", &format!("/v1/transactions?{q}"), "", false)
                    .await
                    .0,
                400,
                "{q}"
            );
        }
        assert_eq!(request("GET", "/v1/transactions/7", "", false).await.0, 200);
        assert_eq!(
            request("GET", "/v1/transactions/404", "", false).await.1["error"]["code"],
            "not_found"
        );
        assert_eq!(
            request("DELETE", "/v1/transactions/7", "", false).await,
            (StatusCode::NO_CONTENT, serde_json::Value::Null)
        );
        assert_eq!(
            request("DELETE", "/v1/transactions/409", "", false).await.1["error"]["code"],
            "opening_balance_immutable"
        );
    }
    #[tokio::test]
    async fn a_transaction_can_be_recorded_for_a_budget_item() {
        let with_item = |id: &str| CREATE.replace('{', &format!(r#"{{"budget_item_id":{id},"#));
        for (id, status) in [
            ("5", 201),
            ("null", 201),
            ("6", 404),
            ("0", 400),
            ("-5", 400),
        ] {
            let (actual, _) = request("POST", "/v1/transactions", &with_item(id), true).await;
            assert_eq!(actual, status, "{id}");
        }
        let last = |body: &str| body.replacen('{', r#"{"final_payment":true,"#, 1);
        for (body, status) in [(last(&with_item("5")), 201), (last(CREATE), 400)] {
            let (actual, _) = request("POST", "/v1/transactions", &body, true).await;
            assert_eq!(actual, status, "{body}");
        }
    }
    #[tokio::test]
    async fn a_refusal_names_the_field_that_is_wrong() {
        let long = "x".repeat(301);
        let cases = [
            (CREATE.replace("\"10.00\"", "\"0\""), "amount"),
            (CREATE.replace("\"10.00\"", "\"1.00001\""), "amount"),
            (
                CREATE.replace("\"10.00\"", "\"1000000000000000\""),
                "amount",
            ),
            (
                CREATE.replace("10:00:00-06:00", "10:00:00"),
                "transaction_date",
            ),
            (CREATE.replace(" Income ", "   "), "description"),
            (CREATE.replace(" Income ", &long), "description"),
            (CREATE.replace("\"category_id\":1,", ""), "category_id"),
            (CREATE.replace("\"income\"", "\"transfer_in\""), "type"),
            (
                CREATE.replace("\"income\"", "\"adjustment\""),
                "category_id",
            ),
            (
                CREATE.replace(
                    "\"category_id\":1,",
                    "\"category_id\":1,\"adjustment_direction\":\"up\",",
                ),
                "adjustment_direction",
            ),
        ];
        for (body, field) in cases {
            let (status, answer) = request("POST", "/v1/transactions", &body, true).await;
            assert_eq!(status, 400, "{body}");
            let fields = answer["error"]["fields"].as_array().unwrap();
            assert!(
                fields.iter().any(|f| f["field"] == field),
                "{body}: {answer}"
            );
            assert!(
                fields.iter().all(|f| f["field"] != "input"),
                "{body}: {answer}"
            );
        }
        // Only the amount is wrong, so only the amount is named.
        let body = CREATE.replace("\"10.00\"", "\"-5\"");
        let (_, answer) = request("POST", "/v1/transactions", &body, true).await;
        let fields = answer["error"]["fields"].as_array().unwrap();
        assert_eq!(fields.len(), 1, "{answer}");
        assert_eq!(fields[0]["message"], AMOUNT);

        for (body, field, message) in [
            (r#"{"amount":"-1"}"#, "amount", AMOUNT),
            (r#"{"description":" "}"#, "description", DESCRIPTION),
            (
                r#"{"transaction_date":"2026-11-12"}"#,
                "transaction_date",
                DATE,
            ),
            (r#"{"account_id":0}"#, "account_id", ID),
            ("{}", "input", "Send at least one change"),
        ] {
            let (status, answer) = request("PATCH", "/v1/transactions/7", body, false).await;
            assert_eq!(status, 400, "{body}");
            let expected = serde_json::json!([{"field": field, "message": message}]);
            assert_eq!(answer["error"]["fields"], expected, "{body}");
        }

        // A period that ends before it starts is about its dates, not about an amount.
        let backwards = "from=2026-11-13T00:00:00Z&to=2026-11-12T00:00:00Z";
        for (query, field) in [
            (backwards, "to"),
            ("from=2026-11-12", "from"),
            ("limit=0", "limit"),
            ("sort=newest", "sort"),
            ("type=card", "type"),
        ] {
            let url = format!("/v1/transactions?{query}");
            let (status, answer) = request("GET", &url, "", false).await;
            assert_eq!(status, 400, "{query}");
            let fields = answer["error"]["fields"].as_array().unwrap();
            assert_eq!(fields.len(), 1, "{query}: {answer}");
            assert_eq!(fields[0]["field"], field, "{query}: {answer}");
        }
    }
    #[tokio::test]
    async fn patch_null_and_input_validation() {
        let valid = r#"{"type":"adjustment","category_id":null,"adjustment_direction":"decrease","notes":null}"#;
        let (s, j) = request("PATCH", "/v1/transactions/7", valid, false).await;
        assert_eq!(s, 200);
        assert!(j["data"]["category_id"].is_null());
        assert_eq!(j["data"]["adjustment_direction"], "decrease");
        for b in [
            "{}",
            r#"{"amount":null}"#,
            r#"{"amount":10}"#,
            r#"{"amount":"-1"}"#,
            r#"{"type":"adjustment"}"#,
            r#"{"description":null}"#,
            r#"{"is_opening_balance":true}"#,
            r#"{"account_id":0}"#,
        ] {
            assert_eq!(
                request("PATCH", "/v1/transactions/7", b, false).await.0,
                400,
                "{b}"
            );
        }
        for b in [
            CREATE.replace("\"10.00\"", "10.00"),
            CREATE.replace("\"income\"", "\"transfer_in\""),
            CREATE.replace("10:00:00-06:00", "10:00:00"),
            CREATE.replace("\"category_id\":1,", ""),
        ] {
            assert_eq!(
                request("POST", "/v1/transactions", &b, true).await.0,
                400,
                "{b}"
            );
        }
        for key in ["", "space key", "é"] {
            assert!(validate_key(key).is_err());
        }
    }
    #[test]
    fn all_error_mappings() {
        use axum::response::IntoResponse;
        for (e, status) in [
            (TransactionError::Storage, 500),
            (TransactionError::InvalidInput, 400),
            (TransactionError::InvalidCategory, 400),
            (TransactionError::NotFound, 404),
            (TransactionError::AccountInactive, 409),
            (TransactionError::AccountClosed, 409),
            (TransactionError::SelfPersonRequired, 409),
            (TransactionError::CurrencyInactive, 409),
            (TransactionError::OpeningImmutable, 409),
            (TransactionError::IdempotencyConflict, 409),
            (TransactionError::ConcurrentChange, 409),
        ] {
            assert_eq!(
                map_error(e, RequestId("test".into()))
                    .into_response()
                    .status()
                    .as_u16(),
                status
            );
        }
    }
}
