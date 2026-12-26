use crate::{
    AppState,
    auth::AuthenticatedProfile,
    error::{ApiError, DataEnvelope, FieldError, RequestId},
    transaction::{Input, path_id},
    validation::{ValidateInput, ValidatedJson},
};
use axum::{
    Extension, Json, Router,
    extract::Path,
    http::StatusCode,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use spendsense_app::{account::parse_money, credit_card::*, transaction::NullablePatch};
use std::sync::Arc;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/v1/billing-schedule-preview", post(schedule_preview))
        .route("/v1/accounts/{accountId}/credit-card-summary", get(summary))
        .route(
            "/v1/statements/{statementId}/payment-preview",
            post(payment_preview),
        )
        .route(
            "/v1/accounts/{accountId}/installment-forecast",
            get(forecast),
        )
        .route(
            "/v1/statements/{statementId}/payments",
            get(payments).post(pay_statement),
        )
        .route(
            "/v1/statements/{statementId}/payment-allocations",
            post(allocate_payment),
        )
        .route(
            "/v1/accounts/{accountId}/unallocated-card-payments",
            get(unallocated_payments),
        )
        .route("/v1/accounts/{accountId}/statements", get(statements))
        .route("/v1/statements/{statementId}", get(statement))
        .route("/v1/statements/{statementId}/items", get(statement_items))
        .route("/v1/statements/{statementId}/close", post(close_statement))
        .route(
            "/v1/accounts/{accountId}/installment-preview",
            post(installment_preview),
        )
        .route("/v1/installment-plans/{planId}", get(plan_detail))
        .route("/v1/accounts/{accountId}/installment-plans", get(plan_list))
        .route(
            "/v1/accounts/{accountId}/credit-card-settings",
            get(settings).patch(update_settings),
        )
        .route(
            "/v1/accounts/{accountId}/credit-impact-preview",
            post(credit_preview),
        )
}

