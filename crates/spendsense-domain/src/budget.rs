//! What a month's budget adds up to: money available, money still to come and go, and what is left.
//! Plans never move money. These figures come from balances, planned items and card bills.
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
    /// These accounts have no role yet, so the month cannot start.
    RolesRequired(Vec<i64>),
    /// Missing, removed or another user's.
    ItemNotFound,
    /// The item would not be expected in the month it belongs to.
    DateOutsideMonth,
    /// Hidden, of the other kind, or no longer active.
    CategoryUnavailable,
    VersionConflict,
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
    pub income_expected: BigDecimal,
    pub planned_expenses: BigDecimal,
    pub card_payments_due: BigDecimal,
}

impl MonthFigures {
    pub fn remaining_commitments(&self) -> BigDecimal {
        &self.planned_expenses + &self.card_payments_due
    }

    /// Negative when the plan needs more money than there will be.
    pub fn projected_money_left(&self) -> BigDecimal {
        &self.available_now + &self.income_expected - self.remaining_commitments()
    }
}

/// The month's figures by currency ID. Every currency that appears in the input gets an entry.
pub fn month_figures(
    month: BudgetMonth,
    accounts: &[AccountBalance],
    items: &[PlannedItem],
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
        let currency = figures.entry(item.currency_id).or_default();
        match (item.included, item.kind) {
            (true, ItemKind::Income) => currency.income_expected += &item.amount,
            (true, ItemKind::Expense) => currency.planned_expenses += &item.amount,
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
    fn item(kind: ItemKind, amount: &str) -> PlannedItem {
        PlannedItem {
            currency_id: MXN,
            kind,
            amount: money(amount),
            included: true,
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
        expense.included = false;
        income.included = false;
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
        dollars.currency_id = USD;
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
}
