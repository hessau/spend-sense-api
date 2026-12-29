//! One month's budget: its settings, its account roles, and everything its figures are made of.
use crate::{
    account::normalize_text,
    credit_card::{CardSettings, CreditImpact, credit_impact, payments_due, split_principal},
    transaction::validate_amount,
};
use async_trait::async_trait;
use bigdecimal::BigDecimal;
use chrono::{DateTime, NaiveDate, Utc};
pub use spendsense_domain::budget::*;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BudgetError {
    Storage,
    InvalidInput,
    IdempotencyConflict,
    Refused(BudgetRefusal),
}

impl From<BudgetRefusal> for BudgetError {
    fn from(refusal: BudgetRefusal) -> Self {
        Self::Refused(refusal)
    }
}

/// The user's choices, by account ID.
pub type AccountRoles = BTreeMap<i64, AccountRole>;

#[derive(Clone, Debug)]
pub struct BudgetSettings {
    pub timezone: String,
    pub today: NaiveDate,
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
    pub fields: ItemFields,
    /// What it repeats from. `None` when it does not repeat, or no longer does.
    pub template: Option<ItemTemplate>,
    pub links: Vec<ItemLink>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemTemplate {
    pub id: i64,
    pub schedule: Schedule,
}

impl BudgetItem {
    pub fn progress(&self) -> ItemProgress {
        ItemProgress {
            planned: self.fields.planned.clone(),
            linked: self.links.iter().map(|link| &link.amount).sum(),
            settled: self.links.iter().any(|link| link.final_payment),
        }
    }

    /// The part of its links bought with a credit card. The card's bill asks for that money.
    pub fn bought_on_card(&self) -> BigDecimal {
        let on_card = self.links.iter().filter(|link| link.on_card);
        on_card.map(|link| &link.amount).sum()
    }
}

/// The transaction behind one of an item's links.
#[derive(Clone, Debug)]
pub struct ItemLink {
    pub id: i64,
    pub transaction_id: i64,
    pub description: String,
    pub transaction_date: DateTime<Utc>,
    pub amount: BigDecimal,
    pub on_card: bool,
    /// Nothing more will be paid or received for the item.
    pub final_payment: bool,
}

/// The item behind one of a transaction's links. It can be in an earlier month, or removed.
#[derive(Clone, Debug)]
pub struct TransactionLink {
    pub id: i64,
    pub item_id: i64,
    pub item_name: String,
    pub month: BudgetMonth,
    pub item_removed: bool,
    pub amount: BigDecimal,
}

#[derive(Clone, Debug)]
pub struct TransactionLinks {
    pub links: Vec<TransactionLink>,
    pub unlinked: BigDecimal,
    /// The items that more of it can be linked to: of the current month, and what the last started
    /// one left unfinished.
    pub linkable: Vec<LinkableItem>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkableItem {
    pub id: i64,
    pub name: String,
    pub month: BudgetMonth,
    pub expected_date: NaiveDate,
}

/// A transaction that fits an item and still has an amount to link.
#[derive(Clone, Debug)]
pub struct LinkableTransaction {
    pub id: i64,
    pub account_name: String,
    pub description: String,
    pub transaction_date: DateTime<Utc>,
    pub amount: BigDecimal,
    pub unlinked: BigDecimal,
}

#[derive(Clone, Copy, Debug)]
pub struct Page {
    pub limit: i64,
    pub offset: i64,
}

#[derive(Clone, Debug)]
pub struct LinkablePage {
    pub transactions: Vec<LinkableTransaction>,
    pub has_more: bool,
}

/// What the user decides about planned income or an expense.
#[derive(Clone, Debug)]
pub struct ItemFields {
    pub name: String,
    pub category_id: i64,
    pub expected_date: NaiveDate,
    pub planned: PlannedItem,
}

/// Trims the name. The amount must be positive, with no more decimals than its currency has.
fn checked_name(
    name: &str,
    amount: &BigDecimal,
    decimal_places: i16,
) -> Result<String, BudgetError> {
    validate_amount(amount, decimal_places).map_err(|_| BudgetError::InvalidInput)?;
    normalize_text(name, 100).map_err(|_| BudgetError::InvalidInput)
}

impl ItemFields {
    pub fn checked(mut self, decimal_places: i16) -> Result<Self, BudgetError> {
        self.name = checked_name(&self.name, &self.planned.amount, decimal_places)?;
        Ok(self)
    }
}

/// What the user decides about something that repeats.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TemplateFields {
    pub name: String,
    pub category_id: i64,
    pub currency_id: i64,
    pub kind: ItemKind,
    pub amount: BigDecimal,
    pub schedule: Schedule,
}

impl TemplateFields {
    /// Its items in a month. Excluding an item skips one month, so each new one is included.
    pub fn items_in(&self, month: BudgetMonth) -> Vec<ItemFields> {
        let dates = self.schedule.dates_in(month).into_iter();
        dates
            .map(|expected_date| ItemFields {
                name: self.name.clone(),
                category_id: self.category_id,
                expected_date,
                planned: PlannedItem {
                    currency_id: self.currency_id,
                    kind: self.kind,
                    amount: self.amount.clone(),
                    included: true,
                },
            })
            .collect()
    }

