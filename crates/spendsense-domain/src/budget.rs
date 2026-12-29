//! What a month's budget adds up to: money available, money still to come and go, and what is left.
//! Plans never move money. These figures come from balances, planned items and card bills.
use crate::billing::closing_in_month;
use bigdecimal::{BigDecimal, Zero};
use chrono::{Datelike, Months, NaiveDate};
use std::collections::BTreeMap;

/// A calendar month in the user's saved time zone. The caller turns an instant into a local date.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct BudgetMonth(NaiveDate);

impl BudgetMonth {
    /// `None` only for dates at the very limits of the calendar.
    pub fn containing(date: NaiveDate) -> Option<Self> {
        date.with_day(1).map(Self)
    }

    pub fn first_day(self) -> NaiveDate {
        self.0
    }

    pub fn contains(self, date: NaiveDate) -> bool {
        (date.year(), date.month()) == (self.0.year(), self.0.month())
    }

    /// The month whose account roles are copied when this one starts.
    pub fn previous(self) -> Option<Self> {
        self.0.checked_sub_months(Months::new(1)).map(Self)
    }

    pub fn next(self) -> Option<Self> {
        self.0.checked_add_months(Months::new(1)).map(Self)
    }

    /// Due this month, or due earlier and still waiting.
    fn has_reached(self, due_date: NaiveDate) -> bool {
        due_date < self.0 || self.contains(due_date)
    }
}

/// What an account's money is for in one month. Credit cards have no role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountRole {
    Available,
    Reserve,
    Excluded,
}

impl AccountRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::Reserve => "reserve",
            Self::Excluded => "excluded",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        [Self::Available, Self::Reserve, Self::Excluded]
            .into_iter()
            .find(|role| role.as_str() == name)
    }
}

/// Why a budget request is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BudgetRefusal {
    SetupRequired,
    AlreadySetUp,
    MonthNotCurrent,
    MonthExists,
    MonthNotStarted,
    /// Missing, another user's, or an account that cannot have a role.
    AccountNotFound,
    /// The first payment must be in the current month or one of the next `Purchase::MAX_WAIT`.
    PurchaseMonthOutOfRange,
    /// A card purchase must be made from today to `Purchase::MAX_WAIT` months from now.
    PurchaseDateOutOfRange,
    /// A purchase has 1 to `Purchase::MAX_PAYMENTS` payments.
    PurchasePaymentsOutOfRange,
    /// Not a month before the current one that was started.
    PastMonthNotFound,
    /// These accounts have no role yet, so the month cannot start.
    RolesRequired(Vec<i64>),
    /// Missing, removed or another user's.
    ItemNotFound,
    /// Not in an earlier month, or not unfinished.
    NothingToCarryOver,
    /// Missing, stopped or another user's.
    TemplateNotFound,
    /// The item has no template to change from now on.
    DoesNotRepeat,
    /// The item would not be expected in the month it belongs to.
    DateOutsideMonth,
    /// Hidden, of the other kind, or no longer active.
    CategoryUnavailable,
    VersionConflict,
    /// Missing, deleted or another user's.
    TransactionNotFound,
    /// Missing or another user's.
    LinkNotFound,
    /// A link is always above zero.
    LinkNotPositive,
    /// Not income for planned income or an expense for a planned expense, or another currency.
    LinkMismatch,
    /// This transaction and this item already have a link.
    AlreadyLinked,
    /// The transaction does not have that much left to link.
    LinkTooLarge,
    /// The type or currency of a transaction or an item cannot change while it has links.
    HasLinks,
    /// A transaction's amount cannot go below what its links use.
    AmountBelowLinks,
}

/// The month it is now for a user who has set up budgets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CurrentMonth {
    pub month: BudgetMonth,
    /// `None` until the month starts. Every role change adds one; items have their own.
    pub version: Option<i64>,
}

/// Setup happens once.
pub fn allow_setup(current: Option<CurrentMonth>) -> Result<(), BudgetRefusal> {
    current.map_or(Ok(()), |_| Err(BudgetRefusal::AlreadySetUp))
}

/// Only the current month can be used. Balances are today's, so figures for another month would
/// be wrong.
pub fn require_current(
    current: Option<CurrentMonth>,
    asked: BudgetMonth,
) -> Result<CurrentMonth, BudgetRefusal> {
    let current = current.ok_or(BudgetRefusal::SetupRequired)?;
    if current.month != asked {
        return Err(BudgetRefusal::MonthNotCurrent);
    }
    Ok(current)
}

impl CurrentMonth {
    pub fn allow_start(self) -> Result<(), BudgetRefusal> {
        self.version
            .map_or(Ok(()), |_| Err(BudgetRefusal::MonthExists))
    }

    /// `accounts` are the ones that can have a role.
    pub fn allow_role_change(
        self,
        expected_version: i64,
        account: i64,
        accounts: &[i64],
    ) -> Result<(), BudgetRefusal> {
        let version = self.version.ok_or(BudgetRefusal::MonthNotStarted)?;
        if !accounts.contains(&account) {
            return Err(BudgetRefusal::AccountNotFound);
        }
        require_version(version, expected_version)
    }

    /// Items belong to a month that has started, on one of its days.
    pub fn allow_item(self, expected_date: NaiveDate) -> Result<(), BudgetRefusal> {
        self.version.ok_or(BudgetRefusal::MonthNotStarted)?;
        if !self.month.contains(expected_date) {
            return Err(BudgetRefusal::DateOutsideMonth);
        }
        Ok(())
    }
}

impl CurrentMonth {
    /// Moves an unfinished item of an earlier month to this one.
    pub fn allow_carry_over(
        self,
        from: BudgetMonth,
        item: &ItemProgress,
    ) -> Result<(), BudgetRefusal> {
        self.version.ok_or(BudgetRefusal::MonthNotStarted)?;
        if from >= self.month || !item.is_unfinished() {
            return Err(BudgetRefusal::NothingToCarryOver);
        }
        Ok(())
    }
}

/// A change must be based on what is saved now, so it cannot undo one the user has not seen.
pub fn require_version(saved: i64, expected: i64) -> Result<(), BudgetRefusal> {
    if saved != expected {
        return Err(BudgetRefusal::VersionConflict);
    }
    Ok(())
}

/// Card debt is not money to plan with, and the dashboard leaves out inactive accounts too.
pub fn can_have_role(is_active: bool, is_credit_card: bool) -> bool {
    is_active && !is_credit_card
}

/// The roles a month starts with: last month's, replaced or completed by the user's choices.
/// Every account needs one. Accounts that are no longer in `accounts` are left behind.
pub fn starting_roles(
    accounts: &[i64],
    last_month: &BTreeMap<i64, AccountRole>,
    chosen: &BTreeMap<i64, AccountRole>,
) -> Result<BTreeMap<i64, AccountRole>, BudgetRefusal> {
    if chosen.keys().any(|id| !accounts.contains(id)) {
        return Err(BudgetRefusal::AccountNotFound);
    }
    let mut roles = BTreeMap::new();
    let mut missing = Vec::new();
    for id in accounts {
        match chosen.get(id).or_else(|| last_month.get(id)) {
            Some(role) => {
                roles.insert(*id, *role);
            }
            None => missing.push(*id),
        }
    }
    if missing.is_empty() {
        Ok(roles)
    } else {
        Err(BudgetRefusal::RolesRequired(missing))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    Income,
    Expense,
}

impl ItemKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Income => "income",
            Self::Expense => "expense",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        [Self::Income, Self::Expense]
            .into_iter()
            .find(|kind| kind.as_str() == name)
    }
}

#[derive(Clone, Debug)]
pub struct AccountBalance {
    pub currency_id: i64,
    pub balance: BigDecimal,
    /// `None` until the user chooses one. The balance is not counted until then.
    pub role: Option<AccountRole>,
}

