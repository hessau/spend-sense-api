//! What repeats in every budget.
use crate::{
    AppState,
    auth::AuthenticatedProfile,
    budget::{
        Created, Reply, SavedItemResponse, Store, field, item_amount, item_kind, map_error, money,
        parse_month, positive_version,
    },
    error::{ApiError, DataEnvelope, ErrorEnvelope, FieldError, RequestId},
    transaction::{key, path_id},
    validation::{ValidateInput, ValidatedJson},
};
use axum::{
    Extension, Json, Router,
    extract::{Path, Query, rejection::QueryRejection},
    http::{HeaderMap, StatusCode},
    routing::{get, patch},
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use spendsense_app::budget::*;
use std::sync::Arc;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/v1/budget-templates", get(list).post(add))
        .route(
            "/v1/budget-templates/{templateId}",
            patch(change).delete(remove),
        )
}

#[derive(Clone, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct TemplateInput {
    #[serde(rename = "type")]
    #[schema(pattern = "^(income|expense)$")]
    kind: String,
    #[schema(min_length = 1, max_length = 100)]
    name: String,
    /// An active category of the same type.
    category_id: i64,
    currency_id: i64,
    /// Of each item. Above zero, with no more decimals than the currency has.
    #[schema(example = "123.45")]
    amount: String,
    /// half_month adds two items to each month.
    #[schema(pattern = "^(month|half_month|year)$")]
    every: String,
    /// A shorter month uses its last day.
    #[schema(minimum = 1, maximum = 31)]
    day: u8,
    /// Only for half_month, and needed there.
    #[serde(default)]
    #[schema(minimum = 1, maximum = 31)]
    second_day: Option<u8>,
    /// Only for year, and needed there: 12 is December.
    #[serde(default)]
    #[schema(minimum = 1, maximum = 12)]
    month: Option<u32>,
}

impl TemplateInput {
    fn fields(self) -> Result<TemplateFields, FieldError> {
        let schedule = Schedule::from_parts(&self.every, self.day, self.second_day, self.month);
        Ok(TemplateFields {
            name: self.name,
            category_id: self.category_id,
            currency_id: self.currency_id,
            kind: item_kind(&self.kind)?,
            amount: item_amount(&self.amount)?,
            schedule: schedule.ok_or_else(|| {
                let parts = "Must be month with day, half_month with two different days in day and second_day, or year with day and month";
                field("every", parts)
            })?,
        })
    }
}

#[derive(Clone, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct AddTemplate {
    template: TemplateInput,
    /// Also adds its items to this month, which must be the current one, as YYYY-MM. Without it, the
    /// first ones come with the next month that is started.
    #[serde(default)]
    #[schema(example = "2027-01")]
    add_to_month: Option<String>,
}

impl AddTemplate {
    fn parts(self) -> Result<(TemplateFields, Option<BudgetMonth>), FieldError> {
        let month = self.add_to_month.map(|month| {
            parse_month(&month).ok_or_else(|| field("add_to_month", "Must be YYYY-MM"))
        });
        Ok((self.template.fields()?, month.transpose()?))
    }
}

impl ValidateInput for AddTemplate {
    fn validate(&self) -> Vec<FieldError> {
        self.clone().parts().err().into_iter().collect()
    }
}

#[derive(Clone, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ChangeTemplate {
    template: TemplateInput,
    /// The version this change is based on.
    #[schema(minimum = 1)]
    expected_version: i64,
}

impl ValidateInput for ChangeTemplate {
    fn validate(&self) -> Vec<FieldError> {
        let fields = self.template.clone().fields().err();
        fields
            .into_iter()
            .chain(positive_version(self.expected_version))
            .collect()
    }
}

/// How an item repeats.
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct RepeatsResponse {
    template_id: i64,
    #[serde(flatten)]
    schedule: ScheduleResponse,
}

impl From<ItemTemplate> for RepeatsResponse {
    fn from(template: ItemTemplate) -> Self {
        Self {
            template_id: template.id,
            schedule: template.schedule.into(),
        }
    }
}

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct ScheduleResponse {
    #[schema(pattern = "^(month|half_month|year)$")]
    every: &'static str,
    day: u8,
    #[schema(required)]
    second_day: Option<u8>,
    #[schema(required)]
    month: Option<u32>,
}

