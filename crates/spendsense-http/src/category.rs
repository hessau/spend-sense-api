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
    routing::{get, patch, post},
};
use serde::{Deserialize, Serialize};
use spendsense_app::category::{
    Categories, Category, CategoryError, CategoryFilter, CategoryType, normalize_name,
};
use std::sync::Arc;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/v1/categories", get(list).post(create))
        .route("/v1/categories/{categoryId}", patch(update))
        .route("/v1/categories/{categoryId}/deactivate", post(deactivate))
        .route("/v1/categories/{categoryId}/reactivate", post(reactivate))
}
#[derive(Serialize)]
struct CategoryResponse {
    id: i64,
    name: String,
    #[serde(rename = "type")]
    kind: &'static str,
    status: &'static str,
    is_system: bool,
    transaction_count: i64,
}
impl From<Category> for CategoryResponse {
    fn from(c: Category) -> Self {
        Self {
            id: c.id,
            name: c.name,
            kind: c.kind.as_str(),
            status: if c.active { "active" } else { "inactive" },
            is_system: c.is_system,
            transaction_count: c.transaction_count,
        }
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateCategory {
    name: String,
    #[serde(rename = "type")]
    kind: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateCategory {
    name: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
}
fn name_errors(name: &str) -> Vec<FieldError> {
    if normalize_name(name).is_err() {
        vec![FieldError {
            field: "name".into(),
            message: "Must contain 1–100 characters and no control characters".into(),
        }]
    } else {
        vec![]
    }
}
impl ValidateInput for CreateCategory {
    fn validate(&self) -> Vec<FieldError> {
        let mut errors = name_errors(&self.name);
        if CategoryType::parse(&self.kind).is_err() {
            errors.push(FieldError {
                field: "type".into(),
                message: "Must be income or expense".into(),
            });
        }
        errors
    }
}
impl ValidateInput for UpdateCategory {
    fn validate(&self) -> Vec<FieldError> {
        let mut errors = self.name.as_deref().map(name_errors).unwrap_or_default();
        if self.name.is_none() && self.kind.is_none() {
            errors.push(FieldError {
                field: "input".into(),
                message: "Provide name or type".into(),
            });
        }
        if self
            .kind
            .as_deref()
            .is_some_and(|kind| CategoryType::parse(kind).is_err())
        {
            errors.push(FieldError {
                field: "type".into(),
                message: "Must be income or expense".into(),
            });
        }
        errors
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ListQuery {
    #[serde(rename = "type")]
    kind: Option<String>,
    status: Option<String>,
}
fn invalid(field: &str, id: RequestId) -> ApiError {
    ApiError::validation(
        id,
        vec![FieldError {
            field: field.into(),
            message: "Invalid value".into(),
        }],
    )
}
fn category_id(raw: &str, id: RequestId) -> Result<i64, ApiError> {
    raw.parse::<i64>()
        .ok()
        .filter(|v| *v > 0)
        .ok_or_else(|| invalid("categoryId", id))
}
fn service(state: &AppState) -> &Categories {
    state
        .categories
        .as_ref()
        .expect("category router has a category service")
}
fn map_error(error: CategoryError, id: RequestId) -> ApiError {
    let (status, code, message) = match error {
        CategoryError::Referenced => (
            StatusCode::CONFLICT,
            "category_type_referenced",
            "A historically used category cannot change type",
        ),
        CategoryError::Storage => return ApiError::internal(id),
        CategoryError::InvalidName => return invalid("name", id),
        CategoryError::InvalidType => return invalid("type", id),
        CategoryError::InvalidUpdate => return invalid("input", id),
        CategoryError::NotFound => (StatusCode::NOT_FOUND, "not_found", "Category not found"),
        CategoryError::SystemImmutable => (
            StatusCode::FORBIDDEN,
            "system_category_immutable",
            "System categories cannot be changed",
        ),
        CategoryError::DuplicateName => (
            StatusCode::CONFLICT,
            "category_name_taken",
            "An active category already uses this name and type",
        ),
        CategoryError::Inactive => (
            StatusCode::BAD_REQUEST,
            "category_inactive",
            "Category is inactive",
        ),
        CategoryError::Incompatible => (
            StatusCode::BAD_REQUEST,
            "category_type_mismatch",
            "Category type is incompatible",
        ),
    };
    ApiError::new(status, code, message, id)
}
async fn list(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    query: Result<Query<ListQuery>, QueryRejection>,
) -> Result<Json<DataEnvelope<Vec<CategoryResponse>>>, ApiError> {
    let Query(query) = query.map_err(|_| invalid("query", id.clone()))?;
    let kind = query
        .kind
        .as_deref()
        .map(CategoryType::parse)
        .transpose()
        .map_err(|_| invalid("type", id.clone()))?;
    let active = match query.status.as_deref() {
        None => None,
        Some("active") => Some(true),
        Some("inactive") => Some(false),
        _ => return Err(invalid("status", id)),
    };
    let rows = service(&state)
        .list(profile.user.id, CategoryFilter { kind, active })
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope {
        data: rows.into_iter().map(Into::into).collect(),
    }))
}
async fn create(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    ValidatedJson(input): ValidatedJson<CreateCategory>,
) -> Result<(StatusCode, Json<DataEnvelope<CategoryResponse>>), ApiError> {
    let kind = CategoryType::parse(&input.kind).map_err(|e| map_error(e, id.clone()))?;
    let row = service(&state)
        .create(profile.user.id, &input.name, kind)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok((StatusCode::CREATED, Json(DataEnvelope { data: row.into() })))
}
async fn update(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
    ValidatedJson(input): ValidatedJson<UpdateCategory>,
) -> Result<Json<DataEnvelope<CategoryResponse>>, ApiError> {
    let cid = category_id(&raw, id.clone())?;
    let kind = input
        .kind
        .as_deref()
        .map(CategoryType::parse)
        .transpose()
        .map_err(|e| map_error(e, id.clone()))?;
    let row = service(&state)
        .update(profile.user.id, cid, input.name.as_deref(), kind)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope { data: row.into() }))
}
async fn change_status(
    state: Arc<AppState>,
    id: RequestId,
    profile: AuthenticatedProfile,
    raw: String,
    active: bool,
) -> Result<Json<DataEnvelope<CategoryResponse>>, ApiError> {
    let cid = category_id(&raw, id.clone())?;
    let row = service(&state)
        .set_active(profile.user.id, cid, active)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope { data: row.into() }))
}
async fn deactivate(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
) -> Result<Json<DataEnvelope<CategoryResponse>>, ApiError> {
    change_status(state, id, profile, raw, false).await
}
async fn reactivate(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
) -> Result<Json<DataEnvelope<CategoryResponse>>, ApiError> {
    change_status(state, id, profile, raw, true).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use axum::{
        body::Body,
        http::Request,
        response::{IntoResponse, Response},
    };
    use http_body_util::BodyExt;
    use spendsense_app::{
        DatabaseHealth, HealthError, Readiness,
        category::{CategoryChange, CategoryStore},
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
    fn row(name: &str, active: bool) -> Category {
        Category {
            transaction_count: 0,
            id: 7,
            user_id: Some(42),
            name: name.into(),
            kind: CategoryType::Expense,
            active,
            is_system: false,
        }
    }
    fn failure(id: i64) -> Result<(), CategoryError> {
        match id {
            1 => Err(CategoryError::NotFound),
            2 => Err(CategoryError::SystemImmutable),
            3 => Err(CategoryError::DuplicateName),
            4 => Err(CategoryError::Storage),
            _ => Ok(()),
        }
    }
    #[async_trait]
    impl CategoryStore for Store {
        async fn list(
            &self,
            owner: i64,
            f: CategoryFilter,
        ) -> Result<Vec<Category>, CategoryError> {
            assert_eq!(owner, 42);
            if f.kind == Some(CategoryType::Income) {
                return Ok(vec![]);
            }
            Ok(vec![row("Food", f.active.unwrap_or(true))])
        }
        async fn visible(&self, _: i64, _: i64) -> Result<Option<Category>, CategoryError> {
            unreachable!()
        }
        async fn create(
            &self,
            owner: i64,
            name: &str,
            kind: CategoryType,
        ) -> Result<Category, CategoryError> {
            assert_eq!(owner, 42);
            assert_eq!(kind, CategoryType::Expense);
            Ok(row(name, true))
        }
        async fn change(
            &self,
            owner: i64,
            id: i64,
            c: CategoryChange,
        ) -> Result<Category, CategoryError> {
            assert_eq!(owner, 42);
            failure(id)?;
            Ok(match c {
                CategoryChange::Update { name, kind } => {
                    let mut category = row(name.as_deref().unwrap_or("Food"), true);
                    category.kind = kind.unwrap_or(category.kind);
                    category
                }
                CategoryChange::SetActive(a) => row("Food", a),
            })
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
            reference_data: None,
            accounts: None,
            categories: Some(Arc::new(Categories::new(Arc::new(Store)))),
        });
        // This fixture exercises routing/extraction, not JWT verification.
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
                last_name: Some("Smith".into()),
            },
        };
        crate::build_router(state, routes().layer(Extension(profile)))
    }
    async fn request(method: &str, uri: &str, body: &str) -> (StatusCode, serde_json::Value) {
        let response = app()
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
        let id = response
            .headers()
            .get("x-request-id")
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned();
        let json: serde_json::Value =
            serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes())
                .unwrap();
        if !status.is_success() {
            assert_eq!(json["error"]["request_id"], id);
        }
        (status, json)
    }
    #[tokio::test]
    async fn routes_normalize_create_update_and_transition() {
        let (status, json) = request(
            "POST",
            "/v1/categories",
            r#"{"name":" Food ","type":"expense"}"#,
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(
            json["data"],
            serde_json::json!({"id":7,"name":"Food","type":"expense","status":"active","is_system":false,"transaction_count":0})
        );
        let (status, json) =
            request("PATCH", "/v1/categories/7", r#"{"name":" Groceries "}"#).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["data"]["name"], "Groceries");
        assert_eq!(json["data"]["type"], "expense");
        let (status, json) = request("PATCH", "/v1/categories/7", r#"{"type":"income"}"#).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["data"]["type"], "income");
        assert_eq!(json["data"]["name"], "Food");
        let (status, json) = request(
            "PATCH",
            "/v1/categories/7",
            r#"{"name":" Salary ","type":"income"}"#,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["data"]["name"], "Salary");
        assert_eq!(json["data"]["type"], "income");
        for (suffix, expected) in [("deactivate", "inactive"), ("reactivate", "active")] {
            let (status, json) = request("POST", &format!("/v1/categories/7/{suffix}"), "").await;
            assert_eq!(status, StatusCode::OK);
            assert_eq!(json["data"]["status"], expected);
        }
        let (status, json) =
            request("GET", "/v1/categories?type=expense&status=inactive", "").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(json["data"][0]["status"], "inactive");
        let (_, json) = request("GET", "/v1/categories?type=income", "").await;
        assert_eq!(json["data"], serde_json::json!([]));
    }
    #[tokio::test]
    async fn rejects_bad_input_and_maps_errors() {
        for (method, uri, body, code) in [
            ("POST", "/v1/categories", "{", "invalid_json"),
            (
                "POST",
                "/v1/categories",
                r#"{"name":"Food","type":"expense","user_id":2}"#,
                "invalid_json",
            ),
            (
                "POST",
                "/v1/categories",
                r#"{"name":"Food","type":"expense","is_system":true}"#,
                "invalid_json",
            ),
            (
                "POST",
                "/v1/categories",
                r#"{"name":"Food","type":"expense","status":"inactive"}"#,
                "invalid_json",
            ),
            (
                "PATCH",
                "/v1/categories/7",
                r#"{"name":"Food","user_id":2}"#,
                "invalid_json",
            ),
            (
                "PATCH",
                "/v1/categories/7",
                r#"{"type":"transfer"}"#,
                "validation_error",
            ),
            ("PATCH", "/v1/categories/7", r#"{}"#, "validation_error"),
            (
                "PATCH",
                "/v1/categories/7",
                r#"{"name":null,"type":null}"#,
                "validation_error",
            ),
            (
                "POST",
                "/v1/categories",
                r#"{"name":" ","type":"expense"}"#,
                "validation_error",
            ),
            (
                "POST",
                "/v1/categories",
                r#"{"name":"Food","type":"transfer"}"#,
                "validation_error",
            ),
            (
                "GET",
                "/v1/categories?type=transfer",
                "",
                "validation_error",
            ),
            (
                "GET",
                "/v1/categories?status=closed",
                "",
                "validation_error",
            ),
            ("GET", "/v1/categories?other=1", "", "validation_error"),
            (
                "GET",
                "/v1/categories?type=income&type=expense",
                "",
                "validation_error",
            ),
            (
                "POST",
                "/v1/categories/0/deactivate",
                "",
                "validation_error",
            ),
            (
                "POST",
                "/v1/categories/-1/deactivate",
                "",
                "validation_error",
            ),
            (
                "POST",
                "/v1/categories/abc/deactivate",
                "",
                "validation_error",
            ),
            (
                "POST",
                "/v1/categories/9223372036854775808/deactivate",
                "",
                "validation_error",
            ),
        ] {
            let (status, json) = request(method, uri, body).await;
            assert_eq!(status, StatusCode::BAD_REQUEST);
            assert_eq!(json["error"]["code"], code);
        }
        for (id, status, code) in [
            (1, StatusCode::NOT_FOUND, "not_found"),
            (2, StatusCode::FORBIDDEN, "system_category_immutable"),
            (3, StatusCode::CONFLICT, "category_name_taken"),
            (4, StatusCode::INTERNAL_SERVER_ERROR, "internal_error"),
        ] {
            let (actual, json) =
                request("POST", &format!("/v1/categories/{id}/reactivate"), "").await;
            assert_eq!(actual, status);
            assert_eq!(json["error"]["code"], code);
            assert!(!json.to_string().contains("sqlx"));
        }
        for name in ["é".repeat(101), "Food\nDrink".into()] {
            let body = serde_json::json!({"name":name,"type":"expense"}).to_string();
            assert_eq!(
                request("POST", "/v1/categories", &body).await.0,
                StatusCode::BAD_REQUEST
            );
        }
    }
    #[tokio::test]
    async fn compatibility_error_mapping_keeps_envelope() {
        for (error, code) in [
            (CategoryError::Inactive, "category_inactive"),
            (CategoryError::Incompatible, "category_type_mismatch"),
        ] {
            let response: Response = map_error(error, RequestId("test-id".into())).into_response();
            assert_eq!(response.status(), StatusCode::BAD_REQUEST);
            let json: serde_json::Value =
                serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes())
                    .unwrap();
            assert_eq!(json["error"]["code"], code);
            assert_eq!(json["error"]["request_id"], "test-id");
        }
    }
}