#[derive(Clone, Debug)]
pub struct PlannedItem {
    pub currency_id: i64,
    pub kind: ItemKind,
    pub amount: BigDecimal,
    pub included: bool,
}

impl PlannedItem {
    /// Its links were made for this type and currency, so they must go before either changes.
    pub fn allow_change(&self, next: &Self, has_links: bool) -> Result<(), BudgetRefusal> {
        if has_links && (self.kind, self.currency_id) != (next.kind, next.currency_id) {
            return Err(BudgetRefusal::HasLinks);
        }
        Ok(())
    }
}

/// The day of the month something repeats on. It is kept apart from any item's date, so what is
/// planned for day 31 returns to it after a shorter month.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RepeatDay(u8);

impl RepeatDay {
    pub fn of(date: NaiveDate) -> Self {
        Self(date.day() as u8)
    }

    /// `None` when no month has that day.
    pub fn from_day(day: u8) -> Option<Self> {
        (1..=31).contains(&day).then_some(Self(day))
    }

    pub fn day(self) -> u8 {
        self.0
    }

    /// That day, or the last one of a shorter month.
    pub fn date_in(self, month: BudgetMonth) -> NaiveDate {
        // A `RepeatDay` is always from 1 to 31, so the month has a day for it.
        closing_in_month(month.first_day(), self.0).unwrap_or(month.first_day())
    }
}

/// When something repeats.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Schedule {
    Monthly(RepeatDay),
    /// Two items in each month, such as a salary on day 15 and on the last one.
    TwiceMonthly(RepeatDay, RepeatDay),
    /// Only in this month of the year, from 1 to 12.
    Yearly(u32, RepeatDay),
}

impl Schedule {
    /// From how it is written in requests and in the database. `None` when a part is missing, is
    /// not possible or does not belong to that rhythm.
    pub fn from_parts(
        every: &str,
        day: u8,
        second_day: Option<u8>,
        month: Option<u32>,
    ) -> Option<Self> {
        let day = RepeatDay::from_day(day)?;
        match (every, second_day, month) {
            ("month", None, None) => Some(Self::Monthly(day)),
            ("half_month", Some(second), None) => {
                Self::twice_monthly(day, RepeatDay::from_day(second)?)
            }
            ("year", None, Some(month @ 1..=12)) => Some(Self::Yearly(month, day)),
            _ => None,
        }
    }

    /// `None` when both days are the same.
    fn twice_monthly(first: RepeatDay, second: RepeatDay) -> Option<Self> {
        (first != second).then_some(Self::TwiceMonthly(first, second))
    }

    pub fn every(self) -> &'static str {
        match self {
            Self::Monthly(_) => "month",
            Self::TwiceMonthly(..) => "half_month",
            Self::Yearly(..) => "year",
        }
    }

    pub fn day(self) -> RepeatDay {
        match self {
            Self::Monthly(day) | Self::TwiceMonthly(day, _) | Self::Yearly(_, day) => day,
        }
    }

    pub fn second_day(self) -> Option<RepeatDay> {
        match self {
            Self::TwiceMonthly(_, second) => Some(second),
            Self::Monthly(_) | Self::Yearly(..) => None,
        }
    }

    pub fn month(self) -> Option<u32> {
        match self {
            Self::Yearly(month, _) => Some(month),
            Self::Monthly(_) | Self::TwiceMonthly(..) => None,
        }
    }

    /// The dates of its items in a month: none, one or two.
    pub fn dates_in(self, month: BudgetMonth) -> Vec<NaiveDate> {
        if self.month().is_some_and(|m| m != month.first_day().month()) {
            return Vec::new();
        }
        let days = std::iter::once(self.day()).chain(self.second_day());
        days.map(|day| day.date_in(month)).collect()
    }

    /// The same rhythm after one of its items moved to another day of its month for good. With two
    /// days, the one nearest to where the item was changes. `None` when both would be the same.
    pub fn moved(self, before: NaiveDate, after: NaiveDate) -> Option<Self> {
        let to = RepeatDay::of(after);
        match self {
            _ if before == after => Some(self),
            Self::Monthly(_) => Some(Self::Monthly(to)),
            Self::Yearly(month, _) => Some(Self::Yearly(month, to)),
            Self::TwiceMonthly(first, second) => {
                // Where each day falls in that month: day 31 can be the 28th.
                let month = BudgetMonth::containing(before)?;
                let distance = |day: RepeatDay| (day.date_in(month) - before).num_days().abs();
                if distance(first) <= distance(second) {
                    Self::twice_monthly(to, second)
                } else {
                    Self::twice_monthly(first, to)
                }
            }
        }
    }
}

/// For income, "paid" means received.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemStatus {
    Unpaid,
    PartiallyPaid,
    Paid,
}

impl ItemStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unpaid => "unpaid",
            Self::PartiallyPaid => "partially_paid",
            Self::Paid => "paid",
        }
    }
}

/// Which of the months an item was in a payment counts in: the one of the payment's own date. A date
/// outside them counts in the nearest one before it, or in the first. `months` are in order.
pub fn month_of_payment(months: &[BudgetMonth], date: NaiveDate) -> Option<BudgetMonth> {
    let reached = months.iter().rev().find(|month| month.0 <= date);
    reached.or(months.first()).copied()
}

/// An item and how much of its transactions belongs to it.
#[derive(Clone, Debug)]
pub struct ItemProgress {
    pub planned: PlannedItem,
    /// Can be more than planned, so a higher real cost stays visible.
    pub linked: BigDecimal,
    /// One of its payments was the final one, so nothing is left even if less than planned was paid.
    pub settled: bool,
}

impl ItemProgress {
    pub fn status(&self) -> ItemStatus {
        // First, because nothing can be left of the part that one month has.
        if self.left().is_zero() {
            ItemStatus::Paid
        } else if self.linked.is_zero() {
            ItemStatus::Unpaid
        } else {
            ItemStatus::PartiallyPaid
        }
    }

    /// What is still to be paid or received, never below zero.
    pub fn left(&self) -> BigDecimal {
        if self.settled {
            return BigDecimal::zero();
        }
        (&self.planned.amount - &self.linked).max(BigDecimal::zero())
    }

    /// The part of an item that belongs to one of the months it was in, with what was planned then:
    /// what the payments of the months before left, and the payments of this one.
    pub fn in_month(
        planned: PlannedItem,
        month: BudgetMonth,
        months: &[BudgetMonth],
        payments: &[Payment],
    ) -> Self {
        let mut before = Self {
            planned,
            linked: BigDecimal::zero(),
            settled: false,
        };
        let mut linked = BigDecimal::zero();
        let mut settled = false;
        for payment in payments {
            let counted = month_of_payment(months, payment.date);
            if counted.is_some_and(|counted| counted < month) {
                before.linked += &payment.amount;
                before.settled |= payment.is_final;
            } else if counted == Some(month) {
                linked += &payment.amount;
                settled |= payment.is_final;
            }
        }
        let amount = before.left();
        Self {
            planned: PlannedItem {
                amount,
                ..before.planned
            },
            linked,
            settled,
        }
    }

    /// Whether something was planned or paid. A month that an item was carried over to has nothing of
    /// it once payments with an older date cover the whole plan.
    pub fn has_amounts(&self) -> bool {
        !(self.planned.amount.is_zero() && self.linked.is_zero())
    }

    /// An excluded item is not waited for.
    pub fn is_unfinished(&self) -> bool {
        self.planned.included && !self.left().is_zero()
    }
}

/// What was paid or received for an item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Payment {
    /// Of the transaction, in the user's time zone.
    pub date: NaiveDate,
    /// The part that belongs to the item.
    pub amount: BigDecimal,
    pub is_final: bool,
}

