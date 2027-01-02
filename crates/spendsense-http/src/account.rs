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
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use spendsense_app::account::{
    Account, AccountCreateOptions, AccountError, AccountFilter, AccountStatus, Accounts,
    AliasPatch, CurrencyChange, CurrencySetup, normalize_alias, normalize_text, parse_money,
    validate_currencies,
};
use std::sync::Arc;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/v1/accounts", get(list).post(create))
        .route("/v1/accounts/{accountId}", get(detail).patch(update))
        .route("/v1/accounts/{accountId}/deactivate", post(deactivate))
        .route("/v1/accounts/{accountId}/reactivate", post(reactivate))
        .route("/v1/accounts/{accountId}/close", post(close))
        .route("/v1/accounts/{accountId}/currencies", post(add_currency))
        .route(
            "/v1/accounts/{accountId}/currencies/{currencyId}",
            axum::routing::patch(reactivate_currency),
        )
        .route(
            "/v1/accounts/{accountId}/currencies/{currencyId}/make-primary",
            post(make_primary),
        )
        .route(
            "/v1/accounts/{accountId}/currencies/{currencyId}/deactivate",
            post(deactivate_currency),
        )
}
#[derive(Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct CurrencyInput {
    currency_id: i64,
    #[serde(default)]
    is_primary: bool,
    #[serde(default = "zero_balance")]
    opening_balance: String,
    opening_balance_at: Option<String>,
}
fn zero_balance() -> String {
    "0".into()
}
impl CurrencyInput {
    fn setup(&self) -> Result<CurrencySetup, AccountError> {
        Ok(CurrencySetup {
            currency_id: self.currency_id,
            is_primary: self.is_primary,
            opening_balance: parse_money(&self.opening_balance)?,
            opening_balance_at: self
                .opening_balance_at
                .as_deref()
                .map(|raw| {
                    DateTime::parse_from_rfc3339(raw)
                        .map(|d| d.with_timezone(&Utc))
                        .map_err(|_| AccountError::InvalidInput)
                })
                .transpose()?,
        })
    }
}
#[derive(Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct AddCurrency {
    currency_id: i64,
    #[serde(default = "zero_balance")]
    opening_balance: String,
    opening_balance_at: Option<String>,
}
impl AddCurrency {
    fn setup(&self) -> Result<CurrencySetup, AccountError> {
        CurrencyInput {
            currency_id: self.currency_id,
            is_primary: false,
            opening_balance: self.opening_balance.clone(),
            opening_balance_at: self.opening_balance_at.clone(),
        }
        .setup()
    }
}
impl ValidateInput for AddCurrency {
    fn validate(&self) -> Vec<FieldError> {
        if self.currency_id <= 0 || self.setup().is_err() {
            vec![field(
                "currency",
                "Invalid currency, decimal amount or RFC3339 timestamp",
            )]
        } else {
            vec![]
        }
    }
}
#[derive(Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReactivateCurrency {
    status: String,
}
impl ValidateInput for ReactivateCurrency {
    fn validate(&self) -> Vec<FieldError> {
        if self.status != "active" {
            vec![field("status", "Must be active")]
        } else {
            vec![]
        }
    }
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct CurrencyResponse {
    currency_id: i64,
    code: String,
    name: String,
    decimal_places: i16,
    status: String,
    is_primary: bool,
    balance: String,
}
#[derive(Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct CreateAccount {
    currencies: Vec<CurrencyInput>,
    name: String,
    alias: Option<String>,
    account_type_id: i64,
    credit_card_settings: Option<crate::credit_card::CardSettingsInput>,
}
#[derive(Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct UpdateAccount {
    name: Option<String>,
    #[serde(default, deserialize_with = "alias_patch")]
    #[schema(value_type=Option<String>,required=false)]
    alias: AliasPatch,
    account_type_id: Option<i64>,
}
fn alias_patch<'de, D: serde::Deserializer<'de>>(d: D) -> Result<AliasPatch, D::Error> {
    Option::<String>::deserialize(d).map(AliasPatch::Set)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ListQuery {
    category: Option<String>,
    account_type_id: Option<i64>,
    status: Option<String>,
    currency_id: Option<i64>,
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct AccountResponse {
    currencies: Vec<CurrencyResponse>,
    id: i64,
    name: String,
    #[schema(required = true)]
    alias: Option<String>,
    account_type_id: i64,
    account_type_name: String,
    category: String,
    status: String,
    #[schema(required = true)]
    credit_card_settings: Option<crate::credit_card::CardSettingsResponse>,
}
impl From<Account> for AccountResponse {
    fn from(a: Account) -> Self {
        Self {
            currencies: a
                .currencies
                .into_iter()
                .map(|v| CurrencyResponse {
                    currency_id: v.currency_id,
                    code: v.code,
                    name: v.name,
                    decimal_places: v.decimal_places,
                    status: v.status,
                    is_primary: v.is_primary,
                    balance: v
                        .balance
                        .with_scale(i64::from(v.decimal_places))
                        .to_plain_string(),
                })
                .collect(),
            credit_card_settings: a.credit_card_settings.map(Into::into),
            id: a.id,
            name: a.name,
            alias: a.alias,
            account_type_id: a.account_type_id,
            account_type_name: a.account_type_name,
            category: a.category,
            status: a.status.as_str().into(),
        }
    }
}
fn field(name: &str, message: &str) -> FieldError {
    FieldError {
        field: name.into(),
        message: message.into(),
    }
}
fn text_errors(name: Option<&str>, alias: Option<&str>, type_id: Option<i64>) -> Vec<FieldError> {
    let mut errors = Vec::new();
    if name.is_some_and(|n| normalize_text(n, 150).is_err()) {
        errors.push(field(
            "name",
            "Must contain 1–150 characters and no control characters",
        ));
    }
    if normalize_alias(alias).is_err() {
        errors.push(field(
            "alias",
            "Must contain at most 50 characters and no control characters",
        ));
    }
    if type_id.is_some_and(|id| id <= 0) {
        errors.push(field("account_type_id", "Must be a positive integer"));
    }
    errors
}
impl ValidateInput for CreateAccount {
    fn validate(&self) -> Vec<FieldError> {
        let mut errors = text_errors(
            Some(&self.name),
            self.alias.as_deref(),
            Some(self.account_type_id),
        );
        let setup = self
            .currencies
            .iter()
            .map(CurrencyInput::setup)
            .collect::<Result<Vec<_>, _>>();
        if setup.and_then(|v| validate_currencies(&v)).is_err() {
            errors.push(field("currencies", "Provide distinct currencies, exactly one primary, valid decimal amounts and RFC3339 timestamps"));
        }
        if self
            .credit_card_settings
            .as_ref()
            .is_some_and(|v| v.settings().is_err())
        {
            errors.push(field(
                "credit_card_settings",
                "Invalid limit or billing settings",
            ));
        }
        errors
    }
}
impl ValidateInput for UpdateAccount {
    fn validate(&self) -> Vec<FieldError> {
        let alias = match &self.alias {
            AliasPatch::Keep => None,
            AliasPatch::Set(v) => v.as_deref(),
        };
        let mut errors = text_errors(self.name.as_deref(), alias, self.account_type_id);
        if self.name.is_none()
            && matches!(self.alias, AliasPatch::Keep)
            && self.account_type_id.is_none()
        {
            errors.push(field("input", "Provide name, alias or account_type_id"));
        }
        errors
    }
}
fn service(state: &AppState) -> &Accounts {
    state
        .accounts
        .as_deref()
        .expect("account service is configured")
}
fn invalid(name: &str, id: RequestId) -> ApiError {
    ApiError::validation(id, vec![field(name, "Invalid value")])
}
fn account_id(raw: &str, id: RequestId) -> Result<i64, ApiError> {
    raw.parse::<i64>()
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| invalid("accountId", id))
}
fn map_error(e: AccountError, id: RequestId) -> ApiError {
    let (status, code, message) = match e {
        AccountError::Storage => return ApiError::internal(id),
        AccountError::BillingTimezoneUnavailable => {
            return ApiError::validation(
                id,
                vec![field(
                    "credit_card_settings.billing_timezone",
                    "Choose a billing timezone from GET /v1/timezones",
                )],
            );
        }
        AccountError::InvalidInput | AccountError::CardConfiguration => {
            return invalid("input", id);
        }
        AccountError::IdempotencyConflict => (
            StatusCode::CONFLICT,
            "idempotency_conflict",
            "Key was already used with different account content",
        ),
        AccountError::CardObligations => (
            StatusCode::CONFLICT,
            "card_obligations",
            "Resolve debt, unbilled charges and unpaid statements before closing the card",
        ),
        AccountError::CardImmutable => (
            StatusCode::CONFLICT,
            "card_configuration_immutable",
            "Card type and currency cannot be changed",
        ),
        AccountError::NotFound => (StatusCode::NOT_FOUND, "not_found", "Resource not found"),
        AccountError::SelfPersonRequired => (
            StatusCode::CONFLICT,
            "self_person_required",
            "An active self Person is required",
        ),
        AccountError::InvalidType => (
            StatusCode::BAD_REQUEST,
            "account_type_unavailable",
            "Account type is unavailable",
        ),
        AccountError::InvalidCurrency => (
            StatusCode::BAD_REQUEST,
            "currency_unavailable",
            "Currency is unavailable",
        ),
        AccountError::CurrencyExists => (
            StatusCode::CONFLICT,
            "currency_exists",
            "Currency is already configured",
        ),
        AccountError::CurrencyInactive => (
            StatusCode::CONFLICT,
            "currency_inactive",
            "Primary currency must be active",
        ),
        AccountError::PrimaryCurrency => (
            StatusCode::CONFLICT,
            "primary_currency",
            "Switch primary currency before deactivating",
        ),
        AccountError::LastCurrency => (
            StatusCode::CONFLICT,
            "last_active_currency",
            "At least one active currency is required",
        ),
        AccountError::NonzeroBalance => (
            StatusCode::CONFLICT,
            "nonzero_balance",
            "Currency balance must be zero before deactivation",
        ),
        AccountError::Closed => (
            StatusCode::CONFLICT,
            "account_closed",
            "Closed accounts cannot be changed",
        ),
        AccountError::Inactive => (
            StatusCode::CONFLICT,
            "account_inactive",
            "Account is inactive",
        ),
    };
    ApiError::new(status, code, message, id)
}
#[utoipa::path(get,path="/v1/accounts",tag="Accounts",security(("bearer_auth"=[])),
    description="Owned accounts with active/inactive currency positions and exact independent balances. Includes all statuses. Currency filter matches active positions; returns all positions. Ordered by name then ID.",
    params(("currency_id"=Option<i64>,Query,description="Active account currency ID"),("category"=Option<String>,Query,description="transactional, savings or credit"),("account_type_id"=Option<i64>,Query,description="Positive account type ID"),("status"=Option<String>,Query,description="active, inactive or closed")),
    responses((status=200,description="Owned accounts",body=DataEnvelope<Vec<AccountResponse>>),
        (status=400,description="validation_error",body=crate::error::ErrorEnvelope),
        (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
        (status=403,description="profile_required",body=crate::error::ErrorEnvelope),
        (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn list(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    query: Result<Query<ListQuery>, QueryRejection>,
) -> Result<Json<DataEnvelope<Vec<AccountResponse>>>, ApiError> {
    let Query(q) = query.map_err(|_| invalid("query", id.clone()))?;
    if q.category
        .as_deref()
        .is_some_and(|s| !matches!(s, "transactional" | "savings" | "credit"))
    {
        return Err(invalid("category", id));
    }
    if q.currency_id.is_some_and(|n| n <= 0) {
        return Err(invalid("currency_id", id));
    }
    if q.account_type_id.is_some_and(|n| n <= 0) {
        return Err(invalid("account_type_id", id));
    }
    let status = q
        .status
        .as_deref()
        .map(AccountStatus::parse)
        .transpose()
        .map_err(|_| invalid("status", id.clone()))?;
    let rows = service(&state)
        .list(
            profile.user.id,
            AccountFilter {
                category: q.category,
                account_type_id: q.account_type_id,
                status,
                currency_id: q.currency_id,
            },
        )
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope {
        data: rows.into_iter().map(Into::into).collect(),
    }))
}
#[utoipa::path(post,path="/v1/accounts",tag="Accounts",security(("bearer_auth"=[])),request_body(content=CreateAccount,example=json!({"name":"Wallet","account_type_id":1,"currencies":[{"currency_id":1,"is_primary":true,"opening_balance":"1500.00"},{"currency_id":2,"opening_balance":"-25.00","opening_balance_at":"2026-11-12T12:00:00Z"}]})),
    params(("Idempotency-Key"=Option<String>,Header,description="Required for credit-card creation; optional for other accounts. Reuse the same key and normalized intent after network failure.")),
    description="Create an active account atomically with required currencies, exactly one primary, and optional opening balances as decimal strings. Nonzero openings create auditable adjustments. Dates accept RFC3339 offsets and default to server UTC. Obtain type/currency IDs from reference data. Owner/status fields are rejected. Credit cards require credit_card_settings, exactly one zero-opening currency, and Idempotency-Key; identical retries replay the original account result.",
    responses((status=201,description="Account created",body=DataEnvelope<AccountResponse>),
        (status=400,description="invalid_json, validation_error, currency_unavailable or account_type_unavailable",body=crate::error::ErrorEnvelope),
        (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
        (status=409,description="self_person_required or idempotency_conflict",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn create(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    headers: HeaderMap,
    ValidatedJson(input): ValidatedJson<CreateAccount>,
) -> Result<(StatusCode, Json<DataEnvelope<AccountResponse>>), ApiError> {
    let key = headers
        .get("idempotency-key")
        .map(|_| crate::transaction::key(&headers, id.clone()).map(str::to_owned))
        .transpose()?;
    let settings = input
        .credit_card_settings
        .as_ref()
        .map(|s| s.settings())
        .transpose()
        .map_err(|e| crate::credit_card::map_error(e, id.clone()))?;
    let a = service(&state)
        .create_configured(
            profile.user.id,
            &input.name,
            input.alias.as_deref(),
            input.account_type_id,
            &input
                .currencies
                .iter()
                .map(CurrencyInput::setup)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| map_error(e, id.clone()))?,
            AccountCreateOptions {
                key,
                card_settings: settings,
            },
        )
        .await
        .map_err(|e| map_error(e, id))?;
    Ok((StatusCode::CREATED, Json(DataEnvelope { data: a.into() })))
}
#[utoipa::path(get,path="/v1/accounts/{accountId}",tag="Accounts",security(("bearer_auth"=[])),
    params(("accountId"=i64,Path,description="Positive account ID")),
    description="Read owned metadata, including inactive/closed accounts and retired type metadata. Missing and foreign IDs have identical responses. Includes all currency positions and independent ledger balances.",
    responses((status=200,description="Account metadata",body=DataEnvelope<AccountResponse>),(status=400,description="validation_error",body=crate::error::ErrorEnvelope),
        (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
        (status=404,description="not_found",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn detail(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
) -> Result<Json<DataEnvelope<AccountResponse>>, ApiError> {
    let aid = account_id(&raw, id.clone())?;
    let a = service(&state)
        .get(profile.user.id, aid)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope { data: a.into() }))
}
#[utoipa::path(patch,path="/v1/accounts/{accountId}",tag="Accounts",security(("bearer_auth"=[])),request_body=UpdateAccount,
    params(("accountId"=i64,Path,description="Positive account ID")),
    description="Edit active/inactive metadata atomically. Omitted alias is preserved; null/blank clears it. Null name/type are unchanged. No effective fields is invalid. Changed types must be available; unchanged retired type is allowed. Example: {\"alias\":null}. Closed accounts are read-only.",
    responses((status=200,description="Updated account",body=DataEnvelope<AccountResponse>),(status=400,description="invalid_json, validation_error or account_type_unavailable",body=crate::error::ErrorEnvelope),
        (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
        (status=404,description="not_found",body=crate::error::ErrorEnvelope),(status=409,description="account_closed",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn update(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
    ValidatedJson(input): ValidatedJson<UpdateAccount>,
) -> Result<Json<DataEnvelope<AccountResponse>>, ApiError> {
    let aid = account_id(&raw, id.clone())?;
    let a = service(&state)
        .update(
            profile.user.id,
            aid,
            input.name.as_deref(),
            input.alias,
            input.account_type_id,
        )
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope { data: a.into() }))
}
async fn change_status(
    state: Arc<AppState>,
    id: RequestId,
    profile: AuthenticatedProfile,
    raw: String,
    status: AccountStatus,
) -> Result<Json<DataEnvelope<AccountResponse>>, ApiError> {
    let aid = account_id(&raw, id.clone())?;
    let a = service(&state)
        .set_status(profile.user.id, aid, status)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope { data: a.into() }))
}

#[utoipa::path(post,path="/v1/accounts/{accountId}/deactivate",tag="Accounts",security(("bearer_auth"=[])),
    description="Idempotently deactivate an active/inactive account. Closed accounts reject this operation.",
    params(("accountId"=i64,Path,description="Positive account ID")),
    responses((status=200,description="Account status",body=DataEnvelope<AccountResponse>),(status=400,description="validation_error",body=crate::error::ErrorEnvelope),
        (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
        (status=404,description="not_found",body=crate::error::ErrorEnvelope),(status=409,description="account_closed",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn deactivate(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
) -> Result<Json<DataEnvelope<AccountResponse>>, ApiError> {
    change_status(state, id, profile, raw, AccountStatus::Inactive).await
}

#[utoipa::path(post,path="/v1/accounts/{accountId}/reactivate",tag="Accounts",security(("bearer_auth"=[])),
    description="Idempotently reactivate an active/inactive account. Closed accounts cannot reopen.",
    params(("accountId"=i64,Path,description="Positive account ID")),
    responses((status=200,description="Account status",body=DataEnvelope<AccountResponse>),(status=400,description="validation_error",body=crate::error::ErrorEnvelope),
        (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
        (status=404,description="not_found",body=crate::error::ErrorEnvelope),(status=409,description="account_closed",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn reactivate(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
) -> Result<Json<DataEnvelope<AccountResponse>>, ApiError> {
    change_status(state, id, profile, raw, AccountStatus::Active).await
}

#[utoipa::path(post,path="/v1/accounts/{accountId}/close",tag="Accounts",security(("bearer_auth"=[])),
    description="Terminal, idempotent closure preserves metadata and ownership. No balance precondition in this increment.",
    params(("accountId"=i64,Path,description="Positive account ID")),
    responses((status=200,description="Account status",body=DataEnvelope<AccountResponse>),(status=400,description="validation_error",body=crate::error::ErrorEnvelope),
        (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
        (status=404,description="not_found",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn close(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
) -> Result<Json<DataEnvelope<AccountResponse>>, ApiError> {
    change_status(state, id, profile, raw, AccountStatus::Closed).await
}

#[utoipa::path(post,path="/v1/accounts/{accountId}/currencies",tag="Accounts",security(("bearer_auth"=[])),
    description="Add a first-time active non-primary currency with an optional opening adjustment. Decimal strings; no duplicate pairs.",
    params(("accountId"=i64,Path,description="Owned account ID")),
    request_body(content=AddCurrency,example=json!({"currency_id":2,"opening_balance":"-25.00"})),
    responses((status=201,description="Updated complete account",body=DataEnvelope<AccountResponse>),
    (status=400,description="invalid_json, validation_error or currency_unavailable",body=crate::error::ErrorEnvelope),
    (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),
    (status=404,description="not_found",body=crate::error::ErrorEnvelope),
    (status=409,description="account_closed, account_inactive (an opening balance on an inactive account), currency_exists, currency_inactive, primary_currency, last_active_currency or nonzero_balance",body=crate::error::ErrorEnvelope),
    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn add_currency(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
    ValidatedJson(input): ValidatedJson<AddCurrency>,
) -> Result<(StatusCode, Json<DataEnvelope<AccountResponse>>), ApiError> {
    let aid = account_id(&raw, id.clone())?;
    let setup = input.setup().map_err(|e| map_error(e, id.clone()))?;
    let a = service(&state)
        .currency(profile.user.id, aid, CurrencyChange::Add(setup))
        .await
        .map_err(|e| map_error(e, id))?;
    Ok((StatusCode::CREATED, Json(DataEnvelope { data: a.into() })))
}

#[utoipa::path(patch,path="/v1/accounts/{accountId}/currencies/{currencyId}",tag="Accounts",security(("bearer_auth"=[])),
    description="Reactivate a configured currency using status active; preserves history without another opening.",
    params(("accountId"=i64,Path,description="Owned account ID"),("currencyId"=i64,Path,description="Configured currency ID")),
    request_body(content=ReactivateCurrency,example=json!({"status":"active"})),
    responses((status=200,description="Updated complete account",body=DataEnvelope<AccountResponse>),
    (status=400,description="invalid_json, validation_error or currency_unavailable",body=crate::error::ErrorEnvelope),
    (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),
    (status=404,description="not_found",body=crate::error::ErrorEnvelope),
    (status=409,description="account_closed, currency_exists, currency_inactive, primary_currency, last_active_currency or nonzero_balance",body=crate::error::ErrorEnvelope),
    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn reactivate_currency(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path((raw, currency)): Path<(String, String)>,
    ValidatedJson(_input): ValidatedJson<ReactivateCurrency>,
) -> Result<Json<DataEnvelope<AccountResponse>>, ApiError> {
    let aid = account_id(&raw, id.clone())?;
    let cid = currency
        .parse::<i64>()
        .ok()
        .filter(|v| *v > 0)
        .ok_or_else(|| invalid("currencyId", id.clone()))?;
    let a = service(&state)
        .currency(profile.user.id, aid, CurrencyChange::Reactivate(cid))
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope { data: a.into() }))
}

#[utoipa::path(post,path="/v1/accounts/{accountId}/currencies/{currencyId}/make-primary",tag="Accounts",security(("bearer_auth"=[])),
    description="Make an active currency primary atomically. Repeated calls are no-ops.",
    params(("accountId"=i64,Path,description="Owned account ID"),("currencyId"=i64,Path,description="Configured currency ID")),
    responses((status=200,description="Updated complete account",body=DataEnvelope<AccountResponse>),
    (status=400,description="invalid_json, validation_error or currency_unavailable",body=crate::error::ErrorEnvelope),
    (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),
    (status=404,description="not_found",body=crate::error::ErrorEnvelope),
    (status=409,description="account_closed, currency_exists, currency_inactive, primary_currency, last_active_currency or nonzero_balance",body=crate::error::ErrorEnvelope),
    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn make_primary(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path((raw, currency)): Path<(String, String)>,
) -> Result<Json<DataEnvelope<AccountResponse>>, ApiError> {
    let aid = account_id(&raw, id.clone())?;
    let cid = currency
        .parse::<i64>()
        .ok()
        .filter(|v| *v > 0)
        .ok_or_else(|| invalid("currencyId", id.clone()))?;
    let a = service(&state)
        .currency(profile.user.id, aid, CurrencyChange::MakePrimary(cid))
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope { data: a.into() }))
}

#[utoipa::path(post,path="/v1/accounts/{accountId}/currencies/{currencyId}/deactivate",tag="Accounts",security(("bearer_auth"=[])),
    description="Deactivate a zero-balance non-primary currency; preserves history and requires another active currency.",
    params(("accountId"=i64,Path,description="Owned account ID"),("currencyId"=i64,Path,description="Configured currency ID")),
    responses((status=200,description="Updated complete account",body=DataEnvelope<AccountResponse>),
    (status=400,description="invalid_json, validation_error or currency_unavailable",body=crate::error::ErrorEnvelope),
    (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),
    (status=404,description="not_found",body=crate::error::ErrorEnvelope),
    (status=409,description="account_closed, currency_exists, currency_inactive, primary_currency, last_active_currency or nonzero_balance",body=crate::error::ErrorEnvelope),
    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn deactivate_currency(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path((raw, currency)): Path<(String, String)>,
) -> Result<Json<DataEnvelope<AccountResponse>>, ApiError> {
    let aid = account_id(&raw, id.clone())?;
    let cid = currency
        .parse::<i64>()
        .ok()
        .filter(|v| *v > 0)
        .ok_or_else(|| invalid("currencyId", id.clone()))?;
    let a = service(&state)
        .currency(profile.user.id, aid, CurrencyChange::Deactivate(cid))
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope { data: a.into() }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use axum::{body::Body, http::Request, response::Response};
    use http_body_util::BodyExt;
    use spendsense_app::{
        DatabaseHealth, HealthError, Readiness,
        account::{AccountChange, AccountStore},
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
    fn row() -> Account {
        Account {
            id: 7,
            person_id: 3,
            name: "Wallet".into(),
            alias: Some("Cash".into()),
            account_type_id: 9,
            account_type_name: "Savings".into(),
            category: "savings".into(),
            credit_card_settings: None,
            status: AccountStatus::Active,
            currencies: vec![],
        }
    }
    fn failure(id: i64) -> Result<(), AccountError> {
        match id {
            1 | 99 => Err(AccountError::NotFound),
            2 => Err(AccountError::Closed),
            3 => Err(AccountError::Storage),
            _ => Ok(()),
        }
    }
    #[async_trait]
    impl AccountStore for Store {
        async fn list(&self, user: i64, f: AccountFilter) -> Result<Vec<Account>, AccountError> {
            assert_eq!(user, 42);
            if f.account_type_id == Some(3) {
                return Err(AccountError::Storage);
            }
            if f.category.as_deref() == Some("transactional") {
                return Ok(vec![]);
            }
            if let Some(id) = f.account_type_id {
                assert_eq!(id, 9);
            }
            let mut a = row();
            if let Some(s) = f.status {
                a.status = s;
            }
            Ok(vec![a])
        }
        async fn get(&self, user: i64, id: i64) -> Result<Option<Account>, AccountError> {
            assert_eq!(user, 42);
            failure(id)?;
            Ok(Some(row()))
        }
        async fn create(
            &self,
            user: i64,
            name: &str,
            alias: Option<&str>,
            type_id: i64,
            _: &[CurrencySetup],
        ) -> Result<Account, AccountError> {
            assert_eq!(user, 42);
            match type_id {
                1 => return Err(AccountError::InvalidType),
                2 => return Err(AccountError::SelfPersonRequired),
                3 => return Err(AccountError::Storage),
                _ => assert_eq!(type_id, 9),
            }
            let mut a = row();
            a.name = name.into();
            a.alias = alias.map(Into::into);
            Ok(a)
        }
        async fn create_configured(
            &self,
            user: i64,
            name: &str,
            alias: Option<&str>,
            type_id: i64,
            currencies: &[CurrencySetup],
            options: AccountCreateOptions,
        ) -> Result<Account, AccountError> {
            if let Some(settings) = options.card_settings {
                assert_eq!((user, type_id), (42, 10));
                assert!(options.key.is_some());
                let mut a = row();
                a.name = name.into();
                a.alias = alias.map(Into::into);
                a.account_type_id = 10;
                a.account_type_name = "Credit Card".into();
                a.category = "credit".into();
                a.credit_card_settings = Some(settings);
                Ok(a)
            } else {
                self.create(user, name, alias, type_id, currencies).await
            }
        }
        async fn change(
            &self,
            user: i64,
            id: i64,
            c: AccountChange,
        ) -> Result<Account, AccountError> {
            assert_eq!(user, 42);
            failure(id)?;
            let mut a = row();
            match c {
                AccountChange::Update {
                    name,
                    alias,
                    account_type_id,
                } => {
                    if let Some(name) = name {
                        a.name = name;
                    }
                    if let AliasPatch::Set(v) = alias {
                        a.alias = v;
                    }
                    if let Some(t) = account_type_id {
                        if t == 1 {
                            return Err(AccountError::InvalidType);
                        }
                        assert_eq!(t, 9);
                    }
                }
                AccountChange::SetStatus(s) => a.status = s,
                AccountChange::Currency(change) => match change {
                    CurrencyChange::Add(value) => {
                        assert_eq!(value.currency_id, 2);
                        assert!(!value.is_primary);
                        assert_eq!(value.opening_balance, parse_money("-2.50").unwrap());
                    }
                    CurrencyChange::Reactivate(id)
                    | CurrencyChange::MakePrimary(id)
                    | CurrencyChange::Deactivate(id) => assert_eq!(id, 2),
                },
            };
            Ok(a)
        }
    }
    fn app() -> Router {
        let state = Arc::new(AppState {
            readiness: Arc::new(Readiness::new(Arc::new(Ready))),
            profiles: None,
            transactions: None,
            transfers: None,
            dashboard: None,
            oidc: None,
            categories: None,
            reference_data: None,
            accounts: Some(Arc::new(Accounts::new(Arc::new(Store)))),
        });
        let profile = AuthenticatedProfile {
            identity: Identity {
                issuer: "https://accounts.test/".into(),
                subject: "alice".into(),
            },
            user: User {
                id: 42,
                email: "alice@example.com".into(),
                username: Some("alice".into()),
                first_name: Some("Alice".into()),
                last_name: Some("Smith".into()),
            },
        };
        crate::build_router(state, routes().layer(Extension(profile)))
    }
    async fn request(method: &str, uri: &str, body: &str) -> (StatusCode, serde_json::Value) {
        request_with_key(method, uri, body, None).await
    }
    async fn request_with_key(
        method: &str,
        uri: &str,
        body: &str,
        key: Option<&str>,
    ) -> (StatusCode, serde_json::Value) {
        let mut builder = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json");
        if let Some(key) = key {
            builder = builder.header("idempotency-key", key);
        }
        let response: Response = app()
            .oneshot(builder.body(Body::from(body.to_owned())).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let id = response.headers()["x-request-id"]
            .to_str()
            .unwrap()
            .to_owned();
        let json: serde_json::Value =
            serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes())
                .unwrap();
        if !status.is_success() {
            assert_eq!(json["error"]["request_id"], id);
            assert!(!json.to_string().contains("sqlx"));
        }
        (status, json)
    }
    #[tokio::test]
    async fn configured_card_create_requires_key_and_returns_settings() {
        let body = r#"{"name":" Travel ","account_type_id":10,"currencies":[{"currency_id":1,"is_primary":true}],"credit_card_settings":{"credit_limit":"20000.00","closing_day":20,"due_days_after_close":20,"billing_timezone":"America/Mexico_City"}}"#;
        let (status, _) = request("POST", "/v1/accounts", body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let (status, v) =
            request_with_key("POST", "/v1/accounts", body, Some("card-create-1")).await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(v["data"]["name"], "Travel");
        assert_eq!(v["data"]["category"], "credit");
        assert_eq!(v["data"]["credit_card_settings"]["credit_limit"], "20000");
        assert_eq!(v["data"]["credit_card_settings"]["version"], 1);
        let fixed = body.replace(
            "\"due_days_after_close\":20",
            "\"due_rule\":{\"type\":\"day_of_month\",\"day\":5,\"month_offset\":1}",
        );
        let (status, fixed_response) =
            request_with_key("POST", "/v1/accounts", &fixed, Some("fixed-create")).await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(
            fixed_response["data"]["credit_card_settings"]["due_rule"]["type"],
            "day_of_month"
        );
        assert!(fixed_response["data"]["credit_card_settings"]["due_days_after_close"].is_null());
        let invalid = body.replace("20000.00", "-1");
        assert_eq!(
            request_with_key("POST", "/v1/accounts", &invalid, Some("bad"))
                .await
                .0,
            StatusCode::BAD_REQUEST
        );
    }
    #[tokio::test]
    async fn contract_successes_and_alias_semantics() {
        let (s, j) = request(
            "POST",
            "/v1/accounts",
            r#"{"name":" Wallet ","alias":" Cash ","account_type_id":9,"currencies":[{"currency_id":1,"is_primary":true}]}"#,
        )
        .await;
        assert_eq!(s, StatusCode::CREATED);
        assert_eq!(
            j["data"],
            serde_json::json!({"id":7,"name":"Wallet","alias":"Cash","account_type_id":9,"account_type_name":"Savings","category":"savings","status":"active","currencies":[],"credit_card_settings":null})
        );
        let (s, j) = request("GET", "/v1/accounts/7", "").await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(j["data"]["id"], 7);
        for (body, expected) in [
            (r#"{"name":" New "}"#, serde_json::json!("Cash")),
            (r#"{"alias":null}"#, serde_json::Value::Null),
            (r#"{"alias":" "}"#, serde_json::Value::Null),
            (r#"{"alias":" New "}"#, serde_json::json!("New")),
            (r#"{"account_type_id":9}"#, serde_json::json!("Cash")),
        ] {
            let (s, j) = request("PATCH", "/v1/accounts/7", body).await;
            assert_eq!(s, StatusCode::OK);
            assert_eq!(j["data"]["alias"], expected);
        }
        for (action, status) in [
            ("deactivate", "inactive"),
            ("reactivate", "active"),
            ("close", "closed"),
        ] {
            let (s, j) = request("POST", &format!("/v1/accounts/7/{action}"), "").await;
            assert_eq!(s, StatusCode::OK);
            assert_eq!(j["data"]["status"], status);
        }
        let (s, j) = request(
            "GET",
            "/v1/accounts?category=savings&account_type_id=9&status=closed",
            "",
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(j["data"][0]["status"], "closed");
        assert_eq!(
            request("GET", "/v1/accounts?category=transactional", "")
                .await
                .1["data"],
            serde_json::json!([])
        );
        assert_eq!(request("GET", "/v1/accounts", "").await.0, StatusCode::OK);
    }
    #[tokio::test]
    async fn rejects_invalid_inputs_and_maps_domain_errors() {
        for query in [
            "status=bad",
            "category=investment",
            "account_type_id=0",
            "account_type_id=x",
            "other=1",
            "currency_id=0",
            "currency_id=x",
            "status=active&status=closed",
            "category=savings&category=transactional",
        ] {
            assert_eq!(
                request("GET", &format!("/v1/accounts?{query}"), "").await.0,
                StatusCode::BAD_REQUEST
            );
        }
        for raw in ["0", "-1", "x", "9223372036854775808"] {
            for (method, suffix) in [("GET", ""), ("PATCH", ""), ("POST", "/close")] {
                assert_eq!(
                    request(
                        method,
                        &format!("/v1/accounts/{raw}{suffix}"),
                        r#"{"alias":null}"#
                    )
                    .await
                    .0,
                    StatusCode::BAD_REQUEST
                );
            }
        }
        for body in [
            "{",
            r#"{}"#,
            r#"{"name":null,"account_type_id":null}"#,
            r#"{"name":" "}"#,
            r#"{"account_type_id":0}"#,
            r#"{"alias":7}"#,
        ] {
            assert_eq!(
                request("PATCH", "/v1/accounts/7", body).await.0,
                StatusCode::BAD_REQUEST
            );
        }
        for (field, value) in [
            ("person_id", serde_json::json!(3)),
            ("personId", serde_json::json!(3)),
            ("owner_id", serde_json::json!(3)),
            ("user_id", serde_json::json!(3)),
            ("status", serde_json::json!("inactive")),
            ("balance", serde_json::json!(0)),
            ("category_id", serde_json::json!(1)),
        ] {
            let mut body = serde_json::json!({"name":"Wallet","account_type_id":9});
            body[field] = value;
            for (method, path) in [("POST", "/v1/accounts"), ("PATCH", "/v1/accounts/7")] {
                let (s, j) = request(method, path, &body.to_string()).await;
                assert_eq!(s, StatusCode::BAD_REQUEST);
                assert_eq!(j["error"]["code"], "invalid_json");
            }
        }
        for (key, value) in [
            ("name", "é".repeat(151)),
            ("alias", "é".repeat(51)),
            ("name", "A\nB".into()),
            ("alias", "A\0B".into()),
        ] {
            let mut b = serde_json::json!({"name":"Wallet","account_type_id":9,"currencies":[{"currency_id":1,"is_primary":true}]});
            b[key] = serde_json::json!(value);
            assert_eq!(
                request("POST", "/v1/accounts", &b.to_string()).await.0,
                StatusCode::BAD_REQUEST
            );
        }
        for (id, status, code) in [
            (1, 404, "not_found"),
            (99, 404, "not_found"),
            (2, 409, "account_closed"),
            (3, 500, "internal_error"),
        ] {
            for (method, suffix) in [
                ("GET", ""),
                ("PATCH", ""),
                ("POST", "/deactivate"),
                ("POST", "/reactivate"),
                ("POST", "/close"),
            ] {
                let (s, j) = request(
                    method,
                    &format!("/v1/accounts/{id}{suffix}"),
                    r#"{"alias":null}"#,
                )
                .await;
                assert_eq!(s.as_u16(), status);
                assert_eq!(j["error"]["code"], code);
            }
        }
        for (id, status, code) in [
            (1, 400, "account_type_unavailable"),
            (2, 409, "self_person_required"),
            (3, 500, "internal_error"),
        ] {
            let b = serde_json::json!({"name":"Wallet","account_type_id":id,"currencies":[{"currency_id":1,"is_primary":true}]});
            let (s, j) = request("POST", "/v1/accounts", &b.to_string()).await;
            assert_eq!(s.as_u16(), status);
            assert_eq!(j["error"]["code"], code);
        }
        assert_eq!(
            request("PATCH", "/v1/accounts/7", r#"{"account_type_id":1}"#)
                .await
                .1["error"]["code"],
            "account_type_unavailable"
        );
        assert_eq!(
            request("GET", "/v1/accounts?account_type_id=3", "").await.0,
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }
    #[tokio::test]
    async fn currency_http_contract() {
        let valid = serde_json::json!({"name":"Wallet","account_type_id":9,"currencies":[{"currency_id":1,"is_primary":true,"opening_balance":"1.2300","opening_balance_at":"2026-01-01T10:00:00-06:00"}]});
        assert_eq!(
            request("POST", "/v1/accounts", &valid.to_string()).await.0,
            StatusCode::CREATED
        );
        let mut missing = valid.clone();
        missing.as_object_mut().unwrap().remove("currencies");
        assert_eq!(
            request("POST", "/v1/accounts", &missing.to_string())
                .await
                .0,
            StatusCode::BAD_REQUEST
        );
        for currencies in [
            serde_json::json!([]),
            serde_json::json!([{"currency_id":1}]),
            serde_json::json!([{"currency_id":1,"is_primary":true},{"currency_id":1}]),
            serde_json::json!([{"currency_id":1,"is_primary":true},{"currency_id":2,"is_primary":true}]),
        ] {
            let mut value = valid.clone();
            value["currencies"] = currencies;
            assert_eq!(
                request("POST", "/v1/accounts", &value.to_string()).await.0,
                StatusCode::BAD_REQUEST
            );
        }
        for (field, bad_value) in [
            ("opening_balance", serde_json::json!(1.2)),
            ("opening_balance", serde_json::json!("1e2")),
            ("opening_balance", serde_json::json!("0.00001")),
            ("opening_balance_at", serde_json::json!("2026-01-01")),
            (
                "opening_balance_at",
                serde_json::json!("2026-01-01T12:00:00"),
            ),
            ("extra", serde_json::json!(true)),
        ] {
            let mut value = valid.clone();
            value["currencies"][0][field] = bad_value;
            assert_eq!(
                request("POST", "/v1/accounts", &value.to_string()).await.0,
                StatusCode::BAD_REQUEST
            );
        }
        for (method, path, body, status) in [
            (
                "POST",
                "/v1/accounts/7/currencies",
                r#"{"currency_id":2,"opening_balance":"-2.50"}"#,
                StatusCode::CREATED,
            ),
            (
                "PATCH",
                "/v1/accounts/7/currencies/2",
                r#"{"status":"active"}"#,
                StatusCode::OK,
            ),
            (
                "POST",
                "/v1/accounts/7/currencies/2/make-primary",
                "",
                StatusCode::OK,
            ),
            (
                "POST",
                "/v1/accounts/7/currencies/2/deactivate",
                "",
                StatusCode::OK,
            ),
            (
                "PATCH",
                "/v1/accounts/7/currencies/2",
                r#"{"status":"inactive"}"#,
                StatusCode::BAD_REQUEST,
            ),
            (
                "PATCH",
                "/v1/accounts/7/currencies/2",
                r#"{"status":"active","opening_balance":"5"}"#,
                StatusCode::BAD_REQUEST,
            ),
            (
                "POST",
                "/v1/accounts/7/currencies",
                r#"{"currency_id":2,"is_primary":true}"#,
                StatusCode::BAD_REQUEST,
            ),
            (
                "POST",
                "/v1/accounts/7/currencies/x/make-primary",
                "",
                StatusCode::BAD_REQUEST,
            ),
        ] {
            assert_eq!(request(method, path, body).await.0, status, "{path}");
        }
        assert_eq!(
            request("GET", "/v1/accounts?currency_id=1", "").await.0,
            StatusCode::OK
        );
        for (error, status, code) in [
            (AccountError::InvalidCurrency, 400, "currency_unavailable"),
            (AccountError::CurrencyExists, 409, "currency_exists"),
            (AccountError::CurrencyInactive, 409, "currency_inactive"),
            (AccountError::PrimaryCurrency, 409, "primary_currency"),
            (AccountError::LastCurrency, 409, "last_active_currency"),
            (AccountError::NonzeroBalance, 409, "nonzero_balance"),
        ] {
            let error = map_error(error, RequestId("test".into()));
            let response = axum::response::IntoResponse::into_response(error);
            assert_eq!(response.status().as_u16(), status);
            let value: serde_json::Value =
                serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes())
                    .unwrap();
            assert_eq!(value["error"]["code"], code);
        }
        let mut account = row();
        account
            .currencies
            .push(spendsense_app::account::AccountCurrency {
                currency_id: 1,
                code: "MXN".into(),
                name: "Mexican Peso".into(),
                decimal_places: 2,
                status: "active".into(),
                is_primary: true,
                balance: parse_money("-25").unwrap(),
            });
        let response = serde_json::to_value(AccountResponse::from(account)).unwrap();
        assert_eq!(response["currencies"][0]["balance"], "-25.00");
    }
}

#[cfg(test)]
mod timezone_error_tests {
    use super::*;
    use axum::response::IntoResponse;
    use http_body_util::BodyExt;

    #[tokio::test]
    async fn unavailable_billing_timezone_identifies_the_field() {
        let response = map_error(
            AccountError::BillingTimezoneUnavailable,
            RequestId("tz".into()),
        )
        .into_response();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["error"]["code"], "validation_error");
        assert_eq!(
            body["error"]["fields"][0]["field"],
            "credit_card_settings.billing_timezone"
        );
    }
}