impl From<Schedule> for ScheduleResponse {
    fn from(schedule: Schedule) -> Self {
        Self {
            every: schedule.every(),
            day: schedule.day().day(),
            second_day: schedule.second_day().map(RepeatDay::day),
            month: schedule.month(),
        }
    }
}

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct TemplateResponse {
    id: i64,
    /// Send it back as expected_version when changing or stopping it.
    version: i64,
    /// income or expense
    #[serde(rename = "type")]
    kind: &'static str,
    name: String,
    category_id: i64,
    currency_id: i64,
    amount: String,
    #[serde(flatten)]
    schedule: ScheduleResponse,
}

impl From<Template> for TemplateResponse {
    fn from(template: Template) -> Self {
        let fields = template.fields;
        Self {
            id: template.id,
            version: template.version,
            kind: fields.kind.as_str(),
            name: fields.name,
            category_id: fields.category_id,
            currency_id: fields.currency_id,
            amount: money(&fields.amount),
            schedule: fields.schedule.into(),
        }
    }
}

#[utoipa::path(get, path = "/v1/budget-templates", tag = "Budgets", operation_id = "budget_templates", security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "What repeats, by name", body = DataEnvelope<Vec<TemplateResponse>>),
        (status = 401, description = "Bearer required", body = ErrorEnvelope),
        (status = 403, description = "profile_required", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope)))]
pub(crate) async fn list(
    Extension(store): Store,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
) -> Reply<Vec<TemplateResponse>> {
    let templates = store
        .templates(profile.user.id)
        .await
        .map_err(|e| map_error(e, id))?;
    let templates = templates.into_iter().map(TemplateResponse::from);
    Ok(Json(DataEnvelope {
        data: templates.collect(),
    }))
}

#[utoipa::path(post, path = "/v1/budget-templates", tag = "Budgets", operation_id = "add_budget_template", security(("bearer_auth" = [])),
    params(("Idempotency-Key" = String, Header, description = "Required, 1-128 characters. Reuse it only to retry the same request.")),
    request_body = AddTemplate,
    responses(
        (status = 201, description = "It repeats from now on. No balance changes. A retry returns the first answer.", body = DataEnvelope<SavedItemResponse>),
        (status = 400, description = "Invalid input, or category_unavailable", body = ErrorEnvelope),
        (status = 401, description = "Bearer required", body = ErrorEnvelope),
        (status = 403, description = "profile_required", body = ErrorEnvelope),
        (status = 409, description = "idempotency_conflict, or with add_to_month: budget_setup_required, budget_month_not_current or budget_month_not_started", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope)))]
pub(crate) async fn add(
    Extension(store): Store,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    headers: HeaderMap,
    ValidatedJson(input): ValidatedJson<AddTemplate>,
) -> Created<SavedItemResponse> {
    let key = key(&headers, id.clone())?;
    let (fields, month) = input
        .parts()
        .map_err(|e| ApiError::validation(id.clone(), vec![e]))?;
    let template = store
        .add_template(profile.user.id, key, fields, month, Utc::now())
        .await
        .map_err(|e| map_error(e, id))?;
    Ok((
        StatusCode::CREATED,
        Json(DataEnvelope {
            data: template.into(),
        }),
    ))
}

#[utoipa::path(patch, path = "/v1/budget-templates/{templateId}", tag = "Budgets", operation_id = "change_budget_template", security(("bearer_auth" = [])),
    params(("templateId" = i64, Path)),
    request_body = ChangeTemplate,
    responses(
        (status = 200, description = "All its fields are replaced, for the months that are started from now on. Items already planned stay as they are.", body = DataEnvelope<SavedItemResponse>),
        (status = 400, description = "Invalid input, or category_unavailable", body = ErrorEnvelope),
        (status = 401, description = "Bearer required", body = ErrorEnvelope),
        (status = 403, description = "profile_required", body = ErrorEnvelope),
        (status = 404, description = "It was not found or was stopped", body = ErrorEnvelope),
        (status = 409, description = "budget_version_conflict", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope)))]
pub(crate) async fn change(
    Extension(store): Store,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(template): Path<String>,
    ValidatedJson(input): ValidatedJson<ChangeTemplate>,
) -> Reply<SavedItemResponse> {
    let template = SavedItem {
        id: path_id(&template, id.clone())?,
        version: input.expected_version,
    };
    let fields = input
        .template
        .fields()
        .map_err(|e| ApiError::validation(id.clone(), vec![e]))?;
    let template = store
        .change_template(profile.user.id, template, fields)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope {
        data: template.into(),
    }))
}

