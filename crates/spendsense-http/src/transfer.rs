use crate::{
    AppState,
    auth::AuthenticatedProfile,
    error::{ApiError, DataEnvelope, FieldError, RequestId},
    transaction::{Explain, Input, date, field, key, map_error, path_id},
    validation::{ValidateInput, ValidatedJson},
};
use axum::{
    Extension, Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    routing::post,
};
use serde::{Deserialize, Serialize};
use spendsense_app::{
    account::parse_money,
    transaction::{NullablePatch, TransactionError},
    transfer::*,
};
use std::sync::Arc;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new().route("/v1/transfers", post(create)).route(
        "/v1/transfers/{transferId}",
        axum::routing::get(detail).patch(update).delete(delete),
    )
}
#[derive(Clone, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct CreateTransfer {
    source_account_id: i64,
    source_currency_id: i64,
    source_amount: String,
    destination_account_id: i64,
    destination_currency_id: i64,
    destination_amount: String,
    /// Destination units per source unit; required, 1 for same-currency transfers.
    exchange_rate: String,
    transfer_date: String,
    description: Option<String>,
    notes: Option<String>,
}
fn money(s: &str) -> Result<bigdecimal::BigDecimal, TransactionError> {
    parse_money(s).map_err(|_| TransactionError::InvalidInput)
}
impl CreateTransfer {
    fn draft(&self) -> Result<TransferDraft, TransactionError> {
        TransferDraft {
            source_account_id: self.source_account_id,
            source_currency_id: self.source_currency_id,
            source_amount: money(&self.source_amount)?,
            destination_account_id: self.destination_account_id,
            destination_currency_id: self.destination_currency_id,
            destination_amount: money(&self.destination_amount)?,
            exchange_rate: rate(&self.exchange_rate)?,
            transfer_date: date(&self.transfer_date)?,
            description: self.description.clone(),
            notes: self.notes.clone(),
        }
        .normalize()
    }
}
// Rate precision differs from monetary precision; accept a plain decimal only.
fn rate(s: &str) -> Result<bigdecimal::BigDecimal, TransactionError> {
    if s.is_empty() || s.len() > 32 || !s.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return Err(TransactionError::InvalidInput);
    }
    s.parse().map_err(|_| TransactionError::InvalidInput)
}
const RATE: &str = "Must be a plain number above zero, with at most 10 decimals";
fn explain_rate(found: &mut Explain, value: Option<&str>) {
    let ok = value.is_none_or(|v| rate(v).is_ok_and(|r| validate_rate(&r).is_ok()));
    found.check(ok, "exchange_rate", RATE);
}
impl ValidateInput for CreateTransfer {
    fn validate(&self) -> Vec<FieldError> {
        if self.draft().is_ok() {
            return vec![];
        }
        let mut found = Explain::default();
        found.id("source_account_id", Some(self.source_account_id));
        found.id("source_currency_id", Some(self.source_currency_id));
        found.id("destination_account_id", Some(self.destination_account_id));
        found.id(
            "destination_currency_id",
            Some(self.destination_currency_id),
        );
        found.check(
            !(self.source_account_id == self.destination_account_id
                && self.source_currency_id == self.destination_currency_id),
            "destination_currency_id",
            "Must be a different currency when both sides are the same account",
        );
        found.amount("source_amount", Some(&self.source_amount));
        found.amount("destination_amount", Some(&self.destination_amount));
        explain_rate(&mut found, Some(&self.exchange_rate));
        // Only when each value is right by itself can the two sides disagree.
        if found.0.is_empty() && self.source_currency_id == self.destination_currency_id {
            let same = money(&self.source_amount)
                .ok()
                .zip(money(&self.destination_amount).ok())
                .is_some_and(|(a, b)| same_currency_amounts(&a, &b));
            let message = "Must equal the source amount when both sides use one currency";
            found.check(same, "destination_amount", message);
            let one = rate(&self.exchange_rate).is_ok_and(|r| same_currency_rate(&r));
            let message = "Must be 1 when both sides use one currency";
            found.check(one, "exchange_rate", message);
        }
        found.date("transfer_date", Some(&self.transfer_date));
        found.description(self.description.as_deref());
        found.notes(self.notes.as_deref());
        found.done()
    }
}
#[derive(Clone, Default, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct PatchTransfer {
    #[serde(default)]
    #[schema(value_type=i64,required=false)]
    source_account_id: Input<i64>,
    #[serde(default)]
    #[schema(value_type=i64,required=false)]
    source_currency_id: Input<i64>,
    #[serde(default)]
    #[schema(value_type=String,required=false)]
    source_amount: Input<String>,
    #[serde(default)]
    #[schema(value_type=i64,required=false)]
    destination_account_id: Input<i64>,
    #[serde(default)]
    #[schema(value_type=i64,required=false)]
    destination_currency_id: Input<i64>,
    #[serde(default)]
    #[schema(value_type=String,required=false)]
    destination_amount: Input<String>,
    #[serde(default)]
    #[schema(value_type=String,required=false)]
    exchange_rate: Input<String>,
    #[serde(default)]
    #[schema(value_type=String,required=false)]
    transfer_date: Input<String>,
    #[serde(default)]
    #[schema(value_type=Option<String>)]
    description: Input<Option<String>>,
    #[serde(default)]
    #[schema(value_type=Option<String>)]
    notes: Input<Option<String>>,
}
impl PatchTransfer {
    fn patch(self) -> Result<TransferPatch, TransactionError> {
        let p = TransferPatch {
            source_account_id: self.source_account_id.optional(),
            source_currency_id: self.source_currency_id.optional(),
            source_amount: self
                .source_amount
                .optional()
                .as_deref()
                .map(money)
                .transpose()?,
            destination_account_id: self.destination_account_id.optional(),
            destination_currency_id: self.destination_currency_id.optional(),
            destination_amount: self
                .destination_amount
                .optional()
                .as_deref()
                .map(money)
                .transpose()?,
            exchange_rate: self
                .exchange_rate
                .optional()
                .as_deref()
                .map(rate)
                .transpose()?,
            transfer_date: self
                .transfer_date
                .optional()
                .as_deref()
                .map(date)
                .transpose()?,
            description: self.description.nullable(),
            notes: self.notes.nullable(),
        };
        if p.source_account_id.is_none()
            && p.source_currency_id.is_none()
            && p.source_amount.is_none()
            && p.destination_account_id.is_none()
            && p.destination_currency_id.is_none()
            && p.destination_amount.is_none()
            && p.exchange_rate.is_none()
            && p.transfer_date.is_none()
            && matches!(p.description, NullablePatch::Keep)
            && matches!(p.notes, NullablePatch::Keep)
        {
            return Err(TransactionError::InvalidInput);
        }
        Ok(p)
    }
}
impl ValidateInput for PatchTransfer {
    fn validate(&self) -> Vec<FieldError> {
        // Checked before the merge: an amount of zero or less is refused whatever was saved, and
        // after the merge nothing says which field it came from.
        let v = self.clone();
        let mut found = Explain::default();
        found.amount("source_amount", v.source_amount.optional().as_deref());
        found.amount(
            "destination_amount",
            v.destination_amount.optional().as_deref(),
        );
        explain_rate(&mut found, v.exchange_rate.optional().as_deref());
        found.date("transfer_date", v.transfer_date.optional().as_deref());
        found.id("source_account_id", v.source_account_id.optional());
        found.id("source_currency_id", v.source_currency_id.optional());
        found.id(
            "destination_account_id",
            v.destination_account_id.optional(),
        );
        let currency = v.destination_currency_id.optional();
        found.id("destination_currency_id", currency);
        found.description(v.description.optional().flatten().as_deref());
        found.notes(v.notes.optional().flatten().as_deref());
        if !found.0.is_empty() {
            return found.0;
        }
        match self.clone().patch() {
            Ok(_) => vec![],
            Err(_) => vec![field("input", "Send at least one change")],
        }
    }
}
const RECONCILE: &str = "The amounts must fit their currencies' decimals, and the destination \
                         amount must be the source amount times the exchange rate, rounded to \
                         the destination currency's decimals";
