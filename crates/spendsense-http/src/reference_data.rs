use crate::{
    AppState,
    auth::AuthenticatedProfile,
    error::{ApiError, DataEnvelope, RequestId},
};
use axum::{Extension, Json, extract::State};
use serde::Serialize;
use spendsense_app::reference_data::{AccountType, Currency};
use std::sync::Arc;

#[derive(Serialize)]
pub(crate) struct CurrencyResponse {
    id: i64,
    name: String,
    code: String,
    decimal_places: i16,
}

impl From<Currency> for CurrencyResponse {
    fn from(value: Currency) -> Self {
        Self {
            id: value.id,
            name: value.name,
            code: value.code,
            decimal_places: value.decimal_places,
        }
    }
}

#[derive(Serialize)]
pub(crate) struct AccountTypeResponse {
    id: i64,
    name: String,
    category: String,
}

impl From<AccountType> for AccountTypeResponse {
    fn from(value: AccountType) -> Self {
        Self {
            id: value.id,
            name: value.name,
            category: value.category,
        }
    }
}

pub(crate) async fn currencies(
    State(state): State<Arc<AppState>>,
    Extension(request_id): Extension<RequestId>,
    Extension(_profile): Extension<AuthenticatedProfile>,
) -> Result<Json<DataEnvelope<Vec<CurrencyResponse>>>, ApiError> {
    let data = state
        .reference_data
        .as_ref()
        .expect("protected router has reference data")
        .currencies()
        .await
        .map_err(|_| ApiError::internal(request_id))?
        .into_iter()
        .map(CurrencyResponse::from)
        .collect();
    Ok(Json(DataEnvelope { data }))
}

pub(crate) async fn account_types(
    State(state): State<Arc<AppState>>,
    Extension(request_id): Extension<RequestId>,
    Extension(_profile): Extension<AuthenticatedProfile>,
) -> Result<Json<DataEnvelope<Vec<AccountTypeResponse>>>, ApiError> {
    let data = state
        .reference_data
        .as_ref()
        .expect("protected router has reference data")
        .account_types()
        .await
        .map_err(|_| ApiError::internal(request_id))?
        .into_iter()
        .map(AccountTypeResponse::from)
        .collect();
    Ok(Json(DataEnvelope { data }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use axum::{http::StatusCode, response::IntoResponse};
    use http_body_util::BodyExt;
    use spendsense_app::{
        DatabaseHealth, HealthError, Readiness,
        identity::{Identity, User},
        reference_data::{ReferenceData, ReferenceDataError, ReferenceDataStore},
    };

    struct Ready;

    #[async_trait]
    impl DatabaseHealth for Ready {
        async fn check(&self) -> Result<(), HealthError> {
            Ok(())
        }
    }

    struct FakeStore {
        fail: bool,
    }

    #[async_trait]
    impl ReferenceDataStore for FakeStore {
        async fn currencies(&self) -> Result<Vec<Currency>, ReferenceDataError> {
            if self.fail {
                return Err(ReferenceDataError);
            }
            Ok(vec![Currency {
                id: 1,
                name: "Mexican Peso".into(),
                code: "MXN".into(),
                decimal_places: 2,
            }])
        }

        async fn account_types(&self) -> Result<Vec<AccountType>, ReferenceDataError> {
            if self.fail {
                return Err(ReferenceDataError);
            }
            Ok(vec![AccountType {
                id: 2,
                name: "Savings".into(),
                category: "savings".into(),
            }])
        }
    }

    fn state(fail: bool) -> Arc<AppState> {
        Arc::new(AppState {
            readiness: Arc::new(Readiness::new(Arc::new(Ready))),
            profiles: None,
            oidc: None,
            categories: None,
            reference_data: Some(Arc::new(ReferenceData::new(Arc::new(FakeStore { fail })))),
            accounts: None,
            transactions: None,
            transfers: None,
            dashboard: None,
        })
    }

    fn profile(id: i64) -> AuthenticatedProfile {
        AuthenticatedProfile {
            identity: Identity {
                issuer: "https://issuer.example/".into(),
                subject: id.to_string(),
            },
            user: User {
                id,
                email: format!("user-{id}@example.com"),
                username: Some(format!("user{id}")),
                first_name: Some("Test".into()),
                last_name: Some("User".into()),
            },
        }
    }

    #[tokio::test]
    async fn both_completed_users_receive_the_same_shared_options() {
        let state = state(false);
        let first = currencies(
            State(state.clone()),
            Extension(RequestId("a".into())),
            Extension(profile(1)),
        )
        .await
        .ok()
        .expect("currency read succeeds");
        let second = currencies(
            State(state.clone()),
            Extension(RequestId("b".into())),
            Extension(profile(2)),
        )
        .await
        .ok()
        .expect("currency read succeeds");
        let first_json = serde_json::to_value(first.0).unwrap();
        let second_json = serde_json::to_value(second.0).unwrap();
        assert_eq!(first_json, second_json);
        assert_eq!(first_json["data"][0]["code"], "MXN");

        let first = account_types(
            State(state.clone()),
            Extension(RequestId("a".into())),
            Extension(profile(1)),
        )
        .await
        .ok()
        .expect("account-type read succeeds");
        let second = account_types(
            State(state),
            Extension(RequestId("b".into())),
            Extension(profile(2)),
        )
        .await
        .ok()
        .expect("account-type read succeeds");
        let first_json = serde_json::to_value(first.0).unwrap();
        let second_json = serde_json::to_value(second.0).unwrap();
        assert_eq!(first_json, second_json);
        assert_eq!(first_json["data"][0]["category"], "savings");
    }

    #[tokio::test]
    async fn storage_failure_returns_generic_internal_error() {
        let response = currencies(
            State(state(true)),
            Extension(RequestId("test-id".into())),
            Extension(profile(1)),
        )
        .await
        .err()
        .unwrap()
        .into_response();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["error"]["code"], "internal_error");
        assert_eq!(body["error"]["request_id"], "test-id");

        let response = account_types(
            State(state(true)),
            Extension(RequestId("other-id".into())),
            Extension(profile(2)),
        )
        .await
        .err()
        .unwrap()
        .into_response();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }
}