/// The parts of a transaction that decide what it can be linked to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkSource {
    /// `None` for transfers and adjustments, which cannot be linked.
    pub kind: Option<ItemKind>,
    pub currency_id: i64,
    pub amount: BigDecimal,
}

/// How much of a transaction belongs to an item. It never moves money.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub item_id: i64,
    pub amount: BigDecimal,
}

impl LinkSource {
    /// What its links leave free.
    pub fn unlinked(&self, links: &[Link]) -> BigDecimal {
        &self.amount - links.iter().map(|link| &link.amount).sum::<BigDecimal>()
    }

    /// Whether some part of it can be linked to this item. `links` are the ones it already has. The
    /// categories may differ.
    pub fn fits(
        &self,
        links: &[Link],
        item_id: i64,
        item: &PlannedItem,
    ) -> Result<(), BudgetRefusal> {
        if (self.kind, self.currency_id) != (Some(item.kind), item.currency_id) {
            return Err(BudgetRefusal::LinkMismatch);
        }
        if links.iter().any(|link| link.item_id == item_id) {
            return Err(BudgetRefusal::AlreadyLinked);
        }
        if self.unlinked(links) <= BigDecimal::zero() {
            return Err(BudgetRefusal::LinkTooLarge);
        }
        Ok(())
    }

    pub fn allow_link(
        &self,
        links: &[Link],
        new: &Link,
        item: &PlannedItem,
    ) -> Result<(), BudgetRefusal> {
        if new.amount <= BigDecimal::zero() {
            return Err(BudgetRefusal::LinkNotPositive);
        }
        self.fits(links, new.item_id, item)?;
        if new.amount > self.unlinked(links) {
            return Err(BudgetRefusal::LinkTooLarge);
        }
        Ok(())
    }

    /// Whether the transaction can become `next`. Returns the new amount of its link when that must
    /// change too: one link for the whole transaction follows its amount.
    pub fn allow_change(
        &self,
        next: &Self,
        links: &[Link],
    ) -> Result<Option<BigDecimal>, BudgetRefusal> {
        if links.is_empty() {
            return Ok(None);
        }
        if (self.kind, self.currency_id) != (next.kind, next.currency_id) {
            return Err(BudgetRefusal::HasLinks);
        }
        if links.len() == 1 && self.unlinked(links).is_zero() {
            return Ok((self.amount != next.amount).then(|| next.amount.clone()));
        }
        if next.unlinked(links) < BigDecimal::zero() {
            return Err(BudgetRefusal::AmountBelowLinks);
        }
        Ok(None)
    }
}

/// A bill and what it still asks for: the unpaid part once closed, or the estimate while open.
#[derive(Clone, Debug)]
pub struct CardBill {
    pub due_date: NaiveDate,
    pub amount: BigDecimal,
}

#[derive(Clone, Debug)]
pub struct CardBills {
    pub currency_id: i64,
    /// Closed bills and the open one. The open bill's estimate already contains its installments,
    /// so never add the installment forecast to it.
    pub bills: Vec<CardBill>,
    /// Payments that reached the card but are not assigned to a bill. That money has left the bank.
    pub unassigned_payments: BigDecimal,
}

impl CardBills {
    /// What must still be paid on this card by the end of the month, including overdue bills.
    pub fn due_in(&self, month: BudgetMonth) -> BigDecimal {
        let due: BigDecimal = self
            .bills
            .iter()
            .filter(|bill| month.has_reached(bill.due_date))
            .map(|bill| &bill.amount)
            .sum();
        (due - &self.unassigned_payments).max(BigDecimal::zero())
    }
}

/// One currency's figures. Currencies are never converted or added together.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MonthFigures {
    pub available_now: BigDecimal,
    /// Shown on its own and never part of `projected_money_left`.
    pub reserve: BigDecimal,
    /// What is left to receive of the planned income.
    pub income_expected: BigDecimal,
    /// The full plan, also what is already paid.
    pub planned_expenses: BigDecimal,
    /// What is left to pay of the planned expenses.
    pub unpaid_expenses: BigDecimal,
    pub card_payments_due: BigDecimal,
}

impl MonthFigures {
    pub fn remaining_commitments(&self) -> BigDecimal {
        &self.unpaid_expenses + &self.card_payments_due
    }

    /// Negative when the plan needs more money than there will be.
    pub fn projected_money_left(&self) -> BigDecimal {
        &self.available_now + &self.income_expected - self.remaining_commitments()
    }

    pub fn health(&self) -> Health {
        Health::of(&self.projected_money_left(), &self.reserve)
    }
}

/// Whether the money of a month covers its plan, in one currency.
/// From best to worst.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Health {
    Covered,
    /// Only with money that was set aside.
    NeedsReserve,
    Short,
}

impl Health {
    pub fn of(money_left: &BigDecimal, reserve: &BigDecimal) -> Self {
        let zero = BigDecimal::zero();
        if *money_left >= zero {
            Self::Covered
        } else if money_left + reserve >= zero {
            Self::NeedsReserve
        } else {
            Self::Short
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Covered => "covered",
            Self::NeedsReserve => "needs_reserve",
            Self::Short => "short",
        }
    }
}

/// What is already known about one currency in a month to come.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AheadFigures {
    pub income: BigDecimal,
    pub expenses: BigDecimal,
    pub card_payments: BigDecimal,
    /// Starts from what the month before leaves.
    pub money_left: BigDecimal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonthAhead {
    pub month: BudgetMonth,
    /// By currency ID.
    pub figures: BTreeMap<i64, AheadFigures>,
}

/// The months after `current`, each starting from what the one before leaves. `repeating` gives what
/// repeats in a month. `cards` holds the bills that exist and those that later installments will be in.
pub fn months_ahead(
    current: BudgetMonth,
    figures: &BTreeMap<i64, MonthFigures>,
    repeating: impl Fn(BudgetMonth) -> Vec<PlannedItem>,
    cards: &[CardBills],
    count: usize,
) -> Vec<MonthAhead> {
    let mut before: BTreeMap<i64, AheadFigures> = BTreeMap::new();
    // Everything due so far, so that each bill counts in one month.
    let mut due_before: BTreeMap<i64, BigDecimal> = BTreeMap::new();
    for (currency, figures) in figures {
        let start = before.entry(*currency).or_default();
        start.money_left = figures.projected_money_left();
        due_before.insert(*currency, figures.card_payments_due.clone());
    }
    let later = std::iter::successors(current.next(), |month| month.next());
    let mut months = Vec::with_capacity(count);
    for month in later.take(count) {
        let mut figures: BTreeMap<i64, AheadFigures> = before
            .iter()
            .map(|(currency, before)| {
                let start = AheadFigures {
                    money_left: before.money_left.clone(),
                    ..Default::default()
                };
                (*currency, start)
            })
            .collect();
        for item in repeating(month) {
            let currency = figures.entry(item.currency_id).or_default();
            match item.kind {
                ItemKind::Income => currency.income += &item.amount,
                ItemKind::Expense => currency.expenses += &item.amount,
            }
        }
        let mut due: BTreeMap<i64, BigDecimal> = BTreeMap::new();
        for card in cards {
            *due.entry(card.currency_id).or_default() += card.due_in(month);
        }
        for (currency, due) in due {
            let before = due_before.insert(currency, due.clone()).unwrap_or_default();
            figures.entry(currency).or_default().card_payments = due - before;
        }
        for currency in figures.values_mut() {
            currency.money_left += &currency.income - &currency.expenses - &currency.card_payments;
        }
        before.clone_from(&figures);
        months.push(MonthAhead { month, figures });
    }
    months
}