/// A new transfer refused after its fields were read: each value is right by itself, so only the
/// saved currencies can show it, and it names what the two sides must agree on.
fn refused(e: TransactionError, id: RequestId) -> ApiError {
    if e != TransactionError::InvalidInput {
        return map_error(e, id);
    }
    ApiError::validation(id, vec![field("destination_amount", RECONCILE)])
}
/// A change refused after its fields were read: it does not fit what is already saved. The
/// request cannot show which saved value it meets, so no single field is named.
fn refused_change(e: TransactionError, id: RequestId) -> ApiError {
    if e != TransactionError::InvalidInput {
        return map_error(e, id);
    }
    let message = format!(
        "This change does not fit the saved transfer. The two sides must not be the same account \
         and currency. With one currency on both sides the amounts are equal and the rate is 1. \
         {RECONCILE}"
    );
    ApiError::validation(id, vec![field("input", &message)])
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct TransferResponse {
    id: i64,
    source_account_id: i64,
    source_currency_id: i64,
    source_amount: String,
    destination_account_id: i64,
    destination_currency_id: i64,
    destination_amount: String,
    exchange_rate: String,
    transfer_date: String,
    description: Option<String>,
    notes: Option<String>,
    source_transaction_id: i64,
    destination_transaction_id: i64,
    created_at: String,
    updated_at: String,
}
impl From<Transfer> for TransferResponse {
    fn from(t: Transfer) -> Self {
        let v = t.fields;
        Self {
            id: t.id,
            source_account_id: v.source_account_id,
            source_currency_id: v.source_currency_id,
            source_amount: v.source_amount.normalized().to_plain_string(),
            destination_account_id: v.destination_account_id,
            destination_currency_id: v.destination_currency_id,
            destination_amount: v.destination_amount.normalized().to_plain_string(),
            exchange_rate: v.exchange_rate.normalized().to_plain_string(),
            transfer_date: v.transfer_date.to_rfc3339(),
            description: v.description,
            notes: v.notes,
            source_transaction_id: t.source_transaction_id,
            destination_transaction_id: t.destination_transaction_id,
            created_at: t.created_at.to_rfc3339(),
            updated_at: t.updated_at.to_rfc3339(),
        }
    }
}
fn store(s: &AppState) -> &dyn TransferStore {
    s.transfers.as_deref().expect("transfer service")
}

#[utoipa::path(post,path="/v1/transfers",tag="Transfers",security(("bearer_auth"=[])),params(("Idempotency-Key"=String,Header,description="Required durable per-user create key")),request_body=CreateTransfer,responses((status=201,description="Transfer operation; both movements atomic",body=DataEnvelope<TransferResponse>),(status=400,description="Invalid transfer",body=crate::error::ErrorEnvelope),(status=401,description="Bearer required",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=404,description="Resource not found",body=crate::error::ErrorEnvelope),(status=409,description="Lifecycle or idempotency conflict; no balances changed",body=crate::error::ErrorEnvelope),(status=500,description="Internal error; no balances changed",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn create(
    State(s): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(p): Extension<AuthenticatedProfile>,
    headers: HeaderMap,
    ValidatedJson(body): ValidatedJson<CreateTransfer>,
) -> Result<(StatusCode, Json<DataEnvelope<TransferResponse>>), ApiError> {
    let result = store(&s)
        .create_transfer(
            p.user.id,
            key(&headers, id.clone())?,
            body.draft().map_err(|e| map_error(e, id.clone()))?,
        )
        .await
        .map_err(|e| refused(e, id))?;
    Ok((
        StatusCode::CREATED,
        Json(DataEnvelope {
            data: result.into(),
        }),
    ))
}

