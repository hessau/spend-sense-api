mod budget;
mod budget_template;
mod credit_card;
mod dashboard;
mod transaction;
mod transfer;
use spendsense_app::transaction::Transactions;
mod account;
use spendsense_app::account::Accounts;
mod auth;
mod category;
pub mod config;
mod docs;
pub mod error;
pub mod oidc;
mod profile;
mod reference_data;
pub mod validation;

use crate::error::{ApiError, DataEnvelope, RequestId};
use axum::{
    Extension, Json, Router,
    extract::{Request, State},
    http::{HeaderName, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::Response,
    routing::get,
};
use oidc::Oidc;
use serde::Serialize;
use spendsense_app::{
    Readiness, category::Categories, identity::UserProfiles, reference_data::ReferenceData,
};
use std::sync::Arc;
use tower_http::trace::{DefaultOnResponse, TraceLayer};
use tracing::Level;
use uuid::Uuid;

#[derive(Serialize, utoipa::ToSchema)]
struct HealthStatus {
    status: &'static str,
}

pub struct AppState {
    readiness: Arc<Readiness>,
    profiles: Option<Arc<UserProfiles>>,
    oidc: Option<Arc<Oidc>>,
    categories: Option<Arc<Categories>>,
    reference_data: Option<Arc<ReferenceData>>,
    accounts: Option<Arc<Accounts>>,
    transactions: Option<Arc<Transactions>>,
    transfers: Option<Arc<dyn spendsense_app::transfer::TransferStore>>,
    dashboard: Option<Arc<dyn spendsense_app::dashboard::DashboardStore>>,
}

pub fn router(readiness: Arc<Readiness>) -> Router {
    build_router(
        Arc::new(AppState {
            readiness,
            profiles: None,
            oidc: None,
            categories: None,
            reference_data: None,
            accounts: None,
            transactions: None,
            transfers: None,
            dashboard: None,
        }),
        Router::new(),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn router_with_auth(
    readiness: Arc<Readiness>,
    profiles: Arc<UserProfiles>,
    oidc: Arc<Oidc>,
    categories: Arc<Categories>,
    reference_data: Arc<ReferenceData>,
    accounts: Arc<Accounts>,
    transactions: Arc<Transactions>,
) -> Router {
    router_with_services(
        readiness,
        profiles,
        oidc,
        categories,
        reference_data,
        accounts,
        transactions,
        None,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn router_with_services(
    readiness: Arc<Readiness>,
    profiles: Arc<UserProfiles>,
    oidc: Arc<Oidc>,
    categories: Arc<Categories>,
    reference_data: Arc<ReferenceData>,
    accounts: Arc<Accounts>,
    transactions: Arc<Transactions>,
    transfers: Option<Arc<dyn spendsense_app::transfer::TransferStore>>,
    dashboard: Option<Arc<dyn spendsense_app::dashboard::DashboardStore>>,
) -> Router {
    router_with_card_services(
        readiness,
        profiles,
        oidc,
        categories,
        reference_data,
        accounts,
        transactions,
        transfers,
        dashboard,
        None,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn router_with_card_services(
    readiness: Arc<Readiness>,
    profiles: Arc<UserProfiles>,
    oidc: Arc<Oidc>,
    categories: Arc<Categories>,
    reference_data: Arc<ReferenceData>,
    accounts: Arc<Accounts>,
    transactions: Arc<Transactions>,
    transfers: Option<Arc<dyn spendsense_app::transfer::TransferStore>>,
    dashboard: Option<Arc<dyn spendsense_app::dashboard::DashboardStore>>,
    cards: Option<Arc<dyn spendsense_app::credit_card::CardStore>>,
    budgets: Option<Arc<dyn spendsense_app::budget::BudgetStore>>,
) -> Router {
    let state = Arc::new(AppState {
        readiness,
        profiles: Some(profiles),
        oidc: Some(oidc),
        categories: Some(categories),
        reference_data: Some(reference_data),
        accounts: Some(accounts),
        transactions: Some(transactions),
        transfers,
        dashboard,
    });
    let mut protected = Router::new()
        .route(
            "/v1/me/profile",
            get(profile::get_profile).post(profile::complete_profile),
        )
        .merge(category::routes())
        .merge(account::routes())
        .merge(transaction::routes())
        .route("/v1/currencies", get(reference_data::currencies))
        .route("/v1/account-types", get(reference_data::account_types))
        .route("/v1/timezones", get(reference_data::timezones));
    if state.transfers.is_some() {
        protected = protected.merge(transfer::routes());
    }
    if state.dashboard.is_some() {
        protected = protected.merge(dashboard::routes());
    }
    if let Some(cards) = cards {
        protected = protected.merge(credit_card::routes().layer(axum::Extension(cards)));
    }
    if let Some(budgets) = budgets {
        protected = protected.merge(budget::routes().layer(axum::Extension(budgets)));
    }
    let protected = protected.route_layer(middleware::from_fn_with_state(
        state.clone(),
        auth::require_auth,
    ));
    build_router(state, protected)
}

fn build_router(state: Arc<AppState>, extra: Router<Arc<AppState>>) -> Router {
    Router::new()
        .route("/v1/health/live", get(live))
        .route("/v1/health/ready", get(ready))
        .merge(extra)
        .merge(docs::router())
        .fallback(not_found)
        .method_not_allowed_fallback(method_not_allowed)
        .with_state(state)
        .layer(TraceLayer::new_for_http().on_response(DefaultOnResponse::new().level(Level::INFO)).make_span_with(|request: &Request| {
            let request_id = request.headers().get("x-request-id").and_then(|value| value.to_str().ok()).unwrap_or("unknown");
            tracing::info_span!("http_request", method = %request.method(), path = %request.uri().path(), request_id)
        }))
        .layer(middleware::from_fn(request_context))
}

async fn request_context(mut request: Request, next: Next) -> Response {
    let id = Uuid::new_v4().to_string();
    let header = HeaderValue::from_str(&id).expect("UUID is a valid header value");
    request
        .headers_mut()
        .insert(HeaderName::from_static("x-request-id"), header.clone());
    request.extensions_mut().insert(RequestId(id));
    let mut response = next.run(request).await;
    response
        .headers_mut()
        .insert(HeaderName::from_static("x-request-id"), header);
    response
}

#[utoipa::path(
    get, path = "/v1/health/live", tag = "Health",
    responses((status = 200, description = "Process is serving requests",
        body = DataEnvelope<HealthStatus>, example = json!({"data":{"status":"ok"}})))
)]
async fn live() -> Json<DataEnvelope<HealthStatus>> {
    Json(DataEnvelope {
        data: HealthStatus { status: "ok" },
    })
}

#[utoipa::path(
    get, path = "/v1/health/ready", tag = "Health",
    responses(
        (status = 200, description = "Database is available", body = DataEnvelope<HealthStatus>,
            example = json!({"data":{"status":"ready"}})),
        (status = 503, description = "dependency_unavailable: database readiness failed",
            body = crate::error::ErrorEnvelope,
            example = json!({"error":{"code":"dependency_unavailable","message":"Service is not ready","request_id":"00000000-0000-4000-8000-000000000001"}}))
    )
)]
async fn ready(
    State(state): State<Arc<AppState>>,
    Extension(request_id): Extension<RequestId>,
) -> Result<Json<DataEnvelope<HealthStatus>>, ApiError> {
    state.readiness.check().await.map_err(|_| {
        tracing::warn!("database readiness check failed");
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "dependency_unavailable",
            "Service is not ready",
            request_id,
        )
    })?;
    Ok(Json(DataEnvelope {
        data: HealthStatus { status: "ready" },
    }))
}

async fn not_found(Extension(request_id): Extension<RequestId>) -> ApiError {
    ApiError::new(
        StatusCode::NOT_FOUND,
        "not_found",
        "Resource not found",
        request_id,
    )
}

async fn method_not_allowed(Extension(request_id): Extension<RequestId>) -> ApiError {
    ApiError::new(
        StatusCode::METHOD_NOT_ALLOWED,
        "method_not_allowed",
        "Method not allowed",
        request_id,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        error::FieldError,
        validation::{ValidateInput, ValidatedJson},
    };
    use async_trait::async_trait;
    use axum::{body::Body, http::Request, routing::post};
    use http_body_util::BodyExt;
    use spendsense_app::reference_data::{
        AccountType, Currency, ReferenceDataError, ReferenceDataStore,
    };
    use spendsense_app::{DatabaseHealth, HealthError};
    use tower::ServiceExt;

    struct TestDatabase(bool);

    #[async_trait]
    impl DatabaseHealth for TestDatabase {
        async fn check(&self) -> Result<(), HealthError> {
            if self.0 { Ok(()) } else { Err(HealthError) }
        }
    }

    struct UnusedTransactions;
    #[async_trait]
    impl spendsense_app::transfer::TransferStore for UnusedTransactions {
        async fn create_transfer(
            &self,
            _: i64,
            _: &str,
            _: spendsense_app::transfer::TransferDraft,
        ) -> Result<spendsense_app::transfer::Transfer, spendsense_app::transaction::TransactionError>
        {
            unreachable!()
        }
        async fn get_transfer(
            &self,
            _: i64,
            _: i64,
        ) -> Result<spendsense_app::transfer::Transfer, spendsense_app::transaction::TransactionError>
        {
            unreachable!()
        }
        async fn update_transfer(
            &self,
            _: i64,
            _: i64,
            _: spendsense_app::transfer::TransferPatch,
        ) -> Result<spendsense_app::transfer::Transfer, spendsense_app::transaction::TransactionError>
        {
            unreachable!()
        }
        async fn delete_transfer(
            &self,
            _: i64,
            _: i64,
        ) -> Result<(), spendsense_app::transaction::TransactionError> {
            unreachable!()
        }
    }
    #[async_trait]
    impl spendsense_app::dashboard::DashboardStore for UnusedTransactions {
        async fn dashboard(
            &self,
            _: i64,
            _: spendsense_app::transaction::TransactionFilter,
        ) -> Result<
            spendsense_app::dashboard::DashboardSummary,
            spendsense_app::transaction::TransactionError,
        > {
            unreachable!()
        }
    }

    #[async_trait]
    impl spendsense_app::transaction::TransactionStore for UnusedTransactions {
        async fn list(
            &self,
            _: i64,
            _: spendsense_app::transaction::TransactionFilter,
        ) -> Result<
            spendsense_app::transaction::TransactionPage,
            spendsense_app::transaction::TransactionError,
        > {
            unreachable!()
        }
        async fn get(
            &self,
            _: i64,
            _: i64,
        ) -> Result<
            Option<spendsense_app::transaction::Transaction>,
            spendsense_app::transaction::TransactionError,
        > {
            unreachable!()
        }
        async fn create(
            &self,
            _: i64,
            _: &str,
            _: spendsense_app::transaction::TransactionDraft,
        ) -> Result<
            spendsense_app::transaction::Transaction,
            spendsense_app::transaction::TransactionError,
        > {
            unreachable!()
        }
        async fn update(
            &self,
            _: i64,
            _: i64,
            _: spendsense_app::transaction::TransactionPatch,
        ) -> Result<
            spendsense_app::transaction::Transaction,
            spendsense_app::transaction::TransactionError,
        > {
            unreachable!()
        }
        async fn delete(
            &self,
            _: i64,
            _: i64,
        ) -> Result<(), spendsense_app::transaction::TransactionError> {
            unreachable!()
        }
    }
    struct UnusedAccounts;
    #[async_trait]
    impl spendsense_app::account::AccountStore for UnusedAccounts {
        async fn list(
            &self,
            _: i64,
            _: spendsense_app::account::AccountFilter,
        ) -> Result<Vec<spendsense_app::account::Account>, spendsense_app::account::AccountError>
        {
            unreachable!()
        }
        async fn get(
            &self,
            _: i64,
            _: i64,
        ) -> Result<Option<spendsense_app::account::Account>, spendsense_app::account::AccountError>
        {
            unreachable!()
        }
        async fn create(
            &self,
            _: i64,
            _: &str,
            _: Option<&str>,
            _: i64,
            _: &[spendsense_app::account::CurrencySetup],
        ) -> Result<spendsense_app::account::Account, spendsense_app::account::AccountError>
        {
            unreachable!()
        }
        async fn change(
            &self,
            _: i64,
            _: i64,
            _: spendsense_app::account::AccountChange,
        ) -> Result<spendsense_app::account::Account, spendsense_app::account::AccountError>
        {
            unreachable!()
        }
    }

    struct UnusedCategories;
    #[async_trait]
    impl spendsense_app::category::CategoryStore for UnusedCategories {
        async fn list(
            &self,
            _: i64,
            _: spendsense_app::category::CategoryFilter,
        ) -> Result<Vec<spendsense_app::category::Category>, spendsense_app::category::CategoryError>
        {
            unreachable!()
        }
        async fn visible(
            &self,
            _: i64,
            _: i64,
        ) -> Result<
            Option<spendsense_app::category::Category>,
            spendsense_app::category::CategoryError,
        > {
            unreachable!()
        }
        async fn create(
            &self,
            _: i64,
            _: &str,
            _: spendsense_app::category::CategoryType,
        ) -> Result<spendsense_app::category::Category, spendsense_app::category::CategoryError>
        {
            unreachable!()
        }
        async fn change(
            &self,
            _: i64,
            _: i64,
            _: spendsense_app::category::CategoryChange,
        ) -> Result<spendsense_app::category::Category, spendsense_app::category::CategoryError>
        {
            unreachable!()
        }
    }

    #[async_trait]
    impl spendsense_app::credit_card::CardStore for UnusedTransactions {
        async fn settings(
            &self,
            _: i64,
            _: i64,
        ) -> Result<spendsense_app::credit_card::CardSettings, spendsense_app::credit_card::CardError>
        {
            unreachable!()
        }
        async fn update_settings(
            &self,
            _: i64,
            _: i64,
            _: spendsense_app::credit_card::SettingsChange,
        ) -> Result<spendsense_app::credit_card::CardSettings, spendsense_app::credit_card::CardError>
        {
            unreachable!()
        }
        async fn credit_preview(
            &self,
            _: i64,
            _: spendsense_app::credit_card::CreditPreviewInput,
        ) -> Result<
            spendsense_app::credit_card::CreditPreview,
            spendsense_app::credit_card::CardError,
        > {
            unreachable!()
        }
    }
    struct TestIdentities;

    struct TestReferenceData;

    #[async_trait]
    impl ReferenceDataStore for TestReferenceData {
        async fn currencies(&self) -> Result<Vec<Currency>, ReferenceDataError> {
            Ok(vec![])
        }

        async fn account_types(&self) -> Result<Vec<AccountType>, ReferenceDataError> {
            Ok(vec![])
        }
    }

    #[async_trait]
    impl spendsense_app::identity::IdentityStore for TestIdentities {
        async fn lookup(
            &self,
            _: &spendsense_app::identity::Identity,
        ) -> Result<spendsense_app::identity::IdentityLookup, spendsense_app::identity::IdentityError>
        {
            Ok(spendsense_app::identity::IdentityLookup::Unknown)
        }
        async fn provision(
            &self,
            _: &spendsense_app::identity::Identity,
            _: &str,
        ) -> Result<spendsense_app::identity::User, spendsense_app::identity::IdentityError>
        {
            unreachable!()
        }
        async fn complete(
            &self,
            _: &spendsense_app::identity::Identity,
            _: &spendsense_app::identity::CompleteFields,
        ) -> Result<spendsense_app::identity::User, spendsense_app::identity::IdentityError>
        {
            unreachable!()
        }
    }

    #[tokio::test]
    async fn profile_routes_require_bearer_access_token() {
        let app = router_with_card_services(
            Arc::new(Readiness::new(Arc::new(TestDatabase(true)))),
            Arc::new(UserProfiles::new(Arc::new(TestIdentities))),
            Arc::new(crate::oidc::test_stub()),
            Arc::new(Categories::new(Arc::new(UnusedCategories))),
            Arc::new(ReferenceData::new(Arc::new(TestReferenceData))),
            Arc::new(Accounts::new(Arc::new(UnusedAccounts))),
            Arc::new(Transactions::new(Arc::new(UnusedTransactions))),
            Some(Arc::new(UnusedTransactions)),
            Some(Arc::new(UnusedTransactions)),
            Some(Arc::new(UnusedTransactions)),
            Some(Arc::new(crate::budget::tests::TestStore)),
        );
        for (method, path) in [
            ("GET", "/v1/accounts/7/credit-card-settings"),
            ("PATCH", "/v1/accounts/7/credit-card-settings"),
            ("POST", "/v1/accounts/7/credit-impact-preview"),
            ("POST", "/v1/statements/82/payment-preview"),
            ("POST", "/v1/accounts/7/installment-preview"),
            ("POST", "/v1/billing-schedule-preview"),
            ("GET", "/v1/accounts/7/installment-plans"),
            ("GET", "/v1/installment-plans/51"),
        ] {
            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(method)
                        .uri(path)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        }
        let missing = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/me/profile")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(missing.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(json(missing).await["error"]["code"], "unauthorized");
        let missing_post = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/me/profile")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"username":"alice","first_name":"Alice","last_name":"Smith"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(missing_post.status(), StatusCode::UNAUTHORIZED);
        let invalid = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/me/profile")
                    .header("authorization", "Bearer not-a-jwt")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(invalid.status(), StatusCode::UNAUTHORIZED);
        for (method, uri) in [
            ("GET", "/v1/accounts"),
            ("POST", "/v1/accounts"),
            ("GET", "/v1/accounts/1"),
            ("PATCH", "/v1/accounts/1"),
            ("POST", "/v1/accounts/1/deactivate"),
            ("POST", "/v1/accounts/1/reactivate"),
            ("POST", "/v1/accounts/1/close"),
            ("POST", "/v1/accounts/1/currencies"),
            ("PATCH", "/v1/accounts/1/currencies/2"),
            ("POST", "/v1/accounts/1/currencies/2/make-primary"),
            ("POST", "/v1/accounts/1/currencies/2/deactivate"),
            ("POST", "/v1/transfers"),
            ("GET", "/v1/transfers/1"),
            ("PATCH", "/v1/transfers/1"),
            ("DELETE", "/v1/transfers/1"),
            ("GET", "/v1/budget-settings"),
            ("POST", "/v1/budget-settings"),
            ("POST", "/v1/budgets"),
            ("GET", "/v1/budgets/2027-01"),
            ("PATCH", "/v1/budgets/2027-01/accounts/1"),
            ("POST", "/v1/budgets/2027-01/items"),
            ("PATCH", "/v1/budget-items/1"),
            ("DELETE", "/v1/budget-items/1"),
            ("GET", "/v1/budget-templates"),
            ("POST", "/v1/budget-templates"),
            ("PATCH", "/v1/budget-templates/1"),
            ("DELETE", "/v1/budget-templates/1"),
            ("POST", "/v1/budget-items/1/links"),
            ("GET", "/v1/budget-items/1/linkable-transactions"),
            ("DELETE", "/v1/budget-links/1"),
            ("GET", "/v1/transactions/1/budget-links"),
            ("GET", "/v1/dashboard/summary"),
            ("GET", "/v1/transactions"),
            ("POST", "/v1/transactions"),
            ("GET", "/v1/transactions/1"),
            ("PATCH", "/v1/transactions/1"),
            ("DELETE", "/v1/transactions/1"),
            ("GET", "/v1/categories"),
            ("POST", "/v1/categories"),
            ("PATCH", "/v1/categories/1"),
            ("POST", "/v1/categories/1/deactivate"),
            ("POST", "/v1/categories/1/reactivate"),
        ] {
            for token in [None, Some("Bearer not-a-jwt")] {
                let mut builder = Request::builder().method(method).uri(uri);
                if let Some(token) = token {
                    builder = builder.header("authorization", token);
                }
                let response = app
                    .clone()
                    .oneshot(builder.body(Body::empty()).unwrap())
                    .await
                    .unwrap();
                assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
                assert_eq!(json(response).await["error"]["code"], "unauthorized");
            }
        }

        for path in ["/v1/currencies", "/v1/account-types", "/v1/timezones"] {
            let missing = app
                .clone()
                .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(missing.status(), StatusCode::UNAUTHORIZED);
            assert_eq!(json(missing).await["error"]["code"], "unauthorized");
            let invalid = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(path)
                        .header("authorization", "Bearer not-a-jwt")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(invalid.status(), StatusCode::UNAUTHORIZED);
        }
        let health = app
            .oneshot(
                Request::builder()
                    .uri("/v1/health/live")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(health.status(), StatusCode::OK);
    }

    fn test_router(healthy: bool) -> Router {
        router(Arc::new(Readiness::new(Arc::new(TestDatabase(healthy)))))
    }

    async fn json(response: Response) -> serde_json::Value {
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        serde_json::from_slice(&bytes).unwrap()
    }

    #[tokio::test]
    async fn liveness_and_readiness_are_distinct() {
        let app = test_router(false);
        let live = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/v1/health/live")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(live.status(), StatusCode::OK);
        assert_eq!(json(live).await["data"]["status"], "ok");

        let ready = app
            .oneshot(
                Request::builder()
                    .uri("/v1/health/ready")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ready.status(), StatusCode::SERVICE_UNAVAILABLE);
        let id = ready
            .headers()
            .get("x-request-id")
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned();
        let body = json(ready).await;
        assert_eq!(body["error"]["code"], "dependency_unavailable");
        assert_eq!(body["error"]["request_id"], id);
    }

    #[tokio::test]
    async fn ready_when_database_is_available() {
        let response = test_router(true)
            .oneshot(
                Request::builder()
                    .uri("/v1/health/ready")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(json(response).await["data"]["status"], "ready");
    }

    #[derive(serde::Deserialize)]
    struct SampleInput {
        name: String,
    }

    impl ValidateInput for SampleInput {
        fn validate(&self) -> Vec<FieldError> {
            if self.name.trim().is_empty() {
                vec![FieldError {
                    field: "name".into(),
                    message: "Must not be blank".into(),
                }]
            } else {
                vec![]
            }
        }
    }

    async fn sample(
        ValidatedJson(input): ValidatedJson<SampleInput>,
    ) -> Json<DataEnvelope<String>> {
        Json(DataEnvelope { data: input.name })
    }

    #[tokio::test]
    async fn validation_and_json_errors_use_standard_shape() {
        let app = build_router(
            Arc::new(AppState {
                readiness: Arc::new(Readiness::new(Arc::new(TestDatabase(true)))),
                profiles: None,
                oidc: None,
                categories: None,
                reference_data: None,
                accounts: None,
                transactions: None,
                transfers: None,
                dashboard: None,
            }),
            Router::new().route("/sample", post(sample)),
        );
        let request = Request::builder()
            .method("POST")
            .uri("/sample")
            .header("content-type", "application/json")
            .body(Body::from(r#"{"name":" "}"#))
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let id = response
            .headers()
            .get("x-request-id")
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned();
        let body = json(response).await;
        assert_eq!(body["error"]["code"], "validation_error");
        assert_eq!(body["error"]["fields"][0]["field"], "name");
        assert_eq!(body["error"]["request_id"], id);

        let request = Request::builder()
            .method("POST")
            .uri("/sample")
            .header("content-type", "application/json")
            .body(Body::from("{"))
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(json(response).await["error"]["code"], "invalid_json");
    }

    async fn fails(Extension(request_id): Extension<RequestId>) -> ApiError {
        ApiError::internal(request_id)
    }

    #[tokio::test]
    async fn internal_error_hides_details_and_preserves_request_id() {
        let app = build_router(
            Arc::new(AppState {
                readiness: Arc::new(Readiness::new(Arc::new(TestDatabase(true)))),
                profiles: None,
                oidc: None,
                categories: None,
                reference_data: None,
                accounts: None,
                transactions: None,
                transfers: None,
                dashboard: None,
            }),
            Router::new().route("/fails", get(fails)),
        );
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/fails")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let id = response
            .headers()
            .get("x-request-id")
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned();
        let body = json(response).await;
        assert_eq!(body["error"]["code"], "internal_error");
        assert_eq!(body["error"]["request_id"], id);
    }

    #[tokio::test]
    async fn unknown_routes_and_methods_use_standard_errors() {
        let app = test_router(true);
        let missing = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/missing")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        assert_eq!(json(missing).await["error"]["code"], "not_found");
        let method = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/health/live")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(method.status(), StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(json(method).await["error"]["code"], "method_not_allowed");
    }

    #[tokio::test]
    async fn documentation_routes_are_public() {
        let app = router_with_auth(
            Arc::new(Readiness::new(Arc::new(TestDatabase(true)))),
            Arc::new(UserProfiles::new(Arc::new(TestIdentities))),
            Arc::new(crate::oidc::test_stub()),
            Arc::new(Categories::new(Arc::new(UnusedCategories))),
            Arc::new(ReferenceData::new(Arc::new(TestReferenceData))),
            Arc::new(Accounts::new(Arc::new(UnusedAccounts))),
            Arc::new(Transactions::new(Arc::new(UnusedTransactions))),
        );
        for path in ["/docs", "/openapi.json"] {
            let response = app
                .clone()
                .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            assert!(response.headers().contains_key("x-request-id"));
            let content_type = response.headers()["content-type"]
                .to_str()
                .unwrap()
                .to_owned();
            let bytes = response.into_body().collect().await.unwrap().to_bytes();
            if path == "/docs" {
                assert!(content_type.starts_with("text/html"));
                let html = std::str::from_utf8(&bytes).unwrap();
                assert!(html.contains("@scalar/api-reference"));
                assert!(html.contains("/v1/me/profile"));
            } else {
                assert!(content_type.starts_with("application/json"));
                let spec: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                assert_eq!(spec["info"]["title"], "SpendSense API");
            }
        }
    }

    fn resolve_schema<'a>(
        spec: &'a serde_json::Value,
        schema: &'a serde_json::Value,
    ) -> &'a serde_json::Value {
        match schema.get("$ref").and_then(serde_json::Value::as_str) {
            Some(reference) => spec.pointer(reference.strip_prefix('#').unwrap()).unwrap(),
            None => schema,
        }
    }

    fn assert_local_references(spec: &serde_json::Value, value: &serde_json::Value) {
        match value {
            serde_json::Value::Object(map) => {
                if let Some(reference) = map.get("$ref").and_then(serde_json::Value::as_str) {
                    assert!(reference.starts_with("#/"));
                    assert!(
                        spec.pointer(&reference[1..]).is_some(),
                        "unresolved {reference}"
                    );
                }
                for child in map.values() {
                    assert_local_references(spec, child);
                }
            }
            serde_json::Value::Array(values) => {
                for child in values {
                    assert_local_references(spec, child);
                }
            }
            _ => {}
        }
    }

    #[tokio::test]
    async fn documented_contract_matches_current_api() {
        let response = test_router(true)
            .oneshot(
                Request::builder()
                    .uri("/openapi.json")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let spec = json(response).await;
        assert_eq!(spec["openapi"], "3.1.0");
        assert_local_references(&spec, &spec);
        assert_eq!(spec["paths"].as_object().unwrap().len(), 50);
        for (path, method, expected) in [
            ("/v1/timezones", "get", vec!["200", "401", "403"]),
            (
                "/v1/budget-settings",
                "get",
                vec!["200", "401", "403", "500"],
            ),
            (
                "/v1/budget-settings",
                "post",
                vec!["201", "400", "401", "403", "404", "409", "500"],
            ),
            (
                "/v1/budgets",
                "get",
                vec!["200", "401", "403", "409", "500"],
            ),
            (
                "/v1/budgets/{month}/results",
                "get",
                vec!["200", "400", "401", "403", "404", "409", "500"],
            ),
            (
                "/v1/budget-purchase-preview",
                "post",
                vec!["200", "400", "401", "403", "404", "409", "500"],
            ),
            (
                "/v1/budget-outlook",
                "get",
                vec!["200", "401", "403", "409", "500"],
            ),
            (
                "/v1/budgets",
                "post",
                vec!["201", "400", "401", "403", "404", "409", "500"],
            ),
            (
                "/v1/budgets/{month}",
                "get",
                vec!["200", "400", "401", "403", "409", "500"],
            ),
            (
                "/v1/budgets/{month}/accounts/{accountId}",
                "patch",
                vec!["200", "400", "401", "403", "404", "409", "500"],
            ),
            (
                "/v1/budgets/{month}/items",
                "post",
                vec!["201", "400", "401", "403", "409", "500"],
            ),
            (
                "/v1/budget-items/{itemId}",
                "patch",
                vec!["200", "400", "401", "403", "404", "409", "500"],
            ),
            (
                "/v1/budget-items/{itemId}",
                "delete",
                vec!["204", "400", "401", "403", "404", "409", "500"],
            ),
            (
                "/v1/budgets/{month}/carry-overs",
                "post",
                vec!["200", "400", "401", "403", "404", "409", "500"],
            ),
            (
                "/v1/budget-templates",
                "get",
                vec!["200", "401", "403", "500"],
            ),
            (
                "/v1/budget-templates",
                "post",
                vec!["201", "400", "401", "403", "409", "500"],
            ),
            (
                "/v1/budget-templates/{templateId}",
                "patch",
                vec!["200", "400", "401", "403", "404", "409", "500"],
            ),
            (
                "/v1/budget-templates/{templateId}",
                "delete",
                vec!["204", "400", "401", "403", "404", "409", "500"],
            ),
            (
                "/v1/budget-items/{itemId}/links",
                "post",
                vec!["201", "400", "401", "403", "404", "409", "500"],
            ),
            (
                "/v1/budget-items/{itemId}/linkable-transactions",
                "get",
                vec!["200", "400", "401", "403", "404", "500"],
            ),
            (
                "/v1/budget-links/{linkId}",
                "delete",
                vec!["204", "400", "401", "403", "404", "500"],
            ),
            (
                "/v1/transactions/{transactionId}/budget-links",
                "get",
                vec!["200", "400", "401", "403", "404", "500"],
            ),
            (
                "/v1/billing-schedule-preview",
                "post",
                vec!["200", "400", "401", "403", "500"],
            ),
            (
                "/v1/accounts/{accountId}/installment-preview",
                "post",
                vec!["200", "400", "401", "403", "404", "409", "500"],
            ),
            (
                "/v1/accounts/{accountId}/installment-plans",
                "get",
                vec!["200", "400", "401", "403", "404", "500"],
            ),
            (
                "/v1/installment-plans/{planId}",
                "get",
                vec!["200", "400", "401", "403", "404", "500"],
            ),
            (
                "/v1/accounts/{accountId}/credit-card-settings",
                "get",
                vec!["200", "400", "401", "403", "404", "500"],
            ),
            (
                "/v1/accounts/{accountId}/credit-card-settings",
                "patch",
                vec!["200", "400", "401", "403", "404", "409", "500"],
            ),
            (
                "/v1/accounts/{accountId}/credit-impact-preview",
                "post",
                vec!["200", "400", "401", "403", "404", "409", "500"],
            ),
            (
                "/v1/transactions",
                "get",
                vec!["200", "400", "401", "403", "500"],
            ),
            (
                "/v1/transactions",
                "post",
                vec!["201", "400", "401", "403", "404", "409", "500"],
            ),
            (
                "/v1/transactions/{transactionId}",
                "get",
                vec!["200", "400", "401", "403", "404", "500"],
            ),
            (
                "/v1/transactions/{transactionId}",
                "patch",
                vec!["200", "400", "401", "403", "404", "409", "500"],
            ),
            (
                "/v1/transactions/{transactionId}",
                "delete",
                vec!["204", "400", "401", "403", "404", "409", "500"],
            ),
        ] {
            let operation = &spec["paths"][path][method];
            assert_eq!(
                operation["security"],
                serde_json::json!([{"bearer_auth":[]} ])
            );
            let mut statuses: Vec<_> = operation["responses"]
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            statuses.sort();
            assert_eq!(statuses, expected);
        }
        let header = &spec["paths"]["/v1/transactions"]["post"]["parameters"][0];
        assert_eq!(header["name"], "Idempotency-Key");
        assert_eq!(header["in"], "header");
        assert_eq!(header["required"], true);
        let create = &spec["components"]["schemas"]["CreateTransaction"];
        assert_eq!(create["additionalProperties"], false);
        assert_eq!(create["properties"]["amount"]["type"], "string");
        assert_eq!(
            create["properties"]["type"]["enum"],
            serde_json::json!(["income", "expense", "adjustment"])
        );
        let patch = &spec["components"]["schemas"]["PatchTransaction"];
        assert!(
            patch
                .get("required")
                .is_none_or(|v| v.as_array().unwrap().is_empty())
        );
        assert_eq!(patch["properties"]["amount"]["type"], "string");
        assert_eq!(
            patch["properties"]["adjustment_direction"]["enum"],
            serde_json::json!(["increase", "decrease", null])
        );
        let response = &spec["components"]["schemas"]["TransactionResponse"];
        assert_eq!(response["properties"]["amount"]["type"], "string");
        let list = &spec["components"]["schemas"]["TransactionListEnvelope"];
        assert!(list["properties"].get("pagination").is_some());
        assert!(
            spec["paths"]["/v1/transactions/{transactionId}"]["delete"]["responses"]["204"]
                .get("content")
                .is_none()
        );

        let expected = [
            ("/v1/health/live", "get", vec!["200"]),
            ("/v1/health/ready", "get", vec!["200", "503"]),
            (
                "/v1/me/profile",
                "get",
                vec!["200", "401", "409", "500", "502", "503"],
            ),
            (
                "/v1/me/profile",
                "post",
                vec!["200", "400", "401", "409", "500", "502", "503"],
            ),
        ];
        for (path, method, statuses) in expected {
            let operation = &spec["paths"][path][method];
            assert!(operation.is_object());
            let mut actual: Vec<_> = operation["responses"]
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            actual.sort();
            assert_eq!(actual, statuses);
            if path == "/v1/me/profile" {
                assert_eq!(
                    operation["security"],
                    serde_json::json!([{"bearer_auth":[]}])
                );
            } else {
                assert!(
                    operation
                        .get("security")
                        .is_none_or(|s| s.as_array().is_some_and(Vec::is_empty))
                );
            }
        }
        let operation_count: usize = spec["paths"]
            .as_object()
            .unwrap()
            .values()
            .map(|item| {
                [
                    "get", "post", "put", "patch", "delete", "head", "options", "trace",
                ]
                .iter()
                .filter(|method| item.get(**method).is_some())
                .count()
            })
            .sum();
        assert_eq!(operation_count, 65);
        let account_key = &spec["paths"]["/v1/accounts"]["post"]["parameters"][0];
        assert_eq!(account_key["name"], "Idempotency-Key");
        assert_eq!(account_key["in"], "header");
        assert_eq!(account_key["required"], false);
        for (path, method, statuses) in [
            (
                "/v1/accounts",
                "get",
                vec!["200", "400", "401", "403", "500"],
            ),
            (
                "/v1/accounts",
                "post",
                vec!["201", "400", "401", "403", "409", "500"],
            ),
            (
                "/v1/accounts/{accountId}",
                "get",
                vec!["200", "400", "401", "403", "404", "500"],
            ),
            (
                "/v1/accounts/{accountId}",
                "patch",
                vec!["200", "400", "401", "403", "404", "409", "500"],
            ),
            (
                "/v1/accounts/{accountId}/deactivate",
                "post",
                vec!["200", "400", "401", "403", "404", "409", "500"],
            ),
            (
                "/v1/accounts/{accountId}/reactivate",
                "post",
                vec!["200", "400", "401", "403", "404", "409", "500"],
            ),
            (
                "/v1/accounts/{accountId}/close",
                "post",
                vec!["200", "400", "401", "403", "404", "500"],
            ),
        ] {
            let operation = &spec["paths"][path][method];
            assert_eq!(
                operation["security"],
                serde_json::json!([{"bearer_auth":[]}])
            );
            let mut actual: Vec<_> = operation["responses"]
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            actual.sort();
            assert_eq!(actual, statuses);
        }
        for (path, method) in [
            ("/v1/accounts/{accountId}/currencies", "post"),
            ("/v1/accounts/{accountId}/currencies/{currencyId}", "patch"),
            (
                "/v1/accounts/{accountId}/currencies/{currencyId}/make-primary",
                "post",
            ),
            (
                "/v1/accounts/{accountId}/currencies/{currencyId}/deactivate",
                "post",
            ),
        ] {
            let operation = &spec["paths"][path][method];
            assert_eq!(
                operation["security"],
                serde_json::json!([{"bearer_auth":[]}])
            );
            assert!(operation["responses"]["409"].is_object());
        }
        assert!(
            spec["components"]["schemas"]["CreateAccount"]["required"]
                .as_array()
                .unwrap()
                .contains(&serde_json::json!("currencies"))
        );
        assert_eq!(
            spec["components"]["schemas"]["CurrencyResponse"]["properties"]["balance"]["type"],
            "string"
        );
        for name in ["CreateAccount", "UpdateAccount"] {
            assert_eq!(
                spec["components"]["schemas"][name]["additionalProperties"],
                false
            );
        }
        let update = &spec["components"]["schemas"]["UpdateAccount"];
        assert!(
            update
                .get("required")
                .is_none_or(|r| r.as_array().unwrap().is_empty())
        );
        let alias = &update["properties"]["alias"];
        assert!(
            alias["type"]
                .as_array()
                .is_some_and(|types| types.contains(&serde_json::json!("null")))
        );
        let response = &spec["components"]["schemas"]["AccountResponse"];
        assert!(
            response["required"]
                .as_array()
                .unwrap()
                .contains(&serde_json::json!("alias"))
        );
        for excluded in ["person_id", "balance"] {
            assert!(response["properties"].get(excluded).is_none());
        }
        assert_eq!(
            spec["components"]["securitySchemes"]["bearer_auth"]["scheme"],
            "bearer"
        );
        let completion = &spec["components"]["schemas"]["CompleteProfile"];
        assert_eq!(completion["additionalProperties"], false);
        let properties = completion["properties"].as_object().unwrap();
        assert_eq!(properties.len(), 3);
        for field in ["username", "first_name", "last_name"] {
            assert!(properties.contains_key(field));
        }
        assert!(
            completion
                .get("required")
                .is_none_or(|r| r.as_array().is_some_and(Vec::is_empty))
        );
        let user = &spec["components"]["schemas"]["UserResponse"];
        let required = user["required"].as_array().unwrap();
        for field in ["id", "email", "username", "first_name", "last_name"] {
            assert!(required.contains(&serde_json::json!(field)));
        }
        for field in ["username", "first_name", "last_name"] {
            let property = &user["properties"][field];
            assert!(
                property["type"]
                    .as_array()
                    .is_some_and(|types| types.contains(&serde_json::json!("null")))
                    || property["oneOf"]
                        .as_array()
                        .is_some_and(|types| types.iter().any(|t| t["type"] == "null"))
            );
        }
        let error = &spec["components"]["schemas"]["ErrorBody"];
        assert!(
            !error["required"]
                .as_array()
                .unwrap()
                .contains(&serde_json::json!("fields"))
        );
        let get = &spec["paths"]["/v1/me/profile"]["get"]["responses"]["200"]["content"]["application/json"];
        let get_envelope = resolve_schema(&spec, &get["schema"]);
        let profile = resolve_schema(&spec, &get_envelope["properties"]["data"]);
        for field in ["state", "user", "missing_fields"] {
            assert!(profile["properties"].get(field).is_some());
        }
        assert_eq!(
            get["examples"]["pending"]["value"]["data"]["state"],
            "needs_profile"
        );
        let post = &spec["paths"]["/v1/me/profile"]["post"]["responses"]["200"]["content"]["application/json"];
        let post_envelope = resolve_schema(&spec, &post["schema"]);
        let post_user = resolve_schema(&spec, &post_envelope["properties"]["data"]);
        assert!(post_user["properties"].get("email").is_some());
        assert!(post_user["properties"].get("state").is_none());
    }
}