#[derive(Clone, Deserialize, Serialize, utoipa::ToSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum DueRuleDto {
    DaysAfterClose { days: u16 },
    DayOfMonth { day: u8, month_offset: u8 },
}
impl From<DueRuleDto> for DueRule {
    fn from(value: DueRuleDto) -> Self {
        match value {
            DueRuleDto::DaysAfterClose { days } => Self::DaysAfterClose { days },
            DueRuleDto::DayOfMonth { day, month_offset } => Self::DayOfMonth { day, month_offset },
        }
    }
}
impl From<DueRule> for DueRuleDto {
    fn from(value: DueRule) -> Self {
        match value {
            DueRule::DaysAfterClose { days } => Self::DaysAfterClose { days },
            DueRule::DayOfMonth { day, month_offset } => Self::DayOfMonth { day, month_offset },
        }
    }
}
#[derive(Clone, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct CardSettingsInput {
    pub credit_limit: Option<String>,
    pub closing_day: u8,
    #[serde(default)]
    #[schema(value_type=u16, required=false)]
    pub due_days_after_close: Input<u16>,
    #[serde(default)]
    #[schema(value_type=DueRuleDto, required=false)]
    pub due_rule: Input<DueRuleDto>,
    pub billing_timezone: String,
}
impl CardSettingsInput {
    pub(crate) fn settings(&self) -> Result<CardSettings, CardError> {
        let due_rule = match (&self.due_rule, &self.due_days_after_close) {
            (Input::Value(rule), Input::Missing) => rule.clone().into(),
            (Input::Missing, Input::Value(days)) => DueRule::DaysAfterClose { days: *days },
            _ => return Err(CardError::InvalidInput),
        };
        let result = CardSettings {
            credit_limit: self
                .credit_limit
                .as_deref()
                .map(parse_money)
                .transpose()
                .map_err(|_| CardError::InvalidInput)?,
            closing_day: self.closing_day,
            due_rule,
            billing_timezone: self.billing_timezone.clone(),
            version: 1,
        };
        result.validate(4)?;
        Ok(result)
    }
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct CardSettingsResponse {
    pub credit_limit: Option<String>,
    pub closing_day: u8,
    pub due_days_after_close: Option<u16>,
    pub due_rule: DueRuleDto,
    pub billing_timezone: String,
    pub version: i64,
}
impl From<CardSettings> for CardSettingsResponse {
    fn from(v: CardSettings) -> Self {
        Self {
            credit_limit: v.credit_limit.map(|n| n.normalized().to_plain_string()),
            closing_day: v.closing_day,
            due_days_after_close: match v.due_rule {
                DueRule::DaysAfterClose { days } => Some(days),
                _ => None,
            },
            due_rule: v.due_rule.into(),
            billing_timezone: v.billing_timezone,
            version: v.version,
        }
    }
}
#[derive(Clone, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct SettingsPatch {
    expected_version: i64,
    #[serde(default)]
    #[schema(value_type=Option<String>,required=false)]
    credit_limit: Input<Option<String>>,
}
impl SettingsPatch {
    fn change(self) -> Result<SettingsChange, CardError> {
        if self.expected_version <= 0 {
            return Err(CardError::InvalidInput);
        }
        let credit_limit = match self.credit_limit.nullable() {
            NullablePatch::Keep => return Err(CardError::InvalidInput),
            NullablePatch::Set(v) => NullablePatch::Set(
                v.as_deref()
                    .map(parse_money)
                    .transpose()
                    .map_err(|_| CardError::InvalidInput)?,
            ),
        };
        Ok(SettingsChange {
            expected_version: self.expected_version,
            credit_limit,
        })
    }
}
impl ValidateInput for SettingsPatch {
    fn validate(&self) -> Vec<FieldError> {
        if self.clone().change().is_ok() {
            vec![]
        } else {
            invalid_fields()
        }
    }
}
#[derive(Clone, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct PreviewInput {
    currency_id: i64,
    amount: String,
    transaction_id: Option<i64>,
}
impl PreviewInput {
    fn input(&self, account_id: i64) -> Result<CreditPreviewInput, CardError> {
        let amount = parse_money(&self.amount).map_err(|_| CardError::InvalidInput)?;
        spendsense_app::transaction::validate_amount(&amount, 4)
            .map_err(|_| CardError::InvalidInput)?;
        if self.currency_id <= 0 || self.transaction_id.is_some_and(|id| id <= 0) {
            return Err(CardError::InvalidInput);
        }
        Ok(CreditPreviewInput {
            account_id,
            currency_id: self.currency_id,
            amount,
            transaction_id: self.transaction_id,
        })
    }
}
impl ValidateInput for PreviewInput {
    fn validate(&self) -> Vec<FieldError> {
        if self.input(1).is_ok() {
            vec![]
        } else {
            invalid_fields()
        }
    }
}
fn invalid_fields() -> Vec<FieldError> {
    vec![FieldError {
        field: "input".into(),
        message: "Invalid card fields, amount or expected version".into(),
    }]
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct CreditImpactResponse {
    pub credit_limit: Option<String>,
    pub current_balance: String,
    pub projected_balance: String,
    pub available_credit: Option<String>,
    pub projected_available_credit: Option<String>,
    pub projected_over_limit_amount: Option<String>,
}
impl From<CreditImpact> for CreditImpactResponse {
    fn from(v: CreditImpact) -> Self {
        Self {
            credit_limit: v.credit_limit.map(|n| n.normalized().to_plain_string()),
            current_balance: v.current_balance.normalized().to_plain_string(),
            projected_balance: v.projected_balance.normalized().to_plain_string(),
            available_credit: v.available_credit.map(|n| n.normalized().to_plain_string()),
            projected_available_credit: v
                .projected_available_credit
                .map(|n| n.normalized().to_plain_string()),
            projected_over_limit_amount: v
                .projected_over_limit_amount
                .map(|n| n.normalized().to_plain_string()),
        }
    }
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct WarningResponse {
    pub code: &'static str,
    pub blocking: bool,
}
pub(crate) fn warnings(impact: &CreditImpact) -> Vec<WarningResponse> {
    if impact.warns() {
        vec![WarningResponse {
            code: "credit_limit_exceeded",
            blocking: false,
        }]
    } else {
        vec![]
    }
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct PreviewResponse {
    account_id: i64,
    currency_id: i64,
    currency_code: String,
    credit_impact: CreditImpactResponse,
    warnings: Vec<WarningResponse>,
}
impl From<CreditPreview> for PreviewResponse {
    fn from(v: CreditPreview) -> Self {
        Self {
            warnings: warnings(&v.credit_impact),
            account_id: v.account_id,
            currency_id: v.currency_id,
            currency_code: v.currency_code,
            credit_impact: v.credit_impact.into(),
        }
    }
}
pub(crate) fn map_error(e: CardError, id: RequestId) -> ApiError {
    let (status, code, message) = match e {
        CardError::StatementVersionConflict => (
            StatusCode::CONFLICT,
            "statement_version_conflict",
            "Statement changed; refresh and review before closing",
        ),
        CardError::StatementNotReady => (
            StatusCode::CONFLICT,
            "statement_not_ready",
            "The billing period has not ended",
        ),
        CardError::BilledPurchaseImmutable => (
            StatusCode::CONFLICT,
            "billed_purchase_immutable",
            "Billed financial fields cannot be changed",
        ),
        CardError::OutstandingObligations => (
            StatusCode::CONFLICT,
            "card_obligations",
            "Card obligations remain",
        ),
        CardError::IdempotencyConflict => (
            StatusCode::CONFLICT,
            "idempotency_conflict",
            "Key was already used with different content",
        ),
        CardError::Storage => return ApiError::internal(id),
        CardError::InvalidInput => return ApiError::validation(id, invalid_fields()),
        CardError::NotFound => (StatusCode::NOT_FOUND, "not_found", "Resource not found"),
        CardError::VersionConflict => (
            StatusCode::CONFLICT,
            "settings_version_conflict",
            "Settings changed; refresh and review",
        ),
        CardError::ClosedPeriod => (
            StatusCode::CONFLICT,
            "closed_period",
            "The billing period is closed or untracked",
        ),
        CardError::ImmutablePurchase => (
            StatusCode::CONFLICT,
            "installment_purchase_immutable",
            "The purchase cannot be changed",
        ),
        CardError::AllocationConflict => (
            StatusCode::CONFLICT,
            "payment_allocation_conflict",
            "Payment allocation is no longer available",
        ),
        CardError::LifecycleConflict => (
            StatusCode::CONFLICT,
            "card_lifecycle_conflict",
            "The card is not writable",
        ),
    };
    ApiError::new(status, code, message, id)
}
/// How many cycles the preview shows.
const PREVIEW_CYCLES: u32 = 3;

#[derive(Clone, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct SchedulePreviewRequest {
    #[schema(format=Date)]
    closing_date: String,
    due_rule: DueRuleDto,
}
impl SchedulePreviewRequest {
    /// Date-only and with a four-digit year, so every date in the answer has the same format.
    fn closing_date(&self) -> Option<chrono::NaiveDate> {
        let date: chrono::NaiveDate = self.closing_date.parse().ok()?;
        (date.to_string() == self.closing_date && chrono::Datelike::year(&date) < 9999)
            .then_some(date)
    }
}
impl ValidateInput for SchedulePreviewRequest {
    fn validate(&self) -> Vec<FieldError> {
        let error = |field: &str, message: &str| {
            vec![FieldError {
                field: field.into(),
                message: message.into(),
            }]
        };
        let Some(close) = self.closing_date() else {
            return error("closing_date", "Must be a valid date (YYYY-MM-DD)");
        };
        match upcoming_cycles(close, &self.due_rule.clone().into(), PREVIEW_CYCLES) {
            Ok(_) => vec![],
            Err(_) => error("due_rule", DueRule::REQUIREMENT),
        }
    }
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct BillingCycleResponse {
    #[schema(format=Date)]
    closing_date: String,
    #[schema(format=Date)]
    due_date: String,
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct SchedulePreviewResponse {
    closing_day: u8,
    due_rule: DueRuleDto,
    cycles: Vec<BillingCycleResponse>,
}

#[utoipa::path(post,path="/v1/billing-schedule-preview",tag="Credit cards",security(("bearer_auth"=[])),
    request_body=SchedulePreviewRequest,
    description="Read-only closing and due dates of three consecutive cycles, starting with closing_date. Its day becomes the closing day; shorter months use their final day. Needs no card and stores nothing.",
    responses((status=200,description="Schedule preview",body=DataEnvelope<SchedulePreviewResponse>),
    (status=400,description="invalid_json or validation_error",body=crate::error::ErrorEnvelope),(status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn schedule_preview(
    Extension(id): Extension<RequestId>,
    Extension(_profile): Extension<AuthenticatedProfile>,
    ValidatedJson(body): ValidatedJson<SchedulePreviewRequest>,
) -> Result<Json<DataEnvelope<SchedulePreviewResponse>>, ApiError> {
    let invalid = |id| map_error(CardError::InvalidInput, id);
    let close = body.closing_date().ok_or_else(|| invalid(id.clone()))?;
    let cycles = upcoming_cycles(close, &body.due_rule.clone().into(), PREVIEW_CYCLES)
        .map_err(|_| invalid(id))?;
    Ok(Json(DataEnvelope {
        data: SchedulePreviewResponse {
            closing_day: chrono::Datelike::day(&close) as u8,
            due_rule: body.due_rule,
            cycles: cycles
                .into_iter()
                .map(|cycle| BillingCycleResponse {
                    closing_date: cycle.closing_date.to_string(),
                    due_date: cycle.due_date.to_string(),
                })
                .collect(),
        },
    }))
}

#[utoipa::path(get,path="/v1/accounts/{accountId}/credit-card-settings",tag="Credit cards",security(("bearer_auth"=[])),
    params(("accountId"=i64,Path,description="Owned credit card account ID")),
    description="Read preserved card settings. Missing, foreign and non-card accounts return the same 404.",
    responses((status=200,description="Card settings",body=DataEnvelope<CardSettingsResponse>),
    (status=400,description="validation_error",body=crate::error::ErrorEnvelope),(status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=404,description="not_found",body=crate::error::ErrorEnvelope),
    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn settings(
    Extension(cards): Extension<Arc<dyn CardStore>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
) -> Result<Json<DataEnvelope<CardSettingsResponse>>, ApiError> {
    let account = path_id(&raw, id.clone())?;
    let result = cards
        .settings(profile.user.id, account)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope {
        data: result.into(),
    }))
}

#[derive(Clone, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct InstallmentPlanInput {
    pub installment_count: u16,
    #[schema(format=Date)]
    pub first_billing_date: Option<String>,
    pub expected_settings_version: i64,
}
impl InstallmentPlanInput {
    pub(crate) fn input(&self) -> Result<PlanInput, CardError> {
        if !(2..=120).contains(&self.installment_count) || self.expected_settings_version <= 0 {
            return Err(CardError::InvalidInput);
        }
        let first_billing_date = self
            .first_billing_date
            .as_deref()
            .map(|v| {
                let date = v
                    .parse::<chrono::NaiveDate>()
                    .map_err(|_| CardError::InvalidInput)?;
                if date.to_string() != v {
                    return Err(CardError::InvalidInput);
                }
                Ok(date)
            })
            .transpose()?;
        Ok(PlanInput {
            installment_count: self.installment_count,
            first_billing_date,
            expected_settings_version: self.expected_settings_version,
        })
    }
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct PlanSummaryResponse {
    pub id: i64,
    pub installment_count: u16,
    #[schema(format=Date)]
    pub first_billing_date: String,
}
impl From<PlanSummary> for PlanSummaryResponse {
    fn from(v: PlanSummary) -> Self {
        Self {
            id: v.id,
            installment_count: v.installment_count,
            first_billing_date: v.first_billing_date.to_string(),
        }
    }
}

#[derive(Clone, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct InstallmentPreviewRequest {
    currency_id: i64,
    amount: String,
    transaction_date: String,
    installment_count: u16,
    #[schema(format=Date)]
    first_billing_date: Option<String>,
    expected_settings_version: i64,
}
impl InstallmentPreviewRequest {
    fn input(&self, account_id: i64) -> Result<InstallmentPreviewInput, CardError> {
        if self.currency_id <= 0 {
            return Err(CardError::InvalidInput);
        }
        let amount = parse_money(&self.amount).map_err(|_| CardError::InvalidInput)?;
        spendsense_app::transaction::validate_amount(&amount, 4)
            .map_err(|_| CardError::InvalidInput)?;
        let plan = InstallmentPlanInput {
            installment_count: self.installment_count,
            first_billing_date: self.first_billing_date.clone(),
            expected_settings_version: self.expected_settings_version,
        }
        .input()?;
        Ok(InstallmentPreviewInput {
            account_id,
            currency_id: self.currency_id,
            amount,
            transaction_date: crate::transaction::date(&self.transaction_date)
                .map_err(|_| CardError::InvalidInput)?,
            plan,
        })
    }
}
impl ValidateInput for InstallmentPreviewRequest {
    fn validate(&self) -> Vec<FieldError> {
        if self.input(1).is_ok() {
            vec![]
        } else {
            invalid_fields()
        }
    }
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct InstallmentResponse {
    id: Option<i64>,
    installment_number: u16,
    principal_amount: String,
    #[schema(format=Date)]
    scheduled_billing_date: String,
    #[schema(format=Date)]
    closing_date: String,
    #[schema(format=Date)]
    due_date: String,
    billed_statement_id: Option<i64>,
}
fn installment_response(
    id: Option<i64>,
    v: InstallmentDraft,
    settings: &CardSettings,
    billed: Option<i64>,
) -> Result<InstallmentResponse, CardError> {
    let period = BillingPeriod::containing(
        v.scheduled_billing_date,
        settings.closing_day,
        &settings.due_rule,
    )?;
    Ok(InstallmentResponse {
        id,
        installment_number: v.installment_number,
        principal_amount: v.principal_amount.normalized().to_plain_string(),
        scheduled_billing_date: v.scheduled_billing_date.to_string(),
        closing_date: period.closing_date.to_string(),
        due_date: period.due_date.to_string(),
        billed_statement_id: billed,
    })
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct InstallmentPreviewResponse {
    account_id: i64,
    currency_id: i64,
    currency_code: String,
    purchase_amount: String,
    settings_version: i64,
    installments: Vec<InstallmentResponse>,
    credit_impact: CreditImpactResponse,
    warnings: Vec<WarningResponse>,
}
impl InstallmentPreviewResponse {
    fn from_core(v: InstallmentPreview) -> Result<Self, CardError> {
        let installments = v
            .installments
            .into_iter()
            .map(|i| installment_response(None, i, &v.settings, None))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            account_id: v.account_id,
            currency_id: v.currency_id,
            currency_code: v.currency_code,
            purchase_amount: v.purchase_amount.normalized().to_plain_string(),
            settings_version: v.settings.version,
            warnings: warnings(&v.credit_impact),
            credit_impact: v.credit_impact.into(),
            installments,
        })
    }
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct PlanListResponse {
    id: i64,
    purchase_transaction_id: i64,
    account_id: i64,
    currency_id: i64,
    currency_code: String,
    purchase_amount: String,
    description: String,
    status: String,
    installment_count: u16,
    #[schema(format=Date)]
    first_billing_date: String,
}
impl From<PlanListItem> for PlanListResponse {
    fn from(v: PlanListItem) -> Self {
        Self {
            id: v.summary.id,
            purchase_transaction_id: v.purchase_transaction_id,
            account_id: v.account_id,
            currency_id: v.currency_id,
            currency_code: v.currency_code,
            purchase_amount: v.purchase_amount.normalized().to_plain_string(),
            description: v.description,
            status: v.status.as_str().into(),
            installment_count: v.summary.installment_count,
            first_billing_date: v.summary.first_billing_date.to_string(),
        }
    }
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct PlanDetailsResponse {
    #[serde(flatten)]
    plan: PlanListResponse,
    installments: Vec<InstallmentResponse>,
}
impl PlanDetailsResponse {
    fn from_core(v: PlanDetails) -> Result<Self, CardError> {
        let installments = v
            .installments
            .into_iter()
            .map(|i| installment_response(Some(i.id), i.fields, &v.settings, i.billed_statement_id))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            plan: v.plan.into(),
            installments,
        })
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlanQuery {
    currency_id: Option<i64>,
    status: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
}
impl PlanQuery {
    fn filter(self, account_id: i64) -> Result<PlanFilter, CardError> {
        let result = PlanFilter {
            account_id,
            currency_id: self.currency_id,
            status: self.status.as_deref().map(PlanStatus::parse).transpose()?,
            limit: self.limit.unwrap_or(50),
            offset: self.offset.unwrap_or(0),
        };
        result.validate()?;
        Ok(result)
    }
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct CardPagination {
    limit: i64,
    offset: i64,
    has_more: bool,
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct PlanListEnvelope {
    data: Vec<PlanListResponse>,
    pagination: CardPagination,
}

#[utoipa::path(post,path="/v1/accounts/{accountId}/installment-preview",tag="Credit cards",security(("bearer_auth"=[])),
    params(("accountId"=i64,Path,description="Owned active credit card ID")),request_body=InstallmentPreviewRequest,
    description="Read-only exact monthly schedule and full-purchase credit impact. Returns expected settings version and date-only closing/due dates. Does not reserve credit or create ledger rows.",
    responses((status=200,description="Schedule preview",body=DataEnvelope<InstallmentPreviewResponse>),
    (status=400,description="invalid_json or validation_error",body=crate::error::ErrorEnvelope),(status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=404,description="not_found",body=crate::error::ErrorEnvelope),
    (status=409,description="settings_version_conflict, closed_period or card_lifecycle_conflict",body=crate::error::ErrorEnvelope),
    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn installment_preview(
    Extension(cards): Extension<Arc<dyn CardStore>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
    ValidatedJson(body): ValidatedJson<InstallmentPreviewRequest>,
) -> Result<Json<DataEnvelope<InstallmentPreviewResponse>>, ApiError> {
    let account = path_id(&raw, id.clone())?;
    let input = body.input(account).map_err(|e| map_error(e, id.clone()))?;
    let result = cards
        .installment_preview(profile.user.id, input)
        .await
        .map_err(|e| map_error(e, id.clone()))?;
    Ok(Json(DataEnvelope {
        data: InstallmentPreviewResponse::from_core(result).map_err(|e| map_error(e, id))?,
    }))
}
#[utoipa::path(get,path="/v1/installment-plans/{planId}",tag="Credit cards",security(("bearer_auth"=[])),
    params(("planId"=i64,Path,description="Owned installment plan ID")),
    description="Read purchase identity, full amount and schedule. Historical inactive/closed account data remains visible. Fully billed is distinct from paid.",
    responses((status=200,description="Plan and schedule",body=DataEnvelope<PlanDetailsResponse>),
    (status=400,description="validation_error",body=crate::error::ErrorEnvelope),(status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=404,description="not_found",body=crate::error::ErrorEnvelope),
    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn plan_detail(
    Extension(cards): Extension<Arc<dyn CardStore>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
) -> Result<Json<DataEnvelope<PlanDetailsResponse>>, ApiError> {
    let plan = path_id(&raw, id.clone())?;
    let result = cards
        .get_plan(profile.user.id, plan)
        .await
        .map_err(|e| map_error(e, id.clone()))?;
    Ok(Json(DataEnvelope {
        data: PlanDetailsResponse::from_core(result).map_err(|_| ApiError::internal(id))?,
    }))
}
#[utoipa::path(get,path="/v1/accounts/{accountId}/installment-plans",tag="Credit cards",security(("bearer_auth"=[])),
    params(("accountId"=i64,Path,description="Owned card ID"),("currency_id"=Option<i64>,Query,description="Currency filter"),
    ("status"=Option<String>,Query,description="active or fully_billed"),("limit"=Option<i64>,Query,description="Default 50, max 100"),("offset"=Option<i64>,Query,description="Default 0")),
    description="Plans ordered by ID descending. Status describes billing, never payment. Backend pagination is independent of schedule rows.",
    responses((status=200,description="Plan page",body=PlanListEnvelope),
    (status=400,description="validation_error",body=crate::error::ErrorEnvelope),(status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=404,description="not_found",body=crate::error::ErrorEnvelope),
    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn plan_list(
    Extension(cards): Extension<Arc<dyn CardStore>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
    query: Result<axum::extract::Query<PlanQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Json<PlanListEnvelope>, ApiError> {
    let account = path_id(&raw, id.clone())?;
    let axum::extract::Query(q) =
        query.map_err(|_| map_error(CardError::InvalidInput, id.clone()))?;
    let filter = q.filter(account).map_err(|e| map_error(e, id.clone()))?;
    let page = cards
        .list_plans(profile.user.id, filter)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(PlanListEnvelope {
        data: page.items.into_iter().map(Into::into).collect(),
        pagination: CardPagination {
            limit: page.limit,
            offset: page.offset,
            has_more: page.has_more,
        },
    }))
}

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct StatementResponse {
    id: i64,
    account_id: i64,
    currency_id: i64,
    currency_code: String,
    #[schema(format=Date)]
    period_start: String,
    #[schema(format=Date)]
    period_end_exclusive: String,
    #[schema(format=Date)]
    closing_date: String,
    #[schema(format=Date)]
    due_date: String,
    billing_timezone: String,
    status: String,
    version: i64,
    #[schema(format=DateTime)]
    closed_at: Option<String>,
    statement_total: String,
    allocated_payments: String,
    remaining_payment: Option<String>,
    payment_status: Option<String>,
    is_overdue: bool,
    item_count: i64,
    can_close: bool,
    capabilities: StatementCapabilitiesResponse,
    #[schema(format=DateTime)]
    calculated_at: String,
}
impl From<Statement> for StatementResponse {
    fn from(v: Statement) -> Self {
        Self {
            id: v.id,
            account_id: v.account_id,
            currency_id: v.currency_id,
            currency_code: v.currency_code,
            period_start: v.period.period_start.to_string(),
            period_end_exclusive: v.period.period_end_exclusive.to_string(),
            closing_date: v.period.closing_date.to_string(),
            due_date: v.period.due_date.to_string(),
            billing_timezone: v.billing_timezone,
            status: v.status.as_str().into(),
            version: v.version,
            closed_at: v.closed_at.map(|d| d.to_rfc3339()),
            statement_total: v.statement_total.normalized().to_plain_string(),
            allocated_payments: v.allocated_payments.normalized().to_plain_string(),
            remaining_payment: v
                .remaining_payment
                .map(|n| n.normalized().to_plain_string()),
            payment_status: v.payment_status,
            is_overdue: v.is_overdue,
            item_count: v.item_count,
            can_close: v.can_close,
            capabilities: v.capabilities.into(),
            calculated_at: v.calculated_at.to_rfc3339(),
        }
    }
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct StatementItemResponse {
    id: Option<i64>,
    statement_id: i64,
    purchase_transaction_id: i64,
    installment_id: Option<i64>,
    installment_plan_id: Option<i64>,
    billed_amount: String,
    purchase_amount: String,
    description: String,
    installment_number: Option<u16>,
    installment_count: Option<u16>,
    #[schema(format=Date)]
    scheduled_billing_date: Option<String>,
}
impl From<StatementItem> for StatementItemResponse {
    fn from(v: StatementItem) -> Self {
        Self {
            id: v.id,
            statement_id: v.statement_id,
            purchase_transaction_id: v.purchase_transaction_id,
            installment_id: v.installment_id,
            installment_plan_id: v.installment_plan_id,
            billed_amount: v.billed_amount.normalized().to_plain_string(),
            purchase_amount: v.purchase_amount.normalized().to_plain_string(),
            description: v.description,
            installment_number: v.installment_number,
            installment_count: v.installment_count,
            scheduled_billing_date: v.scheduled_billing_date.map(|d| d.to_string()),
        }
    }
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct StatementListEnvelope {
    data: Vec<StatementResponse>,
    pagination: CardPagination,
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct StatementItemsEnvelope {
    data: Vec<StatementItemResponse>,
    statement_id: i64,
    statement_version: i64,
    pagination: CardPagination,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StatementQuery {
    currency_id: Option<i64>,
    status: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ItemsQuery {
    limit: Option<i64>,
    offset: Option<i64>,
}
#[derive(Clone, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct CloseStatementRequest {
    expected_version: i64,
}
impl ValidateInput for CloseStatementRequest {
    fn validate(&self) -> Vec<FieldError> {
        if self.expected_version > 0 {
            vec![]
        } else {
            invalid_fields()
        }
    }
}

#[utoipa::path(get,path="/v1/accounts/{accountId}/statements",tag="Credit cards",security(("bearer_auth"=[])),
    params(("accountId"=i64,Path,description="Owned card ID"),("currency_id"=Option<i64>,Query,description="Currency filter"),
    ("status"=Option<String>,Query,description="draft or closed"),("limit"=Option<i64>,Query,description="Default 50, max 100"),("offset"=Option<i64>,Query,description="Default 0")),
    description="Statements ordered by period descending. Draft totals are estimates; draft payment status and remaining payment are null. GET never closes or creates statements.",
    responses((status=200,description="Statement page",body=StatementListEnvelope),(status=400,description="validation_error",body=crate::error::ErrorEnvelope),
    (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
    (status=404,description="not_found",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn statements(
    Extension(cards): Extension<Arc<dyn CardStore>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
    query: Result<axum::extract::Query<StatementQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Json<StatementListEnvelope>, ApiError> {
    let account_id = path_id(&raw, id.clone())?;
    let axum::extract::Query(q) =
        query.map_err(|_| map_error(CardError::InvalidInput, id.clone()))?;
    let filter = StatementFilter {
        account_id,
        currency_id: q.currency_id,
        status: q
            .status
            .as_deref()
            .map(StatementStatus::parse)
            .transpose()
            .map_err(|e| map_error(e, id.clone()))?,
        limit: q.limit.unwrap_or(50),
        offset: q.offset.unwrap_or(0),
    };
    filter.validate().map_err(|e| map_error(e, id.clone()))?;
    let page = cards
        .statements(profile.user.id, filter)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(StatementListEnvelope {
        data: page.items.into_iter().map(Into::into).collect(),
        pagination: CardPagination {
            limit: page.limit,
            offset: page.offset,
            has_more: page.has_more,
        },
    }))
}
#[utoipa::path(get,path="/v1/statements/{statementId}",tag="Credit cards",security(("bearer_auth"=[])),
    params(("statementId"=i64,Path,description="Owned statement ID")),
    description="Read one tracked bill, including inactive/closed account history. Closed is distinct from paid. Monetary values are exact decimal strings; dates use the card timezone.",
    responses((status=200,description="Statement",body=DataEnvelope<StatementResponse>),(status=400,description="validation_error",body=crate::error::ErrorEnvelope),
    (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
    (status=404,description="not_found",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn statement(
    Extension(cards): Extension<Arc<dyn CardStore>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
) -> Result<Json<DataEnvelope<StatementResponse>>, ApiError> {
    let sid = path_id(&raw, id.clone())?;
    let result = cards
        .statement(profile.user.id, sid)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope {
        data: result.into(),
    }))
}
#[utoipa::path(get,path="/v1/statements/{statementId}/items",tag="Credit cards",security(("bearer_auth"=[])),
    params(("statementId"=i64,Path,description="Owned statement ID"),("limit"=Option<i64>,Query,description="Default 50, max 100"),("offset"=Option<i64>,Query,description="Default 0")),
    description="Paginated bill breakdown. Draft item IDs are null, with stable purchase/installment source IDs. Closed item labels/amounts are snapshots. statement_version identifies the parent used for this page; refetch if versions differ across pages.",
    responses((status=200,description="Item page",body=StatementItemsEnvelope),(status=400,description="validation_error",body=crate::error::ErrorEnvelope),
    (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
    (status=404,description="not_found",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn statement_items(
    Extension(cards): Extension<Arc<dyn CardStore>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
    query: Result<axum::extract::Query<ItemsQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Json<StatementItemsEnvelope>, ApiError> {
    let sid = path_id(&raw, id.clone())?;
    let axum::extract::Query(q) =
        query.map_err(|_| map_error(CardError::InvalidInput, id.clone()))?;
    let (limit, offset) = (q.limit.unwrap_or(50), q.offset.unwrap_or(0));
    if !(1..=100).contains(&limit) || offset < 0 {
        return Err(map_error(CardError::InvalidInput, id));
    }
    let page = cards
        .statement_items(profile.user.id, sid, limit, offset)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(StatementItemsEnvelope {
        data: page.items.into_iter().map(Into::into).collect(),
        statement_id: page.statement_id,
        statement_version: page.statement_version,
        pagination: CardPagination {
            limit: page.limit,
            offset: page.offset,
            has_more: page.has_more,
        },
    }))
}
#[utoipa::path(post,path="/v1/statements/{statementId}/close",tag="Credit cards",security(("bearer_auth"=[])),
    params(("statementId"=i64,Path,description="Owned statement ID")),request_body=CloseStatementRequest,
    description="After the full local closing day, freeze eligible items and atomically create the immediate next draft. expected_version must match the reviewed draft. Retrying an already closed statement returns it even with an older version. Inactive card obligations can be closed.",
    responses((status=200,description="Closed statement",body=DataEnvelope<StatementResponse>),(status=400,description="invalid_json or validation_error",body=crate::error::ErrorEnvelope),
    (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
    (status=404,description="not_found",body=crate::error::ErrorEnvelope),(status=409,description="statement_version_conflict, statement_not_ready or card_lifecycle_conflict",body=crate::error::ErrorEnvelope),
    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn close_statement(
    Extension(cards): Extension<Arc<dyn CardStore>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
    ValidatedJson(body): ValidatedJson<CloseStatementRequest>,
) -> Result<Json<DataEnvelope<StatementResponse>>, ApiError> {
    let sid = path_id(&raw, id.clone())?;
    let result = cards
        .close_statement(profile.user.id, sid, body.expected_version)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope {
        data: result.into(),
    }))
}

#[derive(Clone, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct PaymentPreviewRequest {
    source_account_id: i64,
    amount: String,
    transfer_date: String,
}
impl PaymentPreviewRequest {
    fn input(&self, statement_id: i64) -> Result<PaymentPreviewInput, CardError> {
        let amount = parse_money(&self.amount).map_err(|_| CardError::InvalidInput)?;
        spendsense_app::transaction::validate_amount(&amount, 4)
            .map_err(|_| CardError::InvalidInput)?;
        if self.source_account_id <= 0 {
            return Err(CardError::InvalidInput);
        }
        Ok(PaymentPreviewInput {
            statement_id,
            source_account_id: self.source_account_id,
            amount,
            transfer_date: crate::transaction::date(&self.transfer_date)
                .map_err(|_| CardError::InvalidInput)?,
        })
    }
}
impl ValidateInput for PaymentPreviewRequest {
    fn validate(&self) -> Vec<FieldError> {
        if self.input(1).is_ok() {
            vec![]
        } else {
            invalid_fields()
        }
    }
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct PaymentPreviewResponse {
    source_account_id: i64,
    destination_account_id: i64,
    currency_id: i64,
    currency_code: String,
    decimal_places: i16,
    source_balance_after: String,
    destination_balance_after: String,
    allocation_amount: String,
    remaining_payment_after: String,
    statement_version: i64,
    calculated_at: String,
}
impl From<PaymentPreview> for PaymentPreviewResponse {
    fn from(v: PaymentPreview) -> Self {
        Self {
            source_account_id: v.source_account_id,
            destination_account_id: v.destination_account_id,
            currency_id: v.currency_id,
            currency_code: v.currency_code,
            decimal_places: v.decimal_places,
            source_balance_after: v.source_balance_after.normalized().to_plain_string(),
            destination_balance_after: v.destination_balance_after.normalized().to_plain_string(),
            allocation_amount: v.allocation_amount.normalized().to_plain_string(),
            remaining_payment_after: v.remaining_payment_after.normalized().to_plain_string(),
            statement_version: v.statement_version,
            calculated_at: v.calculated_at.to_rfc3339(),
        }
    }
}
#[utoipa::path(post,path="/v1/statements/{statementId}/payment-preview",tag="Credit cards",security(("bearer_auth"=[])),
    params(("statementId"=i64,Path,description="Owned closed statement ID")),request_body=PaymentPreviewRequest,
    description="Read-only snapshot of same-currency payment effects. Does not reserve funds, create receipts or move money. Negative source balances are permitted. Payment revalidates eligibility at commit time; preview balances may change.",
    responses((status=200,description="Payment effects at the calculation instant",body=DataEnvelope<PaymentPreviewResponse>),
    (status=400,description="Invalid fields, amount or date",body=crate::error::ErrorEnvelope),
    (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),
    (status=404,description="not_found",body=crate::error::ErrorEnvelope),
    (status=409,description="payment_allocation_conflict or card_lifecycle_conflict",body=crate::error::ErrorEnvelope),
    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn payment_preview(
    Extension(cards): Extension<Arc<dyn CardStore>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
    ValidatedJson(body): ValidatedJson<PaymentPreviewRequest>,
) -> Result<Json<DataEnvelope<PaymentPreviewResponse>>, ApiError> {
    let resource = path_id(&raw, id.clone())?;
    let input = body.input(resource).map_err(|e| map_error(e, id.clone()))?;
    let result = cards
        .payment_preview(profile.user.id, input)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope {
        data: result.into(),
    }))
}

#[derive(Clone, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct PayStatementRequest {
    source_account_id: i64,
    amount: String,
    transfer_date: String,
    description: Option<String>,
    notes: Option<String>,
}
impl PayStatementRequest {
    fn input(&self, statement_id: i64) -> Result<PayStatement, CardError> {
        if self.source_account_id <= 0 {
            return Err(CardError::InvalidInput);
        }
        let amount = parse_money(&self.amount).map_err(|_| CardError::InvalidInput)?;
        spendsense_app::transaction::validate_amount(&amount, 4)
            .map_err(|_| CardError::InvalidInput)?;
        let description = self
            .description
            .as_ref()
            .map(|s| {
                spendsense_app::account::normalize_text(s, 300).map_err(|_| CardError::InvalidInput)
            })
            .transpose()?;
        if self
            .notes
            .as_ref()
            .is_some_and(|n| n.chars().count() > 4000 || n.contains('\0'))
        {
            return Err(CardError::InvalidInput);
        }
        Ok(PayStatement {
            statement_id,
            source_account_id: self.source_account_id,
            amount,
            transfer_date: crate::transaction::date(&self.transfer_date)
                .map_err(|_| CardError::InvalidInput)?,
            description,
            notes: self.notes.clone(),
        })
    }
}
impl ValidateInput for PayStatementRequest {
    fn validate(&self) -> Vec<FieldError> {
        if self.input(1).is_ok() {
            vec![]
        } else {
            invalid_fields()
        }
    }
}
#[derive(Clone, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct AllocatePaymentRequest {
    transfer_id: i64,
    amount: String,
}
impl AllocatePaymentRequest {
    fn input(&self, statement_id: i64) -> Result<AllocatePayment, CardError> {
        if self.transfer_id <= 0 {
            return Err(CardError::InvalidInput);
        }
        let amount = parse_money(&self.amount).map_err(|_| CardError::InvalidInput)?;
        spendsense_app::transaction::validate_amount(&amount, 4)
            .map_err(|_| CardError::InvalidInput)?;
        Ok(AllocatePayment {
            statement_id,
            transfer_id: self.transfer_id,
            amount,
        })
    }
}
impl ValidateInput for AllocatePaymentRequest {
    fn validate(&self) -> Vec<FieldError> {
        if self.input(1).is_ok() {
            vec![]
        } else {
            invalid_fields()
        }
    }
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct PaymentAllocationResponse {
    id: i64,
    statement_id: i64,
    transfer_id: i64,
    amount: String,
    #[schema(format=DateTime)]
    created_at: String,
}
impl From<PaymentAllocation> for PaymentAllocationResponse {
    fn from(v: PaymentAllocation) -> Self {
        Self {
            id: v.id,
            statement_id: v.statement_id,
            transfer_id: v.transfer_id,
            amount: v.amount.normalized().to_plain_string(),
            created_at: v.created_at.to_rfc3339(),
        }
    }
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct PaymentResponse {
    allocation: PaymentAllocationResponse,
    statement_total: String,
    allocated_payments: String,
    remaining_payment: String,
    payment_status: String,
    credit_impact: CreditImpactResponse,
}
impl From<PaymentResult> for PaymentResponse {
    fn from(v: PaymentResult) -> Self {
        Self {
            allocation: v.allocation.into(),
            statement_total: v.statement_total.normalized().to_plain_string(),
            allocated_payments: v.allocated_payments.normalized().to_plain_string(),
            remaining_payment: v.remaining_payment.normalized().to_plain_string(),
            payment_status: v.payment_status,
            credit_impact: v.credit_impact.into(),
        }
    }
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct PaymentListEnvelope {
    data: Vec<PaymentAllocationResponse>,
    pagination: CardPagination,
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct UnallocatedPaymentResponse {
    transfer_id: i64,
    source_account_id: i64,
    currency_id: i64,
    destination_amount: String,
    allocated_amount: String,
    unallocated_amount: String,
    #[schema(format=DateTime)]
    transfer_date: String,
}
impl From<UnallocatedPayment> for UnallocatedPaymentResponse {
    fn from(v: UnallocatedPayment) -> Self {
        Self {
            transfer_id: v.transfer_id,
            source_account_id: v.source_account_id,
            currency_id: v.currency_id,
            destination_amount: v.destination_amount.normalized().to_plain_string(),
            allocated_amount: v.allocated_amount.normalized().to_plain_string(),
            unallocated_amount: v.unallocated_amount.normalized().to_plain_string(),
            transfer_date: v.transfer_date.to_rfc3339(),
        }
    }
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct UnallocatedPaymentsEnvelope {
    data: Vec<UnallocatedPaymentResponse>,
    pagination: CardPagination,
}
fn item_page(
    query: Result<axum::extract::Query<ItemsQuery>, axum::extract::rejection::QueryRejection>,
    id: RequestId,
) -> Result<(i64, i64), ApiError> {
    let axum::extract::Query(q) =
        query.map_err(|_| map_error(CardError::InvalidInput, id.clone()))?;
    let (limit, offset) = (q.limit.unwrap_or(50), q.offset.unwrap_or(0));
    if !(1..=100).contains(&limit) || offset < 0 {
        return Err(map_error(CardError::InvalidInput, id));
    }
    Ok((limit, offset))
}

#[utoipa::path(post,path="/v1/statements/{statementId}/payments",tag="Credit cards",security(("bearer_auth"=[])),params(("statementId"=i64,Path,description="Owned resource ID"),("Idempotency-Key"=String,Header,description="Required operation-scoped durable retry key")),
    request_body=PayStatementRequest,
    description="Atomically create a same-currency transfer and allocate it to a closed bill. Reject excess over remainder. Key scope is pay_statement; identical retry returns the original snapshot. Refetch the statement for current status.",responses((status=201,description="Operation result",body=DataEnvelope<PaymentResponse>),
    (status=400,description="invalid_json or validation_error",body=crate::error::ErrorEnvelope),
    (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),
    (status=404,description="not_found",body=crate::error::ErrorEnvelope),
    (status=409,description="idempotency_conflict, payment_allocation_conflict or card_lifecycle_conflict",body=crate::error::ErrorEnvelope),
    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn pay_statement(
    Extension(cards): Extension<Arc<dyn CardStore>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
    headers: axum::http::HeaderMap,
    ValidatedJson(body): ValidatedJson<PayStatementRequest>,
) -> Result<(StatusCode, Json<DataEnvelope<PaymentResponse>>), ApiError> {
    let resource = path_id(&raw, id.clone())?;
    let key = crate::transaction::key(&headers, id.clone())?;
    let input = body.input(resource).map_err(|e| map_error(e, id.clone()))?;
    let result = cards
        .pay_statement(profile.user.id, key, input)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok((
        StatusCode::CREATED,
        Json(DataEnvelope {
            data: result.into(),
        }),
    ))
}

#[utoipa::path(post,path="/v1/statements/{statementId}/payment-allocations",tag="Credit cards",security(("bearer_auth"=[])),params(("statementId"=i64,Path,description="Owned resource ID"),("Idempotency-Key"=String,Header,description="Required operation-scoped durable retry key")),
    request_body=AllocatePaymentRequest,
    description="Allocate available incoming transfer funds to a closed bill without moving money. Key scope is allocate_payment. One immutable allocation per bill/transfer; identical key replay returns the original snapshot.",responses((status=201,description="Operation result",body=DataEnvelope<PaymentResponse>),
    (status=400,description="invalid_json or validation_error",body=crate::error::ErrorEnvelope),
    (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),
    (status=404,description="not_found",body=crate::error::ErrorEnvelope),
    (status=409,description="idempotency_conflict, payment_allocation_conflict or card_lifecycle_conflict",body=crate::error::ErrorEnvelope),
    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn allocate_payment(
    Extension(cards): Extension<Arc<dyn CardStore>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
    headers: axum::http::HeaderMap,
    ValidatedJson(body): ValidatedJson<AllocatePaymentRequest>,
) -> Result<(StatusCode, Json<DataEnvelope<PaymentResponse>>), ApiError> {
    let resource = path_id(&raw, id.clone())?;
    let key = crate::transaction::key(&headers, id.clone())?;
    let input = body.input(resource).map_err(|e| map_error(e, id.clone()))?;
    let result = cards
        .allocate_payment(profile.user.id, key, input)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok((
        StatusCode::CREATED,
        Json(DataEnvelope {
            data: result.into(),
        }),
    ))
}

#[utoipa::path(get,path="/v1/statements/{statementId}/payments",tag="Credit cards",security(("bearer_auth"=[])),params(("statementId"=i64,Path,description="Owned resource ID"),("limit"=Option<i64>,Query,description="Default 50, max 100"),("offset"=Option<i64>,Query,description="Default 0")),
    description="List immutable allocations by descending ID, including historical card records. Totals are available on statement detail.",responses((status=200,description="Operation result",body=PaymentListEnvelope),
    (status=400,description="invalid_json or validation_error",body=crate::error::ErrorEnvelope),
    (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),
    (status=404,description="not_found",body=crate::error::ErrorEnvelope),
    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn payments(
    Extension(cards): Extension<Arc<dyn CardStore>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
    query: Result<axum::extract::Query<ItemsQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Json<PaymentListEnvelope>, ApiError> {
    let resource = path_id(&raw, id.clone())?;
    let (limit, offset) = item_page(query, id.clone())?;
    let page = cards
        .payments(profile.user.id, resource, limit, offset)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(PaymentListEnvelope {
        data: page.items.into_iter().map(Into::into).collect(),
        pagination: CardPagination {
            limit: page.limit,
            offset: page.offset,
            has_more: page.has_more,
        },
    }))
}

#[utoipa::path(get,path="/v1/accounts/{accountId}/unallocated-card-payments",tag="Credit cards",security(("bearer_auth"=[])),params(("accountId"=i64,Path,description="Owned resource ID"),("limit"=Option<i64>,Query,description="Default 50, max 100"),("offset"=Option<i64>,Query,description="Default 0")),
    description="Discover incoming transfer amounts not yet allocated, including prepayments and excess. Funds already changed card credit when recorded; allocation does not move them again.",responses((status=200,description="Operation result",body=UnallocatedPaymentsEnvelope),
    (status=400,description="invalid_json or validation_error",body=crate::error::ErrorEnvelope),
    (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),
    (status=404,description="not_found",body=crate::error::ErrorEnvelope),
    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn unallocated_payments(
    Extension(cards): Extension<Arc<dyn CardStore>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
    query: Result<axum::extract::Query<ItemsQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Json<UnallocatedPaymentsEnvelope>, ApiError> {
    let resource = path_id(&raw, id.clone())?;
    let (limit, offset) = item_page(query, id.clone())?;
    let page = cards
        .unallocated_payments(profile.user.id, resource, limit, offset)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(UnallocatedPaymentsEnvelope {
        data: page.items.into_iter().map(Into::into).collect(),
        pagination: CardPagination {
            limit: page.limit,
            offset: page.offset,
            has_more: page.has_more,
        },
    }))
}

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct ActionCapabilityResponse {
    allowed: bool,
    blocked_reason: Option<String>,
}
impl From<ActionCapability> for ActionCapabilityResponse {
    fn from(v: ActionCapability) -> Self {
        Self {
            allowed: v.allowed,
            blocked_reason: v.blocked_reason,
        }
    }
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct StatementCapabilitiesResponse {
    close: ActionCapabilityResponse,
    record_payment: ActionCapabilityResponse,
    allocate_payment: ActionCapabilityResponse,
}
impl From<StatementCapabilities> for StatementCapabilitiesResponse {
    fn from(v: StatementCapabilities) -> Self {
        Self {
            close: v.close.into(),
            record_payment: v.record_payment.into(),
            allocate_payment: v.allocate_payment.into(),
        }
    }
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct CardCapabilitiesResponse {
    record_purchase: ActionCapabilityResponse,
    record_payment: ActionCapabilityResponse,
    allocate_payment: ActionCapabilityResponse,
    edit_credit_limit: ActionCapabilityResponse,
    edit_billing_calendar: ActionCapabilityResponse,
    close_card: ActionCapabilityResponse,
}
impl From<CardCapabilities> for CardCapabilitiesResponse {
    fn from(v: CardCapabilities) -> Self {
        Self {
            record_purchase: v.record_purchase.into(),
            record_payment: v.record_payment.into(),
            allocate_payment: v.allocate_payment.into(),
            edit_credit_limit: v.edit_credit_limit.into(),
            edit_billing_calendar: v.edit_billing_calendar.into(),
            close_card: v.close_card.into(),
        }
    }
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct CardSummaryResponse {
    account_id: i64,
    currency_id: i64,
    currency_code: String,
    signed_balance: String,
    total_debt: String,
    card_credit: String,
    credit_limit: Option<String>,
    available_credit: Option<String>,
    over_limit_amount: Option<String>,
    is_over_limit: Option<bool>,
    unpaid_statement_count: i64,
    unpaid_statement_total: String,
    overdue_statement_count: i64,
    overdue_statement_total: String,
    next_payment: Option<StatementResponse>,
    open_statement: Option<StatementResponse>,
    open_regular_total: String,
    open_installment_total: String,
    unbilled_installment_total: String,
    unallocated_payment_total: String,
    unallocated_payment_count: i64,
    closing_pending: bool,
    capabilities: CardCapabilitiesResponse,
    #[schema(format=DateTime)]
    calculated_at: String,
}
impl From<CardSummary> for CardSummaryResponse {
    fn from(v: CardSummary) -> Self {
        Self {
            account_id: v.account_id,
            currency_id: v.currency_id,
            currency_code: v.currency_code,
            signed_balance: v.signed_balance.normalized().to_plain_string(),
            total_debt: v.total_debt.normalized().to_plain_string(),
            card_credit: v.card_credit.normalized().to_plain_string(),
            is_over_limit: v
                .credit_impact
                .credit_limit
                .as_ref()
                .map(|_| v.credit_impact.warns()),
            credit_limit: v
                .credit_impact
                .credit_limit
                .map(|n| n.normalized().to_plain_string()),
            available_credit: v
                .credit_impact
                .available_credit
                .map(|n| n.normalized().to_plain_string()),
            over_limit_amount: v
                .credit_impact
                .projected_over_limit_amount
                .map(|n| n.normalized().to_plain_string()),
            unpaid_statement_count: v.unpaid_statement_count,
            unpaid_statement_total: v.unpaid_statement_total.normalized().to_plain_string(),
            overdue_statement_count: v.overdue_statement_count,
            overdue_statement_total: v.overdue_statement_total.normalized().to_plain_string(),
            next_payment: v.next_payment.map(Into::into),
            open_statement: v.open_statement.map(Into::into),
            open_regular_total: v.open_regular_total.normalized().to_plain_string(),
            open_installment_total: v.open_installment_total.normalized().to_plain_string(),
            unbilled_installment_total: v.unbilled_installment_total.normalized().to_plain_string(),
            unallocated_payment_total: v.unallocated_payment_total.normalized().to_plain_string(),
            unallocated_payment_count: v.unallocated_payment_count,
            closing_pending: v.closing_pending,
            capabilities: v.capabilities.into(),
            calculated_at: v.calculated_at.to_rfc3339(),
        }
    }
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct ForecastBillResponse {
    statement_id: Option<i64>,
    #[schema(format=Date)]
    period_start: String,
    #[schema(format=Date)]
    period_end_exclusive: String,
    #[schema(format=Date)]
    closing_date: String,
    #[schema(format=Date)]
    due_date: String,
    scheduled_principal: String,
    installment_count: i64,
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct ForecastMonthResponse {
    month: String,
    scheduled_principal: String,
    installment_count: i64,
    bills: Vec<ForecastBillResponse>,
}
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct InstallmentForecastResponse {
    account_id: i64,
    currency_id: i64,
    currency_code: String,
    from_month: String,
    months: u8,
    items: Vec<ForecastMonthResponse>,
    has_more: bool,
    #[schema(format=DateTime)]
    calculated_at: String,
}
impl From<InstallmentForecast> for InstallmentForecastResponse {
    fn from(v: InstallmentForecast) -> Self {
        Self {
            account_id: v.account_id,
            currency_id: v.currency_id,
            currency_code: v.currency_code,
            from_month: v.from_month.format("%Y-%m").to_string(),
            months: v.months,
            has_more: v.has_more,
            items: v
                .items
                .into_iter()
                .map(|m| ForecastMonthResponse {
                    month: m.month.format("%Y-%m").to_string(),
                    scheduled_principal: m.scheduled_principal.normalized().to_plain_string(),
                    installment_count: m.installment_count,
                    bills: m
                        .bills
                        .into_iter()
                        .map(|b| ForecastBillResponse {
                            statement_id: b.statement_id,
                            period_start: b.period.period_start.to_string(),
                            period_end_exclusive: b.period.period_end_exclusive.to_string(),
                            closing_date: b.period.closing_date.to_string(),
                            due_date: b.period.due_date.to_string(),
                            scheduled_principal: b
                                .scheduled_principal
                                .normalized()
                                .to_plain_string(),
                            installment_count: b.installment_count,
                        })
                        .collect(),
                })
                .collect(),
            calculated_at: v.calculated_at.to_rfc3339(),
        }
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SummaryQuery {
    currency_id: Option<i64>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ForecastQuery {
    currency_id: Option<i64>,
    from_month: Option<String>,
    months: Option<u8>,
}
impl ForecastQuery {
    fn input(self, account_id: i64) -> Result<ForecastInput, CardError> {
        let from_month = self
            .from_month
            .map(|s| {
                if s.len() != 7
                    || s.as_bytes()[4] != b'-'
                    || !s
                        .bytes()
                        .enumerate()
                        .all(|(i, c)| i == 4 || c.is_ascii_digit())
                {
                    return Err(CardError::InvalidInput);
                }
                chrono::NaiveDate::parse_from_str(&format!("{s}-01"), "%Y-%m-%d")
                    .map_err(|_| CardError::InvalidInput)
            })
            .transpose()?;
        let input = ForecastInput {
            account_id,
            currency_id: self.currency_id,
            from_month,
            months: self.months.unwrap_or(12),
        };
        input.validate()?;
        Ok(input)
    }
}
#[utoipa::path(get,path="/v1/accounts/{accountId}/credit-card-summary",tag="Credit cards",security(("bearer_auth"=[])),
    params(("accountId"=i64,Path,description="Owned card ID"),("currency_id"=Option<i64>,Query,description="Optional card currency")),
    description="Authoritative exact debt, credit, all unpaid/overdue obligations and unallocated funds from one snapshot. next_payment is the earliest unpaid closed bill, including overdue bills; null means none. open_statement is a separate estimate. Capabilities carry blocked reasons. No limit produces null limit/availability/excess/is_over_limit.",
    responses((status=200,description="Card summary",body=DataEnvelope<CardSummaryResponse>),(status=400,description="validation_error",body=crate::error::ErrorEnvelope),
    (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
    (status=404,description="not_found; includes non-card or mismatched currency",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn summary(
    Extension(cards): Extension<Arc<dyn CardStore>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
    query: Result<axum::extract::Query<SummaryQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Json<DataEnvelope<CardSummaryResponse>>, ApiError> {
    let account_id = path_id(&raw, id.clone())?;
    let axum::extract::Query(q) =
        query.map_err(|_| map_error(CardError::InvalidInput, id.clone()))?;
    if q.currency_id.is_some_and(|c| c <= 0) {
        return Err(map_error(CardError::InvalidInput, id));
    }
    let result = cards
        .summary(
            profile.user.id,
            SummaryInput {
                account_id,
                currency_id: q.currency_id,
            },
        )
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope {
        data: result.into(),
    }))
}
#[utoipa::path(get,path="/v1/accounts/{accountId}/installment-forecast",tag="Credit cards",security(("bearer_auth"=[])),
    params(("accountId"=i64,Path,description="Owned card ID"),("currency_id"=Option<i64>,Query,description="Optional card currency"),
    ("from_month"=Option<String>,Query,description="YYYY-MM, default current local month"),("months"=Option<u8>,Query,description="1–24, default 12")),
    description="Unbilled installment principal by payment due month, including zero months. Bills retain exact closing/due/period dates; multiple periods may share a due month. Excludes already billed portions, unknown future purchases and prepayment netting. has_more means scheduled unbilled principal exists after the requested window. Read-only, including inactive/closed history.",
    responses((status=200,description="Bounded monthly forecast",body=DataEnvelope<InstallmentForecastResponse>),(status=400,description="validation_error",body=crate::error::ErrorEnvelope),
    (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
    (status=404,description="not_found; includes non-card or mismatched currency",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn forecast(
    Extension(cards): Extension<Arc<dyn CardStore>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
    query: Result<axum::extract::Query<ForecastQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Json<DataEnvelope<InstallmentForecastResponse>>, ApiError> {
    let account = path_id(&raw, id.clone())?;
    let axum::extract::Query(q) =
        query.map_err(|_| map_error(CardError::InvalidInput, id.clone()))?;
    let input = q.input(account).map_err(|e| map_error(e, id.clone()))?;
    let result = cards
        .forecast(profile.user.id, input)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope {
        data: result.into(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, http::Request};
    use http_body_util::BodyExt;
    use spendsense_app::{
        DatabaseHealth, HealthError, Readiness,
        identity::{Identity, User},
    };
    use std::sync::Mutex;
    use tower::ServiceExt;
    struct Store(Mutex<CardSettings>);
    fn initial() -> CardSettings {
        CardSettings {
            credit_limit: Some(20000.into()),
            closing_day: 20,
            due_rule: spendsense_app::credit_card::DueRule::DaysAfterClose { days: 20 },
            billing_timezone: "America/Mexico_City".into(),
            version: 1,
        }
    }
    #[async_trait::async_trait]
    impl DatabaseHealth for Store {
        async fn check(&self) -> Result<(), HealthError> {
            Ok(())
        }
    }
    #[async_trait::async_trait]
    impl CardStore for Store {
        async fn summary(&self, owner: i64, input: SummaryInput) -> Result<CardSummary, CardError> {
            let settings = self.settings(owner, input.account_id).await?;
            if input.currency_id.is_some_and(|c| c != 2) {
                return Err(CardError::NotFound);
            }
            let mut next = self.statement(owner, 82).await?;
            next.statement_total = 300.into();
            next.remaining_payment = Some(300.into());
            next.period = BillingPeriod::containing(
                "2025-01-15".parse().unwrap(),
                20,
                &spendsense_app::credit_card::DueRule::DaysAfterClose { days: 20 },
            )?;
            let mut open = self.statement(owner, 81).await?;
            open.statement_total = 1300.into();
            open.period = BillingPeriod::containing(
                "2025-03-15".parse().unwrap(),
                20,
                &spendsense_app::credit_card::DueRule::DaysAfterClose { days: 20 },
            )?;
            Ok(CardSummary {
                account_id: input.account_id,
                currency_id: 2,
                currency_code: "MXN".into(),
                signed_balance: (-16300).into(),
                total_debt: 16300.into(),
                card_credit: 0.into(),
                credit_impact: credit_impact(
                    settings.credit_limit.as_ref(),
                    &(-16300).into(),
                    &(-16300).into(),
                ),
                unpaid_statement_count: 2,
                unpaid_statement_total: 4100.into(),
                overdue_statement_count: 2,
                overdue_statement_total: 4100.into(),
                next_payment: Some(next),
                open_statement: Some(open),
                open_regular_total: 0.into(),
                open_installment_total: 1300.into(),
                unbilled_installment_total: 12200.into(),
                unallocated_payment_total: 0.into(),
                unallocated_payment_count: 0,
                closing_pending: true,
                capabilities: CardCapabilities {
                    record_purchase: ActionCapability::from_reason(None),
                    record_payment: ActionCapability::from_reason(None),
                    allocate_payment: ActionCapability::from_reason(None),
                    edit_credit_limit: ActionCapability::from_reason(None),
                    edit_billing_calendar: ActionCapability::from_reason(Some(
                        "billing_calendar_immutable",
                    )),
                    close_card: ActionCapability::from_reason(Some("card_obligations")),
                },
                calculated_at: chrono::Utc::now(),
            })
        }
        async fn forecast(
            &self,
            owner: i64,
            input: ForecastInput,
        ) -> Result<InstallmentForecast, CardError> {
            self.settings(owner, input.account_id).await?;
            input.validate()?;
            if input.currency_id.is_some_and(|c| c != 2) {
                return Err(CardError::NotFound);
            }
            let from = input.from_month.unwrap_or("2026-11-01".parse().unwrap());
            let mut items = vec![];
            for n in 0..input.months {
                let month = from
                    .checked_add_months(chrono::Months::new(u32::from(n)))
                    .ok_or(CardError::InvalidInput)?;
                let scheduled = month >= "2025-04-01".parse().unwrap()
                    && month <= "2025-06-01".parse().unwrap();
                let bills = if scheduled {
                    let prior = month.checked_sub_months(chrono::Months::new(1)).unwrap();
                    vec![ForecastBill {
                        statement_id: if n == 1 { Some(81) } else { None },
                        period: BillingPeriod::containing(
                            prior,
                            20,
                            &spendsense_app::credit_card::DueRule::DaysAfterClose { days: 20 },
                        )?,
                        scheduled_principal: 1300.into(),
                        installment_count: 2,
                    }]
                } else {
                    vec![]
                };
                items.push(ForecastMonth {
                    month,
                    scheduled_principal: if scheduled { 1300.into() } else { 0.into() },
                    installment_count: if scheduled { 2 } else { 0 },
                    bills,
                });
            }
            let end = from
                .checked_add_months(chrono::Months::new(u32::from(input.months)))
                .ok_or(CardError::InvalidInput)?;
            Ok(InstallmentForecast {
                account_id: input.account_id,
                currency_id: 2,
                currency_code: "MXN".into(),
                from_month: from,
                months: input.months,
                items,
                has_more: end <= "2025-06-01".parse().unwrap(),
                calculated_at: chrono::Utc::now(),
            })
        }

        async fn payment_preview(
            &self,
            owner: i64,
            input: PaymentPreviewInput,
        ) -> Result<PaymentPreview, CardError> {
            let bill = self.statement(owner, input.statement_id).await?;
            if input.source_account_id != 8 {
                return Err(CardError::NotFound);
            }
            if bill.status != StatementStatus::Closed || input.amount > 3800 {
                return Err(CardError::AllocationConflict);
            }
            Ok(PaymentPreview {
                source_account_id: 8,
                destination_account_id: 7,
                currency_id: 2,
                currency_code: "MXN".into(),
                decimal_places: 2,
                source_balance_after: bigdecimal::BigDecimal::from(10000) - &input.amount,
                destination_balance_after: bigdecimal::BigDecimal::from(-3800) + &input.amount,
                remaining_payment_after: bigdecimal::BigDecimal::from(3800) - &input.amount,
                allocation_amount: input.amount,
                statement_version: bill.version,
                calculated_at: "2026-11-16T12:00:00Z".parse().unwrap(),
            })
        }
        async fn pay_statement(
            &self,
            owner: i64,
            key: &str,
            input: PayStatement,
        ) -> Result<PaymentResult, CardError> {
            let s = self.statement(owner, input.statement_id).await?;
            if key == "changed" {
                return Err(CardError::IdempotencyConflict);
            }
            if input.source_account_id == 7 {
                return Err(CardError::InvalidInput);
            }
            spendsense_app::transaction::validate_amount(&input.amount, 2)
                .map_err(|_| CardError::InvalidInput)?;
            if s.status != StatementStatus::Closed || input.amount > 3800 {
                return Err(CardError::AllocationConflict);
            }
            Ok(mock_payment(input.amount, true))
        }
        async fn allocate_payment(
            &self,
            owner: i64,
            _key: &str,
            input: AllocatePayment,
        ) -> Result<PaymentResult, CardError> {
            let s = self.statement(owner, input.statement_id).await?;
            if input.transfer_id != 91 {
                return Err(CardError::NotFound);
            }
            if s.status != StatementStatus::Closed || input.amount > 3800 {
                return Err(CardError::AllocationConflict);
            }
            Ok(mock_payment(input.amount, false))
        }
        async fn payments(
            &self,
            owner: i64,
            id: i64,
            limit: i64,
            offset: i64,
        ) -> Result<PaymentPage, CardError> {
            self.statement(owner, id).await?;
            Ok(PaymentPage {
                items: if offset == 0 {
                    vec![mock_payment(2000.into(), true).allocation]
                } else {
                    vec![]
                },
                limit,
                offset,
                has_more: false,
            })
        }
        async fn unallocated_payments(
            &self,
            owner: i64,
            id: i64,
            limit: i64,
            offset: i64,
        ) -> Result<UnallocatedPaymentPage, CardError> {
            self.settings(owner, id).await?;
            Ok(UnallocatedPaymentPage {
                items: if offset == 0 {
                    vec![UnallocatedPayment {
                        transfer_id: 91,
                        source_account_id: 8,
                        currency_id: 2,
                        destination_amount: 5000.into(),
                        allocated_amount: 3800.into(),
                        unallocated_amount: 1200.into(),
                        transfer_date: "2025-02-10T12:00:00Z".parse().unwrap(),
                    }]
                } else {
                    vec![]
                },
                limit,
                offset,
                has_more: false,
            })
        }

        async fn statements(
            &self,
            owner: i64,
            filter: StatementFilter,
        ) -> Result<StatementPage, CardError> {
            self.settings(owner, filter.account_id).await?;
            filter.validate()?;
            let items = if filter.offset == 0
                && filter.currency_id.is_none_or(|c| c == 2)
                && filter.status.is_none_or(|s| s == StatementStatus::Draft)
            {
                vec![self.statement(owner, 81).await?]
            } else {
                vec![]
            };
            Ok(StatementPage {
                items,
                limit: filter.limit,
                offset: filter.offset,
                has_more: false,
            })
        }
        async fn statement(&self, owner: i64, id: i64) -> Result<Statement, CardError> {
            self.settings(owner, 7).await?;
            if id != 81 && id != 82 {
                return Err(CardError::NotFound);
            }
            let closed = id == 82;
            Ok(Statement {
                id,
                account_id: 7,
                currency_id: 2,
                currency_code: "MXN".into(),
                period: BillingPeriod::containing(
                    "2025-02-15".parse().unwrap(),
                    20,
                    &spendsense_app::credit_card::DueRule::DaysAfterClose { days: 20 },
                )?,
                billing_timezone: "America/Mexico_City".into(),
                status: if closed {
                    StatementStatus::Closed
                } else {
                    StatementStatus::Draft
                },
                version: 3,
                closed_at: closed.then(chrono::Utc::now),
                statement_total: 3800.into(),
                allocated_payments: 0.into(),
                remaining_payment: closed.then(|| 3800.into()),
                payment_status: closed.then(|| "unpaid".into()),
                is_overdue: closed,
                item_count: 1,
                can_close: !closed,
                capabilities: StatementCapabilities {
                    close: ActionCapability::from_reason(if closed {
                        Some("statement_closed")
                    } else {
                        None
                    }),
                    record_payment: ActionCapability::from_reason(if closed {
                        None
                    } else {
                        Some("statement_not_closed")
                    }),
                    allocate_payment: ActionCapability::from_reason(if closed {
                        None
                    } else {
                        Some("statement_not_closed")
                    }),
                },
                calculated_at: chrono::Utc::now(),
            })
        }
        async fn statement_items(
            &self,
            owner: i64,
            id: i64,
            limit: i64,
            offset: i64,
        ) -> Result<StatementItemPage, CardError> {
            let s = self.statement(owner, id).await?;
            let items = if offset == 0 {
                vec![StatementItem {
                    id: (s.status == StatementStatus::Closed).then_some(901),
                    statement_id: id,
                    purchase_transaction_id: 101,
                    installment_id: Some(600),
                    installment_plan_id: Some(51),
                    billed_amount: 1000.into(),
                    purchase_amount: 12000.into(),
                    description: "Product".into(),
                    installment_number: Some(1),
                    installment_count: Some(12),
                    scheduled_billing_date: Some(s.period.closing_date),
                }]
            } else {
                vec![]
            };
            Ok(StatementItemPage {
                statement_id: id,
                statement_version: s.version,
                items,
                limit,
                offset,
                has_more: false,
            })
        }
        async fn close_statement(
            &self,
            owner: i64,
            id: i64,
            version: i64,
        ) -> Result<Statement, CardError> {
            let s = self.statement(owner, id).await?;
            if s.status == StatementStatus::Closed {
                return Ok(s);
            }
            if version != s.version {
                return Err(CardError::StatementVersionConflict);
            }
            self.statement(owner, 82).await
        }

        async fn installment_preview(
            &self,
            owner: i64,
            input: InstallmentPreviewInput,
        ) -> Result<InstallmentPreview, CardError> {
            let settings = self.settings(owner, input.account_id).await?;
            let date = input.transaction_date.date_naive();
            let period = BillingPeriod::containing(date, settings.closing_day, &settings.due_rule)?;
            let installments =
                build_schedule(&input.amount, 2, &input.plan, &settings, date, &period)?;
            let balance = bigdecimal::BigDecimal::from(-19500);
            let impact = credit_impact(
                settings.credit_limit.as_ref(),
                &balance,
                &(&balance - &input.amount),
            );
            Ok(InstallmentPreview {
                account_id: input.account_id,
                currency_id: input.currency_id,
                currency_code: "MXN".into(),
                purchase_amount: input.amount,
                settings,
                installments,
                credit_impact: impact,
            })
        }
        async fn get_plan(&self, owner: i64, id: i64) -> Result<PlanDetails, CardError> {
            if id != 51 {
                return Err(CardError::NotFound);
            }
            let settings = self.settings(owner, 7).await?;
            let date = "2026-11-15".parse().unwrap();
            let period = BillingPeriod::containing(date, settings.closing_day, &settings.due_rule)?;
            let summary = PlanSummary {
                id,
                installment_count: 12,
                first_billing_date: period.closing_date,
            };
            let drafts = build_schedule(
                &12000.into(),
                2,
                &PlanInput {
                    installment_count: 12,
                    first_billing_date: Some(period.closing_date),
                    expected_settings_version: settings.version,
                },
                &settings,
                date,
                &period,
            )?;
            Ok(PlanDetails {
                plan: PlanListItem {
                    summary,
                    purchase_transaction_id: 101,
                    account_id: 7,
                    currency_id: 2,
                    currency_code: "MXN".into(),
                    purchase_amount: 12000.into(),
                    description: "Product".into(),
                    status: PlanStatus::Active,
                },
                settings,
                installments: drafts
                    .into_iter()
                    .enumerate()
                    .map(|(n, fields)| InstallmentRecord {
                        id: 600 + n as i64,
                        fields,
                        billed_statement_id: None,
                    })
                    .collect(),
            })
        }
        async fn list_plans(&self, owner: i64, filter: PlanFilter) -> Result<PlanPage, CardError> {
            filter.validate()?;
            self.settings(owner, filter.account_id).await?;
            let plan = self.get_plan(owner, 51).await?.plan;
            let items = if filter.offset == 0
                && filter.currency_id.is_none_or(|id| id == 2)
                && filter.status != Some(PlanStatus::FullyBilled)
            {
                vec![plan]
            } else {
                vec![]
            };
            Ok(PlanPage {
                items,
                limit: filter.limit,
                offset: filter.offset,
                has_more: false,
            })
        }

        async fn settings(&self, owner: i64, account: i64) -> Result<CardSettings, CardError> {
            assert_eq!(owner, 42);
            if account != 7 {
                return Err(CardError::NotFound);
            }
            Ok(self.0.lock().unwrap().clone())
        }
        async fn update_settings(
            &self,
            owner: i64,
            account: i64,
            change: SettingsChange,
        ) -> Result<CardSettings, CardError> {
            let mut v = self.settings(owner, account).await?;
            if change.expected_version != v.version {
                return Err(CardError::VersionConflict);
            }
            if let NullablePatch::Set(limit) = change.credit_limit {
                v.credit_limit = limit;
            }
            v.validate(2)?;
            v.version += 1;
            *self.0.lock().unwrap() = v.clone();
            Ok(v)
        }
        async fn credit_preview(
            &self,
            owner: i64,
            input: CreditPreviewInput,
        ) -> Result<CreditPreview, CardError> {
            let v = self.settings(owner, input.account_id).await?;
            spendsense_app::transaction::validate_amount(&input.amount, 2)
                .map_err(|_| CardError::InvalidInput)?;
            let balance = bigdecimal::BigDecimal::from(-19500);
            let projected = &balance - &input.amount;
            Ok(CreditPreview {
                account_id: input.account_id,
                currency_id: input.currency_id,
                currency_code: "MXN".into(),
                credit_impact: credit_impact(v.credit_limit.as_ref(), &balance, &projected),
            })
        }
    }
    fn app() -> Router {
        let store = Arc::new(Store(Mutex::new(initial())));
        let state = Arc::new(AppState {
            readiness: Arc::new(Readiness::new(store.clone())),
            profiles: None,
            oidc: None,
            categories: None,
            reference_data: None,
            accounts: None,
            transactions: None,
            transfers: None,
            dashboard: None,
        });
        let cards: Arc<dyn CardStore> = store;
        let profile = AuthenticatedProfile {
            identity: Identity {
                issuer: "https://cards.test/".into(),
                subject: "owner".into(),
            },
            user: User {
                id: 42,
                email: "owner@cards.test".into(),
                username: Some("owner".into()),
                first_name: Some("Card".into()),
                last_name: Some("Owner".into()),
            },
        };
        crate::build_router(
            state,
            routes().layer(Extension(cards)).layer(Extension(profile)),
        )
    }
    async fn request(
        app: Router,
        method: &str,
        path: &str,
        body: &str,
    ) -> (StatusCode, serde_json::Value) {
        let response = app
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(path)
                    .header("content-type", "application/json")
                    .body(Body::from(body.to_owned()))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let request_id = response.headers()["x-request-id"]
            .to_str()
            .unwrap()
            .to_owned();
        let json: serde_json::Value =
            serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes())
                .unwrap();
        if !status.is_success() {
            assert_eq!(json["error"]["request_id"], request_id);
        }
        (status, json)
    }
    fn mock_payment(amount: bigdecimal::BigDecimal, moves: bool) -> PaymentResult {
        let remaining = bigdecimal::BigDecimal::from(3800) - &amount;
        PaymentResult {
            allocation: PaymentAllocation {
                id: 601,
                statement_id: 82,
                transfer_id: 91,
                amount: amount.clone(),
                created_at: chrono::Utc::now(),
            },
            statement_total: 3800.into(),
            allocated_payments: amount.clone(),
            remaining_payment: remaining.clone(),
            payment_status: if remaining == 0 {
                "paid"
            } else {
                "partially_paid"
            }
            .into(),
            credit_impact: credit_impact(
                Some(&20000.into()),
                &(-3800).into(),
                &if moves {
                    bigdecimal::BigDecimal::from(-3800) + amount
                } else {
                    (-3800).into()
                },
            ),
        }
    }
    async fn payment_request(
        app: Router,
        path: &str,
        body: &str,
        key: Option<&str>,
    ) -> (StatusCode, serde_json::Value) {
        let mut builder = Request::builder()
            .method("POST")
            .uri(path)
            .header("content-type", "application/json");
        if let Some(key) = key {
            builder = builder.header("Idempotency-Key", key);
        }
        let response = app
            .oneshot(builder.body(Body::from(body.to_owned())).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let request_id = response.headers()["x-request-id"]
            .to_str()
            .unwrap()
            .to_owned();
        let v: serde_json::Value =
            serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes())
                .unwrap();
        if !status.is_success() {
            assert_eq!(v["error"]["request_id"], request_id);
        }
        (status, v)
    }
    fn normalize_fixture(v: &mut serde_json::Value) {
        match v {
            serde_json::Value::Object(m) => {
                for (key, value) in m {
                    if key == "request_id" {
                        *value = serde_json::json!("fixture-request-id");
                    } else if ["calculated_at", "created_at", "updated_at", "closed_at"]
                        .contains(&key.as_str())
                        && !value.is_null()
                    {
                        *value = serde_json::json!("2026-11-15T12:00:00+00:00");
                    } else {
                        normalize_fixture(value);
                    }
                }
            }
            serde_json::Value::Array(a) => {
                for value in a {
                    normalize_fixture(value);
                }
            }
            _ => {}
        }
    }
    async fn frontend_contract_samples() -> serde_json::Value {
        let mut cases = vec![];
        for (name, method, path, body, key) in [
            (
                "payment_preview",
                "POST",
                "/v1/statements/82/payment-preview",
                r#"{"source_account_id":8,"amount":"2000","transfer_date":"2025-02-10T12:00:00Z"}"#,
                None,
            ),
            (
                "card_settings",
                "GET",
                "/v1/accounts/7/credit-card-settings",
                "",
                None,
            ),
            (
                "over_limit_regular_preview",
                "POST",
                "/v1/accounts/7/credit-impact-preview",
                r#"{"currency_id":2,"amount":"1000"}"#,
                None,
            ),
            (
                "twelve_installment_preview",
                "POST",
                "/v1/accounts/7/installment-preview",
                r#"{"currency_id":2,"amount":"12000","transaction_date":"2026-11-15T12:00:00-06:00","installment_count":12,"expected_settings_version":1}"#,
                None,
            ),
            ("saved_plan", "GET", "/v1/installment-plans/51", "", None),
            ("draft_statement", "GET", "/v1/statements/81", "", None),
            ("closed_statement", "GET", "/v1/statements/82", "", None),
            (
                "installment_bill_item",
                "GET",
                "/v1/statements/82/items?limit=1",
                "",
                None,
            ),
            (
                "partial_payment",
                "POST",
                "/v1/statements/82/payments",
                r#"{"source_account_id":8,"amount":"2000","transfer_date":"2025-02-10T12:00:00-06:00"}"#,
                Some("partial-payment"),
            ),
            (
                "full_payment",
                "POST",
                "/v1/statements/82/payments",
                r#"{"source_account_id":8,"amount":"3800","transfer_date":"2025-02-10T12:00:00-06:00"}"#,
                Some("full-payment"),
            ),
            (
                "existing_payment_allocation",
                "POST",
                "/v1/statements/82/payment-allocations",
                r#"{"transfer_id":91,"amount":"2000"}"#,
                Some("allocate-payment"),
            ),
            (
                "unallocated_excess",
                "GET",
                "/v1/accounts/7/unallocated-card-payments",
                "",
                None,
            ),
            (
                "card_summary",
                "GET",
                "/v1/accounts/7/credit-card-summary",
                "",
                None,
            ),
            (
                "due_month_forecast",
                "GET",
                "/v1/accounts/7/installment-forecast?from_month=2025-03&months=3",
                "",
                None,
            ),
            (
                "stale_statement_version",
                "POST",
                "/v1/statements/81/close",
                r#"{"expected_version":2}"#,
                None,
            ),
            (
                "invalid_forecast_window",
                "GET",
                "/v1/accounts/7/installment-forecast?months=25",
                "",
                None,
            ),
        ] {
            let (status, response) = if key.is_some() {
                payment_request(app(), path, body, key).await
            } else {
                request(app(), method, path, body).await
            };
            cases.push(serde_json::json!({"name":name,"verification":"routed_mock","method":method,"path":path,"request":if body.is_empty(){serde_json::Value::Null}else{serde_json::from_str::<serde_json::Value>(body).unwrap()},"idempotency_key":key,"status":status.as_u16(),"response":response}));
        }
        let app = app();
        request(
            app.clone(),
            "PATCH",
            "/v1/accounts/7/credit-card-settings",
            r#"{"expected_version":1,"credit_limit":null}"#,
        )
        .await;
        let (status, response) =
            request(app, "GET", "/v1/accounts/7/credit-card-summary", "").await;
        cases.push(serde_json::json!({"name":"no_limit_summary","verification":"routed_mock","method":"GET","path":"/v1/accounts/7/credit-card-summary","precondition":"credit_limit has been cleared","status":status.as_u16(),"response":response}));
        use spendsense_app::{
            account::{Account, AccountCurrency, AccountStatus},
            transaction::{Transaction, TransactionDraft, TransactionType},
        };
        let account = Account {
            id: 7,
            person_id: 1,
            name: "Travel".into(),
            alias: None,
            account_type_id: 10,
            account_type_name: "Credit Card".into(),
            category: "credit".into(),
            status: AccountStatus::Active,
            credit_card_settings: Some(initial()),
            currencies: vec![AccountCurrency {
                currency_id: 2,
                code: "MXN".into(),
                name: "Mexican Peso".into(),
                decimal_places: 2,
                status: "active".into(),
                is_primary: true,
                balance: 0.into(),
            }],
        };
        cases.push(serde_json::json!({"name":"zero_debt_card_create","verification":"serialized_dto","method":"POST","path":"/v1/accounts","idempotency_key":"new-card",
            "request":{"name":"Travel","account_type_id":10,"currencies":[{"currency_id":2,"is_primary":true}],"credit_card_settings":{"credit_limit":"20000","closing_day":20,"due_days_after_close":20,"billing_timezone":"America/Mexico_City"}},"status":201,
            "response":serde_json::to_value(DataEnvelope {data:crate::account::AccountResponse::from(account)}).unwrap()}));
        let fixed = CardSettings {
            due_rule: DueRule::DayOfMonth {
                day: 5,
                month_offset: 1,
            },
            ..initial()
        };
        cases.push(serde_json::json!({"name":"fixed_day_card_settings","verification":"serialized_dto","method":"GET","path":"/v1/accounts/7/credit-card-settings","request":null,"status":200,
            "response":serde_json::to_value(DataEnvelope { data: CardSettingsResponse::from(fixed) }).unwrap()}));
        let transaction = Transaction {
            id: 101,
            transfer_id: None,
            installment_plan: Some(PlanSummary {
                id: 51,
                installment_count: 12,
                first_billing_date: "2026-11-20".parse().unwrap(),
            }),
            credit_impact: Some(credit_impact(
                Some(&20000.into()),
                &0.into(),
                &(-12000).into(),
            )),
            warnings: vec![],
            fields: TransactionDraft {
                account_id: 7,
                currency_id: 2,
                kind: TransactionType::Expense,
                category_id: Some(1),
                adjustment_direction: None,
                amount: 12000.into(),
                transaction_date: "2026-11-15T18:00:00Z".parse().unwrap(),
                description: "Product".into(),
                notes: None,
            },
            is_opening_balance: false,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        };
        cases.push(serde_json::json!({"name":"full_price_financed_purchase","verification":"serialized_dto","method":"POST","path":"/v1/transactions","idempotency_key":"purchase",
            "request":{"account_id":7,"currency_id":2,"type":"expense","category_id":1,"amount":"12000","transaction_date":"2026-11-15T12:00:00-06:00","description":"Product","installment_plan":{"installment_count":12,"expected_settings_version":1}},"status":201,
            "response":serde_json::to_value(DataEnvelope {data:crate::transaction::TransactionResponse::from(transaction)}).unwrap()}));
        use axum::response::IntoResponse;
        for (name, e) in [
            (
                "planned_financial_edit_conflict",
                CardError::ImmutablePurchase,
            ),
            (
                "billed_financial_edit_conflict",
                CardError::BilledPurchaseImmutable,
            ),
        ] {
            let response = map_error(e, RequestId("fixture-request-id".into())).into_response();
            let status = response.status();
            let value: serde_json::Value =
                serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes())
                    .unwrap();
            cases.push(serde_json::json!({"name":name,"verification":"serialized_error","method":"PATCH","path":"/v1/transactions/101","request":{"amount":"13000"},"status":status.as_u16(),"response":value}));
        }
        let mut result = serde_json::json!({"schema_status":"verified_against_serialized_responses","notes":"Independent mock scenarios, not one connected account timeline. Discover actual currency/account/category IDs from reference endpoints. Timestamp/request IDs are normalized. Persistence/concurrency behavior is verified separately by PostgreSQL integration tests.","cases":cases});
        normalize_fixture(&mut result);
        result
    }
    #[tokio::test]
    async fn frontend_contract_fixtures_match_serialized_responses() {
        let saved: serde_json::Value = serde_json::from_str(include_str!(
            "../../../docs/fixtures/credit-card-contracts.json"
        ))
        .unwrap();
        let actual = frontend_contract_samples().await;
        assert_eq!(saved["schema_status"], actual["schema_status"]);
        assert_eq!(saved["notes"], actual["notes"]);
        assert_eq!(
            saved["cases"].as_array().unwrap().len(),
            actual["cases"].as_array().unwrap().len()
        );
        for (saved, actual) in saved["cases"]
            .as_array()
            .unwrap()
            .iter()
            .zip(actual["cases"].as_array().unwrap())
        {
            assert_eq!(saved, actual, "fixture {}", saved["name"]);
        }
        assert!(saved["cases"].as_array().unwrap().len() >= 20);
    }

    #[tokio::test]
    async fn summary_and_forecast_routes_keep_obligations_estimates_and_null_limits_distinct() {
        let app = app();
        let (status, v) =
            request(app.clone(), "GET", "/v1/accounts/7/credit-card-summary", "").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(v["data"]["total_debt"], "16300");
        assert_eq!(v["data"]["signed_balance"], "-16300");
        assert_eq!(v["data"]["next_payment"]["remaining_payment"], "300");
        assert_eq!(v["data"]["open_statement"]["statement_total"], "1300");
        assert!(v["data"]["open_statement"]["remaining_payment"].is_null());
        assert_eq!(v["data"]["unpaid_statement_total"], "4100");
        assert_eq!(v["data"]["available_credit"], "3700");
        assert_eq!(v["data"]["is_over_limit"], false);
        assert_eq!(
            v["data"]["capabilities"]["edit_billing_calendar"]["blocked_reason"],
            "billing_calendar_immutable"
        );
        assert_eq!(
            v["data"]["open_statement"]["capabilities"]["record_payment"]["allowed"],
            false
        );
        let (status, v) = request(
            app.clone(),
            "GET",
            "/v1/accounts/7/installment-forecast?from_month=2025-03&months=3",
            "",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(v["data"]["items"].as_array().unwrap().len(), 3);
        assert_eq!(v["data"]["items"][0]["scheduled_principal"], "0");
        assert_eq!(v["data"]["items"][1]["scheduled_principal"], "1300");
        assert_eq!(v["data"]["items"][1]["month"], "2025-04");
        assert_eq!(v["data"]["items"][1]["bills"][0]["due_date"], "2025-04-09");
        assert_eq!(v["data"]["has_more"], true);
        request(
            app.clone(),
            "PATCH",
            "/v1/accounts/7/credit-card-settings",
            r#"{"expected_version":1,"credit_limit":null}"#,
        )
        .await;
        let (_, v) = request(app.clone(), "GET", "/v1/accounts/7/credit-card-summary", "").await;
        for field in [
            "credit_limit",
            "available_credit",
            "over_limit_amount",
            "is_over_limit",
        ] {
            assert!(v["data"][field].is_null(), "{field}");
        }
        for query in [
            "from_month=2025-2",
            "from_month=2025-02-01",
            "from_month=2025-13",
            "from_month=0000-01",
            "from_month=9998-01",
            "months=0",
            "months=25",
            "months=-1",
            "currency_id=0",
            "offset=1",
        ] {
            assert_eq!(
                request(
                    app.clone(),
                    "GET",
                    &format!("/v1/accounts/7/installment-forecast?{query}"),
                    ""
                )
                .await
                .0,
                StatusCode::BAD_REQUEST,
                "{query}"
            );
        }
        for path in [
            "/v1/accounts/7/credit-card-summary?currency_id=0",
            "/v1/accounts/7/credit-card-summary?limit=1",
        ] {
            assert_eq!(
                request(app.clone(), "GET", path, "").await.0,
                StatusCode::BAD_REQUEST
            );
        }
        for path in [
            "/v1/accounts/99/credit-card-summary",
            "/v1/accounts/99/installment-forecast",
            "/v1/accounts/7/credit-card-summary?currency_id=1",
        ] {
            assert_eq!(
                request(app.clone(), "GET", path, "").await.0,
                StatusCode::NOT_FOUND
            );
        }
        let (_, spec) = request(app.clone(), "GET", "/openapi.json", "").await;
        for path in [
            "/v1/accounts/{accountId}/credit-card-summary",
            "/v1/accounts/{accountId}/installment-forecast",
        ] {
            let op = &spec["paths"][path]["get"];
            assert_eq!(op["security"], serde_json::json!([{"bearer_auth":[]}]));
            for status in ["200", "400", "401", "403", "404", "500"] {
                assert!(op["responses"][status].is_object());
            }
        }
    }

    #[tokio::test]
    async fn payment_preview_is_keyless_validated_and_documented() {
        let body =
            r#"{"source_account_id":8,"amount":"2000","transfer_date":"2025-02-10T12:00:00Z"}"#;
        let (status, value) =
            request(app(), "POST", "/v1/statements/82/payment-preview", body).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["data"]["source_balance_after"], "8000");
        assert_eq!(value["data"]["destination_balance_after"], "-1800");
        assert_eq!(value["data"]["remaining_payment_after"], "1800");
        for bad in [
            body.replace("2000", "-1"),
            body.replace("2000", "0"),
            body.replace("2000", "4000"),
            body.replace(":8,", ":0,"),
            body.replace("Z\"", "\""),
            body.replace("}", ",\"expected_version\":3}"),
        ] {
            let (status, _) =
                request(app(), "POST", "/v1/statements/82/payment-preview", &bad).await;
            assert!(status == StatusCode::BAD_REQUEST || status == StatusCode::CONFLICT);
        }
        assert_eq!(
            request(app(), "POST", "/v1/statements/81/payment-preview", body)
                .await
                .0,
            StatusCode::CONFLICT
        );
        assert_eq!(
            request(app(), "POST", "/v1/statements/999/payment-preview", body)
                .await
                .0,
            StatusCode::NOT_FOUND
        );
        let (_, spec) = request(app(), "GET", "/openapi.json", "").await;
        let op = &spec["paths"]["/v1/statements/{statementId}/payment-preview"]["post"];
        assert_eq!(op["security"], serde_json::json!([{"bearer_auth": []}]));
        assert_eq!(op["parameters"].as_array().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn payment_routes_validate_keys_and_preserve_exact_operation_results() {
        let app = app();
        let path = "/v1/statements/82/payments";
        let body = r#"{"source_account_id":8,"amount":"2000.00","transfer_date":"2025-02-10T12:00:00-06:00","description":" Payment "}"#;
        let (status, v) = payment_request(app.clone(), path, body, Some("payment")).await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(v["data"]["allocation"]["transfer_id"], 91);
        assert_eq!(v["data"]["allocation"]["amount"], "2000");
        assert_eq!(v["data"]["remaining_payment"], "1800");
        assert_eq!(v["data"]["payment_status"], "partially_paid");
        assert_eq!(v["data"]["credit_impact"]["projected_balance"], "-1800");
        let (status, v) = payment_request(
            app.clone(),
            "/v1/statements/82/payment-allocations",
            r#"{"transfer_id":91,"amount":"2000"}"#,
            Some("allocate"),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(v["data"]["credit_impact"]["projected_balance"], "-3800");
        let (status, v) = request(
            app.clone(),
            "GET",
            "/v1/accounts/7/unallocated-card-payments?limit=1",
            "",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(v["data"][0]["unallocated_amount"], "1200");
        assert_eq!(v["pagination"]["limit"], 1);
        let (status, v) = request(app.clone(), "GET", path, "").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(v["data"][0]["id"], 601);
        for key in [None, Some("bad key")] {
            assert_eq!(
                payment_request(app.clone(), path, body, key).await.0,
                StatusCode::BAD_REQUEST
            );
        }
        let (status, v) = payment_request(app.clone(), path, body, Some("changed")).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(v["error"]["code"], "idempotency_conflict");
        for body in [
            r#"{"source_account_id":0,"amount":"1","transfer_date":"2025-01-01T12:00:00Z"}"#,
            r#"{"source_account_id":8,"amount":"-1","transfer_date":"2025-01-01T12:00:00Z"}"#,
            r#"{"source_account_id":8,"amount":"1","transfer_date":"2025-01-01T12:00:00"}"#,
            r#"{"source_account_id":8,"amount":"1","transfer_date":"2025-01-01T12:00:00Z","force":true}"#,
        ] {
            assert_eq!(
                payment_request(app.clone(), path, body, Some("valid"))
                    .await
                    .0,
                StatusCode::BAD_REQUEST
            );
        }
        assert_eq!(
            payment_request(
                app.clone(),
                "/v1/statements/81/payments",
                body,
                Some("valid")
            )
            .await
            .0,
            StatusCode::CONFLICT
        );
        for path in [
            "/v1/statements/82/payments?limit=0",
            "/v1/accounts/7/unallocated-card-payments?offset=-1",
        ] {
            assert_eq!(
                request(app.clone(), "GET", path, "").await.0,
                StatusCode::BAD_REQUEST
            );
        }
        let (_, spec) = request(app.clone(), "GET", "/openapi.json", "").await;
        for path in [
            "/v1/statements/{statementId}/payments",
            "/v1/statements/{statementId}/payment-allocations",
        ] {
            let op = &spec["paths"][path]["post"];
            assert_eq!(op["parameters"][1]["name"], "Idempotency-Key");
            assert_eq!(op["security"], serde_json::json!([{"bearer_auth":[]}]));
            assert!(op["responses"]["409"].is_object());
        }
    }

    #[tokio::test]
    async fn statement_routes_preserve_draft_nulls_snapshots_versions_and_errors() {
        let app = app();
        let (status, v) = request(
            app.clone(),
            "GET",
            "/v1/accounts/7/statements?status=draft&limit=1",
            "",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(v["pagination"]["limit"], 1);
        assert_eq!(v["data"][0]["statement_total"], "3800");
        assert!(v["data"][0]["remaining_payment"].is_null());
        assert!(v["data"][0]["payment_status"].is_null());
        assert_eq!(v["data"][0]["closing_date"], "2025-02-20");
        for (sid, item_id) in [(81, serde_json::Value::Null), (82, serde_json::json!(901))] {
            let (status, v) = request(
                app.clone(),
                "GET",
                &format!("/v1/statements/{sid}/items?limit=1"),
                "",
            )
            .await;
            assert_eq!(status, StatusCode::OK);
            assert_eq!(v["statement_version"], 3);
            assert_eq!(v["data"][0]["id"], item_id);
            assert_eq!(v["data"][0]["billed_amount"], "1000");
            assert_eq!(v["data"][0]["purchase_amount"], "12000");
            assert_eq!(v["data"][0]["purchase_transaction_id"], 101);
        }
        let (status, v) = request(app.clone(), "GET", "/v1/statements/82", "").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(v["data"]["remaining_payment"], "3800");
        assert_eq!(v["data"]["status"], "closed");
        let (status, v) = request(
            app.clone(),
            "POST",
            "/v1/statements/81/close",
            r#"{"expected_version":2}"#,
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(v["error"]["code"], "statement_version_conflict");
        assert_eq!(
            request(
                app.clone(),
                "POST",
                "/v1/statements/81/close",
                r#"{"expected_version":3}"#
            )
            .await
            .0,
            StatusCode::OK
        );
        assert_eq!(
            request(
                app.clone(),
                "POST",
                "/v1/statements/82/close",
                r#"{"expected_version":1}"#
            )
            .await
            .0,
            StatusCode::OK
        );
        for path in [
            "/v1/accounts/7/statements?status=paid",
            "/v1/accounts/7/statements?limit=101",
            "/v1/accounts/7/statements?currency_id=0",
            "/v1/accounts/7/statements?unknown=1",
            "/v1/statements/81/items?limit=0",
            "/v1/statements/81/items?offset=-1",
            "/v1/statements/81/items?status=draft",
            "/v1/statements/invalid",
        ] {
            assert_eq!(
                request(app.clone(), "GET", path, "").await.0,
                StatusCode::BAD_REQUEST,
                "{path}"
            );
        }
        for body in [
            r#"{"expected_version":0}"#,
            r#"{}"#,
            r#"{"expected_version":3,"force":true}"#,
        ] {
            assert_eq!(
                request(app.clone(), "POST", "/v1/statements/81/close", body)
                    .await
                    .0,
                StatusCode::BAD_REQUEST
            );
        }
        for path in [
            "/v1/accounts/99/statements",
            "/v1/statements/99",
            "/v1/statements/99/items",
        ] {
            assert_eq!(
                request(app.clone(), "GET", path, "").await.0,
                StatusCode::NOT_FOUND
            );
        }
        let (status, spec) = request(app.clone(), "GET", "/openapi.json", "").await;
        assert_eq!(status, StatusCode::OK);
        for (path, method) in [
            ("/v1/accounts/{accountId}/statements", "get"),
            ("/v1/statements/{statementId}", "get"),
            ("/v1/statements/{statementId}/items", "get"),
            ("/v1/statements/{statementId}/close", "post"),
        ] {
            let op = &spec["paths"][path][method];
            assert_eq!(op["security"], serde_json::json!([{"bearer_auth":[]}]));
            for code in ["200", "400", "401", "403", "404", "500"] {
                assert!(op["responses"][code].is_object(), "{path}: {code}");
            }
        }
        assert!(
            spec["paths"]["/v1/statements/{statementId}/close"]["post"]["responses"]["409"]
                .is_object()
        );
    }

    #[tokio::test]
    async fn schedule_preview_returns_three_cycles_and_names_the_invalid_field() {
        let path = "/v1/billing-schedule-preview";
        let body =
            |date: &str, rule: &str| format!("{{\"closing_date\":\"{date}\",\"due_rule\":{rule}}}");
        let days = r#"{"type":"days_after_close","days":20}"#;
        let (status, v) = request(app(), "POST", path, &body("2027-01-31", days)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            v["data"],
            serde_json::json!({
                "closing_day": 31,
                "due_rule": {"type": "days_after_close", "days": 20},
                "cycles": [
                    {"closing_date": "2027-01-31", "due_date": "2027-02-20"},
                    {"closing_date": "2027-02-28", "due_date": "2027-03-20"},
                    {"closing_date": "2027-03-31", "due_date": "2027-04-20"},
                ],
            })
        );
        let same_month = r#"{"type":"day_of_month","day":25,"month_offset":0}"#;
        let (status, v) = request(app(), "POST", path, &body("2026-11-20", same_month)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(v["data"]["cycles"][2]["due_date"], "2027-01-25");
        for (date, rule, field) in [
            ("2027-02-29", days, "closing_date"),
            ("2027-2-1", days, "closing_date"),
            ("2027-02-01T00:00:00Z", days, "closing_date"),
            ("+12027-02-01", days, "closing_date"),
            ("9999-12-31", days, "closing_date"),
            (
                "2027-01-20",
                r#"{"type":"days_after_close","days":91}"#,
                "due_rule",
            ),
            ("2027-01-25", same_month, "due_rule"),
        ] {
            let (status, v) = request(app(), "POST", path, &body(date, rule)).await;
            assert_eq!(status, StatusCode::BAD_REQUEST, "{date} {rule}");
            assert_eq!(v["error"]["code"], "validation_error");
            assert_eq!(v["error"]["fields"][0]["field"], field, "{date} {rule}");
            if field == "due_rule" {
                assert_eq!(v["error"]["fields"][0]["message"], DueRule::REQUIREMENT);
            }
        }
        let (status, v) = request(
            app(),
            "POST",
            path,
            &body("2027-01-20", r#"{"type":"weekly"}"#),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(v["error"]["code"], "invalid_json");
    }

    #[tokio::test]
    async fn installment_preview_and_plan_reads_preserve_amounts_dates_and_pagination() {
        let app = app();
        let body = r#"{"currency_id":2,"amount":"12000.00","transaction_date":"2026-11-15T12:00:00-06:00","installment_count":12,"expected_settings_version":1}"#;
        let (status, v) = request(
            app.clone(),
            "POST",
            "/v1/accounts/7/installment-preview",
            body,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(v["data"]["purchase_amount"], "12000");
        assert_eq!(v["data"]["installments"].as_array().unwrap().len(), 12);
        assert_eq!(v["data"]["installments"][0]["principal_amount"], "1000");
        assert!(v["data"]["installments"][0]["id"].is_null());
        assert_eq!(v["data"]["installments"][0]["due_date"], "2026-12-10");
        assert_eq!(
            v["data"]["credit_impact"]["projected_over_limit_amount"],
            "11500"
        );
        assert_eq!(v["data"]["warnings"][0]["blocking"], false);
        let (status, v) = request(app.clone(), "GET", "/v1/installment-plans/51", "").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(v["data"]["purchase_transaction_id"], 101);
        assert_eq!(v["data"]["purchase_amount"], "12000");
        assert_eq!(v["data"]["installments"][0]["id"], 600);
        let (status, v) = request(
            app.clone(),
            "GET",
            "/v1/accounts/7/installment-plans?limit=1",
            "",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(v["data"].as_array().unwrap().len(), 1);
        assert_eq!(v["pagination"]["limit"], 1);
        assert_eq!(v["pagination"]["has_more"], false);
        let (status, v) = request(
            app.clone(),
            "GET",
            "/v1/accounts/7/installment-plans?offset=1",
            "",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(v["data"], serde_json::json!([]));
        for query in [
            "limit=0",
            "limit=101",
            "offset=-1",
            "status=paid",
            "currency_id=0",
            "unknown=1",
        ] {
            assert_eq!(
                request(
                    app.clone(),
                    "GET",
                    &format!("/v1/accounts/7/installment-plans?{query}"),
                    ""
                )
                .await
                .0,
                StatusCode::BAD_REQUEST
            );
        }
        assert_eq!(
            request(app.clone(), "GET", "/v1/installment-plans/99", "")
                .await
                .0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            request(
                app.clone(),
                "POST",
                "/v1/accounts/7/installment-preview",
                &body.replace(":12,", ":121,")
            )
            .await
            .0,
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            request(
                app,
                "POST",
                "/v1/accounts/7/installment-preview",
                &body.replace(
                    "\"expected_settings_version\":1",
                    "\"expected_settings_version\":2"
                )
            )
            .await
            .0,
            StatusCode::CONFLICT
        );
    }
    #[tokio::test]
    async fn card_routes_read_clear_and_warn_without_blocking() {
        let app = app();
        let (status, v) = request(
            app.clone(),
            "GET",
            "/v1/accounts/7/credit-card-settings",
            "",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(v["data"]["credit_limit"], "20000");
        let (status, v) = request(
            app.clone(),
            "POST",
            "/v1/accounts/7/credit-impact-preview",
            r#"{"currency_id":2,"amount":"1000.00"}"#,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            v["data"]["credit_impact"]["projected_over_limit_amount"],
            "500"
        );
        assert_eq!(v["data"]["warnings"][0]["code"], "credit_limit_exceeded");
        assert_eq!(v["data"]["warnings"][0]["blocking"], false);
        let (status, v) = request(
            app.clone(),
            "PATCH",
            "/v1/accounts/7/credit-card-settings",
            r#"{"expected_version":1,"credit_limit":null}"#,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(v["data"]["credit_limit"].is_null());
        let (status, v) = request(
            app,
            "POST",
            "/v1/accounts/7/credit-impact-preview",
            r#"{"currency_id":2,"amount":"1000"}"#,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(v["data"]["warnings"], serde_json::json!([]));
        assert!(v["data"]["credit_impact"]["projected_available_credit"].is_null());
    }
    #[tokio::test]
    async fn card_routes_reject_invalid_inputs_and_preserve_error_envelopes() {
        let app = app();
        for (method, path, body, expected) in [
            (
                "PATCH",
                "/v1/accounts/7/credit-card-settings",
                r#"{"expected_version":1}"#,
                400,
            ),
            (
                "PATCH",
                "/v1/accounts/7/credit-card-settings",
                r#"{"expected_version":1,"credit_limit":"-1"}"#,
                400,
            ),
            (
                "PATCH",
                "/v1/accounts/7/credit-card-settings",
                r#"{"expected_version":1,"credit_limit":100}"#,
                400,
            ),
            (
                "PATCH",
                "/v1/accounts/7/credit-card-settings",
                r#"{"expected_version":1,"closing_day":21}"#,
                400,
            ),
            (
                "PATCH",
                "/v1/accounts/7/credit-card-settings",
                r#"{"expected_version":2,"credit_limit":null}"#,
                409,
            ),
            (
                "POST",
                "/v1/accounts/7/credit-impact-preview",
                r#"{"currency_id":2,"amount":"1.001"}"#,
                400,
            ),
            (
                "POST",
                "/v1/accounts/7/credit-impact-preview",
                r#"{"currency_id":2,"amount":"0"}"#,
                400,
            ),
            ("GET", "/v1/accounts/99/credit-card-settings", "", 404),
            ("GET", "/v1/accounts/0/credit-card-settings", "", 400),
        ] {
            let (status, v) = request(app.clone(), method, path, body).await;
            assert_eq!(status.as_u16(), expected, "{path} {body}");
            assert!(v["error"]["code"].is_string());
        }
    }
}
#[utoipa::path(patch,path="/v1/accounts/{accountId}/credit-card-settings",tag="Credit cards",security(("bearer_auth"=[])),
    params(("accountId"=i64,Path,description="Owned credit card account ID")),request_body=SettingsPatch,
    description="Change or clear credit_limit using expected_version. Null clears; omission is invalid. Limit reductions below debt are allowed. Calendar changes are unsupported. No-op preserves version.",
    responses((status=200,description="Updated settings",body=DataEnvelope<CardSettingsResponse>),
    (status=400,description="invalid_json or validation_error",body=crate::error::ErrorEnvelope),(status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=404,description="not_found",body=crate::error::ErrorEnvelope),
    (status=409,description="settings_version_conflict or card_lifecycle_conflict",body=crate::error::ErrorEnvelope),
    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn update_settings(
    Extension(cards): Extension<Arc<dyn CardStore>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
    ValidatedJson(input): ValidatedJson<SettingsPatch>,
) -> Result<Json<DataEnvelope<CardSettingsResponse>>, ApiError> {
    let account = path_id(&raw, id.clone())?;
    let change = input.change().map_err(|e| map_error(e, id.clone()))?;
    let result = cards
        .update_settings(profile.user.id, account, change)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope {
        data: result.into(),
    }))
}
#[utoipa::path(post,path="/v1/accounts/{accountId}/credit-impact-preview",tag="Credit cards",security(("bearer_auth"=[])),
    params(("accountId"=i64,Path,description="Owned credit card account ID")),request_body=PreviewInput,
    description="Read-only preview of a full expense against recorded credit. Optional transaction_id replaces an existing eligible expense amount. No credit is reserved. Over-limit warnings are successful, nonblocking responses.",
    responses((status=200,description="Preview with nonblocking warnings",body=DataEnvelope<PreviewResponse>),
    (status=400,description="invalid_json or validation_error",body=crate::error::ErrorEnvelope),(status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=404,description="not_found",body=crate::error::ErrorEnvelope),
    (status=409,description="card_lifecycle_conflict",body=crate::error::ErrorEnvelope),
    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn credit_preview(
    Extension(cards): Extension<Arc<dyn CardStore>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
    ValidatedJson(input): ValidatedJson<PreviewInput>,
) -> Result<Json<DataEnvelope<PreviewResponse>>, ApiError> {
    let account = path_id(&raw, id.clone())?;
    let input = input.input(account).map_err(|e| map_error(e, id.clone()))?;
    let result = cards
        .credit_preview(profile.user.id, input)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope {
        data: result.into(),
    }))
}

#[cfg(test)]
#[test]
fn due_rule_input_accepts_one_representation_and_rejects_invalid_variants() {
    let input = |extra: &str| {
        format!("{{\"closing_day\":20,\"billing_timezone\":\"America/Mexico_City\",{extra}}}")
    };
    for extra in [
        r#""due_days_after_close":15"#,
        r#""due_rule":{"type":"days_after_close","days":15}"#,
        r#""due_rule":{"type":"day_of_month","day":5,"month_offset":1}"#,
    ] {
        let v: CardSettingsInput = serde_json::from_str(&input(extra)).unwrap();
        assert!(v.settings().is_ok());
    }
    for extra in [
        r#""due_rule":{"type":"days_after_close","days":0}"#,
        r#""due_rule":{"type":"day_of_month","day":20,"month_offset":0}"#,
        r#""due_days_after_close":15,"due_rule":{"type":"days_after_close","days":15}"#,
    ] {
        let v: CardSettingsInput = serde_json::from_str(&input(extra)).unwrap();
        assert!(v.settings().is_err());
    }
    for extra in [
        r#""due_rule":null"#,
        r#""due_days_after_close":null"#,
        r#""due_rule":{"type":"day_of_month","day":5,"month_offset":1,"days":15}"#,
    ] {
        assert!(serde_json::from_str::<CardSettingsInput>(&input(extra)).is_err());
    }
    assert!(
        serde_json::from_str::<CardSettingsInput>(r#"{"closing_day":20,"billing_timezone":"UTC"}"#)
            .unwrap()
            .settings()
            .is_err()
    );
}