/// A purchase the user is thinking about, and what is paid for it in which month.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Purchase {
    pub currency_id: i64,
    /// In order. Two bills of a card can be due in the same month.
    pub payments: Vec<(BudgetMonth, BigDecimal)>,
}

impl Purchase {
    pub const MAX_PAYMENTS: u16 = 24;
    /// How many months after the current one the purchase can start.
    pub const MAX_WAIT: u32 = 24;

    fn check_count(payments: usize) -> Result<(), BudgetRefusal> {
        if payments == 0 || payments > usize::from(Self::MAX_PAYMENTS) {
            return Err(BudgetRefusal::PurchasePaymentsOutOfRange);
        }
        Ok(())
    }

    /// Paid with money: one payment each month from `first`.
    pub fn with_money(
        currency_id: i64,
        current: BudgetMonth,
        first: BudgetMonth,
        payments: Vec<BigDecimal>,
    ) -> Result<Self, BudgetRefusal> {
        Self::check_count(payments.len())?;
        let last = current.0.checked_add_months(Months::new(Self::MAX_WAIT));
        if first < current || last.is_none_or(|last| first.0 > last) {
            return Err(BudgetRefusal::PurchaseMonthOutOfRange);
        }
        let months = std::iter::successors(Some(first), |month| month.next());
        Ok(Self {
            currency_id,
            payments: months.zip(payments).collect(),
        })
    }

    /// Paid with a card: each part leaves the bank when its bill is due. `payments` has those dates.
    pub fn with_card(
        currency_id: i64,
        today: NaiveDate,
        bought: NaiveDate,
        payments: Vec<(NaiveDate, BigDecimal)>,
    ) -> Result<Self, BudgetRefusal> {
        Self::check_count(payments.len())?;
        let last = today.checked_add_months(Months::new(Self::MAX_WAIT));
        if bought < today || last.is_none_or(|last| bought > last) {
            return Err(BudgetRefusal::PurchaseDateOutOfRange);
        }
        let payments = payments.into_iter();
        let payments = payments.filter_map(|(due, amount)| {
            let month = BudgetMonth::containing(due)?;
            Some((month, amount))
        });
        Ok(Self {
            currency_id,
            payments: payments.collect(),
        })
    }

    /// How many months after `current` its last payment is.
    pub fn months_until_paid(&self, current: BudgetMonth) -> usize {
        let last = self.payments.last().map_or(current, |(month, _)| *month);
        let later = std::iter::successors(Some(current), |month| month.next());
        later.take_while(|month| *month < last).count()
    }

    /// Each month with and without it. `months` are the money left in its currency without it, from
    /// the current month on.
    pub fn effect(&self, months: Vec<(BudgetMonth, BigDecimal)>) -> Vec<PurchaseMonth> {
        let mut paid = BigDecimal::zero();
        let months = months.into_iter().map(|(month, without)| {
            let now = self.payments.iter().filter(|(due, _)| *due == month);
            let payment: BigDecimal = now.map(|(_, amount)| amount).sum();
            paid += &payment;
            PurchaseMonth {
                month,
                payment,
                left_with: &without - &paid,
                left_without: without,
            }
        });
        months.collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PurchaseMonth {
    pub month: BudgetMonth,
    pub payment: BigDecimal,
    pub left_without: BigDecimal,
    pub left_with: BigDecimal,
}

/// The health of the worst of these months.
pub fn worst_health<'a>(
    money_left: impl Iterator<Item = &'a BigDecimal>,
    reserve: &BigDecimal,
) -> Health {
    let months = money_left.map(|left| Health::of(left, reserve));
    months.max().unwrap_or(Health::Covered)
}

/// How an earlier month turned out in one currency.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MonthResults {
    pub planned_income: BigDecimal,
    pub received: BigDecimal,
    pub planned_expenses: BigDecimal,
    pub paid: BigDecimal,
}

/// The totals of the included items, by currency ID.
pub fn month_results(items: &[ItemProgress]) -> BTreeMap<i64, MonthResults> {
    let mut results: BTreeMap<i64, MonthResults> = BTreeMap::new();
    for item in items.iter().filter(|item| item.planned.included) {
        let currency = results.entry(item.planned.currency_id).or_default();
        let (planned, linked) = match item.planned.kind {
            ItemKind::Income => (&mut currency.planned_income, &mut currency.received),
            ItemKind::Expense => (&mut currency.planned_expenses, &mut currency.paid),
        };
        *planned += &item.planned.amount;
        *linked += &item.linked;
    }
    results
}

/// The month's figures by currency ID. Every currency that appears in the input gets an entry.
pub fn month_figures(
    month: BudgetMonth,
    accounts: &[AccountBalance],
    items: &[ItemProgress],
    cards: &[CardBills],
) -> BTreeMap<i64, MonthFigures> {
    let mut figures: BTreeMap<i64, MonthFigures> = BTreeMap::new();
    for account in accounts {
        let currency = figures.entry(account.currency_id).or_default();
        match account.role {
            Some(AccountRole::Available) => currency.available_now += &account.balance,
            Some(AccountRole::Reserve) => currency.reserve += &account.balance,
            Some(AccountRole::Excluded) | None => {}
        }
    }
    for item in items {
        let planned = &item.planned;
        let currency = figures.entry(planned.currency_id).or_default();
        match (planned.included, planned.kind) {
            (true, ItemKind::Income) => currency.income_expected += item.left(),
            (true, ItemKind::Expense) => {
                currency.planned_expenses += &planned.amount;
                currency.unpaid_expenses += item.left();
            }
            (false, _) => {}
        }
    }
    for card in cards {
        figures
            .entry(card.currency_id)
            .or_default()
            .card_payments_due += card.due_in(month);
    }
    figures
}

#[cfg(test)]
mod tests {
    use super::*;

    const MXN: i64 = 1;
    const USD: i64 = 2;

    fn date(value: &str) -> NaiveDate {
        value.parse().unwrap()
    }
    fn money(value: &str) -> BigDecimal {
        value.parse().unwrap()
    }
    fn january() -> BudgetMonth {
        BudgetMonth::containing(date("2027-01-15")).unwrap()
    }
    fn account(currency_id: i64, balance: &str, role: Option<AccountRole>) -> AccountBalance {
        AccountBalance {
            currency_id,
            balance: money(balance),
            role,
        }
    }
    fn available(balance: &str) -> AccountBalance {
        account(MXN, balance, Some(AccountRole::Available))
    }
    fn item(kind: ItemKind, amount: &str) -> ItemProgress {
        linked(kind, amount, "0")
    }
    fn linked(kind: ItemKind, amount: &str, linked: &str) -> ItemProgress {
        ItemProgress {
            planned: PlannedItem {
                currency_id: MXN,
                kind,
                amount: money(amount),
                included: true,
            },
            linked: money(linked),
            settled: false,
        }
    }
    fn card(bills: &[(&str, &str)], unassigned: &str) -> CardBills {
        CardBills {
            currency_id: MXN,
            bills: bills
                .iter()
                .map(|(due, amount)| CardBill {
                    due_date: date(due),
                    amount: money(amount),
                })
                .collect(),
            unassigned_payments: money(unassigned),
        }
    }

    #[test]
    fn a_month_runs_from_its_first_to_its_last_day() {
        assert_eq!(january().first_day(), date("2027-01-01"));
        assert!(january().contains(date("2027-01-01")));
        assert!(january().contains(date("2027-01-31")));
        assert!(!january().contains(date("2026-12-31")));
        assert!(!january().contains(date("2027-02-01")));
        assert!(!january().contains(date("2026-01-15")));
        let december = BudgetMonth::containing(date("2026-12-31"));
        assert_eq!(january().previous(), december);
    }

