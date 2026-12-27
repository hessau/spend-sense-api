//! One month's budget: its settings and its account roles.
use async_trait::async_trait;
use chrono::{DateTime, Utc};
pub use spendsense_domain::budget::*;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BudgetError {
    Storage,
    InvalidInput,
    /// Missing, another user's, or an account that cannot have a role.
    AccountNotFound,
    SetupRequired,
    AlreadySetUp,
    /// This slice only works on the month that is current in the user's time zone.
    MonthNotCurrent,
    MonthExists,
    MonthNotStarted,
    /// These accounts have no role yet, so the month cannot start.
    RolesRequired(Vec<i64>),
    VersionConflict,
    IdempotencyConflict,
}

/// The user's choices, by account ID.
pub type AccountRoles = BTreeMap<i64, AccountRole>;

#[derive(Clone, Debug)]
pub struct BudgetSettings {
    pub timezone: String,
    pub current_month: BudgetMonth,
}

/// Starts the current month, the first time with a time zone.
#[derive(Clone, Debug)]
pub enum StartMonth {
    Setup { timezone: String },
    Current(BudgetMonth),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedMonth {
    pub month: BudgetMonth,
    pub version: i64,
}

/// `now` decides which month is current, in the user's saved time zone.
#[async_trait]
pub trait BudgetStore: Send + Sync {
    /// `None` until the user sets up budgets.
    async fn budget_settings(
        &self,
        owner: i64,
        now: DateTime<Utc>,
    ) -> Result<Option<BudgetSettings>, BudgetError>;
    /// Repeating a request with its key returns the first answer.
    async fn start_month(
        &self,
        owner: i64,
        key: &str,
        start: StartMonth,
        chosen: AccountRoles,
        now: DateTime<Utc>,
    ) -> Result<SavedMonth, BudgetError>;
    async fn set_account_role(
        &self,
        owner: i64,
        saved: SavedMonth,
        account_id: i64,
        role: AccountRole,
        now: DateTime<Utc>,
    ) -> Result<SavedMonth, BudgetError>;
}
