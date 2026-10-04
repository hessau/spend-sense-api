mod auth;
mod category;
pub mod config;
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

#[derive(Serialize)]
struct HealthStatus {
    status: &'static str,
}

pub struct AppState {
    readiness: Arc<Readiness>,
    profiles: Option<Arc<UserProfiles>>,
    oidc: Option<Arc<Oidc>>,
    categories: Option<Arc<Categories>>,
    reference_data: Option<Arc<ReferenceData>>,
}

pub fn router(readiness: Arc<Readiness>) -> Router {
    build_router(
        Arc::new(AppState {
            readiness,
            profiles: None,
            oidc: None,
            categories: None,
            reference_data: None,
        }),
        Router::new(),
    )
}

pub fn router_with_auth(
    readiness: Arc<Readiness>,
    profiles: Arc<UserProfiles>,
    oidc: Arc<Oidc>,
    categories: Arc<Categories>,
    reference_data: Arc<ReferenceData>,
) -> Router {
    let state = Arc::new(AppState {
        readiness,
        profiles: Some(profiles),
        oidc: Some(oidc),
        categories: Some(categories),
        reference_data: Some(reference_data),
    });
    let protected = Router::new()
        .route(
            "/v1/me/profile",
            get(profile::get_profile).post(profile::complete_profile),
        )
        .merge(category::routes())
        .route("/v1/currencies", get(reference_data::currencies))
        .route("/v1/account-types", get(reference_data::account_types))
        .route_layer(middleware::from_fn_with_state(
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

async fn live() -> Json<DataEnvelope<HealthStatus>> {
    Json(DataEnvelope {
        data: HealthStatus { status: "ok" },
    })
}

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
        let app = router_with_auth(
            Arc::new(Readiness::new(Arc::new(TestDatabase(true)))),
            Arc::new(UserProfiles::new(Arc::new(TestIdentities))),
            Arc::new(crate::oidc::test_stub()),
            Arc::new(Categories::new(Arc::new(UnusedCategories))),
            Arc::new(ReferenceData::new(Arc::new(TestReferenceData))),
        );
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

        for path in ["/v1/currencies", "/v1/account-types"] {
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
}
