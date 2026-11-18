//! Exact card schedule and credit calculations, independent of HTTP and storage.
use bigdecimal::{BigDecimal, Zero};
use chrono::{Datelike, Days, Months, NaiveDate};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CardError {
    InvalidInput,
    NotFound,
    VersionConflict,
    ClosedPeriod,
    ImmutablePurchase,
    AllocationConflict,
    IdempotencyConflict,
    LifecycleConflict,
    Storage,
    StatementVersionConflict,
    StatementNotReady,
    BilledPurchaseImmutable,
    OutstandingObligations,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DueRule {
    DaysAfterClose { days: u16 },
    DayOfMonth { day: u8, month_offset: u8 },
}

impl DueRule {
    pub fn validate(&self, closing_day: u8) -> Result<(), CardError> {
        let valid = (1..=31).contains(&closing_day)
            && match *self {
                Self::DaysAfterClose { days } => (1..=90).contains(&days),
                Self::DayOfMonth { day, month_offset } => {
                    (1..=31).contains(&day)
                        && (month_offset == 1
                            || (month_offset == 0 && closing_day <= 27 && day > closing_day))
                }
            };
        if valid {
            Ok(())
        } else {
            Err(CardError::InvalidInput)
        }
    }

    pub fn due_date(&self, close: NaiveDate) -> Result<NaiveDate, CardError> {
        self.validate(close.day() as u8)?;
        let due = match *self {
            Self::DaysAfterClose { days } => close.checked_add_days(Days::new(u64::from(days))),
            Self::DayOfMonth { day, month_offset } => close
                .with_day(1)
                .and_then(|m| m.checked_add_months(Months::new(u32::from(month_offset))))
                .and_then(|m| closing_in_month(m, day).ok()),
        }
        .ok_or(CardError::InvalidInput)?;
        if due <= close {
            return Err(CardError::InvalidInput);
        }
        Ok(due)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardSettings {
    pub credit_limit: Option<BigDecimal>,
    pub closing_day: u8,
    pub due_rule: DueRule,
    pub billing_timezone: String,
    pub version: i64,
}

impl CardSettings {
    pub fn validate(&self, places: i16) -> Result<(), CardError> {
        self.due_rule.validate(self.closing_day)?;
        if !(0..=4).contains(&places)
            || self.version <= 0
            || self.billing_timezone.is_empty()
            || self.billing_timezone.len() > 100
            || !self
                .billing_timezone
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"/_+-".contains(&b))
        {
            return Err(CardError::InvalidInput);
        }
        if let Some(limit) = &self.credit_limit {
            crate::transaction::validate_amount(limit, places)
                .map_err(|_| CardError::InvalidInput)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreditImpact {
    pub credit_limit: Option<BigDecimal>,
    pub current_balance: BigDecimal,
    pub projected_balance: BigDecimal,
    pub available_credit: Option<BigDecimal>,
    pub projected_available_credit: Option<BigDecimal>,
    pub projected_over_limit_amount: Option<BigDecimal>,
}

impl CreditImpact {
    pub fn warns(&self) -> bool {
        self.projected_over_limit_amount
            .as_ref()
            .is_some_and(|v| v > &BigDecimal::zero())
    }
}

pub fn credit_impact(
    limit: Option<&BigDecimal>,
    current: &BigDecimal,
    projected: &BigDecimal,
) -> CreditImpact {
    let available = |balance: &BigDecimal| limit.map(|v| (v + balance).max(BigDecimal::zero()));
    CreditImpact {
        credit_limit: limit.cloned(),
        current_balance: current.clone(),
        projected_balance: projected.clone(),
        available_credit: available(current),
        projected_available_credit: available(projected),
        projected_over_limit_amount: limit.map(|v| (-projected - v).max(BigDecimal::zero())),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanInput {
    pub installment_count: u16,
    pub first_billing_date: Option<NaiveDate>,
    pub expected_settings_version: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallmentDraft {
    pub installment_number: u16,
    pub principal_amount: BigDecimal,
    pub scheduled_billing_date: NaiveDate,
}

pub fn split_principal(
    total: &BigDecimal,
    count: u16,
    places: i16,
) -> Result<Vec<BigDecimal>, CardError> {
    if !(2..=120).contains(&count) || !(0..=4).contains(&places) {
        return Err(CardError::InvalidInput);
    }
    crate::transaction::validate_amount(total, places).map_err(|_| CardError::InvalidInput)?;
    let unit = BigDecimal::new(1.into(), i64::from(places));
    let base = (total / BigDecimal::from(count)).with_scale(i64::from(places));
    if base < unit {
        return Err(CardError::InvalidInput);
    }
    let mut remainder = total - &base * BigDecimal::from(count);
    let mut values = vec![base; usize::from(count)];
    for value in &mut values {
        if remainder >= unit {
            *value += &unit;
            remainder -= &unit;
        }
    }
    if !remainder.is_zero() {
        return Err(CardError::InvalidInput);
    }
    Ok(values)
}

pub fn monthly_date(anchor: NaiveDate, offset: u32) -> Result<NaiveDate, CardError> {
    anchor
        .checked_add_months(Months::new(offset))
        .ok_or(CardError::InvalidInput)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BillingPeriod {
    pub period_start: NaiveDate,
    pub period_end_exclusive: NaiveDate,
    pub closing_date: NaiveDate,
    pub due_date: NaiveDate,
}

fn closing_in_month(month: NaiveDate, day: u8) -> Result<NaiveDate, CardError> {
    (1..=u32::from(day))
        .rev()
        .find_map(|d| NaiveDate::from_ymd_opt(month.year(), month.month(), d))
        .ok_or(CardError::InvalidInput)
}

impl BillingPeriod {
    /// The adapter supplies the date in the validated card timezone.
    pub fn containing(
        local_date: NaiveDate,
        closing_day: u8,
        due_rule: &DueRule,
    ) -> Result<Self, CardError> {
        due_rule.validate(closing_day)?;
        let mut month = local_date.with_day(1).ok_or(CardError::InvalidInput)?;
        let mut closing_date = closing_in_month(month, closing_day)?;
        if local_date > closing_date {
            month = monthly_date(month, 1)?;
            closing_date = closing_in_month(month, closing_day)?;
        }
        let previous_month = month
            .checked_sub_months(Months::new(1))
            .ok_or(CardError::InvalidInput)?;
        let previous_close = closing_in_month(previous_month, closing_day)?;
        Ok(Self {
            period_start: previous_close
                .checked_add_days(Days::new(1))
                .ok_or(CardError::InvalidInput)?,
            period_end_exclusive: closing_date
                .checked_add_days(Days::new(1))
                .ok_or(CardError::InvalidInput)?,
            closing_date,
            due_date: due_rule.due_date(closing_date)?,
        })
    }

    pub fn contains(&self, date: NaiveDate) -> bool {
        self.period_start <= date && date < self.period_end_exclusive
    }

    pub fn is_overdue(&self, local_today: NaiveDate, remaining: &BigDecimal) -> bool {
        local_today > self.due_date && remaining > &BigDecimal::zero()
    }
}

pub fn build_schedule(
    total: &BigDecimal,
    places: i16,
    input: &PlanInput,
    settings: &CardSettings,
    purchase_local_date: NaiveDate,
    open_period: &BillingPeriod,
) -> Result<Vec<InstallmentDraft>, CardError> {
    settings.validate(places)?;
    if input.expected_settings_version != settings.version {
        return Err(CardError::VersionConflict);
    }
    if !open_period.contains(purchase_local_date) {
        return Err(CardError::ClosedPeriod);
    }
    let first = input.first_billing_date.unwrap_or(open_period.closing_date);
    if first < purchase_local_date || first < open_period.period_start {
        return Err(CardError::InvalidInput);
    }
    let first_period = BillingPeriod::containing(first, settings.closing_day, &settings.due_rule)?;
    let first_month = first_period
        .closing_date
        .with_day(1)
        .ok_or(CardError::InvalidInput)?;
    let amounts = split_principal(total, input.installment_count, places)?;
    amounts
        .into_iter()
        .enumerate()
        .map(|(index, principal_amount)| {
            let scheduled_billing_date = monthly_date(first, index as u32)?;
            let actual = BillingPeriod::containing(
                scheduled_billing_date,
                settings.closing_day,
                &settings.due_rule,
            )?;
            let expected_close = closing_in_month(
                monthly_date(first_month, index as u32)?,
                settings.closing_day,
            )?;
            if actual.closing_date != expected_close {
                return Err(CardError::InvalidInput);
            }
            Ok(InstallmentDraft {
                installment_number: index as u16 + 1,
                principal_amount,
                scheduled_billing_date,
            })
        })
        .collect()
}

#[derive(Clone, Debug)]
pub struct SettingsChange {
    pub expected_version: i64,
    pub credit_limit: crate::transaction::NullablePatch<BigDecimal>,
}

#[derive(Clone, Debug)]
pub struct CreditPreviewInput {
    pub account_id: i64,
    pub currency_id: i64,
    pub amount: BigDecimal,
    pub transaction_id: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreditPreview {
    pub account_id: i64,
    pub currency_id: i64,
    pub currency_code: String,
    pub credit_impact: CreditImpact,
}

#[async_trait::async_trait]
pub trait CardStore: Send + Sync {
    async fn summary(&self, _owner: i64, _input: SummaryInput) -> Result<CardSummary, CardError> {
        Err(CardError::Storage)
    }
    async fn forecast(
        &self,
        _owner: i64,
        _input: ForecastInput,
    ) -> Result<InstallmentForecast, CardError> {
        Err(CardError::Storage)
    }
    async fn payment_preview(
        &self,
        _owner: i64,
        _input: PaymentPreviewInput,
    ) -> Result<PaymentPreview, CardError> {
        Err(CardError::Storage)
    }
    async fn pay_statement(
        &self,
        _owner: i64,
        _key: &str,
        _input: PayStatement,
    ) -> Result<PaymentResult, CardError> {
        Err(CardError::Storage)
    }
    async fn allocate_payment(
        &self,
        _owner: i64,
        _key: &str,
        _input: AllocatePayment,
    ) -> Result<PaymentResult, CardError> {
        Err(CardError::Storage)
    }
    async fn payments(
        &self,
        _owner: i64,
        _statement: i64,
        _limit: i64,
        _offset: i64,
    ) -> Result<PaymentPage, CardError> {
        Err(CardError::Storage)
    }
    async fn unallocated_payments(
        &self,
        _owner: i64,
        _account: i64,
        _limit: i64,
        _offset: i64,
    ) -> Result<UnallocatedPaymentPage, CardError> {
        Err(CardError::Storage)
    }

    async fn statements(
        &self,
        _owner: i64,
        _filter: StatementFilter,
    ) -> Result<StatementPage, CardError> {
        Err(CardError::Storage)
    }
    async fn statement(&self, _owner: i64, _id: i64) -> Result<Statement, CardError> {
        Err(CardError::Storage)
    }
    async fn statement_items(
        &self,
        _owner: i64,
        _id: i64,
        _limit: i64,
        _offset: i64,
    ) -> Result<StatementItemPage, CardError> {
        Err(CardError::Storage)
    }
    async fn close_statement(
        &self,
        _owner: i64,
        _id: i64,
        _expected_version: i64,
    ) -> Result<Statement, CardError> {
        Err(CardError::Storage)
    }

    async fn installment_preview(
        &self,
        _owner: i64,
        _input: InstallmentPreviewInput,
    ) -> Result<InstallmentPreview, CardError> {
        Err(CardError::Storage)
    }
    async fn get_plan(&self, _owner: i64, _id: i64) -> Result<PlanDetails, CardError> {
        Err(CardError::Storage)
    }
    async fn list_plans(&self, _owner: i64, _filter: PlanFilter) -> Result<PlanPage, CardError> {
        Err(CardError::Storage)
    }

    async fn settings(&self, owner: i64, account: i64) -> Result<CardSettings, CardError>;
    async fn update_settings(
        &self,
        owner: i64,
        account: i64,
        change: SettingsChange,
    ) -> Result<CardSettings, CardError>;
    async fn credit_preview(
        &self,
        owner: i64,
        input: CreditPreviewInput,
    ) -> Result<CreditPreview, CardError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanSummary {
    pub id: i64,
    pub installment_count: u16,
    pub first_billing_date: NaiveDate,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CardWarning {
    CreditLimitExceeded,
}
impl CardWarning {
    pub fn as_str(&self) -> &'static str {
        "credit_limit_exceeded"
    }
}

#[derive(Clone, Debug)]
pub struct InstallmentPreviewInput {
    pub account_id: i64,
    pub currency_id: i64,
    pub amount: BigDecimal,
    pub transaction_date: chrono::DateTime<chrono::Utc>,
    pub plan: PlanInput,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallmentPreview {
    pub account_id: i64,
    pub currency_id: i64,
    pub currency_code: String,
    pub purchase_amount: BigDecimal,
    pub settings: CardSettings,
    pub installments: Vec<InstallmentDraft>,
    pub credit_impact: CreditImpact,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanStatus {
    Active,
    FullyBilled,
}
impl PlanStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::FullyBilled => "fully_billed",
        }
    }
    pub fn parse(v: &str) -> Result<Self, CardError> {
        match v {
            "active" => Ok(Self::Active),
            "fully_billed" => Ok(Self::FullyBilled),
            _ => Err(CardError::InvalidInput),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanListItem {
    pub summary: PlanSummary,
    pub purchase_transaction_id: i64,
    pub account_id: i64,
    pub currency_id: i64,
    pub currency_code: String,
    pub purchase_amount: BigDecimal,
    pub description: String,
    pub status: PlanStatus,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallmentRecord {
    pub id: i64,
    pub fields: InstallmentDraft,
    pub billed_statement_id: Option<i64>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanDetails {
    pub plan: PlanListItem,
    pub settings: CardSettings,
    pub installments: Vec<InstallmentRecord>,
}
#[derive(Clone, Debug)]
pub struct PlanFilter {
    pub account_id: i64,
    pub currency_id: Option<i64>,
    pub status: Option<PlanStatus>,
    pub limit: i64,
    pub offset: i64,
}
impl PlanFilter {
    pub fn validate(&self) -> Result<(), CardError> {
        if self.account_id <= 0
            || self.currency_id.is_some_and(|id| id <= 0)
            || !(1..=100).contains(&self.limit)
            || self.offset < 0
        {
            return Err(CardError::InvalidInput);
        }
        Ok(())
    }
}
#[derive(Clone, Debug)]
pub struct PlanPage {
    pub items: Vec<PlanListItem>,
    pub limit: i64,
    pub offset: i64,
    pub has_more: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatementStatus {
    Draft,
    Closed,
}
impl StatementStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Closed => "closed",
        }
    }
    pub fn parse(value: &str) -> Result<Self, CardError> {
        match value {
            "draft" => Ok(Self::Draft),
            "closed" => Ok(Self::Closed),
            _ => Err(CardError::InvalidInput),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Statement {
    pub id: i64,
    pub account_id: i64,
    pub currency_id: i64,
    pub currency_code: String,
    pub period: BillingPeriod,
    pub billing_timezone: String,
    pub status: StatementStatus,
    pub version: i64,
    pub closed_at: Option<chrono::DateTime<chrono::Utc>>,
    pub statement_total: BigDecimal,
    pub allocated_payments: BigDecimal,
    pub remaining_payment: Option<BigDecimal>,
    pub payment_status: Option<String>,
    pub is_overdue: bool,
    pub item_count: i64,
    pub can_close: bool,
    pub capabilities: StatementCapabilities,
    pub calculated_at: chrono::DateTime<chrono::Utc>,
}
#[derive(Clone, Debug)]
pub struct StatementFilter {
    pub account_id: i64,
    pub currency_id: Option<i64>,
    pub status: Option<StatementStatus>,
    pub limit: i64,
    pub offset: i64,
}
impl StatementFilter {
    pub fn validate(&self) -> Result<(), CardError> {
        if self.account_id <= 0
            || self.currency_id.is_some_and(|id| id <= 0)
            || !(1..=100).contains(&self.limit)
            || self.offset < 0
        {
            return Err(CardError::InvalidInput);
        }
        Ok(())
    }
}
#[derive(Clone, Debug)]
pub struct StatementPage {
    pub items: Vec<Statement>,
    pub limit: i64,
    pub offset: i64,
    pub has_more: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatementItem {
    pub id: Option<i64>,
    pub statement_id: i64,
    pub purchase_transaction_id: i64,
    pub installment_id: Option<i64>,
    pub installment_plan_id: Option<i64>,
    pub billed_amount: BigDecimal,
    pub purchase_amount: BigDecimal,
    pub description: String,
    pub installment_number: Option<u16>,
    pub installment_count: Option<u16>,
    pub scheduled_billing_date: Option<NaiveDate>,
}
#[derive(Clone, Debug)]
pub struct StatementItemPage {
    pub statement_id: i64,
    pub statement_version: i64,
    pub items: Vec<StatementItem>,
    pub limit: i64,
    pub offset: i64,
    pub has_more: bool,
}

#[derive(Clone, Debug)]
pub struct PaymentPreviewInput {
    pub statement_id: i64,
    pub source_account_id: i64,
    pub amount: BigDecimal,
    pub transfer_date: chrono::DateTime<chrono::Utc>,
}
#[derive(Clone, Debug)]
pub struct PaymentPreview {
    pub source_account_id: i64,
    pub destination_account_id: i64,
    pub currency_id: i64,
    pub currency_code: String,
    pub decimal_places: i16,
    pub source_balance_after: BigDecimal,
    pub destination_balance_after: BigDecimal,
    pub allocation_amount: BigDecimal,
    pub remaining_payment_after: BigDecimal,
    pub statement_version: i64,
    pub calculated_at: chrono::DateTime<chrono::Utc>,
}
#[derive(Clone, Debug)]
pub struct PayStatement {
    pub statement_id: i64,
    pub source_account_id: i64,
    pub amount: BigDecimal,
    pub transfer_date: chrono::DateTime<chrono::Utc>,
    pub description: Option<String>,
    pub notes: Option<String>,
}
#[derive(Clone, Debug)]
pub struct AllocatePayment {
    pub statement_id: i64,
    pub transfer_id: i64,
    pub amount: BigDecimal,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaymentAllocation {
    pub id: i64,
    pub statement_id: i64,
    pub transfer_id: i64,
    pub amount: BigDecimal,
    pub created_at: chrono::DateTime<chrono::Utc>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaymentResult {
    pub allocation: PaymentAllocation,
    pub statement_total: BigDecimal,
    pub allocated_payments: BigDecimal,
    pub remaining_payment: BigDecimal,
    pub payment_status: String,
    pub credit_impact: CreditImpact,
}
#[derive(Clone, Debug)]
pub struct PaymentPage {
    pub items: Vec<PaymentAllocation>,
    pub limit: i64,
    pub offset: i64,
    pub has_more: bool,
}
#[derive(Clone, Debug)]
pub struct UnallocatedPayment {
    pub transfer_id: i64,
    pub source_account_id: i64,
    pub currency_id: i64,
    pub destination_amount: BigDecimal,
    pub allocated_amount: BigDecimal,
    pub unallocated_amount: BigDecimal,
    pub transfer_date: chrono::DateTime<chrono::Utc>,
}
#[derive(Clone, Debug)]
pub struct UnallocatedPaymentPage {
    pub items: Vec<UnallocatedPayment>,
    pub limit: i64,
    pub offset: i64,
    pub has_more: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionCapability {
    pub allowed: bool,
    pub blocked_reason: Option<String>,
}
impl ActionCapability {
    pub fn from_reason(reason: Option<&str>) -> Self {
        Self {
            allowed: reason.is_none(),
            blocked_reason: reason.map(str::to_owned),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatementCapabilities {
    pub close: ActionCapability,
    pub record_payment: ActionCapability,
    pub allocate_payment: ActionCapability,
}
#[derive(Clone, Debug)]
pub struct CardCapabilities {
    pub record_purchase: ActionCapability,
    pub record_payment: ActionCapability,
    pub allocate_payment: ActionCapability,
    pub edit_credit_limit: ActionCapability,
    pub edit_billing_calendar: ActionCapability,
    pub close_card: ActionCapability,
}
#[derive(Clone, Debug)]
pub struct SummaryInput {
    pub account_id: i64,
    pub currency_id: Option<i64>,
}
#[derive(Clone, Debug)]
pub struct CardSummary {
    pub account_id: i64,
    pub currency_id: i64,
    pub currency_code: String,
    pub signed_balance: BigDecimal,
    pub total_debt: BigDecimal,
    pub card_credit: BigDecimal,
    pub credit_impact: CreditImpact,
    pub unpaid_statement_count: i64,
    pub unpaid_statement_total: BigDecimal,
    pub overdue_statement_count: i64,
    pub overdue_statement_total: BigDecimal,
    pub next_payment: Option<Statement>,
    pub open_statement: Option<Statement>,
    pub open_regular_total: BigDecimal,
    pub open_installment_total: BigDecimal,
    pub unbilled_installment_total: BigDecimal,
    pub unallocated_payment_total: BigDecimal,
    pub unallocated_payment_count: i64,
    pub closing_pending: bool,
    pub capabilities: CardCapabilities,
    pub calculated_at: chrono::DateTime<chrono::Utc>,
}
#[derive(Clone, Debug)]
pub struct ForecastInput {
    pub account_id: i64,
    pub currency_id: Option<i64>,
    pub from_month: Option<NaiveDate>,
    pub months: u8,
}
impl ForecastInput {
    pub fn validate(&self) -> Result<(), CardError> {
        if self.account_id <= 0
            || self.currency_id.is_some_and(|id| id <= 0)
            || !(1..=24).contains(&self.months)
            || self
                .from_month
                .is_some_and(|d| d.day() != 1 || d.year() < 1 || d.year() > 9997)
        {
            return Err(CardError::InvalidInput);
        }
        Ok(())
    }
}
#[derive(Clone, Debug)]
pub struct ForecastBill {
    pub statement_id: Option<i64>,
    pub period: BillingPeriod,
    pub scheduled_principal: BigDecimal,
    pub installment_count: i64,
}
#[derive(Clone, Debug)]
pub struct ForecastMonth {
    pub month: NaiveDate,
    pub scheduled_principal: BigDecimal,
    pub installment_count: i64,
    pub bills: Vec<ForecastBill>,
}
#[derive(Clone, Debug)]
pub struct InstallmentForecast {
    pub account_id: i64,
    pub currency_id: i64,
    pub currency_code: String,
    pub from_month: NaiveDate,
    pub months: u8,
    pub items: Vec<ForecastMonth>,
    pub has_more: bool,
    pub calculated_at: chrono::DateTime<chrono::Utc>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }
    fn money(s: &str) -> BigDecimal {
        s.parse().unwrap()
    }
    fn settings() -> CardSettings {
        CardSettings {
            credit_limit: Some(money("20000")),
            closing_day: 20,
            due_rule: DueRule::DaysAfterClose { days: 20 },
            billing_timezone: "America/Mexico_City".into(),
            version: 1,
        }
    }

    #[test]
    fn schedule_counts_full_purchase_and_defaults_to_current_close() {
        let period = BillingPeriod::containing(
            date("2026-11-13"),
            20,
            &DueRule::DaysAfterClose { days: 20 },
        )
        .unwrap();
        let input = PlanInput {
            installment_count: 12,
            first_billing_date: None,
            expected_settings_version: 1,
        };
        let rows = build_schedule(
            &money("12000"),
            2,
            &input,
            &settings(),
            date("2026-11-13"),
            &period,
        )
        .unwrap();
        assert_eq!(rows.len(), 12);
        assert!(rows.iter().all(|r| r.principal_amount == money("1000")));
        assert_eq!(rows[0].scheduled_billing_date, date("2026-11-20"));
        assert_eq!(rows[11].scheduled_billing_date, date("2027-10-20"));
        assert_eq!(rows[11].installment_number, 12);
    }

    #[test]
    fn thirds_and_all_precisions_conserve_money() {
        assert_eq!(
            split_principal(&money("100"), 3, 2).unwrap(),
            vec![money("33.34"), money("33.33"), money("33.33")]
        );
        for places in 0..=4 {
            let unit = BigDecimal::new(1.into(), i64::from(places));
            for count in 2..=120 {
                let total = &unit * BigDecimal::from(count * 3 + 1);
                let parts = split_principal(&total, count, places).unwrap();
                assert!(parts.iter().all(|p| p >= &unit));
                assert!(parts.windows(2).all(|w| w[0] >= w[1]));
                assert!(parts.iter().all(|p| p - &parts[parts.len() - 1] <= unit));
                assert_eq!(parts.into_iter().sum::<BigDecimal>(), total);
            }
        }
    }

    #[test]
    fn rejects_invalid_amount_count_and_precision() {
        for (amount, count, places) in [
            ("0", 12, 2),
            ("-1", 12, 2),
            ("0.01", 2, 2),
            ("1.001", 2, 2),
            ("100", 1, 2),
            ("100", 121, 2),
            ("100", 2, -1),
            ("100", 2, 5),
            ("1000000000000000", 2, 2),
        ] {
            assert_eq!(
                split_principal(&money(amount), count, places),
                Err(CardError::InvalidInput)
            );
        }
    }

    #[test]
    fn original_anchor_survives_short_months_and_leap_years() {
        let anchor = date("2027-01-31");
        assert_eq!(monthly_date(anchor, 1).unwrap(), date("2027-02-28"));
        assert_eq!(monthly_date(anchor, 2).unwrap(), date("2027-03-31"));
        assert_eq!(
            monthly_date(date("2028-01-31"), 1).unwrap(),
            date("2028-02-29")
        );
        assert!(monthly_date(NaiveDate::MAX, 1).is_err());
    }

    #[test]
    fn billing_periods_include_close_day_and_cross_years() {
        let p = BillingPeriod::containing(
            date("2026-11-20"),
            20,
            &DueRule::DaysAfterClose { days: 20 },
        )
        .unwrap();
        assert_eq!(p.period_start, date("2026-10-21"));
        assert_eq!(p.period_end_exclusive, date("2026-11-21"));
        assert_eq!(p.due_date, date("2026-12-10"));
        assert!(p.contains(date("2026-11-20")));
        assert!(!p.contains(date("2026-11-21")));
        let next = BillingPeriod::containing(
            date("2026-11-21"),
            20,
            &DueRule::DaysAfterClose { days: 20 },
        )
        .unwrap();
        assert_eq!(next.period_start, p.period_end_exclusive);
        let feb = BillingPeriod::containing(
            date("2028-02-29"),
            31,
            &DueRule::DaysAfterClose { days: 20 },
        )
        .unwrap();
        assert_eq!(feb.closing_date, date("2028-02-29"));
        assert_eq!(feb.period_start, date("2028-02-01"));
        let year = BillingPeriod::containing(
            date("2026-12-25"),
            20,
            &DueRule::DaysAfterClose { days: 20 },
        )
        .unwrap();
        assert_eq!(year.closing_date, date("2027-01-20"));
        for (day, due) in [(0, 20), (32, 20), (20, 0), (20, 91)] {
            assert!(
                BillingPeriod::containing(
                    date("2026-11-13"),
                    day,
                    &DueRule::DaysAfterClose { days: due }
                )
                .is_err()
            );
        }
    }

    #[test]
    fn monthly_installments_require_one_successive_billing_period_each() {
        let mut settings = settings();
        settings.closing_day = 29;
        let purchase = date("2027-01-15");
        let period =
            BillingPeriod::containing(purchase, 29, &DueRule::DaysAfterClose { days: 20 }).unwrap();
        let mut input = PlanInput {
            installment_count: 3,
            first_billing_date: Some(date("2027-01-30")),
            expected_settings_version: 1,
        };
        assert_eq!(
            build_schedule(&money("300"), 2, &input, &settings, purchase, &period),
            Err(CardError::InvalidInput)
        );
        input.first_billing_date = Some(date("2027-02-28"));
        let schedule =
            build_schedule(&money("300"), 2, &input, &settings, purchase, &period).unwrap();
        let closing: Vec<_> = schedule
            .iter()
            .map(|i| {
                BillingPeriod::containing(
                    i.scheduled_billing_date,
                    29,
                    &DueRule::DaysAfterClose { days: 20 },
                )
                .unwrap()
                .closing_date
            })
            .collect();
        assert_eq!(
            closing,
            vec![date("2027-02-28"), date("2027-03-29"), date("2027-04-29")]
        );
    }

    #[test]
    fn overdue_requires_positive_remainder_after_due_date() {
        let p = BillingPeriod::containing(
            date("2026-11-13"),
            20,
            &DueRule::DaysAfterClose { days: 20 },
        )
        .unwrap();
        assert!(!p.is_overdue(date("2026-12-10"), &money("1")));
        assert!(p.is_overdue(date("2026-12-11"), &money("1")));
        assert!(!p.is_overdue(date("2026-12-11"), &money("0")));
    }

    #[test]
    fn limits_warn_without_rejecting_and_payments_restore_credit() {
        for (before, after, available, excess, warning) in [
            ("0", "-12000", "8000", "0", false),
            ("-12000", "-11000", "9000", "0", false),
            ("-19500", "-20500", "0", "500", true),
            ("-20500", "-21000", "0", "1000", true),
            ("-19000", "-20000", "0", "0", false),
            ("500", "500", "20500", "0", false),
        ] {
            let impact = credit_impact(Some(&money("20000")), &money(before), &money(after));
            assert_eq!(impact.projected_available_credit, Some(money(available)));
            assert_eq!(impact.projected_over_limit_amount, Some(money(excess)));
            assert_eq!(impact.warns(), warning);
        }
        let no_limit = credit_impact(None, &money("0"), &money("-999999"));
        assert_eq!(no_limit.projected_available_credit, None);
        assert_eq!(no_limit.projected_over_limit_amount, None);
        assert!(!no_limit.warns());
    }

    #[test]
    fn settings_validate_currency_precision_but_not_debt() {
        let mut v = settings();
        assert_eq!(v.validate(2), Ok(()));
        v.credit_limit = None;
        assert_eq!(v.validate(2), Ok(()));
        for limit in ["0", "-1", "1.001"] {
            v.credit_limit = Some(money(limit));
            assert_eq!(v.validate(2), Err(CardError::InvalidInput));
        }
        v.credit_limit = Some(money("100"));
        v.billing_timezone = " UTC ".into();
        assert!(v.validate(2).is_err());
    }

    #[test]
    fn schedule_validates_versions_period_and_allows_delay() {
        let p = BillingPeriod::containing(
            date("2026-11-13"),
            20,
            &DueRule::DaysAfterClose { days: 20 },
        )
        .unwrap();
        let mut input = PlanInput {
            installment_count: 3,
            first_billing_date: Some(date("2026-12-20")),
            expected_settings_version: 1,
        };
        let rows = build_schedule(
            &money("100"),
            2,
            &input,
            &settings(),
            date("2026-11-13"),
            &p,
        )
        .unwrap();
        assert_eq!(rows[0].scheduled_billing_date, date("2026-12-20"));
        input.expected_settings_version = 2;
        assert_eq!(
            build_schedule(
                &money("100"),
                2,
                &input,
                &settings(),
                date("2026-11-13"),
                &p
            ),
            Err(CardError::VersionConflict)
        );
        input.expected_settings_version = 1;
        input.first_billing_date = Some(date("2026-11-12"));
        assert_eq!(
            build_schedule(
                &money("100"),
                2,
                &input,
                &settings(),
                date("2026-11-13"),
                &p
            ),
            Err(CardError::InvalidInput)
        );
        assert_eq!(
            build_schedule(
                &money("100"),
                2,
                &input,
                &settings(),
                date("2026-10-20"),
                &p
            ),
            Err(CardError::ClosedPeriod)
        );
    }

    #[test]
    fn fixed_monthly_due_rules_clamp_and_recover_without_changing_period_membership() {
        let rule = DueRule::DayOfMonth {
            day: 31,
            month_offset: 1,
        };
        for (closing, expected) in [
            ("2027-01-20", "2027-02-28"),
            ("2028-01-20", "2028-02-29"),
            ("2027-02-20", "2027-03-31"),
            ("2026-12-20", "2027-01-31"),
        ] {
            let fixed = BillingPeriod::containing(date(closing), 20, &rule).unwrap();
            let old =
                BillingPeriod::containing(date(closing), 20, &DueRule::DaysAfterClose { days: 15 })
                    .unwrap();
            assert_eq!(fixed.due_date, date(expected));
            assert_eq!(
                (fixed.period_start, fixed.period_end_exclusive),
                (old.period_start, old.period_end_exclusive)
            );
        }
        assert_eq!(
            DueRule::DayOfMonth {
                day: 20,
                month_offset: 0
            }
            .due_date(date("2027-02-05"))
            .unwrap(),
            date("2027-02-20")
        );
        for (closing, day, month_offset) in [
            (28, 31, 0),
            (20, 20, 0),
            (20, 19, 0),
            (5, 0, 1),
            (5, 32, 1),
            (5, 20, 2),
        ] {
            assert!(
                DueRule::DayOfMonth { day, month_offset }
                    .validate(closing)
                    .is_err()
            );
        }
        assert!(rule.due_date(NaiveDate::MAX).is_err());
    }
}