#[utoipa::path(get,path="/v1/transfers/{transferId}",tag="Transfers",security(("bearer_auth"=[])),params(("transferId"=i64,Path)),responses((status=200,description="Transfer operation; both movements atomic",body=DataEnvelope<TransferResponse>),(status=400,description="Invalid transfer",body=crate::error::ErrorEnvelope),(status=401,description="Bearer required",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=404,description="Resource not found",body=crate::error::ErrorEnvelope),(status=409,description="Lifecycle or idempotency conflict; no balances changed",body=crate::error::ErrorEnvelope),(status=500,description="Internal error; no balances changed",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn detail(
    State(s): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(p): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
) -> Result<Json<DataEnvelope<TransferResponse>>, ApiError> {
    let tid = path_id(&raw, id.clone())?;
    let result = store(&s)
        .get_transfer(p.user.id, tid)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope {
        data: result.into(),
    }))
}

#[utoipa::path(patch,path="/v1/transfers/{transferId}",tag="Transfers",security(("bearer_auth"=[])),params(("transferId"=i64,Path)),request_body=PatchTransfer,responses((status=200,description="Transfer operation; both movements atomic",body=DataEnvelope<TransferResponse>),(status=400,description="Invalid transfer",body=crate::error::ErrorEnvelope),(status=401,description="Bearer required",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=404,description="Resource not found",body=crate::error::ErrorEnvelope),(status=409,description="Lifecycle or idempotency conflict; no balances changed",body=crate::error::ErrorEnvelope),(status=500,description="Internal error; no balances changed",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn update(
    State(s): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(p): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
    ValidatedJson(body): ValidatedJson<PatchTransfer>,
) -> Result<Json<DataEnvelope<TransferResponse>>, ApiError> {
    let tid = path_id(&raw, id.clone())?;
    let result = store(&s)
        .update_transfer(
            p.user.id,
            tid,
            body.patch().map_err(|e| map_error(e, id.clone()))?,
        )
        .await
        .map_err(|e| refused_change(e, id))?;
    Ok(Json(DataEnvelope {
        data: result.into(),
    }))
}

