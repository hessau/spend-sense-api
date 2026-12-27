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
        let Json(value) = Json::<T>::from_request(req, state).await.map_err(|_| {
            ApiError::new(
                StatusCode::BAD_REQUEST,
                "invalid_json",
                "Request body must be valid JSON",
                request_id.clone(),
            )
        })?;
        let errors = value.validate();
        if errors.is_empty() {
            Ok(Self(value))
        } else {
            Err(ApiError::validation(request_id, errors))
        }
    }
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
}
