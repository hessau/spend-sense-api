use crate::{
    AppState,
    auth::AuthenticatedProfile,
    error::{ApiError, DataEnvelope, ErrorEnvelope, FieldError, RequestId},
    transaction::key,
    validation::{ValidateInput, ValidatedJson, first_day_of_month},
};
use axum::{
    Extension, Json, Router,
    extract::Path,
    http::{HeaderMap, StatusCode},
    routing::{get, patch, post},
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use spendsense_app::{budget::*, reference_data::is_available_timezone};
use std::sync::Arc;

type Store = Extension<Arc<dyn BudgetStore>>;
type Reply<T> = Result<Json<DataEnvelope<T>>, ApiError>;
type Created<T> = Result<(StatusCode, Json<DataEnvelope<T>>), ApiError>;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/v1/budget-settings", get(settings).post(set_up))
        .route("/v1/budgets", post(start_month))
        .route(
            "/v1/budgets/{month}/accounts/{accountId}",
            patch(set_account_role),
        )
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

fn field(field: &str, message: impl Into<String>) -> FieldError {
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

fn parse_month(raw: &str) -> Option<BudgetMonth> {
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
        let version =
            (self.expected_version <= 0).then(|| field("expected_version", "Must be positive"));
        role.into_iter().chain(version).collect()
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

fn map_error(error: BudgetError, id: RequestId) -> ApiError {
    let conflict = |code, message| ApiError::new(StatusCode::CONFLICT, code, message, id.clone());
    let refusal = match error {
        BudgetError::Refused(refusal) => refusal,
        BudgetError::Storage => {
            tracing::warn!("budget request failed");
            return ApiError::internal(id);
        }
        BudgetError::InvalidInput => {
            return ApiError::validation(id, vec![field("input", "Invalid value")]);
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
            "Account not found, or it cannot have a role",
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
        (status = 201, description = "The month has started with last month's roles and the ones sent. A retry returns the first answer.", body = DataEnvelope<SavedMonthResponse>),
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
    let account = crate::transaction::path_id(&account, id.clone())?;
    let role = AccountRole::parse(&input.role)
        .ok_or_else(|| map_error(BudgetError::InvalidInput, id.clone()))?;
    let saved = store
        .set_account_role(profile.user.id, saved, account, role, Utc::now())
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope { data: saved.into() }))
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
    use tower::ServiceExt;

    /// January 2027 has started with version 3. Account 7 is the only one that can have a role.
    pub(crate) struct TestStore;

    fn january() -> BudgetMonth {
        parse_month("2027-01").unwrap()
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
            assert_eq!((owner, month), (42, january()));
            Err(BudgetRefusal::SetupRequired.into())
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
    }

    async fn request(method: &str, uri: &str, body: Value) -> (u16, Value) {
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
        (status, serde_json::from_slice(&body).unwrap())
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
                "invalid_json",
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
}