    #[test]
    fn a_repeating_day_returns_after_a_shorter_month() {
        let month = |day| BudgetMonth::containing(date(day)).unwrap();
        for (planned, next, expected) in [
            ("2027-01-05", "2027-02-01", "2027-02-05"),
            ("2027-01-28", "2027-02-01", "2027-02-28"),
            ("2027-01-31", "2027-02-01", "2027-02-28"),
            ("2027-01-30", "2028-02-01", "2028-02-29"),
            ("2027-01-31", "2027-03-01", "2027-03-31"),
            ("2027-01-31", "2027-04-01", "2027-04-30"),
        ] {
            let repeated = RepeatDay::of(date(planned)).date_in(month(next));
            assert_eq!(repeated, date(expected), "{planned}");
        }
        assert_eq!(RepeatDay::from_day(31).map(RepeatDay::day), Some(31));
        assert_eq!(RepeatDay::from_day(0), None);
        assert_eq!(RepeatDay::from_day(32), None);
    }

    fn schedule(every: &str, day: u8, second: Option<u8>, month: Option<u32>) -> Schedule {
        Schedule::from_parts(every, day, second, month).unwrap()
    }

    #[test]
    fn each_rhythm_has_its_dates_in_a_month() {
        let month = |day| BudgetMonth::containing(date(day)).unwrap();
        let monthly = schedule("month", 31, None, None);
        let twice = schedule("half_month", 15, Some(31), None);
        let yearly = schedule("year", 29, None, Some(2));
        for (schedule, asked, expected) in [
            (monthly, "2027-02-01", vec!["2027-02-28"]),
            (twice, "2027-02-01", vec!["2027-02-15", "2027-02-28"]),
            (twice, "2027-03-01", vec!["2027-03-15", "2027-03-31"]),
            (yearly, "2027-02-01", vec!["2027-02-28"]),
            (yearly, "2028-02-01", vec!["2028-02-29"]),
            (yearly, "2027-03-01", vec![]),
        ] {
            let expected: Vec<_> = expected.into_iter().map(date).collect();
            assert_eq!(schedule.dates_in(month(asked)), expected, "{schedule:?}");
        }
    }

    #[test]
    fn a_schedule_needs_exactly_the_parts_of_its_rhythm() {
        for (every, day, second, month) in [
            ("month", 0, None, None),
            ("month", 32, None, None),
            ("month", 1, Some(15), None),
            ("month", 1, None, Some(1)),
            ("half_month", 1, None, None),
            ("half_month", 1, Some(32), None),
            ("half_month", 15, Some(15), None),
            ("half_month", 1, Some(15), Some(1)),
            ("year", 1, None, None),
            ("year", 1, None, Some(0)),
            ("year", 1, None, Some(13)),
            ("year", 1, Some(15), Some(1)),
            ("week", 1, None, None),
        ] {
            let parts = Schedule::from_parts(every, day, second, month);
            assert_eq!(parts, None, "{every} {day} {second:?} {month:?}");
        }
        for (every, second, month) in [
            ("month", None, None),
            ("half_month", Some(15), None),
            ("year", None, Some(12)),
        ] {
            let saved = schedule(every, 31, second, month);
            let day = saved.second_day().map(RepeatDay::day);
            assert_eq!(
                (saved.every(), saved.day().day(), day, saved.month()),
                (every, 31, second, month)
            );
        }
    }

    #[test]
    fn moving_an_item_for_good_moves_its_day() {
        let monthly = schedule("month", 31, None, None);
        let twice = |first, second| schedule("half_month", first, Some(second), None);
        let yearly = |day| schedule("year", day, None, Some(2));
        let (end, tenth) = ("2027-02-28", "2027-02-10");
        for (schedule, before, after, expected) in [
            // The same date keeps day 31 after a shorter month.
            (monthly, end, end, Some(monthly)),
            (monthly, end, tenth, Some(schedule("month", 10, None, None))),
            (yearly(28), end, tenth, Some(yearly(10))),
            (twice(15, 31), end, tenth, Some(twice(15, 10))),
            (twice(15, 31), "2027-02-14", tenth, Some(twice(10, 31))),
            // Day 31 is on the last day here, so that is the one that moves.
            (twice(25, 31), end, "2027-02-27", Some(twice(25, 27))),
            (
                twice(29, 31),
                "2027-04-30",
                "2027-04-20",
                Some(twice(29, 20)),
            ),
            // Two items on the same day are not twice a month.
            (twice(10, 31), end, tenth, None),
        ] {
            let moved = schedule.moved(date(before), date(after));
            assert_eq!(moved, expected, "{schedule:?} {before} {after}");
        }
    }

    #[test]
    fn only_unfinished_items_of_an_earlier_month_carry_over() {
        use BudgetRefusal::*;
        let february = BudgetMonth::containing(date("2027-02-10")).unwrap();
        let current = |version| CurrentMonth {
            month: february,
            version,
        };
        let partly = linked(ItemKind::Expense, "8000", "5000");
        let mut excluded = partly.clone();
        excluded.planned.included = false;
        let paid = linked(ItemKind::Income, "8000", "8500");
        for (version, from, item, expected) in [
            (Some(1), january(), &partly, Ok(())),
            (Some(1), january(), &excluded, Err(NothingToCarryOver)),
            (Some(1), january(), &paid, Err(NothingToCarryOver)),
            (Some(1), february, &partly, Err(NothingToCarryOver)),
            (None, january(), &partly, Err(MonthNotStarted)),
        ] {
            assert_eq!(current(version).allow_carry_over(from, item), expected);
        }
    }

    #[test]
    fn health_looks_at_the_money_left_and_then_at_the_reserve() {
        for (left, reserve, expected) in [
            ("0", "0", Health::Covered),
            ("-500", "500", Health::NeedsReserve),
            ("-500.01", "500", Health::Short),
            ("-1", "-5", Health::Short),
        ] {
            assert_eq!(Health::of(&money(left), &money(reserve)), expected);
        }
    }

    /// Each month's income, expenses, card payments and money left in pesos.
    fn ahead(repeating: &[ItemProgress], cards: &[CardBills], count: usize) -> Vec<[i64; 4]> {
        use bigdecimal::ToPrimitive;
        let figures = month_figures(january(), &[available("1000")], &[], cards);
        let repeating: Vec<_> = repeating.iter().map(|item| item.planned.clone()).collect();
        months_ahead(january(), &figures, |_| repeating.clone(), cards, count)
            .iter()
            .map(|month| {
                let f = &month.figures[&MXN];
                [&f.income, &f.expenses, &f.card_payments, &f.money_left]
                    .map(|amount| amount.to_i64().unwrap())
            })
            .collect()
    }

    #[test]
    fn each_month_ahead_starts_from_what_the_one_before_leaves() {
        let plan = [
            item(ItemKind::Income, "10000"),
            item(ItemKind::Expense, "8000"),
        ];
        let months = ahead(&plan, &[], 3);
        assert_eq!(
            months,
            [
                [10_000, 8_000, 0, 3_000],
                [10_000, 8_000, 0, 5_000],
                [10_000, 8_000, 0, 7_000]
            ]
        );
        let months = months_ahead(january(), &BTreeMap::new(), |_| vec![], &[], 2);
        let days: Vec<_> = months.iter().map(|m| m.month.first_day()).collect();
        assert_eq!(days, [date("2027-02-01"), date("2027-03-01")]);
        // Each month is asked for its own items.
        let march = |month: BudgetMonth| match month.first_day() == date("2027-03-01") {
            true => vec![item(ItemKind::Income, "500").planned],
            false => vec![],
        };
        let months = months_ahead(january(), &BTreeMap::new(), march, &[], 3);
        let income = |m: &MonthAhead| m.figures.get(&MXN).map(|f| f.income.clone());
        let incomes: Vec<_> = months.iter().map(income).collect();
        assert_eq!(incomes, [None, Some(money("500")), Some(money("0"))]);
    }

