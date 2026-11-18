use crate::{
    AppState,
    error::{ApiError, FieldError, RequestId},
    oidc::{OidcError, ProviderProfile},
};
use axum::{
    extract::{Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use spendsense_app::identity::{Identity, IdentityError, IdentityLookup, User, valid_email};
use std::sync::Arc;

/// Installed on the protected route group. Pending users may reach the profile route.
#[derive(Clone)]
pub(crate) struct AuthenticatedProfile {
    pub identity: Identity,
    pub user: User,
}

pub(crate) async fn require_auth(
    State(state): State<Arc<AppState>>,
    mut request: Request,
    next: Next,
) -> Response {
    let request_id = request
        .extensions()
        .get::<RequestId>()
        .expect("request context middleware installs a request ID")
        .clone();
    match authenticate(&state, request.headers(), &request_id).await {
        Ok(profile) => {
            if profile_required(&profile.user, request.uri().path()) {
                return incomplete_profile_response(request_id);
            }
            request.extensions_mut().insert(profile);
            next.run(request).await
        }
        Err(error) => error.into_response(),
    }
}

async fn authenticate(
    state: &AppState,
    headers: &HeaderMap,
    request_id: &RequestId,
) -> Result<AuthenticatedProfile, ApiError> {
    let oidc = state.oidc.as_ref().ok_or_else(|| {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "dependency_unavailable",
            "Service is not ready",
            request_id.clone(),
        )
    })?;
    let profiles = state.profiles.as_ref().ok_or_else(|| {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "dependency_unavailable",
            "Service is not ready",
            request_id.clone(),
        )
    })?;
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .filter(|token| !token.is_empty() && !token.contains(char::is_whitespace))
        .ok_or_else(|| unauthorized(request_id.clone()))?;
    let subject = oidc
        .validate(token)
        .await
        .map_err(|error| map_oidc_error(error, request_id.clone()))?;
    let identity = Identity {
        issuer: oidc.issuer().into(),
        subject,
    };
    let lookup = profiles
        .lookup(&identity)
        .await
        .map_err(|error| map_identity_error(error, request_id.clone()))?;
    let user = match lookup {
        IdentityLookup::Active(user) => user,
        IdentityLookup::Unknown => {
            let provider = oidc
                .user_info(token, &identity.subject)
                .await
                .map_err(|error| map_oidc_error(error, request_id.clone()))?;
            let email = required_email(&provider, request_id.clone())?;
            profiles
                .provision(&identity, &email)
                .await
                .map_err(|error| map_identity_error(error, request_id.clone()))?
        }
        IdentityLookup::Inactive => return Err(unauthorized(request_id.clone())),
    };
    Ok(AuthenticatedProfile { identity, user })
}

fn profile_required(user: &User, path: &str) -> bool {
    !user.is_complete() && path != "/v1/me/profile"
}

fn incomplete_profile_response(request_id: RequestId) -> Response {
    ApiError::new(
        StatusCode::FORBIDDEN,
        "profile_required",
        "Complete your profile before accessing this resource",
        request_id,
    )
    .into_response()
}

fn required_email(profile: &ProviderProfile, request_id: RequestId) -> Result<String, ApiError> {
    profile
        .email
        .as_deref()
        .map(str::trim)
        .filter(|value| valid_email(value))
        .map(str::to_owned)
        .ok_or_else(|| {
            ApiError::new(
                StatusCode::BAD_GATEWAY,
                "provider_profile_incomplete",
                "Auth0 did not return the required profile fields",
                request_id,
            )
            .with_fields(vec![FieldError {
                field: "email".into(),
                message: "Auth0 must return a valid email address".into(),
            }])
        })
}

fn unauthorized(request_id: RequestId) -> ApiError {
    ApiError::new(
        StatusCode::UNAUTHORIZED,
        "unauthorized",
        "Authentication required",
        request_id,
    )
}

fn map_oidc_error(error: OidcError, request_id: RequestId) -> ApiError {
    match error {
        OidcError::InvalidToken => unauthorized(request_id),
        OidcError::ProviderUnavailable => ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "dependency_unavailable",
            "Identity provider unavailable",
            request_id,
        ),
    }
}