    /// Takes over what an edit of one of its items changed, and nothing else: the item could already
    /// be different for its month only. The type goes with the category, and the amount with the
    /// currency, because each pair must fit together.
    pub fn after_change(
        mut self,
        before: &ItemFields,
        after: &ItemFields,
    ) -> Result<Self, BudgetError> {
        if before.name != after.name {
            self.name.clone_from(&after.name);
        }
        let (old, new) = (&before.planned, &after.planned);
        if (before.category_id, old.kind) != (after.category_id, new.kind) {
            (self.category_id, self.kind) = (after.category_id, new.kind);
        }
        if (old.currency_id, &old.amount) != (new.currency_id, &new.amount) {
            (self.currency_id, self.amount) = (new.currency_id, new.amount.clone());
        }
        self.schedule = self
            .schedule
            .moved(before.expected_date, after.expected_date)
            .ok_or(BudgetError::InvalidInput)?;
        Ok(self)
    }

    pub fn checked(mut self, decimal_places: i16) -> Result<Self, BudgetError> {
        self.name = checked_name(&self.name, &self.amount, decimal_places)?;
        Ok(self)
    }
}

#[derive(Clone, Debug)]
pub struct Template {
    pub id: i64,
    pub version: i64,
    pub fields: TemplateFields,
}

/// How far a change to an item goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    ThisMonth,
    /// Also its template, so also the months to come.
    FromNowOn,
}

/// Changes to an item. `None` keeps what is saved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemPatch {
    pub kind: Option<ItemKind>,
    pub name: Option<String>,
    pub category_id: Option<i64>,
    pub currency_id: Option<i64>,
    pub amount: Option<BigDecimal>,
    pub expected_date: Option<NaiveDate>,
    pub included: Option<bool>,
}

impl ItemPatch {
    pub fn apply_to(self, saved: ItemFields) -> ItemFields {
        ItemFields {
            name: self.name.unwrap_or(saved.name),
            category_id: self.category_id.unwrap_or(saved.category_id),
            expected_date: self.expected_date.unwrap_or(saved.expected_date),
            planned: PlannedItem {
                currency_id: self.currency_id.unwrap_or(saved.planned.currency_id),
                kind: self.kind.unwrap_or(saved.planned.kind),
                amount: self.amount.unwrap_or(saved.planned.amount),
                included: self.included.unwrap_or(saved.planned.included),
            },
        }
    }
}

/// The ID of an item or a template, and the version its next change must be based on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavedItem {
    pub id: i64,
    pub version: i64,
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
    /// What the last started month left to pay or receive. They count in no figure here, and there
    /// are none until this month starts.
    pub unfinished: Vec<BudgetItem>,
    /// What starting the month will add. Empty once it has started.
    pub repeating: Vec<ItemFields>,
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
        let repeating = self.repeating.iter().map(|fields| ItemProgress {
            planned: fields.planned.clone(),
            linked: 0.into(),
            settled: false,
        });
        let items = self.items.iter().map(BudgetItem::progress);
        let items: Vec<_> = items.chain(repeating).collect();
        let cards: Vec<_> = self.cards.iter().map(|card| card.bills.clone()).collect();
        month_figures(self.month, &balances, &items, &cards)
    }
}

/// An item as it counts in one earlier month.
#[derive(Clone, Debug)]
pub struct PastItem {
    pub id: i64,
    pub name: String,
    pub category_id: i64,
    pub expected_date: NaiveDate,
    /// What was planned for that month and what was paid or received for it.
    pub progress: ItemProgress,
    /// What was left moved to a later month.
    pub carried_over: bool,
}

#[derive(Clone, Debug)]
pub struct PastMonth {
    pub month: BudgetMonth,
    pub items: Vec<PastItem>,
    pub currency_codes: BTreeMap<i64, String>,
}

impl PastMonth {
    pub fn results(&self) -> BTreeMap<i64, MonthResults> {
        let items: Vec<_> = self.items.iter().map(|i| i.progress.clone()).collect();
        month_results(&items)
    }
}

/// How many months the outlook shows.
pub const OUTLOOK_MONTHS: usize = 6;