#[derive(Deserialize, utoipa::IntoParams)]
#[serde(deny_unknown_fields)]
pub(crate) struct StopTemplateQuery {
    /// The version the removal is based on.
    #[param(minimum = 1)]
    expected_version: i64,
}

#[utoipa::path(delete, path = "/v1/budget-templates/{templateId}", tag = "Budgets", operation_id = "stop_budget_template", security(("bearer_auth" = [])),
    params(("templateId" = i64, Path), StopTemplateQuery),
    responses(
        (status = 204, description = "It no longer repeats. Items already planned stay. Stopping it again also succeeds."),
        (status = 400, description = "Invalid input", body = ErrorEnvelope),
        (status = 401, description = "Bearer required", body = ErrorEnvelope),
        (status = 403, description = "profile_required", body = ErrorEnvelope),
        (status = 404, description = "It was not found", body = ErrorEnvelope),
        (status = 409, description = "budget_version_conflict", body = ErrorEnvelope),
        (status = 500, description = "Internal error", body = ErrorEnvelope)))]
pub(crate) async fn remove(
    Extension(store): Store,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(template): Path<String>,
    query: Result<Query<StopTemplateQuery>, QueryRejection>,
) -> Result<StatusCode, ApiError> {
    let version = query.ok().map(|Query(query)| query.expected_version);
    let version = version.filter(|version| *version > 0).ok_or_else(|| {
        let error = field("expected_version", "Send its version, once");
        ApiError::validation(id.clone(), vec![error])
    })?;
    let template = SavedItem {
        id: path_id(&template, id.clone())?,
        version,
    };
    store
        .remove_template(profile.user.id, template)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::budget::tests::{TestStore, request};
    use async_trait::async_trait;
    use chrono::DateTime;
    use serde_json::{Value, json};

    fn salary() -> TemplateFields {
        TemplateFields {
            name: "Salary".into(),
            category_id: 3,
            currency_id: 1,
            kind: ItemKind::Income,
            amount: "700.5000".parse().unwrap(),
            schedule: Schedule::from_parts("half_month", 15, Some(31), None).unwrap(),
        }
    }

    /// Template 31 has version 2.
    fn found(template: SavedItem) -> Result<(), BudgetError> {
        match (template.id, template.version) {
            (31, 2) => Ok(()),
            (31, _) => Err(BudgetRefusal::VersionConflict.into()),
            _ => Err(BudgetRefusal::TemplateNotFound.into()),
        }
    }

    #[async_trait]
    impl TemplateStore for TestStore {
        async fn templates(&self, owner: i64) -> Result<Vec<Template>, BudgetError> {
            assert_eq!(owner, 42);
            Ok(vec![Template {
                id: 31,
                version: 2,
                fields: salary(),
            }])
        }
        async fn add_template(
            &self,
            owner: i64,
            key: &str,
            fields: TemplateFields,
            month: Option<BudgetMonth>,
            _: DateTime<Utc>,
        ) -> Result<SavedItem, BudgetError> {
            assert_eq!((owner, key), (42, "k1"));
            assert_eq!(fields, salary());
            if month.is_some_and(|month| month != parse_month("2027-01").unwrap()) {
                return Err(BudgetRefusal::MonthNotCurrent.into());
            }
            Ok(SavedItem { id: 31, version: 1 })
        }
        async fn change_template(
            &self,
            owner: i64,
            template: SavedItem,
            fields: TemplateFields,
        ) -> Result<SavedItem, BudgetError> {
            assert_eq!((owner, fields), (42, salary()));
            found(template)?;
            Ok(SavedItem { id: 31, version: 3 })
        }
        async fn remove_template(
            &self,
            owner: i64,
            template: SavedItem,
        ) -> Result<(), BudgetError> {
            assert_eq!(owner, 42);
            found(template)
        }
    }

    /// `changes` are to the template, and `rest` is what goes next to it.
    fn input(changes: Value, rest: Value) -> Value {
        let mut template = json!({"type": "income", "name": "Salary", "category_id": 3,
            "currency_id": 1, "amount": "700.50", "every": "half_month", "day": 15, "second_day": 31});
        let extend = |to: &mut Value, from: Value| {
            let fields = from.as_object().unwrap().clone();
            to.as_object_mut().unwrap().extend(fields);
        };
        extend(&mut template, changes);
        let mut input = json!({"template": template});
        extend(&mut input, rest);
        input
    }

    #[tokio::test]
    async fn templates_are_listed_added_changed_and_stopped() {
        let list = "/v1/budget-templates";
        let one = "/v1/budget-templates/31";
        let (status, body) = request("GET", list, Value::Null).await;
        assert_eq!(status, 200);
        assert_eq!(
            body["data"],
            json!([{"id": 31, "version": 2, "type": "income", "name": "Salary", "category_id": 3,
                "currency_id": 1, "amount": "700.5", "every": "half_month", "day": 15,
                "second_day": 31, "month": null}])
        );
        for body in [json!({}), json!({"add_to_month": "2027-01"})] {
            let (status, body) = request("POST", list, input(json!({}), body)).await;
            assert_eq!(
                (status, &body["data"]),
                (201, &json!({"id": 31, "version": 1}))
            );
        }
        let change = input(json!({}), json!({"expected_version": 2}));
        let (status, body) = request("PATCH", one, change).await;
        assert_eq!(
            (status, &body["data"]),
            (200, &json!({"id": 31, "version": 3}))
        );
        let stop = format!("{one}?expected_version=2");
        let stopped = request("DELETE", &stop, Value::Null).await;
        assert_eq!(stopped, (204, Value::Null));
    }

    #[tokio::test]
    async fn refused_template_requests_say_why() {
        let list = "/v1/budget-templates";
        let one = "/v1/budget-templates/31";
        let version = |version: i64| input(json!({}), json!({"expected_version": version}));
        for (method, uri, body, status, code, at) in [
            (
                "POST",
                list,
                input(json!({"note": "x"}), json!({})),
                400,
                "invalid_json",
                None,
            ),
            (
                "POST",
                list,
                input(json!({"every": "week"}), json!({})),
                400,
                "validation_error",
                Some("every"),
            ),
            (
                "POST",
                list,
                input(json!({"month": 1}), json!({})),
                400,
                "validation_error",
                Some("every"),
            ),
            (
                "POST",
                list,
                input(json!({"day": 32}), json!({})),
                400,
                "validation_error",
                Some("every"),
            ),
            (
                "POST",
                list,
                input(json!({"amount": "1e3"}), json!({})),
                400,
                "validation_error",
                Some("amount"),
            ),
            (
                "POST",
                list,
                input(json!({"type": "transfer"}), json!({})),
                400,
                "validation_error",
                Some("type"),
            ),
            (
                "POST",
                list,
                input(json!({}), json!({"add_to_month": "2027-1"})),
                400,
                "validation_error",
                Some("add_to_month"),
            ),
            (
                "POST",
                list,
                input(json!({}), json!({"add_to_month": "2027-02"})),
                409,
                "budget_month_not_current",
                None,
            ),
            (
                "PATCH",
                one,
                input(json!({}), json!({})),
                400,
                "validation_error",
                Some("expected_version"),
            ),
            (
                "PATCH",
                one,
                version(0),
                400,
                "validation_error",
                Some("expected_version"),
            ),
            (
                "PATCH",
                one,
                version(1),
                409,
                "budget_version_conflict",
                None,
            ),
            (
                "PATCH",
                "/v1/budget-templates/32",
                version(2),
                404,
                "not_found",
                None,
            ),
            (
                "DELETE",
                one,
                Value::Null,
                400,
                "validation_error",
                Some("expected_version"),
            ),
            (
                "DELETE",
                "/v1/budget-templates/31?expected_version=1",
                Value::Null,
                409,
                "budget_version_conflict",
                None,
            ),
            (
                "DELETE",
                "/v1/budget-templates/32?expected_version=2",
                Value::Null,
                404,
                "not_found",
                None,
            ),
        ] {
            let sent = format!("{method} {uri} {body}");
            let (actual, answer) = request(method, uri, body).await;
            let error = &answer["error"];
            assert_eq!((actual, &error["code"]), (status, &json!(code)), "{sent}");
            assert_eq!(error["fields"][0]["field"].as_str(), at, "{sent}");
        }
    }
}