#[utoipa::path(delete,path="/v1/transfers/{transferId}",tag="Transfers",security(("bearer_auth"=[])),params(("transferId"=i64,Path)),responses((status=204,description="Both movements soft deleted"),(status=400,description="Invalid transfer",body=crate::error::ErrorEnvelope),(status=401,description="Bearer required",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=404,description="Resource not found",body=crate::error::ErrorEnvelope),(status=409,description="Lifecycle or idempotency conflict; no balances changed",body=crate::error::ErrorEnvelope),(status=500,description="Internal error; no balances changed",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn delete(
    State(s): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(p): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
) -> Result<StatusCode, ApiError> {
    let tid = path_id(&raw, id.clone())?;
    store(&s)
        .delete_transfer(p.user.id, tid)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use axum::{body::Body, http::Request};
    use chrono::Utc;
    use http_body_util::BodyExt;
    use spendsense_app::{
        DatabaseHealth, HealthError, Readiness,
        dashboard::*,
        identity::{Identity, User},
        transaction::TransactionFilter,
    };
    use tower::ServiceExt;
    struct Store;
    #[async_trait]
    impl DatabaseHealth for Store {
        async fn check(&self) -> Result<(), HealthError> {
            Ok(())
        }
    }
    fn record() -> Transfer {
        let v: CreateTransfer = serde_json::from_value(body()).unwrap();
        Transfer {
            id: 1,
            fields: v.draft().unwrap(),
            source_transaction_id: 2,
            destination_transaction_id: 3,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }
    #[async_trait]
    impl TransferStore for Store {
        async fn create_transfer(
            &self,
            owner: i64,
            key: &str,
            v: TransferDraft,
        ) -> Result<Transfer, TransactionError> {
            assert_eq!(owner, 7);
            assert_eq!(key, "retry");
            let mut t = record();
            t.fields = v;
            Ok(t)
        }
        async fn get_transfer(&self, owner: i64, id: i64) -> Result<Transfer, TransactionError> {
            assert_eq!(owner, 7);
            if id == 1 {
                Ok(record())
            } else {
                Err(TransactionError::NotFound)
            }
        }
        async fn update_transfer(
            &self,
            owner: i64,
            id: i64,
            p: TransferPatch,
        ) -> Result<Transfer, TransactionError> {
            let mut t = self.get_transfer(owner, id).await?;
            t.fields = p.apply(t.fields)?;
            Ok(t)
        }
        async fn delete_transfer(&self, owner: i64, id: i64) -> Result<(), TransactionError> {
            self.get_transfer(owner, id).await.map(|_| ())
        }
    }
    #[async_trait]
    impl DashboardStore for Store {
        async fn dashboard(
            &self,
            owner: i64,
            f: TransactionFilter,
        ) -> Result<DashboardSummary, TransactionError> {
            assert_eq!(owner, 7);
            f.validate()?;
            Ok(DashboardSummary {
                balances: vec![
                    Balance {
                        account_id: 1,
                        currency_id: 1,
                        currency_code: "MXN".into(),
                        balance: 10.into(),
                    },
                    Balance {
                        account_id: 2,
                        currency_id: 1,
                        currency_code: "MXN".into(),
                        balance: (-20).into(),
                    },
                ],
                totals: vec![],
                spending_by_category: vec![],
                recent_transactions: vec![],
            })
        }
    }
    fn app() -> Router {
        let state = Arc::new(AppState {
            readiness: Arc::new(Readiness::new(Arc::new(Store))),
            profiles: None,
            oidc: None,
            categories: None,
            reference_data: None,
            accounts: None,
            transactions: None,
            transfers: Some(Arc::new(Store)),
            dashboard: Some(Arc::new(Store)),
        });
        let profile = AuthenticatedProfile {
            identity: Identity {
                issuer: "test".into(),
                subject: "test".into(),
            },
            user: User {
                id: 7,
                email: "test@example.com".into(),
                username: Some("test".into()),
                first_name: Some("Test".into()),
                last_name: Some("User".into()),
            },
        };
        crate::build_router(
            state,
            routes()
                .merge(crate::dashboard::routes())
                .layer(Extension(profile)),
        )
    }
    fn body() -> serde_json::Value {
        serde_json::json!({"source_account_id":1,"source_currency_id":1,"source_amount":"20.00","destination_account_id":2,"destination_currency_id":1,"destination_amount":"20","exchange_rate":"1","transfer_date":"2026-11-12T10:00:00-06:00"})
    }
    async fn send(
        method: &str,
        url: &str,
        value: serde_json::Value,
        key: bool,
    ) -> (StatusCode, serde_json::Value) {
        let mut r = Request::builder()
            .method(method)
            .uri(url)
            .header("content-type", "application/json");
        if key {
            r = r.header("Idempotency-Key", "retry");
        }
        let response = app()
            .oneshot(
                r.body(if value.is_null() {
                    Body::empty()
                } else {
                    Body::from(value.to_string())
                })
                .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        assert!(response.headers().contains_key("x-request-id"));
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        (
            status,
            if bytes.is_empty() {
                serde_json::Value::Null
            } else {
                serde_json::from_slice(&bytes).unwrap()
            },
        )
    }
    #[tokio::test]
    async fn routes_serialize_transfers_and_dashboard() {
        let (status, value) = send("POST", "/v1/transfers", body(), true).await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(value["data"]["source_amount"], "20");
        assert_eq!(value["data"]["source_transaction_id"], 2);
        assert_eq!(
            send("GET", "/v1/transfers/1", serde_json::Value::Null, false)
                .await
                .0,
            StatusCode::OK
        );
        let (status, value) = send(
            "PATCH",
            "/v1/transfers/1",
            serde_json::json!({"notes":"Changed","description":null}),
            false,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["data"]["notes"], "Changed");
        assert!(value["data"]["description"].is_null());
        assert_eq!(
            send("DELETE", "/v1/transfers/1", serde_json::Value::Null, false)
                .await
                .0,
            StatusCode::NO_CONTENT
        );
        assert_eq!(
            send("GET", "/v1/transfers/2", serde_json::Value::Null, false)
                .await
                .0,
            StatusCode::NOT_FOUND
        );
        let (status, value) = send(
            "GET",
            "/v1/dashboard/summary?currency_id=1",
            serde_json::Value::Null,
            false,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["data"]["balances_by_currency"][0]["balance"], "-10");
        assert_eq!(value["data"]["timezone"], "UTC");
    }
    #[tokio::test]
    async fn a_refused_transfer_names_the_field_that_is_wrong() {
        use serde_json::json;
        for (field, value, named) in [
            ("source_amount", json!("0"), "source_amount"),
            ("destination_amount", json!("1.00001"), "destination_amount"),
            ("destination_amount", json!("21"), "destination_amount"),
            ("exchange_rate", json!("1e0"), "exchange_rate"),
            ("exchange_rate", json!("2"), "exchange_rate"),
            // The same account with the same currency moves nothing. The currency is named,
            // because under BE-10 the account alone is allowed: only the pair is refused.
            (
                "destination_account_id",
                json!(1),
                "destination_currency_id",
            ),
            ("transfer_date", json!("2026-11-12"), "transfer_date"),
            ("description", json!("x".repeat(301)), "description"),
            ("notes", json!("x".repeat(4001)), "notes"),
        ] {
            let mut b = body();
            b[field] = value;
            let (status, answer) = send("POST", "/v1/transfers", b.clone(), true).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{b}");
            let expected: Vec<_> = answer["error"]["fields"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| f["field"].as_str().unwrap().to_owned())
                .collect();
            assert_eq!(expected, [named], "{b}: {answer}");
        }
        for (b, named) in [
            (json!({}), "input"),
            (json!({"transfer_date":"bad"}), "transfer_date"),
            (json!({"source_amount":"-1"}), "source_amount"),
            (json!({"description":"x".repeat(301)}), "description"),
            (json!({"notes":"x".repeat(4001)}), "notes"),
            (json!({"source_account_id":0}), "source_account_id"),
            (
                json!({"destination_currency_id":-1}),
                "destination_currency_id",
            ),
        ] {
            let (_, answer) = send("PATCH", "/v1/transfers/1", b.clone(), false).await;
            assert_eq!(answer["error"]["fields"][0]["field"], named, "{b}");
        }
        let url = "/v1/dashboard/summary?from=2026-11-13T00:00:00Z&to=2026-11-12T00:00:00Z";
        let (_, answer) = send("GET", url, serde_json::Value::Null, false).await;
        let expected = json!([{"field": "to", "message": "Must be after from"}]);
        assert_eq!(answer["error"]["fields"], expected);
    }
    #[tokio::test]
    async fn rejects_invalid_transfer_and_summary_inputs() {
        assert_eq!(
            send("POST", "/v1/transfers", body(), false).await.0,
            StatusCode::BAD_REQUEST
        );
        for (field, value) in [
            ("user_id", serde_json::json!(7)),
            ("source_amount", serde_json::json!("0")),
            ("exchange_rate", serde_json::json!("1e0")),
            ("destination_account_id", serde_json::json!(1)),
            ("source_amount", serde_json::json!(20)),
        ] {
            let mut b = body();
            b[field] = value;
            assert_eq!(
                send("POST", "/v1/transfers", b, true).await.0,
                StatusCode::BAD_REQUEST
            );
        }
        for b in [
            serde_json::json!({}),
            serde_json::json!({"source_amount":null}),
            serde_json::json!({"transfer_date":"bad"}),
        ] {
            assert_eq!(
                send("PATCH", "/v1/transfers/1", b, false).await.0,
                StatusCode::BAD_REQUEST
            );
        }
        for url in [
            "/v1/transfers/0",
            "/v1/dashboard/summary?currency_id=-1",
            "/v1/dashboard/summary?from=2026-11-12",
            "/v1/dashboard/summary?from=2026-11-13T00:00:00Z&to=2026-11-12T00:00:00Z",
            "/v1/dashboard/summary?user_id=7",
        ] {
            assert_eq!(
                send("GET", url, serde_json::Value::Null, false).await.0,
                StatusCode::BAD_REQUEST
            );
        }
    }
}
