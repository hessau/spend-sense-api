use crate::{
    AppState,
    auth::{AuthenticatedProfile, map_identity_error},
    error::{ApiError, DataEnvelope, FieldError, RequestId},
    validation::{ValidateInput, ValidatedJson},
};
use axum::{Extension, Json, extract::State};
use serde::{Deserialize, Serialize};
use spendsense_app::identity::{CompletionInput, User};
use std::sync::Arc;

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct ProfileResponse {
    /// "needs_profile" when fields are missing; otherwise "complete".
    #[schema(value_type = String)]
    state: &'static str,
    user: UserResponse,
    missing_fields: Vec<&'static str>,
}

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct UserResponse {
    id: i64,
    email: String,
    #[schema(required = true)]
    username: Option<String>,
    #[schema(required = true)]
    first_name: Option<String>,
    #[schema(required = true)]
    last_name: Option<String>,
}

impl From<User> for UserResponse {
    fn from(user: User) -> Self {
        Self {
            id: user.id,
            email: user.email,
            username: user.username,
            first_name: user.first_name,
            last_name: user.last_name,
        }
    }
}

/// Supply missing fields only. Stored values win over submitted values.
/// Omitted/null values are accepted in JSON but completion fails if a required
/// field is still absent after merging saved values. Email is provider-owned.
#[derive(Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CompleteProfile {
    /// Missing username: 3–30 ASCII letters, digits, underscores or hyphens.
    username: Option<String>,
    /// Missing name: trimmed, nonblank, no controls, at most 100 Unicode scalar values.
    first_name: Option<String>,
    /// Same validation as first_name when the stored last name is missing.
    last_name: Option<String>,
}

impl ValidateInput for CompleteProfile {
    fn validate(&self) -> Vec<FieldError> {
        Vec::new()
    }
}

/// Provision or retrieve the local profile. First valid use can create a pending account.
/// Existing profiles need no Auth0 UserInfo fetch.
#[utoipa::path(
    get, path = "/v1/me/profile", tag = "Profile",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Saved pending or complete profile", body = DataEnvelope<ProfileResponse>,
            examples(
                ("pending" = (value = json!({"data":{"state":"needs_profile","user":{"id":42,"email":"alice@example.com","username":null,"first_name":null,"last_name":null},"missing_fields":["username","first_name","last_name"]}}))),
                ("complete" = (value = json!({"data":{"state":"complete","user":{"id":42,"email":"alice@example.com","username":"alice","first_name":"Alice","last_name":"Smith"},"missing_fields":[]}})))
            )),
        (status = 401, description = "unauthorized: missing/invalid token, inactive identity, or mismatched provider subject", body = crate::error::ErrorEnvelope),
        (status = 409, description = "email_conflict: provider email belongs to another account", body = crate::error::ErrorEnvelope),
        (status = 500, description = "internal_error: storage failure; details hidden", body = crate::error::ErrorEnvelope),
        (status = 502, description = "provider_profile_incomplete: missing/invalid provider email; fields identifies email", body = crate::error::ErrorEnvelope),
        (status = 503, description = "dependency_unavailable: identity provider unavailable", body = crate::error::ErrorEnvelope)
    )
)]
pub async fn get_profile(
    Extension(profile): Extension<AuthenticatedProfile>,
) -> Json<DataEnvelope<ProfileResponse>> {
    let missing_fields = profile.user.missing_fields();
    Json(DataEnvelope {
        data: ProfileResponse {
            state: if missing_fields.is_empty() {
                "complete"
            } else {
                "needs_profile"
            },
            user: profile.user.into(),
            missing_fields,
        },
    })
}