/// What the months after the current one are made of, read at one point in time.
#[derive(Clone, Debug)]
pub struct Outlook {
    /// In the user's time zone.
    pub today: NaiveDate,
    pub current: MonthBudget,
    /// What repeats, also when this month's item is excluded.
    pub templates: Vec<TemplateFields>,
    /// The bills of `current`, and those that later installments will be in.
    pub cards: Vec<CardBills>,
}

impl Outlook {
    /// A card has a bill to close. Its newer purchases are in no bill, so they are missing here.
    pub fn closing_pending(&self) -> bool {
        self.current.cards.iter().any(|card| card.closing_pending)
    }

    /// Some account has no role yet, so its money is not counted.
    pub fn roles_missing(&self) -> bool {
        self.current.accounts.iter().any(|a| a.role.is_none())
    }

    pub fn months(&self, count: usize) -> Vec<MonthAhead> {
        months_ahead(
            self.current.month,
            &self.current.figures(),
            |month| {
                let items = self.templates.iter().flat_map(|t| t.items_in(month));
                items.map(|item| item.planned).collect()
            },
            &self.cards,
            count,
        )
    }
}

/// How the user would pay for a purchase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaidWith {
    /// Cash or a debit card, from this month on.
    Money(BudgetMonth),
    CreditCard {
        account_id: i64,
        /// When it would be bought, in the user's time zone.
        bought: NaiveDate,
    },
}

/// What a purchase would cost and how it would be paid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PurchasePlan {
    pub currency_id: i64,
    pub amount: BigDecimal,
    pub paid_with: PaidWith,
    /// One each month.
    pub payment_count: u16,
}

impl PurchasePlan {
    /// Divides the amount as card installments are.
    fn parts(&self, decimal_places: i16) -> Result<Vec<BigDecimal>, BudgetError> {
        let parts = match self.payment_count {
            1 => validate_amount(&self.amount, decimal_places)
                .map(|()| vec![self.amount.clone()])
                .ok(),
            2..=Purchase::MAX_PAYMENTS => {
                split_principal(&self.amount, self.payment_count, decimal_places).ok()
            }
            _ => None,
        };
        parts.ok_or(BudgetError::InvalidInput)
    }
}

/// What a card adds to a purchase.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PurchaseCard {
    pub account_id: i64,
    pub name: String,
    pub currency_id: i64,
    pub settings: CardSettings,
    /// Today's. Below zero is what is owed.
    pub balance: BigDecimal,
}

#[derive(Clone, Debug)]
pub struct PurchasePreview {
    pub currency_id: i64,
    pub currency_code: String,
    pub reserve: BigDecimal,
    /// As in the outlook.
    pub closing_pending: bool,
    pub roles_missing: bool,
    /// The card it would be paid with, and what would be left of its credit limit.
    pub card: Option<(PurchaseCard, CreditImpact)>,
    pub months: Vec<PurchaseMonth>,
}

impl PurchasePreview {
    pub fn health_with(&self) -> Health {
        worst_health(self.months.iter().map(|m| &m.left_with), &self.reserve)
    }

    pub fn health_without(&self) -> Health {
        worst_health(self.months.iter().map(|m| &m.left_without), &self.reserve)
    }
}

/// From the current month until the last payment, or as far as the outlook if that is later.
/// Saves nothing.
pub async fn preview_purchase(
    store: &dyn BudgetStore,
    owner: i64,
    plan: PurchasePlan,
    now: DateTime<Utc>,
) -> Result<PurchasePreview, BudgetError> {
    let places = store.currency_places(plan.currency_id).await?;
    let parts = plan.parts(places)?;
    let card = match plan.paid_with {
        PaidWith::Money(_) => None,
        PaidWith::CreditCard { account_id, .. } => {
            Some(store.purchase_card(owner, account_id).await?)
        }
    };
    let outlook = store.outlook(owner, now).await?;
    let current = outlook.current.month;
    let purchase = match (&card, plan.paid_with) {
        (Some(card), PaidWith::CreditCard { bought, .. }) => {
            if card.currency_id != plan.currency_id {
                return Err(BudgetError::InvalidInput);
            }
            let due = payments_due(&card.settings, bought, plan.payment_count);
            let due = due.map_err(|_| BudgetError::InvalidInput)?;
            let payments = due.into_iter().zip(parts).collect();
            Purchase::with_card(plan.currency_id, outlook.today, bought, payments)?
        }
        (_, PaidWith::Money(first)) => {
            Purchase::with_money(plan.currency_id, current, first, parts)?
        }
        (None, PaidWith::CreditCard { .. }) => return Err(BudgetRefusal::AccountNotFound.into()),
    };
    let card = card.map(|card| {
        let after = &card.balance - &plan.amount;
        let impact = credit_impact(card.settings.credit_limit.as_ref(), &card.balance, &after);
        (card, impact)
    });
    let count = purchase.months_until_paid(current).max(OUTLOOK_MONTHS);
    let currency = purchase.currency_id;
    let figures = outlook.current.figures().remove(&currency);
    let figures = figures.unwrap_or_default();
    let mut months = vec![(current, figures.projected_money_left())];
    months.extend(outlook.months(count).iter().map(|ahead| {
        let left = ahead.figures.get(&currency).map(|f| f.money_left.clone());
        (ahead.month, left.unwrap_or_default())
    }));
    let codes = &outlook.current.currency_codes;
    Ok(PurchasePreview {
        currency_id: currency,
        currency_code: codes.get(&currency).cloned().unwrap_or_default(),
        reserve: figures.reserve,
        closing_pending: outlook.closing_pending(),
        roles_missing: outlook.roles_missing(),
        card,
        months: purchase.effect(months),
    })
}

