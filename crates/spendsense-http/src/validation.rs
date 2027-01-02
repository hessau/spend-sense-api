use crate::error::{ApiError, FieldError, RequestId};
use axum::{
    Json,
    extract::{FromRequest, Request},
    http::StatusCode,
};
use chrono::NaiveDate;
use serde::de::DeserializeOwned;

/// Implement on request DTOs. Validation stays at the HTTP boundary.
pub trait ValidateInput {
    fn validate(&self) -> Vec<FieldError>;
}

pub struct ValidatedJson<T>(pub T);

impl<S, T> FromRequest<S> for ValidatedJson<T>
where
    S: Send + Sync,
    T: DeserializeOwned + ValidateInput,
{
    type Rejection = ApiError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let request_id = req
            .extensions()
            .get::<RequestId>()
            .cloned()
            .unwrap_or_else(|| RequestId("unknown".into()));
        let Json(value) = Json::<T>::from_request(req, state).await.map_err(|e| {
            // Valid JSON that simply leaves a value out is a missing field, not broken JSON.
            match missing_field(&e.body_text()) {
                Some(name) => ApiError::validation(
                    request_id.clone(),
                    vec![FieldError {
                        field: name,
                        message: "Is required".into(),
                    }],
                ),
                None => ApiError::new(
                    StatusCode::BAD_REQUEST,
                    "invalid_json",
                    "Request body must be valid JSON",
                    request_id.clone(),
                ),
            }
        })?;
        let errors = value.validate();
        if errors.is_empty() {
            Ok(Self(value))
        } else {
            Err(ApiError::validation(request_id, errors))
        }
    }
}

/// The name Serde reports for a field the body left out, if that is what went wrong.
/// An unknown field, a wrong type and malformed JSON all stay "invalid_json".
fn missing_field(reported: &str) -> Option<String> {
    let rest = reported.split_once("missing field `")?.1;
    let name = rest.split_once('`')?.0;
    let usable = !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    usable.then(|| name.to_owned())
}

/// The first day of a month written exactly as YYYY-MM.
pub(crate) fn first_day_of_month(raw: &str) -> Option<NaiveDate> {
    let bytes = raw.as_bytes();
    let well_formed = bytes.len() == 7
        && bytes.iter().enumerate().all(|(i, c)| {
            if i == 4 {
                *c == b'-'
            } else {
                c.is_ascii_digit()
            }
        });
    if !well_formed {
        return None;
    }
    format!("{raw}-01").parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_are_four_digits_a_dash_and_two_digits() {
        let day = first_day_of_month("2027-01").unwrap();
        assert_eq!(day.to_string(), "2027-01-01");
        for raw in [
            "2027-13", "2027-1", "202-701", "+027-01", "2027/01", "2027-011", "202é-1", "",
        ] {
            assert_eq!(first_day_of_month(raw), None, "{raw}");
        }
    }

    #[test]
    fn tells_a_missing_field_from_broken_json() {
        let body = "Failed to deserialize the JSON body into the target type: missing field `expected_date` at line 1 column 120";
        assert_eq!(missing_field(body).as_deref(), Some("expected_date"));
        for other in [
            "Failed to parse the request body as JSON: expected value at line 1 column 1",
            "Failed to deserialize the JSON body into the target type: unknown field `note`, expected one of `type`, `name`",
            "Expected request with `Content-Type: application/json`",
            "missing field `` at line 1 column 2",
            "missing field `not a field name` at line 1 column 2",
        ] {
            assert_eq!(missing_field(other), None, "{other}");
        }
    }
}