    #[test]
    fn each_card_bill_is_paid_in_one_month() {
        let installments = card(
            &[
                ("2027-01-20", "300"),
                ("2027-02-20", "300"),
                ("2027-03-20", "300"),
            ],
            "0",
        );
        // This month's is already in its figures.
        assert_eq!(
            ahead(&[], &[installments], 3),
            [[0, 0, 300, 400], [0, 0, 300, 100], [0, 0, 0, 100]]
        );
        // A payment without a bill lowers the first ones.
        let paid = card(&[("2027-02-20", "300"), ("2027-03-20", "300")], "400");
        assert_eq!(ahead(&[], &[paid], 2), [[0, 0, 0, 1_000], [0, 0, 200, 800]]);
    }

    fn purchase(first: &str, payments: &[&str]) -> Purchase {
        let first = BudgetMonth::containing(date(first)).unwrap();
        let payments = payments.iter().map(|amount| money(amount)).collect();
        Purchase::with_money(MXN, january(), first, payments).unwrap()
    }

    #[test]
    fn a_purchase_lowers_each_month_from_its_first_payment() {
        // 3,000 now and 1,000 more each month.
        let months = || {
            let months = std::iter::successors(Some(january()), |month| month.next());
            months
                .zip([3_000, 4_000, 5_000, 6_000].map(BigDecimal::from))
                .collect::<Vec<_>>()
        };
        for (purchase, expected, worst) in [
            (
                purchase("2027-01-01", &["2500"]),
                [500, 1_500, 2_500, 3_500],
                Health::Covered,
            ),
            (
                purchase("2027-02-01", &["2000", "2000", "2000"]),
                [3_000, 2_000, 1_000, 0],
                Health::Covered,
            ),
            // Later months are covered, but this one is not.
            (
                purchase("2027-01-01", &["3200"]),
                [-200, 800, 1_800, 2_800],
                Health::NeedsReserve,
            ),
            (
                purchase("2027-02-01", &["4501"]),
                [3_000, -501, 499, 1_499],
                Health::Short,
            ),
        ] {
            let effect = purchase.effect(months());
            let left: Vec<_> = effect.iter().map(|m| m.left_with.clone()).collect();
            assert_eq!(left, expected.map(BigDecimal::from));
            assert_eq!(worst_health(left.iter(), &money("500")), worst);
            let without: Vec<_> = effect
                .into_iter()
                .map(|m| (m.month, m.left_without))
                .collect();
            assert_eq!(without, months());
        }
    }

    #[test]
    fn a_purchase_starts_within_24_months() {
        let months =
            |first, payments: &[&str]| purchase(first, payments).months_until_paid(january());
        assert_eq!(months("2027-01-31", &["1"]), 0);
        assert_eq!(months("2027-02-01", &["1", "1", "1"]), 3);
        assert_eq!(months("2029-01-01", &["1"]), 24);
        for first in ["2029-02-01", "2026-12-31"] {
            let first = BudgetMonth::containing(date(first)).unwrap();
            let refused = Purchase::with_money(MXN, january(), first, vec![money("1")]);
            assert_eq!(refused, Err(BudgetRefusal::PurchaseMonthOutOfRange));
        }
        let today = date("2027-01-10");
        let bought = |day| Purchase::with_card(MXN, today, date(day), vec![(today, money("1"))]);
        assert!(bought("2027-01-10").is_ok() && bought("2029-01-10").is_ok());
        for day in ["2027-01-09", "2029-01-11"] {
            assert_eq!(bought(day), Err(BudgetRefusal::PurchaseDateOutOfRange));
        }
    }

    #[test]
    fn a_purchase_has_1_to_24_payments() {
        let today = date("2027-01-10");
        for (count, allowed) in [(0, false), (1, true), (24, true), (25, false)] {
            let cash = Purchase::with_money(MXN, january(), january(), vec![money("1"); count]);
            let card = Purchase::with_card(MXN, today, today, vec![(today, money("1")); count]);
            for result in [cash, card] {
                let refused = result.err();
                let expected = (!allowed).then_some(BudgetRefusal::PurchasePaymentsOutOfRange);
                assert_eq!(refused, expected, "{count}");
            }
        }
    }

    #[test]
    fn a_card_purchase_is_paid_when_its_bills_are_due() {
        // A bill that closes on January 31 and one on February 28 can both be due in March.
        let due = [
            ("2027-03-02", "100"),
            ("2027-03-30", "100"),
            ("2027-04-30", "50"),
        ];
        let due = due.map(|(day, amount)| (date(day), money(amount))).to_vec();
        let today = date("2027-01-10");
        let purchase = Purchase::with_card(MXN, today, today, due).unwrap();
        assert_eq!(purchase.months_until_paid(january()), 3);
        let months = std::iter::successors(Some(january()), |month| month.next());
        let effect = purchase.effect(months.take(4).map(|m| (m, money("1000"))).collect());
        let shown: Vec<_> = effect
            .into_iter()
            .map(|m| (m.payment, m.left_with))
            .collect();
        let expected = [("0", "1000"), ("0", "1000"), ("200", "800"), ("50", "750")];
        assert_eq!(
            shown,
            expected.map(|(paid, left)| (money(paid), money(left)))
        );
    }

    #[test]
    fn a_carried_item_counts_each_payment_in_one_month() {
        let months = [
            january(),
            BudgetMonth::containing(date("2027-02-01")).unwrap(),
        ];
        let part = |amount: &str, month, payments: &[(&str, &str)]| {
            let payments: Vec<_> = payments
                .iter()
                .map(|(day, amount)| Payment {
                    date: date(day),
                    amount: money(amount.trim_end_matches(" final")),
                    is_final: amount.ends_with(" final"),
                })
                .collect();
            let planned = item(ItemKind::Expense, amount).planned;
            ItemProgress::in_month(planned, month, &months, &payments)
        };
        let shown = |part: &ItemProgress| (part.planned.amount.clone(), part.linked.clone());
        // Rent of 8,000, with 5,000 paid in January and the rest in February.
        let paid = [("2027-01-10", "5000"), ("2027-02-03", "3000")];
        let first = part("8000", months[0], &paid);
        assert_eq!(shown(&first), (money("8000"), money("5000")));
        let second = part("8000", months[1], &paid);
        assert_eq!(shown(&second), (money("3000"), money("3000")));
        // All of it was really paid in January, or its plan was lowered since.
        let nothing_left = part("4000", months[1], &[("2027-01-30", "5000")]);
        assert_eq!(nothing_left.status(), ItemStatus::Paid);
        assert_eq!(shown(&nothing_left), (money("0"), money("0")));
        // The final payment was lower than planned, so nothing moved to February.
        let settled = [("2027-01-30", "7900 final")];
        let first = part("8000", months[0], &settled);
        assert_eq!(shown(&first), (money("8000"), money("7900")));
        assert_eq!(first.status(), ItemStatus::Paid);
        let second = part("8000", months[1], &settled);
        assert_eq!(shown(&second), (money("0"), money("0")));
        assert!(!second.has_amounts());
        let first = part("8000", months[0], &paid);
        assert!(!nothing_left.has_amounts());
        // Paid twice: nothing was planned any more, but the payment must stay visible.
        let twice = part(
            "8000",
            months[1],
            &[("2027-01-30", "8000"), ("2027-02-03", "10")],
        );
        assert_eq!(shown(&twice), (money("0"), money("10")));
        assert!(twice.has_amounts() && first.has_amounts());

        let mut excluded = linked(ItemKind::Expense, "50", "10");
        excluded.planned.included = false;
        let totals = month_results(&[first, excluded, linked(ItemKind::Income, "100", "120")]);
        let expected = MonthResults {
            planned_income: money("100"),
            received: money("120"),
            planned_expenses: money("8000"),
            paid: money("5000"),
        };
        assert_eq!(totals[&MXN], expected);
    }