pub(crate) fn map_identity_error(error: IdentityError, request_id: RequestId) -> ApiError {
    use IdentityError::*;
    let (field, message) = match error {
        Inactive => return unauthorized(request_id),
        Storage => return ApiError::internal(request_id),
        EmailTaken => {
            return ApiError::new(
                StatusCode::CONFLICT,
                "email_conflict",
                "Email is already in use",
                request_id,
            )
            .with_fields(vec![FieldError {
                field: "email".into(),
                message: "This email belongs to another account".into(),
            }]);
        }
        UsernameTaken => {
            return ApiError::new(
                StatusCode::CONFLICT,
                "username_conflict",
                "Username is already in use",
                request_id,
            )
            .with_fields(vec![FieldError {
                field: "username".into(),
                message: "Choose another username".into(),
            }]);
        }
        InvalidEmail => ("email", "Enter a valid email address"),
        InvalidUsername => (
            "username",
            "Use 3 to 30 letters, numbers, underscores, or hyphens",
        ),
        UsernameIsEmail => ("username", "Username must differ from email"),
        MissingField(field) => (field, "This field is required"),
        InvalidField(field) => (field, "Enter a nonblank name of at most 100 characters"),
    };
    ApiError::validation(
        request_id,
        vec![FieldError {
            field: field.into(),
            message: message.into(),
        }],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use http_body_util::BodyExt;

    #[test]
    fn username_collision_reports_conflict() {
        let response =
            map_identity_error(IdentityError::UsernameTaken, RequestId("test-id".into()))
                .into_response();
        assert_eq!(response.status(), StatusCode::CONFLICT);
    }

    #[test]
    fn field_errors_and_email_collision_are_distinct() {
        assert_eq!(
            map_identity_error(IdentityError::EmailTaken, RequestId("test-id".into()))
                .into_response()
                .status(),
            StatusCode::CONFLICT
        );
        assert_eq!(
            map_identity_error(
                IdentityError::MissingField("last_name"),
                RequestId("test-id".into())
            )
            .into_response()
            .status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            map_identity_error(
                IdentityError::InvalidField("first_name"),
                RequestId("test-id".into())
            )
            .into_response()
            .status(),
            StatusCode::BAD_REQUEST
        );
    }

    #[tokio::test]
    async fn incomplete_profile_is_blocked_except_at_profile() {
        let pending = User {
            id: 1,
            email: "alice@example.com".into(),
            username: None,
            first_name: None,
            last_name: None,
        };
        let complete = User {
            username: Some("alice".into()),
            first_name: Some("Alice".into()),
            last_name: Some("Smith".into()),
            ..pending.clone()
        };
        assert!(!profile_required(&pending, "/v1/me/profile"));
        assert!(profile_required(&pending, "/v1/accounts"));
        assert!(profile_required(&pending, "/v1/currencies"));
        assert!(profile_required(&pending, "/v1/account-types"));
        assert!(profile_required(&pending, "/v1/timezones"));
        assert!(!profile_required(&complete, "/v1/accounts"));
        for path in [
            "/v1/accounts",
            "/v1/accounts/1",
            "/v1/accounts/1/deactivate",
            "/v1/accounts/1/reactivate",
            "/v1/accounts/1/close",
            "/v1/accounts/1/currencies",
            "/v1/accounts/1/currencies/2",
            "/v1/accounts/1/currencies/2/make-primary",
            "/v1/accounts/1/currencies/2/deactivate",
            "/v1/transfers",
            "/v1/transfers/1",
            "/v1/dashboard/summary",
            "/v1/transactions",
            "/v1/transactions/1",
            "/v1/categories",
            "/v1/categories/1",
            "/v1/categories/1/deactivate",
            "/v1/categories/1/reactivate",
        ] {
            assert!(profile_required(&pending, path));
            assert!(!profile_required(&complete, path));
        }

        assert!(!profile_required(&complete, "/v1/currencies"));
        assert!(!profile_required(&complete, "/v1/account-types"));
        assert!(!profile_required(&complete, "/v1/timezones"));
        let blocked = incomplete_profile_response(RequestId("test-id".into()));
        assert_eq!(blocked.status(), StatusCode::FORBIDDEN);
        assert!(blocked.headers().get(header::LOCATION).is_none());
        let bytes = blocked.into_body().collect().await.unwrap().to_bytes();
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["error"]["code"], "profile_required");
    }

    #[test]
    fn missing_auth0_email_fails_for_new_profile() {
        let profile = ProviderProfile {
            sub: "auth0|subject".into(),
            email: None,
        };
        let result = required_email(&profile, RequestId("test-id".into()));
        assert_eq!(
            result.err().unwrap().into_response().status(),
            StatusCode::BAD_GATEWAY
        );
    }
}
