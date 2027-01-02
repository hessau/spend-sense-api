use async_trait::async_trait;
use bigdecimal::{BigDecimal, Zero};
use chrono::{DateTime, Utc};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransactionType {
    Income,
    Expense,
    Adjustment,
    TransferIn,
    TransferOut,
}
impl TransactionType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Income => "income",
            Self::Expense => "expense",
            Self::Adjustment => "adjustment",
            Self::TransferIn => "transfer_in",
            Self::TransferOut => "transfer_out",
        }
    }
    pub fn parse_stored(s: &str) -> Result<Self, TransactionError> {
        match s {
            "transfer_in" => Ok(Self::TransferIn),
            "transfer_out" => Ok(Self::TransferOut),
            _ => Self::parse(s),
        }
    }
    pub fn parse(s: &str) -> Result<Self, TransactionError> {
        match s {
            "income" => Ok(Self::Income),
            "expense" => Ok(Self::Expense),
            "adjustment" => Ok(Self::Adjustment),
            _ => Err(TransactionError::InvalidInput),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdjustmentDirection {
    Increase,
    Decrease,
}
impl AdjustmentDirection {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Increase => "increase",
            Self::Decrease => "decrease",
        }
    }
    pub fn parse(s: &str) -> Result<Self, TransactionError> {
        match s {
            "increase" => Ok(Self::Increase),
            "decrease" => Ok(Self::Decrease),
            _ => Err(TransactionError::InvalidInput),
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum NullablePatch<T> {
    #[default]
    Keep,
    Set(Option<T>),
}
impl<T> NullablePatch<T> {
    fn apply(self, value: &mut Option<T>) {
        if let Self::Set(v) = self {
            *value = v;
        }
    }
    pub fn is_keep(&self) -> bool {
        matches!(self, Self::Keep)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransactionDraft {
    pub account_id: i64,
    pub currency_id: i64,
    pub kind: TransactionType,
    pub category_id: Option<i64>,
    pub adjustment_direction: Option<AdjustmentDirection>,
    pub amount: BigDecimal,
    pub transaction_date: DateTime<Utc>,
    pub description: String,
    pub notes: Option<String>,
}
#[derive(Clone, Debug)]
pub struct TransactionCreate {
    pub fields: TransactionDraft,
    pub installment_plan: Option<crate::credit_card::PlanInput>,
    /// Links the whole transaction to this item. If either part fails, nothing is saved.
    pub budget_item_id: Option<i64>,
    /// Nothing more will be paid or received for that item.
    pub final_payment: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transaction {
    pub id: i64,
    pub transfer_id: Option<i64>,
    pub installment_plan: Option<crate::credit_card::PlanSummary>,
    pub credit_impact: Option<crate::credit_card::CreditImpact>,
    pub warnings: Vec<crate::credit_card::CardWarning>,
    pub fields: TransactionDraft,
    pub is_opening_balance: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
#[derive(Clone, Debug, Default)]
pub struct TransactionPatch {
    pub account_id: Option<i64>,
    pub currency_id: Option<i64>,
    pub kind: Option<TransactionType>,
    pub category_id: NullablePatch<i64>,
    pub adjustment_direction: NullablePatch<AdjustmentDirection>,
    pub amount: Option<BigDecimal>,
    pub transaction_date: Option<DateTime<Utc>>,
    pub description: Option<String>,
    pub notes: NullablePatch<String>,
}
impl TransactionPatch {
    pub fn validate(&self) -> Result<(), TransactionError> {
        if self.account_id.is_none()
            && self.currency_id.is_none()
            && self.kind.is_none()
            && self.category_id.is_keep()
            && self.adjustment_direction.is_keep()
            && self.amount.is_none()
            && self.transaction_date.is_none()
            && self.description.is_none()
            && self.notes.is_keep()
        {
            return Err(TransactionError::InvalidInput);
        }
        if self.account_id.is_some_and(|i| i <= 0)
            || self.currency_id.is_some_and(|i| i <= 0)
            || matches!(self.category_id,NullablePatch::Set(Some(i)) if i<=0)
        {
            return Err(TransactionError::InvalidInput);
        }
        if let Some(a) = &self.amount {
            validate_amount(a, 4)?;
        }
        if let Some(s) = &self.description {
            crate::account::normalize_text(s, 300).map_err(|_| TransactionError::InvalidInput)?;
        }
        if let NullablePatch::Set(Some(s)) = &self.notes {
            validate_notes(s)?;
        }
        Ok(())
    }
    pub fn apply_to(
        self,
        mut current: TransactionDraft,
    ) -> Result<TransactionDraft, TransactionError> {
        self.validate()?;
        if let Some(v) = self.account_id {
            current.account_id = v;
        }
        if let Some(v) = self.currency_id {
            current.currency_id = v;
        }
        if let Some(v) = self.kind {
            current.kind = v;
        }
        if let Some(v) = self.amount {
            current.amount = v;
        }
        if let Some(v) = self.transaction_date {
            current.transaction_date = v;
        }
        if let Some(v) = self.description {
            current.description = v;
        }
        self.category_id.apply(&mut current.category_id);
        self.adjustment_direction
            .apply(&mut current.adjustment_direction);
        self.notes.apply(&mut current.notes);
        normalize_draft(current)
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub enum DateSort {
    #[default]
    Desc,
    Asc,
}
#[derive(Clone, Debug)]
pub struct TransactionFilter {
    pub account_id: Option<i64>,
    pub currency_id: Option<i64>,
    pub category_id: Option<i64>,
    pub kind: Option<TransactionType>,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub limit: i64,
    pub offset: i64,
    pub sort: DateSort,
}
impl Default for TransactionFilter {
    fn default() -> Self {
        Self {
            account_id: None,
            currency_id: None,
            category_id: None,
            kind: None,
            from: None,
            to: None,
            limit: 50,
            offset: 0,
            sort: DateSort::Desc,
        }
    }
}
impl TransactionFilter {
    pub fn validate(&self) -> Result<(), TransactionError> {
        if [self.account_id, self.currency_id, self.category_id]
            .into_iter()
            .flatten()
            .any(|id| id <= 0)
            || !valid_limit(self.limit)
            || !valid_offset(self.offset)
            || matches!((self.from,self.to),(Some(a),Some(b)) if a>=b)
        {
            return Err(TransactionError::InvalidInput);
        }
        Ok(())
    }
}
#[derive(Clone, Debug)]
pub struct TransactionPage {
    pub items: Vec<Transaction>,
    pub limit: i64,
    pub offset: i64,
    pub has_more: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransactionError {
    Storage,
    NotFound,
    InvalidInput,
    AccountInactive,
    AccountClosed,
    SelfPersonRequired,
    CurrencyInactive,
    InvalidCategory,
    OpeningImmutable,
    IdempotencyConflict,
    ConcurrentChange,
    TransferImmutable,
    Card(crate::credit_card::CardError),
    Budget(crate::budget::BudgetRefusal),
}
#[async_trait]
pub trait TransactionStore: Send + Sync {
    async fn list(
        &self,
        owner: i64,
        filter: TransactionFilter,
    ) -> Result<TransactionPage, TransactionError>;
    async fn get(&self, owner: i64, id: i64) -> Result<Option<Transaction>, TransactionError>;
    async fn create(
        &self,
        owner: i64,
        key: &str,
        draft: TransactionDraft,
    ) -> Result<Transaction, TransactionError>;
    async fn create_with_plan(
        &self,
        owner: i64,
        key: &str,
        command: TransactionCreate,
    ) -> Result<Transaction, TransactionError> {
        if command.installment_plan.is_some() || command.budget_item_id.is_some() {
            return Err(TransactionError::InvalidInput);
        }
        self.create(owner, key, command.fields).await
    }
    async fn update(
        &self,
        owner: i64,
        id: i64,
        patch: TransactionPatch,
    ) -> Result<Transaction, TransactionError>;
    async fn delete(&self, owner: i64, id: i64) -> Result<(), TransactionError>;
}
pub fn validate_key(key: &str) -> Result<(), TransactionError> {
    if key.is_empty()
        || key.len() > 128
        || !key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.:".contains(&b))
    {
        return Err(TransactionError::InvalidInput);
    }
    Ok(())
}
pub fn validate_amount(v: &BigDecimal, places: i16) -> Result<(), TransactionError> {
    if v <= &BigDecimal::zero() {
        return Err(TransactionError::InvalidInput);
    }
    crate::account::validate_money(v, places).map_err(|_| TransactionError::InvalidInput)
}
/// How many rows one page of a list may ask for.
pub fn valid_limit(limit: i64) -> bool {
    (1..=100).contains(&limit)
}
pub fn valid_offset(offset: i64) -> bool {
    offset >= 0
}
pub fn validate_notes(s: &str) -> Result<(), TransactionError> {
    if s.chars().count() > 4000 || s.contains('\0') {
        Err(TransactionError::InvalidInput)
    } else {
        Ok(())
    }
}
pub fn normalize_draft(mut v: TransactionDraft) -> Result<TransactionDraft, TransactionError> {
    if v.account_id <= 0 || v.currency_id <= 0 || v.category_id.is_some_and(|id| id <= 0) {
        return Err(TransactionError::InvalidInput);
    }
    validate_amount(&v.amount, 4)?;
    match v.kind {
        TransactionType::Adjustment
            if v.category_id.is_none() && v.adjustment_direction.is_some() => {}
        TransactionType::Income | TransactionType::Expense
            if v.category_id.is_some() && v.adjustment_direction.is_none() => {}
        _ => return Err(TransactionError::InvalidInput),
    }
    v.description = crate::account::normalize_text(&v.description, 300)
        .map_err(|_| TransactionError::InvalidInput)?;
    if let Some(s) = &v.notes {
        validate_notes(s)?;
    }
    Ok(v)
}
pub struct Transactions {
    store: Arc<dyn TransactionStore>,
}
impl Transactions {
    pub fn new(store: Arc<dyn TransactionStore>) -> Self {
        Self { store }
    }
    pub async fn list(
        &self,
        owner: i64,
        f: TransactionFilter,
    ) -> Result<TransactionPage, TransactionError> {
        f.validate()?;
        self.store.list(owner, f).await
    }
    pub async fn get(&self, owner: i64, id: i64) -> Result<Transaction, TransactionError> {
        valid_id(id)?;
        self.store
            .get(owner, id)
            .await?
            .ok_or(TransactionError::NotFound)
    }
    pub async fn create(
        &self,
        owner: i64,
        key: &str,
        v: TransactionDraft,
    ) -> Result<Transaction, TransactionError> {
        validate_key(key)?;
        self.store.create(owner, key, normalize_draft(v)?).await
    }
    pub async fn create_with_plan(
        &self,
        owner: i64,
        key: &str,
        command: TransactionCreate,
    ) -> Result<Transaction, TransactionError> {
        validate_key(key)?;
        let fields = normalize_draft(command.fields)?;
        // It finishes an item, so there must be one.
        if command.final_payment && command.budget_item_id.is_none() {
            return Err(TransactionError::InvalidInput);
        }
        if command.installment_plan.as_ref().is_some_and(|plan| {
            fields.kind != TransactionType::Expense
                || !(2..=120).contains(&plan.installment_count)
                || plan.expected_settings_version <= 0
        }) {
            return Err(TransactionError::InvalidInput);
        }
        self.store
            .create_with_plan(
                owner,
                key,
                TransactionCreate {
                    fields,
                    installment_plan: command.installment_plan,
                    budget_item_id: command.budget_item_id,
                    final_payment: command.final_payment,
                },
            )
            .await
    }
    pub async fn update(
        &self,
        owner: i64,
        id: i64,
        p: TransactionPatch,
    ) -> Result<Transaction, TransactionError> {
        valid_id(id)?;
        p.validate()?;
        self.store.update(owner, id, p).await
    }
    pub async fn delete(&self, owner: i64, id: i64) -> Result<(), TransactionError> {
        valid_id(id)?;
        self.store.delete(owner, id).await
    }
}
pub fn valid_id(id: i64) -> Result<(), TransactionError> {
    if id > 0 {
        Ok(())
    } else {
        Err(TransactionError::InvalidInput)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn draft() -> TransactionDraft {
        TransactionDraft {
            account_id: 1,
            currency_id: 1,
            kind: TransactionType::Expense,
            category_id: Some(1),
            adjustment_direction: None,
            amount: BigDecimal::from(2),
            transaction_date: DateTime::parse_from_rfc3339("2026-11-12T10:00:00-06:00")
                .unwrap()
                .to_utc(),
            description: " Lunch ".into(),
            notes: None,
        }
    }
    #[test]
    fn shapes_and_patch_merge() {
        let d = draft();
        assert_eq!(normalize_draft(d.clone()).unwrap().description, "Lunch");
        assert!(TransactionPatch::default().validate().is_err());
        assert!(
            TransactionPatch {
                kind: Some(TransactionType::Adjustment),
                ..Default::default()
            }
            .apply_to(d.clone())
            .is_err()
        );
        let a = TransactionPatch {
            kind: Some(TransactionType::Adjustment),
            category_id: NullablePatch::Set(None),
            adjustment_direction: NullablePatch::Set(Some(AdjustmentDirection::Decrease)),
            ..Default::default()
        }
        .apply_to(d.clone())
        .unwrap();
        assert_eq!(a.category_id, None);
        for kind in [
            TransactionType::Income,
            TransactionType::Expense,
            TransactionType::Adjustment,
        ] {
            for category in [None, Some(1)] {
                for direction in [
                    None,
                    Some(AdjustmentDirection::Increase),
                    Some(AdjustmentDirection::Decrease),
                ] {
                    let mut v = d.clone();
                    v.kind = kind;
                    v.category_id = category;
                    v.adjustment_direction = direction;
                    assert_eq!(
                        normalize_draft(v).is_ok(),
                        if kind == TransactionType::Adjustment {
                            category.is_none() && direction.is_some()
                        } else {
                            category.is_some() && direction.is_none()
                        }
                    );
                }
            }
        }
        assert_eq!(
            TransactionType::parse("transfer_in"),
            Err(TransactionError::InvalidInput)
        );
    }
    #[test]
    fn boundaries() {
        use crate::account::parse_money;
        for raw in ["0", "-1", "1000000000000000", "1.00001", "1e2", "+2"] {
            assert!(
                parse_money(raw)
                    .ok()
                    .is_none_or(|v| validate_amount(&v, 4).is_err())
            );
        }
        assert!(validate_amount(&parse_money("1.2300").unwrap(), 2).is_ok());
        assert!(validate_amount(&parse_money("1.234").unwrap(), 2).is_err());
        for k in ["", "has space", "é", "x\n"] {
            assert!(validate_key(k).is_err());
        }
        assert!(validate_key(&"a".repeat(128)).is_ok());
        assert!(validate_key(&"a".repeat(129)).is_err());
        assert!(
            TransactionFilter {
                limit: 101,
                ..Default::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            TransactionFilter {
                offset: -1,
                ..Default::default()
            }
            .validate()
            .is_err()
        );
        let mut d = draft();
        d.description = "é".repeat(300);
        assert!(normalize_draft(d.clone()).is_ok());
        d.description.push('x');
        assert!(normalize_draft(d).is_err());
        let mut d = draft();
        d.notes = Some("line\nline".into());
        assert!(normalize_draft(d.clone()).is_ok());
        d.notes = Some("\0".into());
        assert!(normalize_draft(d).is_err());
    }
}
