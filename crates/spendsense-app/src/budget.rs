//! One month's budget: its settings, its account roles, and everything its figures are made of.
use async_trait::async_trait;
use bigdecimal::BigDecimal;
use chrono::{DateTime, NaiveDate, Utc};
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

#[derive(Clone, Debug)]
pub struct BudgetAccount {
    pub id: i64,
    pub name: String,
    pub role: Option<AccountRole>,
    /// Current balance by currency ID.
    pub balances: BTreeMap<i64, BigDecimal>,
}

#[derive(Clone, Debug)]
pub struct BudgetCard {
    pub account_id: i64,
    pub name: String,
    pub bills: CardBills,
    /// A bill's period has ended but the user has not closed it. Until then the next bill does not
    /// exist, so purchases made since are missing from what is due.
    pub closing_pending: bool,
}

#[derive(Clone, Debug)]
pub struct BudgetItem {
    pub id: i64,
    pub version: i64,
    pub name: String,
    pub category_id: i64,
    pub expected_date: NaiveDate,
    pub planned: PlannedItem,
}

/// Everything shown for a month, read at one point in time.
#[derive(Clone, Debug)]
pub struct MonthBudget {
    pub month: BudgetMonth,
    pub timezone: String,
    /// `None` when the month has not started: a forecast with last month's roles.
    pub version: Option<i64>,
    pub accounts: Vec<BudgetAccount>,
    pub cards: Vec<BudgetCard>,
    pub items: Vec<BudgetItem>,
    pub currency_codes: BTreeMap<i64, String>,
}

impl MonthBudget {
    pub fn figures(&self) -> BTreeMap<i64, MonthFigures> {
        let balances: Vec<_> = self
            .accounts
            .iter()
            .flat_map(|account| {
                account
                    .balances
                    .iter()
                    .map(|(currency_id, balance)| AccountBalance {
                        currency_id: *currency_id,
                        balance: balance.clone(),
                        role: account.role,
                    })
            })
            .collect();
        let items: Vec<_> = self.items.iter().map(|item| item.planned.clone()).collect();
        let cards: Vec<_> = self.cards.iter().map(|card| card.bills.clone()).collect();
        month_figures(self.month, &balances, &items, &cards)
    }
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
    /// Never saves anything.
    async fn month_budget(
        &self,
        owner: i64,
        month: BudgetMonth,
        now: DateTime<Utc>,
    ) -> Result<MonthBudget, BudgetError>;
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