    #[test]
    fn a_payment_counts_in_the_month_of_its_date() {
        let month = |day| BudgetMonth::containing(date(day)).unwrap();
        let (january, march) = (month("2027-01-01"), month("2027-03-01"));
        for (paid, expected) in [
            ("2026-12-30", january),
            ("2027-01-01", january),
            ("2027-01-31", january),
            // February was never started, or the item was still in January.
            ("2027-02-28", january),
            ("2027-03-01", march),
            ("2027-04-02", march),
        ] {
            let counted = month_of_payment(&[january, march], date(paid));
            assert_eq!(counted, Some(expected), "{paid}");
        }
        assert_eq!(month_of_payment(&[], date("2027-01-01")), None);
    }

    #[test]
    fn a_final_payment_leaves_nothing_to_pay() {
        let mut item = linked(ItemKind::Expense, "500", "450");
        assert_eq!((item.left(), item.is_unfinished()), (money("50"), true));
        item.settled = true;
        assert_eq!((item.left(), item.is_unfinished()), (money("0"), false));
        assert_eq!(item.status(), ItemStatus::Paid);
        // What was planned stays, next to what was really paid.
        let figures = month_figures(january(), &[available("1000")], &[item], &[]);
        let figures = &figures[&MXN];
        assert_eq!(figures.planned_expenses, money("500"));
        assert_eq!(figures.projected_money_left(), money("1000"));
    }

    #[test]
    fn projection_adds_income_and_subtracts_commitments() {
        let figures = month_figures(
            january(),
            &[available("20000")],
            &[
                item(ItemKind::Income, "10000"),
                item(ItemKind::Expense, "8000"),
            ],
            &[],
        );
        assert_eq!(figures[&MXN].projected_money_left(), money("22000"));
    }

    #[test]
    fn unplanned_spending_lowers_available_and_projected_money_equally() {
        let plan = [item(ItemKind::Expense, "8000")];
        let before = &month_figures(january(), &[available("20000")], &plan, &[])[&MXN];
        let after = &month_figures(january(), &[available("15000")], &plan, &[])[&MXN];
        let spent = money("5000");
        assert_eq!(&before.available_now - &after.available_now, spent);
        assert_eq!(
            before.projected_money_left() - after.projected_money_left(),
            spent
        );
        assert_eq!(
            before.remaining_commitments(),
            after.remaining_commitments()
        );
    }

    #[test]
    fn only_available_accounts_count_and_reserve_is_shown_apart() {
        let figures = month_figures(
            january(),
            &[
                available("700"),
                available("-100"),
                account(MXN, "1000", Some(AccountRole::Reserve)),
                account(MXN, "5000", Some(AccountRole::Excluded)),
                account(MXN, "9000", None),
            ],
            &[],
            &[],
        );
        assert_eq!(figures[&MXN].available_now, money("600"));
        assert_eq!(figures[&MXN].reserve, money("1000"));
        assert_eq!(figures[&MXN].projected_money_left(), money("600"));
    }

    #[test]
    fn excluded_items_count_nowhere() {
        let mut expense = item(ItemKind::Expense, "300");
        let mut income = item(ItemKind::Income, "200");
        expense.planned.included = false;
        income.planned.included = false;
        let figures = month_figures(january(), &[available("1000")], &[expense, income], &[]);
        assert_eq!(figures[&MXN].remaining_commitments(), money("0"));
        assert_eq!(figures[&MXN].income_expected, money("0"));
        assert_eq!(figures[&MXN].projected_money_left(), money("1000"));
    }

    #[test]
    fn a_plan_can_need_more_money_than_there_is() {
        let expenses = [item(ItemKind::Expense, "150.25")];
        let figures = month_figures(january(), &[available("100")], &expenses, &[]);
        assert_eq!(figures[&MXN].projected_money_left(), money("-50.25"));
    }

    #[test]
    fn bills_count_when_due_this_month_or_overdue() {
        let bills = card(
            &[
                ("2026-12-20", "1"),
                ("2027-01-01", "20"),
                ("2027-01-31", "300"),
                ("2027-02-01", "4000"),
            ],
            "0",
        );
        assert_eq!(bills.due_in(january()), money("321"));
    }

    #[test]
    fn unassigned_payments_lower_what_is_due_but_never_below_zero() {
        let due = |unassigned| card(&[("2027-01-10", "500")], unassigned).due_in(january());
        assert_eq!(due("0"), money("500"));
        assert_eq!(due("200"), money("300"));
        assert_eq!(due("500"), money("0"));
        assert_eq!(due("800"), money("0"));
    }

    #[test]
    fn extra_money_on_one_card_does_not_pay_another() {
        let cards = [
            card(&[("2027-01-10", "500")], "800"),
            card(&[("2027-01-10", "400")], "0"),
        ];
        let figures = month_figures(january(), &[available("1000")], &[], &cards);
        assert_eq!(figures[&MXN].card_payments_due, money("400"));
        assert_eq!(figures[&MXN].projected_money_left(), money("600"));
    }

    #[test]
    fn currencies_stay_separate() {
        let mut dollars = item(ItemKind::Expense, "30");
        dollars.planned.currency_id = USD;
        let mut dollar_card = card(&[("2027-01-10", "5")], "0");
        dollar_card.currency_id = USD;
        let figures = month_figures(
            january(),
            &[
                available("1000"),
                account(USD, "100", Some(AccountRole::Available)),
            ],
            &[dollars, item(ItemKind::Expense, "400")],
            &[dollar_card],
        );
        assert_eq!(figures.len(), 2);
        assert_eq!(figures[&MXN].projected_money_left(), money("600"));
        assert_eq!(figures[&USD].projected_money_left(), money("65"));
    }

    #[test]
    fn a_month_starts_with_last_months_roles_and_the_users_choices() {
        use AccountRole::*;
        let last_month = BTreeMap::from([(1, Available), (2, Reserve), (9, Available)]);
        let start = |chosen: &[(i64, AccountRole)]| {
            starting_roles(&[1, 2, 3], &last_month, &chosen.iter().copied().collect())
        };
        assert_eq!(start(&[]), Err(BudgetRefusal::RolesRequired(vec![3])));
        assert_eq!(
            start(&[(3, Excluded), (2, Available)]),
            Ok(BTreeMap::from([
                (1, Available),
                (2, Available),
                (3, Excluded)
            ]))
        );
        // Account 9 had a role last month but is no longer one of the user's active accounts.
        assert_eq!(
            start(&[(3, Excluded), (9, Reserve)]),
            Err(BudgetRefusal::AccountNotFound)
        );
    }

    #[test]
    fn budgets_are_set_up_once_and_only_the_current_month_is_used() {
        let january = BudgetMonth(date("2027-01-01"));
        let february = BudgetMonth(date("2027-02-01"));
        let waiting = CurrentMonth {
            month: january,
            version: None,
        };
        assert_eq!(allow_setup(None), Ok(()));
        assert_eq!(allow_setup(Some(waiting)), Err(BudgetRefusal::AlreadySetUp));
        let ask = |current, month| require_current(current, month);
        assert_eq!(ask(None, january), Err(BudgetRefusal::SetupRequired));
        assert_eq!(ask(Some(waiting), january), Ok(waiting));
        let refused = ask(Some(waiting), february);
        assert_eq!(refused, Err(BudgetRefusal::MonthNotCurrent));
    }

