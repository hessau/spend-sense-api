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

#[derive(Serialize)]
pub(crate) struct ProfileResponse {
    state: &'static str,
    user: UserResponse,
    missing_fields: Vec<&'static str>,
}

#[derive(Serialize)]
pub(crate) struct UserResponse {
    id: i64,
    email: String,
    username: Option<String>,
    first_name: Option<String>,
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompleteProfile {
    username: Option<String>,
    first_name: Option<String>,
    last_name: Option<String>,
}

impl ValidateInput for CompleteProfile {
    fn validate(&self) -> Vec<FieldError> {
        Vec::new()
    }
}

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