/// `now` decides which month is current, in the user's saved time zone.
#[async_trait]
pub trait BudgetStore: TemplateStore {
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
    /// Never saves anything.
    async fn outlook(&self, owner: i64, now: DateTime<Utc>) -> Result<Outlook, BudgetError>;
    /// A credit card that can still be used, with its billing dates and limit.
    async fn purchase_card(&self, owner: i64, account_id: i64)
    -> Result<PurchaseCard, BudgetError>;
    /// Refuses a currency that is missing or no longer active.
    async fn currency_places(&self, currency_id: i64) -> Result<i16, BudgetError>;
    /// The started months before the current one, newest first.
    async fn past_months(
        &self,
        owner: i64,
        now: DateTime<Utc>,
    ) -> Result<Vec<BudgetMonth>, BudgetError>;
    async fn past_month(
        &self,
        owner: i64,
        month: BudgetMonth,
        now: DateTime<Utc>,
    ) -> Result<PastMonth, BudgetError>;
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
    /// Repeating a request with its key returns the first answer.
    async fn add_item(
        &self,
        owner: i64,
        key: &str,
        month: BudgetMonth,
        fields: ItemFields,
        now: DateTime<Utc>,
    ) -> Result<SavedItem, BudgetError>;
    async fn change_item(
        &self,
        owner: i64,
        item: SavedItem,
        patch: ItemPatch,
        scope: Scope,
        now: DateTime<Utc>,
    ) -> Result<SavedItem, BudgetError>;
    /// Removing an item again succeeds, so a lost answer can be retried.
    async fn remove_item(
        &self,
        owner: i64,
        item: SavedItem,
        scope: Scope,
        now: DateTime<Utc>,
    ) -> Result<(), BudgetError>;
    /// Moves unfinished items of earlier months to the current one, expected today: all or none.
    async fn carry_over(
        &self,
        owner: i64,
        month: BudgetMonth,
        items: Vec<SavedItem>,
        now: DateTime<Utc>,
    ) -> Result<Vec<SavedItem>, BudgetError>;
    /// Links part or all of a transaction to an item of any month. Repeating a request with
    /// its key returns the first answer: the link's ID.
    async fn add_link(
        &self,
        owner: i64,
        key: &str,
        transaction_id: i64,
        link: Link,
        final_payment: bool,
    ) -> Result<i64, BudgetError>;
    /// Works in any month. Removing a link again succeeds, so a lost answer can be retried.
    async fn remove_link(&self, owner: i64, link_id: i64) -> Result<(), BudgetError>;
    /// Newest first.
    async fn linkable_transactions(
        &self,
        owner: i64,
        item_id: i64,
        page: Page,
    ) -> Result<LinkablePage, BudgetError>;
    async fn transaction_links(
        &self,
        owner: i64,
        transaction_id: i64,
        now: DateTime<Utc>,
    ) -> Result<TransactionLinks, BudgetError>;
}

/// What repeats. A change here counts from the next month that is started.
#[async_trait]
pub trait TemplateStore: Send + Sync {
    /// By name.
    async fn templates(&self, owner: i64) -> Result<Vec<Template>, BudgetError>;
    /// Also adds its items to `month`, which must be the current one. Repeating a request with its
    /// key returns the first answer.
    async fn add_template(
        &self,
        owner: i64,
        key: &str,
        fields: TemplateFields,
        month: Option<BudgetMonth>,
        now: DateTime<Utc>,
    ) -> Result<SavedItem, BudgetError>;
    async fn change_template(
        &self,
        owner: i64,
        template: SavedItem,
        fields: TemplateFields,
    ) -> Result<SavedItem, BudgetError>;
    /// Keeps the items it already added. Stopping it again succeeds.
    async fn remove_template(&self, owner: i64, template: SavedItem) -> Result<(), BudgetError>;
}