    #[test]
    fn a_month_starts_once_and_changes_need_its_version() {
        let month = BudgetMonth(date("2027-01-01"));
        let at = |version| CurrentMonth { month, version };
        assert_eq!(at(None).allow_start(), Ok(()));
        assert_eq!(at(Some(1)).allow_start(), Err(BudgetRefusal::MonthExists));
        let change =
            |version, expected, account| at(version).allow_role_change(expected, account, &[7]);
        assert_eq!(change(Some(2), 2, 7), Ok(()));
        assert_eq!(change(None, 1, 7), Err(BudgetRefusal::MonthNotStarted));
        assert_eq!(change(Some(2), 2, 8), Err(BudgetRefusal::AccountNotFound));
        assert_eq!(change(Some(2), 1, 7), Err(BudgetRefusal::VersionConflict));
        let add = |version, day| at(version).allow_item(date(day));
        assert_eq!(add(Some(1), "2027-01-31"), Ok(()));
        assert_eq!(add(None, "2027-01-31"), Err(BudgetRefusal::MonthNotStarted));
        let outside = Err(BudgetRefusal::DateOutsideMonth);
        assert_eq!(add(Some(1), "2027-02-01"), outside);
        assert_eq!(add(Some(1), "2026-12-31"), outside);
        assert!(can_have_role(true, false));
        assert!(!can_have_role(false, false) && !can_have_role(true, true));
    }

    #[test]
    fn an_item_is_paid_when_its_links_reach_the_plan() {
        use ItemStatus::*;
        let rent = |paid| {
            let item = linked(ItemKind::Expense, "8000", paid);
            (item.status(), item.left())
        };
        assert_eq!(rent("0"), (Unpaid, money("8000")));
        assert_eq!(rent("5000"), (PartiallyPaid, money("3000")));
        assert_eq!(rent("7999.99"), (PartiallyPaid, money("0.01")));
        assert_eq!(rent("8000.00"), (Paid, money("0")));
        assert_eq!(rent("8500"), (Paid, money("0")));
    }

    /// One currency's projection from the available balance and one item.
    fn projected(balance: &str, item: ItemProgress) -> BigDecimal {
        month_figures(january(), &[available(balance)], &[item], &[])[&MXN].projected_money_left()
    }

    #[test]
    fn a_linked_payment_counts_once() {
        use ItemKind::*;
        assert_eq!(
            projected("20000", item(Expense, "8000")),
            money("12000"),
            "before paying"
        );
        assert_eq!(
            projected("12000", linked(Expense, "8000", "8000")),
            money("12000")
        );
        assert_eq!(
            projected("12000", item(Expense, "8000")),
            money("4000"),
            "without a link"
        );
        assert_eq!(
            projected("11500", linked(Expense, "8000", "8500")),
            money("11500")
        );
        assert_eq!(projected("20000", item(Income, "10000")), money("30000"));
        assert_eq!(
            projected("30000", linked(Income, "10000", "10000")),
            money("30000")
        );
    }

    #[test]
    fn the_figures_keep_the_full_plan_apart_from_what_is_left() {
        let items = [
            linked(ItemKind::Expense, "8000", "5000"),
            linked(ItemKind::Expense, "100", "300"),
            linked(ItemKind::Income, "1000", "400"),
        ];
        let figures = &month_figures(january(), &[], &items, &[])[&MXN];
        assert_eq!(figures.planned_expenses, money("8100"));
        assert_eq!(figures.unpaid_expenses, money("3000"));
        assert_eq!(figures.remaining_commitments(), money("3000"));
        assert_eq!(figures.income_expected, money("600"));
    }

    #[test]
    fn a_purchase_on_a_card_counts_only_in_its_bill() {
        let phone = [linked(ItemKind::Expense, "900", "900")];
        let bill = [card(&[("2027-01-20", "300")], "0")];
        let figures = &month_figures(january(), &[available("1000")], &phone, &bill)[&MXN];
        assert_eq!(figures.remaining_commitments(), money("300"));
        assert_eq!(figures.projected_money_left(), money("700"));
    }

    fn source(kind: Option<ItemKind>, amount: &str) -> LinkSource {
        LinkSource {
            kind,
            currency_id: MXN,
            amount: money(amount),
        }
    }
    fn expense(amount: &str) -> LinkSource {
        source(Some(ItemKind::Expense), amount)
    }
    fn links(amounts: &[&str]) -> Vec<Link> {
        (1..)
            .zip(amounts)
            .map(|(item_id, amount)| Link {
                item_id,
                amount: money(amount),
            })
            .collect()
    }

    #[test]
    fn links_share_a_transaction_up_to_its_amount() {
        let plan = item(ItemKind::Expense, "50").planned;
        let add = |existing: &[&str], item_id, amount| {
            let new = Link {
                item_id,
                amount: money(amount),
            };
            expense("1000").allow_link(&links(existing), &new, &plan)
        };
        assert_eq!(add(&[], 9, "1000"), Ok(()));
        assert_eq!(add(&[], 9, "1000.01"), Err(BudgetRefusal::LinkTooLarge));
        assert_eq!(add(&["600"], 9, "400"), Ok(()));
        assert_eq!(
            add(&["600", "400"], 9, "1"),
            Err(BudgetRefusal::LinkTooLarge)
        );
        assert_eq!(add(&["600"], 1, "400"), Err(BudgetRefusal::AlreadyLinked));
        for amount in ["0", "-500"] {
            assert_eq!(add(&[], 9, amount), Err(BudgetRefusal::LinkNotPositive));
        }
    }

    #[test]
    fn only_income_and_expenses_of_the_items_type_and_currency_are_linked() {
        let plan = item(ItemKind::Income, "50").planned;
        let new = &links(&["10"])[0];
        let link = |source: LinkSource| source.allow_link(&[], new, &plan);
        assert_eq!(link(source(Some(ItemKind::Income), "10")), Ok(()));
        assert_eq!(link(expense("10")), Err(BudgetRefusal::LinkMismatch));
        assert_eq!(link(source(None, "10")), Err(BudgetRefusal::LinkMismatch));
        let mut dollars = source(Some(ItemKind::Income), "10");
        dollars.currency_id = USD;
        assert_eq!(link(dollars), Err(BudgetRefusal::LinkMismatch));
    }

    #[test]
    fn a_linked_transaction_changes_only_as_far_as_its_links_allow() {
        let change = |existing: &[&str], next: LinkSource| {
            expense("500").allow_change(&next, &links(existing))
        };
        assert_eq!(change(&["500"], expense("450")), Ok(Some(money("450"))));
        assert_eq!(change(&["500"], expense("700")), Ok(Some(money("700"))));
        assert_eq!(change(&["500"], expense("500.00")), Ok(None));
        assert_eq!(change(&["300"], expense("300")), Ok(None));
        let below = Err(BudgetRefusal::AmountBelowLinks);
        assert_eq!(change(&["300"], expense("299")), below);
        assert_eq!(change(&["300", "200"], expense("499")), below);
        assert_eq!(change(&["300", "200"], expense("600")), Ok(None));
        let has_links = Err(BudgetRefusal::HasLinks);
        assert_eq!(change(&["500"], source(None, "500")), has_links);
        let mut dollars = expense("500");
        dollars.currency_id = USD;
        assert_eq!(change(&["1"], dollars.clone()), has_links);
        assert_eq!(change(&[], dollars), Ok(None));
    }

    #[test]
    fn a_linked_item_keeps_its_type_and_currency_but_not_its_amount() {
        let plan = item(ItemKind::Expense, "500").planned;
        let mut dollars = plan.clone();
        dollars.currency_id = USD;
        let income = item(ItemKind::Income, "500").planned;
        for next in [&dollars, &income] {
            assert_eq!(plan.allow_change(next, true), Err(BudgetRefusal::HasLinks));
            assert_eq!(plan.allow_change(next, false), Ok(()));
        }
        let lower = item(ItemKind::Expense, "1").planned;
        assert_eq!(plan.allow_change(&lower, true), Ok(()));
    }
}