/// Complete missing fields and create the linked self Person. Retries return the saved
/// user. Stored values win, email cannot be submitted, and no redirect is returned.
#[utoipa::path(
    post, path = "/v1/me/profile", tag = "Profile",
    security(("bearer_auth" = [])),
    request_body(content = CompleteProfile, example = json!({"username":"alice","first_name":"Alice","last_name":"Smith"})),
    responses(
        (status = 200, description = "Completed user including idempotent retries", body = DataEnvelope<UserResponse>,
            example = json!({"data":{"id":42,"email":"alice@example.com","username":"alice","first_name":"Alice","last_name":"Smith"}})),
        (status = 400, description = "invalid_json: malformed JSON, wrong content type, or unknown fields; validation_error: missing/invalid values after merging saved fields", body = crate::error::ErrorEnvelope,
            examples(
                ("invalid_json" = (value = json!({"error":{"code":"invalid_json","message":"Request body must be valid JSON","request_id":"00000000-0000-4000-8000-000000000001"}}))),
                ("validation_error" = (value = json!({"error":{"code":"validation_error","message":"Request validation failed","request_id":"00000000-0000-4000-8000-000000000001","fields":[{"field":"username","message":"This field is required"}]}})))
            )),
        (status = 401, description = "unauthorized: missing/invalid token, inactive identity, or mismatched provider subject", body = crate::error::ErrorEnvelope),
        (status = 409, description = "email_conflict during provisioning or username_conflict during completion", body = crate::error::ErrorEnvelope,
            example = json!({"error":{"code":"username_conflict","message":"Username is already in use","request_id":"00000000-0000-4000-8000-000000000001","fields":[{"field":"username","message":"Choose another username"}]}})),
        (status = 500, description = "internal_error: storage failure; details hidden", body = crate::error::ErrorEnvelope),
        (status = 502, description = "provider_profile_incomplete: missing/invalid provider email; fields identifies email", body = crate::error::ErrorEnvelope),
        (status = 503, description = "dependency_unavailable: identity provider unavailable", body = crate::error::ErrorEnvelope)
    )
)]
pub async fn complete_profile(
    State(state): State<Arc<AppState>>,
    Extension(request_id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    ValidatedJson(input): ValidatedJson<CompleteProfile>,
) -> Result<Json<DataEnvelope<UserResponse>>, ApiError> {
    let user = state
        .profiles
        .as_ref()
        .expect("protected router has a profile store")
        .complete(
            &profile.identity,
            CompletionInput {
                username: input.username,
                first_name: input.first_name,
                last_name: input.last_name,
            },
        )
        .await
        .map_err(|error| map_identity_error(error, request_id))?;
    Ok(Json(DataEnvelope { data: user.into() }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use spendsense_app::{
        DatabaseHealth, HealthError, Readiness,
        identity::{CompleteFields, Identity, IdentityError, IdentityLookup, IdentityStore},
    };

    struct Ready;

    #[async_trait]
    impl DatabaseHealth for Ready {
        async fn check(&self) -> Result<(), HealthError> {
            Ok(())
        }
    }

    struct CapturingStore;

    #[test]
    fn completion_rejects_client_email() {
        let input = r#"{"email":"alice@example.com","username":"alice","first_name":"Alice","last_name":"Smith"}"#;
        assert!(serde_json::from_str::<CompleteProfile>(input).is_err());
    }

    #[async_trait]
    impl IdentityStore for CapturingStore {
        async fn lookup(&self, _: &Identity) -> Result<IdentityLookup, IdentityError> {
            Ok(IdentityLookup::Active(User {
                id: 42,
                email: "alice@example.com".into(),
                username: None,
                first_name: None,
                last_name: None,
            }))
        }

        async fn provision(&self, _: &Identity, _: &str) -> Result<User, IdentityError> {
            unreachable!()
        }

        async fn complete(
            &self,
            _: &Identity,
            fields: &CompleteFields,
        ) -> Result<User, IdentityError> {
            Ok(User {
                id: 42,
                email: "alice@example.com".into(),
                username: Some(fields.username.clone()),
                first_name: Some(fields.first_name.clone()),
                last_name: Some(fields.last_name.clone()),
            })
        }
    }

    #[tokio::test]
    async fn complete_profile_saves_username_chosen_by_client() {
        let state = Arc::new(AppState {
            readiness: Arc::new(Readiness::new(Arc::new(Ready))),
            profiles: Some(Arc::new(spendsense_app::identity::UserProfiles::new(
                Arc::new(CapturingStore),
            ))),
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
                issuer: "https://issuer.example/".into(),
                subject: "auth0|new".into(),
            },
            user: User {
                id: 42,
                email: "alice@example.com".into(),
                username: None,
                first_name: None,
                last_name: None,
            },
        };
        let result = complete_profile(
            State(state),
            Extension(RequestId("test-id".into())),
            Extension(profile),
            ValidatedJson(CompleteProfile {
                username: Some("my_username".into()),
                first_name: Some("Alice".into()),
                last_name: Some("Smith".into()),
            }),
        )
        .await;
        let Ok(Json(response)) = result else {
            panic!("profile completion failed");
        };
        let json = serde_json::to_value(response).unwrap();
        assert_eq!(json["data"]["username"], "my_username");
        assert_eq!(json["data"]["first_name"], "Alice");
        assert_eq!(json["data"]["last_name"], "Smith");
    }

    #[tokio::test]
    async fn profile_response_shows_pending_and_complete_users() {
        let identity = Identity {
            issuer: "https://issuer.example/".into(),
            subject: "auth0|new".into(),
        };
        let pending = User {
            id: 42,
            email: "alice@example.com".into(),
            username: None,
            first_name: None,
            last_name: None,
        };
        let new_profile = AuthenticatedProfile {
            identity: identity.clone(),
            user: pending.clone(),
        };
        let Json(new_response) = get_profile(Extension(new_profile)).await;
        let new_json = serde_json::to_value(new_response).unwrap();
        assert_eq!(new_json["data"]["state"], "needs_profile");
        assert_eq!(new_json["data"]["user"]["id"], 42);
        assert_eq!(new_json["data"]["user"]["email"], "alice@example.com");
        assert_eq!(
            new_json["data"]["missing_fields"],
            serde_json::json!(["username", "first_name", "last_name"])
        );
        assert!(new_json["data"].get("suggestions").is_none());

        let Json(existing_response) = get_profile(Extension(AuthenticatedProfile {
            identity,
            user: User {
                username: Some("alice".into()),
                first_name: Some("Alice".into()),
                last_name: Some("Smith".into()),
                ..pending
            },
        }))
        .await;
        let existing_json = serde_json::to_value(existing_response).unwrap();
        assert_eq!(existing_json["data"]["state"], "complete");
        assert_eq!(existing_json["data"]["user"]["id"], 42);
        assert_eq!(existing_json["data"]["user"]["username"], "alice");
        assert_eq!(
            existing_json["data"]["missing_fields"],
            serde_json::json!([])
        );
    }
}
