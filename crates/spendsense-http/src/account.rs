use crate::{
    AppState,
    auth::AuthenticatedProfile,
    error::{ApiError, DataEnvelope, FieldError, RequestId},
    validation::{ValidateInput, ValidatedJson},
};
use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State, rejection::QueryRejection},
    http::StatusCode,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use spendsense_app::account::{
    Account, AccountError, AccountFilter, AccountStatus, Accounts, AliasPatch, normalize_alias,
    normalize_text,
};
use std::sync::Arc;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/v1/accounts", get(list).post(create))
        .route("/v1/accounts/{accountId}", get(detail).patch(update))
        .route("/v1/accounts/{accountId}/deactivate", post(deactivate))
        .route("/v1/accounts/{accountId}/reactivate", post(reactivate))
        .route("/v1/accounts/{accountId}/close", post(close))
}
#[derive(Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct CreateAccount {
    name: String,
    alias: Option<String>,
    account_type_id: i64,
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
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct AccountResponse {
    id: i64,
    name: String,
    #[schema(required = true)]
    alias: Option<String>,
    account_type_id: i64,
    account_type_name: String,
    category: String,
    status: String,
}
impl From<Account> for AccountResponse {
    fn from(a: Account) -> Self {
        Self {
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
        text_errors(
            Some(&self.name),
            self.alias.as_deref(),
            Some(self.account_type_id),
        )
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
        AccountError::InvalidInput => return invalid("input", id),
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
        AccountError::Closed => (
            StatusCode::CONFLICT,
            "account_closed",
            "Closed accounts cannot be changed",
        ),
    };
    ApiError::new(status, code, message, id)
}
#[utoipa::path(get,path="/v1/accounts",tag="Accounts",security(("bearer_auth"=[])),
    description="Owned account metadata only; currencies and balances await BE-08/09. Includes all statuses by default. Category is account-type grouping. Ordered by name then ID.",
    params(("category"=Option<String>,Query,description="transactional or savings"),("account_type_id"=Option<i64>,Query,description="Positive account type ID"),("status"=Option<String>,Query,description="active, inactive or closed")),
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
        .is_some_and(|s| !matches!(s, "transactional" | "savings"))
    {
        return Err(invalid("category", id));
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
            },
        )
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope {
        data: rows.into_iter().map(Into::into).collect(),
    }))
}
#[utoipa::path(post,path="/v1/accounts",tag="Accounts",security(("bearer_auth"=[])),request_body=CreateAccount,
    description="Create active metadata-only account for the caller's active self Person. Ownership/status/currency/balance fields are rejected. Example: {\"name\":\"Wallet\",\"alias\":null,\"account_type_id\":2}. Type ID must come from reference data. BE-08 will add required currency setup.",
    responses((status=201,description="Account created",body=DataEnvelope<AccountResponse>),
        (status=400,description="invalid_json, validation_error or account_type_unavailable",body=crate::error::ErrorEnvelope),
        (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
        (status=409,description="self_person_required",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn create(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    ValidatedJson(input): ValidatedJson<CreateAccount>,
) -> Result<(StatusCode, Json<DataEnvelope<AccountResponse>>), ApiError> {
    let a = service(&state)
        .create(
            profile.user.id,
            &input.name,
            input.alias.as_deref(),
            input.account_type_id,
        )
        .await
        .map_err(|e| map_error(e, id))?;
    Ok((StatusCode::CREATED, Json(DataEnvelope { data: a.into() })))
}
#[utoipa::path(get,path="/v1/accounts/{accountId}",tag="Accounts",security(("bearer_auth"=[])),
    params(("accountId"=i64,Path,description="Positive account ID")),
    description="Read owned metadata, including inactive/closed accounts and retired type metadata. Missing and foreign IDs have identical responses. No currency/balance projection yet.",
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
            status: AccountStatus::Active,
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
            };
            Ok(a)
        }
    }
    fn app() -> Router {
        let state = Arc::new(AppState {
            readiness: Arc::new(Readiness::new(Arc::new(Ready))),
            profiles: None,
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
        let response: Response = app()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(uri)
                    .header("content-type", "application/json")
                    .body(Body::from(body.to_owned()))
                    .unwrap(),
            )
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
    async fn contract_successes_and_alias_semantics() {
        let (s, j) = request(
            "POST",
            "/v1/accounts",
            r#"{"name":" Wallet ","alias":" Cash ","account_type_id":9}"#,
        )
        .await;
        assert_eq!(s, StatusCode::CREATED);
        assert_eq!(
            j["data"],
            serde_json::json!({"id":7,"name":"Wallet","alias":"Cash","account_type_id":9,"account_type_name":"Savings","category":"savings","status":"active"})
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
            "currency_id=1",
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
            ("currencies", serde_json::json!([])),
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
            let mut b = serde_json::json!({"name":"Wallet","account_type_id":9});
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
            let b = serde_json::json!({"name":"Wallet","account_type_id":id});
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
}
