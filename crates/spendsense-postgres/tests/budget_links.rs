//! Linking transactions to planned items, on a real database.
use bigdecimal::BigDecimal;
use chrono::{DateTime, Utc};
use spendsense_app::{
    account::{Accounts, CurrencySetup},
    budget::{AccountRole::Available, BudgetError::Refused, BudgetRefusal::*, Scope::*, *},
    credit_card::PlanInput,
    identity::{CompleteFields, Identity, IdentityStore},
    transaction::*,
};
use spendsense_postgres::{Postgres, open_first_statement};
use sqlx::PgPool;
use std::sync::Arc;

const PESOS: i64 = 1;
const DOLLARS: i64 = 2;
const JANUARY: &str = "2025-01-10T18:00:00Z";
const FEBRUARY: &str = "2025-02-10T18:00:00Z";

fn time(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
}
fn money(text: &str) -> BigDecimal {
    text.parse().unwrap()
}
fn january() -> BudgetMonth {
    BudgetMonth::containing("2025-01-01".parse().unwrap()).unwrap()
}

struct Fixture {
    db: Arc<Postgres>,
    pool: PgPool,
}

/// A user whose January has started with 20,000 pesos in the bank.
#[derive(Clone, Copy)]
struct Planner {
    id: i64,
    bank: i64,
    food: i64,
    salary: i64,
}

impl Fixture {
    async fn new(pool: PgPool) -> Self {
        let db = Arc::new(Postgres::from_pool(pool.clone()));
        db.migrate().await.unwrap();
        Self { db, pool }
    }

    async fn planner(&self, name: &str) -> Planner {
        let identity = Identity {
            issuer: "https://budgets.test/".into(),
            subject: name.into(),
        };
        let email = format!("{name}@example.com");
        let user = self.db.provision(&identity, &email).await.unwrap();
        let names = CompleteFields {
            username: name.into(),
            first_name: name.into(),
            last_name: "Test".into(),
        };
        self.db.complete(&identity, &names).await.unwrap();
        let mut pesos = CurrencySetup::zero(PESOS, true);
        pesos.opening_balance = 20_000.into();
        pesos.opening_balance_at = Some(time("2024-01-01T12:00:00Z"));
        let currencies = [pesos, CurrencySetup::zero(DOLLARS, false)];
        let accounts = Accounts::new(self.db.clone());
        let account = accounts.create(user.id, "Bank", None, 1, &currencies).await;
        let bank = account.unwrap().id;
        let setup = StartMonth::Setup {
            timezone: "America/Mexico_City".into(),
        };
        let roles = AccountRoles::from([(bank, Available)]);
        self.db
            .start_month(user.id, "setup", setup, roles, time(JANUARY))
            .await
            .unwrap();
        let category = async |name: &str| -> i64 {
            sqlx::query_scalar("SELECT id FROM category WHERE name=$1")
                .bind(name)
                .fetch_one(&self.pool)
                .await
                .unwrap()
        };
        Planner {
            id: user.id,
            bank,
            food: category("Food").await,
            salary: category("Salary").await,
        }
    }

    async fn plan(&self, user: Planner, kind: ItemKind, currency: i64, amount: &str) -> SavedItem {
        let fields = ItemFields {
            name: "Plan".into(),
            category_id: match kind {
                ItemKind::Income => user.salary,
                ItemKind::Expense => user.food,
            },
            expected_date: "2025-01-05".parse().unwrap(),
            planned: PlannedItem {
                currency_id: currency,
                kind,
                amount: money(amount),
                included: true,
            },
        };
        let key = self.free_key("budget_item").await;
        let saved = self
            .db
            .add_item(user.id, &key, january(), fields, time(JANUARY));
        saved.await.unwrap()
    }

    /// A key no earlier request used, from how many rows a table has.
    async fn free_key(&self, table: &str) -> String {
        let rows: i64 = sqlx::query_scalar(&format!("SELECT count(*) FROM {table}"))
            .fetch_one(&self.pool)
            .await
            .unwrap();
        format!("{table}-{rows}")
    }

    fn draft(&self, user: Planner, kind: TransactionType, amount: &str) -> TransactionDraft {
        TransactionDraft {
            account_id: user.bank,
            currency_id: PESOS,
            kind,
            category_id: match kind {
                TransactionType::Income => Some(user.salary),
                TransactionType::Expense => Some(user.food),
                _ => None,
            },
            adjustment_direction: (kind == TransactionType::Adjustment)
                .then_some(AdjustmentDirection::Decrease),
            amount: money(amount),
            // Before the month: links do not look at the date.
            transaction_date: time("2024-12-30T18:00:00Z"),
            description: "Payment".into(),
            notes: None,
        }
    }

    async fn record(&self, user: Planner, draft: TransactionDraft) -> i64 {
        let key = self.free_key("financial_transaction").await;
        let saved = self.db.create(user.id, &key, draft).await;
        saved.unwrap().id
    }

    async fn pay(&self, user: Planner, amount: &str) -> i64 {
        let draft = self.draft(user, TransactionType::Expense, amount);
        self.record(user, draft).await
    }

    async fn link(
        &self,
        user: Planner,
        key: &str,
        transaction: i64,
        item: SavedItem,
        amount: &str,
    ) -> Result<i64, BudgetError> {
        let link = Link {
            item_id: item.id,
            amount: money(amount),
        };
        self.db
            .add_link(user.id, key, transaction, link, false)
            .await
    }

    async fn month(&self, user: Planner) -> MonthBudget {
        let view = self
            .db
            .month_budget(user.id, january(), time(JANUARY))
            .await;
        view.unwrap()
    }

    /// The first item's status and what is left of it, then available and projected money in pesos.
    async fn shown(&self, user: Planner) -> (ItemStatus, BigDecimal, BigDecimal, BigDecimal) {
        let month = self.month(user).await;
        let item = month.items[0].progress();
        let figures = month.figures().remove(&PESOS).unwrap();
        let projected = figures.projected_money_left();
        (item.status(), item.left(), figures.available_now, projected)
    }

    async fn linkable(&self, user: Planner, item: SavedItem) -> Vec<(i64, BigDecimal)> {
        let page = Page {
            limit: 50,
            offset: 0,
        };
        let page = self.db.linkable_transactions(user.id, item.id, page).await;
        let transactions = page.unwrap().transactions.into_iter();
        transactions.map(|t| (t.id, t.unlinked)).collect()
    }

    async fn offered(
        &self,
        user: Planner,
        transaction: i64,
    ) -> Result<TransactionLinks, BudgetError> {
        self.db
            .transaction_links(user.id, transaction, time(JANUARY))
            .await
    }

    /// The IDs of the items a transaction can still be linked to.
    async fn items_for(&self, user: Planner, transaction: i64) -> Vec<i64> {
        let links = self.offered(user, transaction).await.unwrap();
        links.linkable.iter().map(|item| item.id).collect()
    }
}

#[sqlx::test(migrations = false)]
async fn a_linked_payment_is_counted_once(pool: PgPool) {
    use ItemStatus::*;
    let f = Fixture::new(pool).await;
    let user = f.planner("alice").await;
    let rent = f.plan(user, ItemKind::Expense, PESOS, "8000").await;
    let first = f.pay(user, "5000").await;
    let shown = |status, left, available, projected| {
        (status, money(left), money(available), money(projected))
    };
    // Without a link the payment counts twice.
    let before = shown(Unpaid, "8000", "15000", "7000");
    assert_eq!(f.shown(user).await, before);
    let link = f.link(user, "a", first, rent, "5000").await.unwrap();
    let partly = shown(PartiallyPaid, "3000", "15000", "12000");
    assert_eq!(f.shown(user).await, partly);
    let second = f.pay(user, "3500").await;
    f.link(user, "b", second, rent, "3500").await.unwrap();
    // 500 more than planned: that much less is left.
    let paid = shown(Paid, "0", "11500", "11500");
    assert_eq!(f.shown(user).await, paid);
    let month = f.month(user).await;
    let links: Vec<_> = month.items[0]
        .links
        .iter()
        .map(|l| (l.transaction_id, l.amount.clone(), l.on_card))
        .collect();
    assert_eq!(
        links,
        [
            (first, money("5000"), false),
            (second, money("3500"), false)
        ]
    );
    f.db.remove_link(user.id, link).await.unwrap();
    // The answer may have been lost, so the same request succeeds again.
    f.db.remove_link(user.id, link).await.unwrap();
    let after = shown(PartiallyPaid, "4500", "11500", "7000");
    assert_eq!(f.shown(user).await, after);
}

#[sqlx::test(migrations = false)]
async fn a_transaction_is_shared_up_to_its_amount(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let user = f.planner("alice").await;
    let one = f.plan(user, ItemKind::Expense, PESOS, "600").await;
    let other = f.plan(user, ItemKind::Expense, PESOS, "900").await;
    let third = f.plan(user, ItemKind::Expense, PESOS, "50").await;
    let paid = f.pay(user, "1000").await;
    assert_eq!(f.linkable(user, one).await, [(paid, money("1000"))]);
    let all = [one.id, other.id, third.id];
    assert_eq!(f.items_for(user, paid).await, all);
    f.link(user, "a", paid, one, "600").await.unwrap();
    assert_eq!(
        f.link(user, "b", paid, one, "1").await,
        Err(Refused(AlreadyLinked))
    );
    assert!(f.linkable(user, one).await.is_empty());
    assert_eq!(f.linkable(user, other).await, [(paid, money("400"))]);
    assert_eq!(f.items_for(user, paid).await, [other.id, third.id]);
    let more_decimals = f.link(user, "b", paid, other, "1.005").await;
    assert_eq!(more_decimals, Err(BudgetError::InvalidInput));
    assert_eq!(
        f.link(user, "b", paid, other, "0").await,
        Err(Refused(LinkNotPositive))
    );
    f.link(user, "b", paid, other, "400").await.unwrap();
    assert_eq!(
        f.link(user, "c", paid, third, "1").await,
        Err(Refused(LinkTooLarge))
    );
    assert!(f.linkable(user, third).await.is_empty());
    let links = f.offered(user, paid).await.unwrap();
    assert_eq!(links.unlinked, money("0"));
    assert!(links.linkable.is_empty());
    let items: Vec<_> = links
        .links
        .iter()
        .map(|l| (l.item_id, l.amount.clone(), l.month, l.item_removed))
        .collect();
    let expected = [
        (one.id, money("600"), january(), false),
        (other.id, money("400"), january(), false),
    ];
    assert_eq!(items, expected);
}

#[sqlx::test(migrations = false)]
async fn two_requests_cannot_use_the_same_money(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let user = f.planner("alice").await;
    let one = f.plan(user, ItemKind::Expense, PESOS, "1000").await;
    let other = f.plan(user, ItemKind::Expense, PESOS, "1000").await;
    let paid = f.pay(user, "1000").await;
    let (first, second) = tokio::join!(
        f.link(user, "a", paid, one, "1000"),
        f.link(user, "b", paid, other, "1000")
    );
    let refused = [first, second].into_iter().filter_map(Result::err);
    assert_eq!(refused.collect::<Vec<_>>(), [Refused(LinkTooLarge)]);
}

#[sqlx::test(migrations = false)]
async fn repeating_a_link_request_returns_the_first_answer(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let user = f.planner("alice").await;
    let item = f.plan(user, ItemKind::Expense, PESOS, "100").await;
    let paid = f.pay(user, "100").await;
    let (one, other) = tokio::join!(
        f.link(user, "a", paid, item, "60"),
        f.link(user, "a", paid, item, "60.00")
    );
    assert_eq!(one, other);
    let link = one.unwrap();
    assert_eq!(
        f.link(user, "a", paid, item, "61").await,
        Err(BudgetError::IdempotencyConflict)
    );
    f.db.remove_link(user.id, link).await.unwrap();
    // Also after it was removed, and without adding it again.
    assert_eq!(f.link(user, "a", paid, item, "60").await, Ok(link));
    assert!(f.month(user).await.items[0].links.is_empty());
}

#[sqlx::test(migrations = false)]
async fn only_matching_transactions_are_offered_and_linked(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let user = f.planner("alice").await;
    let other = f.planner("bob").await;
    let pesos = f.plan(user, ItemKind::Expense, PESOS, "100").await;
    let dollars = f.plan(user, ItemKind::Expense, DOLLARS, "100").await;
    let income = f.plan(user, ItemKind::Income, PESOS, "100").await;
    let older = f.pay(user, "10").await;
    let newer = f.pay(user, "20").await;
    let mut draft = f.draft(user, TransactionType::Income, "30");
    let received = f.record(user, draft).await;
    draft = f.draft(user, TransactionType::Adjustment, "40");
    let adjusted = f.record(user, draft).await;
    let foreign = f.pay(other, "50").await;
    let deleted = f.pay(user, "60").await;
    f.db.delete(user.id, deleted).await.unwrap();
    // Newest first; the two have the same date.
    let expenses = [(newer, money("20")), (older, money("10"))];
    assert_eq!(f.linkable(user, pesos).await, expenses);
    assert!(f.linkable(user, dollars).await.is_empty());
    assert_eq!(f.linkable(user, income).await, [(received, money("30"))]);
    assert_eq!(f.items_for(user, older).await, [pesos.id]);
    assert_eq!(f.items_for(user, received).await, [income.id]);
    assert!(f.items_for(user, adjusted).await.is_empty());
    // More than one group of transactions that do not fit is read to find the older ones.
    sqlx::query(
        "INSERT INTO financial_transaction(account_id,currency_id,category_id,type,amount,transaction_date,description)
         SELECT $1,$2,$3,'income',1,'2027-01-05T12:00:00Z','Many' FROM generate_series(1,450)",
    )
    .bind(user.bank)
    .bind(PESOS)
    .bind(user.salary)
    .execute(&f.pool)
    .await
    .unwrap();
    assert_eq!(f.linkable(user, pesos).await, expenses);
    let page = |limit, offset| {
        let page = Page { limit, offset };
        f.db.linkable_transactions(user.id, pesos.id, page)
    };
    let first = page(1, 0).await.unwrap();
    assert_eq!((first.transactions[0].id, first.has_more), (newer, true));
    let last = page(1, 1).await.unwrap();
    assert_eq!((last.transactions[0].id, last.has_more), (older, false));
    for (transaction, item, refusal) in [
        (older, dollars, LinkMismatch),
        (older, income, LinkMismatch),
        (received, pesos, LinkMismatch),
        (adjusted, pesos, LinkMismatch),
        (foreign, pesos, TransactionNotFound),
        (deleted, pesos, TransactionNotFound),
    ] {
        let refused = f.link(user, "k", transaction, item, "1").await;
        assert_eq!(refused, Err(Refused(refusal)));
    }
    let opening = "SELECT id FROM financial_transaction WHERE is_opening_balance AND account_id=$1";
    let opening: i64 = sqlx::query_scalar(opening)
        .bind(user.bank)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    let refused = f.link(user, "k", opening, pesos, "1").await;
    assert_eq!(refused, Err(Refused(LinkMismatch)));
    f.link(user, "k", received, income, "30").await.unwrap();
    let figures = f.month(user).await.figures().remove(&PESOS).unwrap();
    assert_eq!(figures.income_expected, money("70"));
}

#[sqlx::test(migrations = false)]
async fn users_never_reach_each_others_links(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let (alice, bob) = (f.planner("alice").await, f.planner("bob").await);
    let hers = f.plan(alice, ItemKind::Expense, PESOS, "100").await;
    let paid = f.pay(alice, "100").await;
    let link = f.link(alice, "a", paid, hers, "100").await.unwrap();
    let his_payment = f.pay(bob, "100").await;
    assert_eq!(
        f.link(bob, "a", his_payment, hers, "1").await,
        Err(Refused(ItemNotFound))
    );
    assert_eq!(
        f.db.remove_link(bob.id, link).await,
        Err(Refused(LinkNotFound))
    );
    let links = f.offered(bob, paid).await;
    assert_eq!(links.unwrap_err(), Refused(TransactionNotFound));
    let page = Page {
        limit: 1,
        offset: 0,
    };
    let offered = f.db.linkable_transactions(bob.id, hers.id, page).await;
    assert_eq!(offered.unwrap_err(), Refused(ItemNotFound));
    assert_eq!(f.month(alice).await.items[0].links.len(), 1);
}

#[sqlx::test(migrations = false)]
async fn a_linked_item_can_change_its_plan_or_be_removed(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let user = f.planner("alice").await;
    let item = f.plan(user, ItemKind::Expense, PESOS, "100").await;
    let other = f.plan(user, ItemKind::Expense, PESOS, "100").await;
    let paid = f.pay(user, "80").await;
    let link = f.link(user, "a", paid, item, "80").await.unwrap();
    let change = |item, patch| {
        f.db.change_item(user.id, item, patch, ThisMonth, time(JANUARY))
    };
    let to_dollars = ItemPatch {
        currency_id: Some(DOLLARS),
        ..Default::default()
    };
    let to_income = ItemPatch {
        kind: Some(ItemKind::Income),
        category_id: Some(user.salary),
        ..Default::default()
    };
    for patch in [to_dollars.clone(), to_income] {
        assert_eq!(change(item, patch).await, Err(Refused(HasLinks)));
    }
    let lower = ItemPatch {
        amount: Some(money("80")),
        ..Default::default()
    };
    // Linking does not change the item's version.
    let item = change(item, lower).await.unwrap();
    assert_eq!(f.shown(user).await.0, ItemStatus::Paid);
    let raise = ItemPatch {
        amount: Some(money("100")),
        ..Default::default()
    };
    let item = change(item, raise).await.unwrap();
    assert_eq!(f.shown(user).await.0, ItemStatus::PartiallyPaid);
    f.db.remove_item(user.id, item, ThisMonth, time(JANUARY))
        .await
        .unwrap();
    // The link of a removed item still uses the transaction, until it is removed there.
    assert_eq!(
        f.link(user, "b", paid, other, "1").await,
        Err(Refused(LinkTooLarge))
    );
    let links = f.offered(user, paid).await.unwrap();
    assert_eq!(
        (links.links[0].id, links.links[0].item_removed),
        (link, true)
    );
    f.db.remove_link(user.id, link).await.unwrap();
    assert_eq!(
        f.link(user, "b", paid, item, "1").await,
        Err(Refused(ItemNotFound))
    );
    let link = f.link(user, "b", paid, other, "80").await.unwrap();
    f.db.remove_link(user.id, link).await.unwrap();
    change(other, to_dollars).await.unwrap();
}

#[sqlx::test(migrations = false)]
async fn a_late_payment_is_linked_to_an_item_of_an_earlier_month(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let user = f.planner("alice").await;
    let item = f.plan(user, ItemKind::Expense, PESOS, "100").await;
    let february = "2025-02-01".parse().unwrap();
    let start = StartMonth::Current(BudgetMonth::containing(february).unwrap());
    let roles = AccountRoles::new();
    let started =
        f.db.start_month(user.id, "february", start, roles, time(FEBRUARY));
    started.await.unwrap();
    let late = f.pay(user, "60").await;
    assert_eq!(f.linkable(user, item).await, [(late, money("60"))]);
    let link = f.link(user, "a", late, item, "60").await.unwrap();
    let draft = f.draft(user, TransactionType::Expense, "40");
    f.pay_item(user, "k", draft, Some(item.id)).await.unwrap();
    // The view is January's, where the item is.
    assert_eq!(f.shown(user).await.0, ItemStatus::Paid);
    // Its plan can no longer change.
    let change = f.db.change_item(
        user.id,
        item,
        ItemPatch::default(),
        Scope::ThisMonth,
        time(FEBRUARY),
    );
    assert_eq!(change.await, Err(Refused(MonthNotCurrent)));
    f.db.remove_link(user.id, link).await.unwrap();
    let links = f.offered(user, late).await.unwrap();
    assert_eq!((links.links.len(), links.unlinked), (0, money("60")));
}

impl Fixture {
    /// Records an expense and links it to an item in one request.
    async fn pay_item(
        &self,
        user: Planner,
        key: &str,
        draft: TransactionDraft,
        item_id: Option<i64>,
    ) -> Result<Transaction, TransactionError> {
        let create = TransactionCreate {
            fields: draft,
            installment_plan: None,
            budget_item_id: item_id,
            final_payment: false,
        };
        self.db.create_with_plan(user.id, key, create).await
    }

    async fn transactions(&self, user: Planner) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM financial_transaction WHERE account_id=$1")
            .bind(user.bank)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }
}

#[sqlx::test(migrations = false)]
async fn a_payment_and_its_link_are_saved_together_and_once(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let user = f.planner("alice").await;
    let item = f.plan(user, ItemKind::Expense, PESOS, "500").await;
    let before = f.transactions(user).await;
    let draft = || f.draft(user, TransactionType::Expense, "500");
    let pay = |item| f.pay_item(user, "k", draft(), item);
    let (one, other) = tokio::join!(pay(Some(item.id)), pay(Some(item.id)));
    let paid = one.unwrap();
    assert_eq!(other.unwrap().id, paid.id);
    assert_eq!(f.transactions(user).await, before + 1);
    let links = f.month(user).await.items[0].links.clone();
    assert_eq!((links.len(), links[0].transaction_id), (1, paid.id));
    assert_eq!(links[0].amount, money("500"));
    // The item is part of the request.
    assert_eq!(
        pay(None).await.unwrap_err(),
        TransactionError::IdempotencyConflict
    );
    // A retry after the link was removed does not add it again.
    f.db.remove_link(user.id, links[0].id).await.unwrap();
    assert_eq!(pay(Some(item.id)).await.unwrap().id, paid.id);
    assert!(f.month(user).await.items[0].links.is_empty());
}

#[sqlx::test(migrations = false)]
async fn a_payment_that_cannot_be_linked_is_not_saved(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let (user, other) = (f.planner("alice").await, f.planner("bob").await);
    let item = f.plan(user, ItemKind::Expense, PESOS, "500").await;
    let income = f.plan(user, ItemKind::Income, PESOS, "500").await;
    let removed = f.plan(user, ItemKind::Expense, PESOS, "500").await;
    f.db.remove_item(user.id, removed, ThisMonth, time(JANUARY))
        .await
        .unwrap();
    let foreign = f.plan(other, ItemKind::Expense, PESOS, "500").await;
    let before = f.transactions(user).await;
    let draft = || f.draft(user, TransactionType::Expense, "500");
    for (item, refusal) in [
        (removed, ItemNotFound),
        (foreign, ItemNotFound),
        (income, LinkMismatch),
    ] {
        let refused = f.pay_item(user, "k", draft(), Some(item.id)).await;
        assert_eq!(refused.unwrap_err(), TransactionError::Budget(refusal));
    }
    assert_eq!(f.transactions(user).await, before);
    // The key is still free.
    let paid = f.pay_item(user, "k", draft(), Some(item.id)).await;
    paid.unwrap();
}

#[sqlx::test(migrations = false)]
async fn links_follow_changes_to_their_transaction(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let user = f.planner("alice").await;
    let rent = f.plan(user, ItemKind::Expense, PESOS, "500").await;
    let other = f.plan(user, ItemKind::Expense, PESOS, "500").await;
    let paid = f.pay(user, "500").await;
    let linked = f.link(user, "a", paid, rent, "500").await.unwrap();
    let change = |patch: TransactionPatch| f.db.update(user.id, paid, patch);
    let amount = |amount: &str| TransactionPatch {
        amount: Some(money(amount)),
        ..Default::default()
    };
    change(amount("450")).await.unwrap();
    let (status, left, ..) = f.shown(user).await;
    assert_eq!((status, left), (ItemStatus::PartiallyPaid, money("50")));
    let to_dollars = TransactionPatch {
        currency_id: Some(DOLLARS),
        ..Default::default()
    };
    let to_income = TransactionPatch {
        kind: Some(TransactionType::Income),
        category_id: NullablePatch::Set(Some(user.salary)),
        ..Default::default()
    };
    let to_adjustment = TransactionPatch {
        kind: Some(TransactionType::Adjustment),
        category_id: NullablePatch::Set(None),
        adjustment_direction: NullablePatch::Set(Some(AdjustmentDirection::Decrease)),
        ..Default::default()
    };
    for patch in [to_dollars.clone(), to_income, to_adjustment] {
        let refused = change(patch).await.unwrap_err();
        assert_eq!(refused, TransactionError::Budget(HasLinks));
    }
    // Partly linked, or shared: the links stay as they are.
    f.db.remove_link(user.id, linked).await.unwrap();
    f.link(user, "b", paid, rent, "200").await.unwrap();
    f.link(user, "c", paid, other, "100").await.unwrap();
    let refused = change(amount("299")).await.unwrap_err();
    assert_eq!(refused, TransactionError::Budget(AmountBelowLinks));
    change(amount("300")).await.unwrap();
    change(amount("800")).await.unwrap();
    let links = f.offered(user, paid).await.unwrap();
    assert_eq!(links.unlinked, money("500"));
    f.db.delete(user.id, paid).await.unwrap();
    let month = f.month(user).await;
    assert!(month.items.iter().all(|item| item.links.is_empty()));
    assert_eq!(f.shown(user).await.0, ItemStatus::Unpaid);
    // Without links, everything can change.
    let free = f.pay(user, "10").await;
    f.db.update(user.id, free, to_dollars).await.unwrap();
}

#[sqlx::test(migrations = false)]
async fn a_link_and_a_lower_amount_cannot_both_be_saved(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let user = f.planner("alice").await;
    let item = f.plan(user, ItemKind::Expense, PESOS, "500").await;
    let paid = f.pay(user, "100").await;
    let lower = TransactionPatch {
        amount: Some(money("50")),
        ..Default::default()
    };
    let (link, change) = tokio::join!(
        f.link(user, "a", paid, item, "60"),
        f.db.update(user.id, paid, lower)
    );
    match (link, change) {
        (Ok(_), Err(refused)) => assert_eq!(refused, TransactionError::Budget(AmountBelowLinks)),
        (Err(refused), Ok(_)) => assert_eq!(refused, Refused(LinkTooLarge)),
        both => panic!("one of the two must be refused: {both:?}"),
    }
}

#[sqlx::test(migrations = false)]
async fn a_card_purchase_in_installments_is_counted_once(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let user = f.planner("alice").await;
    let phone = f.plan(user, ItemKind::Expense, PESOS, "900").await;
    // Its first bill closes on January 20 and is due on January 30.
    let mut tx = f.pool.begin().await.unwrap();
    let card: i64 = sqlx::query_scalar("INSERT INTO account(name,account_type_id,person_id) SELECT 'Card',t.id,p.id FROM account_type t CROSS JOIN person p WHERE t.category='credit' AND p.user_id=$1 AND p.is_self RETURNING account.id")
        .bind(user.id).fetch_one(&mut *tx).await.unwrap();
    for sql in [
        "INSERT INTO account_currency(account_id,currency_id,is_primary) VALUES($1,1,true)",
        "INSERT INTO credit_card_settings(account_id,credit_limit,closing_day,due_days_after_close,billing_timezone,created_at) VALUES($1,20000,20,10,'America/Mexico_City','2025-01-10T18:00:00Z')",
    ] {
        sqlx::query(sql).bind(card).execute(&mut *tx).await.unwrap();
    }
    open_first_statement(&mut tx, user.id, card).await.unwrap();
    tx.commit().await.unwrap();
    let mut fields = f.draft(user, TransactionType::Expense, "900");
    fields.account_id = card;
    fields.transaction_date = time("2025-01-15T18:00:00Z");
    let purchase = TransactionCreate {
        fields,
        installment_plan: Some(PlanInput {
            installment_count: 3,
            first_billing_date: None,
            expected_settings_version: 1,
        }),
        budget_item_id: Some(phone.id),
        final_payment: false,
    };
    f.db.create_with_plan(user.id, "phone", purchase)
        .await
        .unwrap();
    let month = f.month(user).await;
    assert_eq!(month.items[0].bought_on_card(), money("900"));
    assert_eq!(f.shown(user).await.1, money("0"));
    let figures = month.figures().remove(&PESOS).unwrap();
    assert_eq!(figures.card_payments_due, money("300"));
    assert_eq!(figures.projected_money_left(), money("19700"));
}

#[sqlx::test(migrations = false)]
async fn an_unfinished_item_moves_to_the_new_month_with_its_payments(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let (user, other) = (f.planner("alice").await, f.planner("bob").await);
    let rent = f.plan(user, ItemKind::Expense, PESOS, "8000").await;
    let paid = f.plan(user, ItemKind::Expense, PESOS, "100").await;
    let excluded = f.plan(user, ItemKind::Expense, PESOS, "70").await;
    let phone = f.plan(user, ItemKind::Expense, PESOS, "30").await;
    // As if the rent came from a template.
    let schedule = Schedule::from_parts("month", 5, None, None).unwrap();
    let repeats = TemplateFields {
        name: "Rent".into(),
        category_id: user.food,
        currency_id: PESOS,
        kind: ItemKind::Expense,
        amount: money("8000"),
        schedule,
    };
    let added =
        f.db.add_template(user.id, "rent", repeats, None, time(JANUARY));
    let template = added.await.unwrap();
    sqlx::query("UPDATE budget_item SET template_id=$1 WHERE id=$2")
        .bind(template.id)
        .bind(rent.id)
        .execute(&f.pool)
        .await
        .unwrap();
    let change = |item, patch| {
        f.db.change_item(user.id, item, patch, Scope::ThisMonth, time(JANUARY))
    };
    let exclude = ItemPatch {
        included: Some(false),
        ..Default::default()
    };
    let excluded = change(excluded, exclude).await.unwrap();
    let payment = f.pay(user, "5100").await;
    f.link(user, "a", payment, rent, "5000").await.unwrap();
    f.link(user, "b", payment, paid, "100").await.unwrap();

    let february = BudgetMonth::containing("2025-02-01".parse().unwrap()).unwrap();
    let carry_all = |user: Planner, items: &[SavedItem]| {
        f.db.carry_over(user.id, february, items.to_vec(), time(FEBRUARY))
    };
    let carry = async |user: Planner, item| carry_all(user, &[item]).await.map(|moved| moved[0]);
    assert_eq!(carry(user, rent).await, Err(Refused(MonthNotStarted)));
    let start = async |month: BudgetMonth, key: &str, now: &str| {
        let start = StartMonth::Current(month);
        let started =
            f.db.start_month(user.id, key, start, AccountRoles::new(), time(now));
        started.await.unwrap();
    };
    start(february, "february", FEBRUARY).await;
    let view = async || {
        let view = f.db.month_budget(user.id, february, time(FEBRUARY));
        view.await.unwrap()
    };
    let names = |items: &[BudgetItem]| items.iter().map(|i| i.id).collect::<Vec<_>>();
    let before = view().await;
    assert_eq!(names(&before.unfinished), [rent.id, phone.id]);
    // A late payment can still be linked to what January left.
    let own = before.items[0].id;
    let late = f.pay(user, "10").await;
    let offered = f.db.transaction_links(user.id, late, time(FEBRUARY));
    let offered = offered.await.unwrap().linkable;
    let offered: Vec<_> = offered.iter().map(|i| (i.id, i.month)).collect();
    let late_items = [(rent.id, january()), (phone.id, january())];
    assert_eq!(offered, [&[(own, february)], &late_items[..]].concat());
    assert_eq!(before.unfinished[0].progress().left(), money("3000"));
    // Only February's own rent counts so far: 14,900 in the bank less 8,000.
    let left = |view: &MonthBudget| view.figures()[&PESOS].projected_money_left();
    assert_eq!(left(&before), money("6900"));

    assert_eq!(carry(user, paid).await, Err(Refused(NothingToCarryOver)));
    assert_eq!(
        carry(user, excluded).await,
        Err(Refused(NothingToCarryOver))
    );
    assert_eq!(carry(other, rent).await, Err(Refused(ItemNotFound)));
    // One that cannot move keeps the others where they are.
    assert_eq!(
        carry_all(user, &[phone, rent, paid]).await,
        Err(Refused(NothingToCarryOver))
    );
    assert_eq!(names(&view().await.unfinished), [rent.id, phone.id]);
    let (one, two) = tokio::join!(
        carry_all(user, &[rent, phone]),
        carry_all(user, &[rent, phone])
    );
    let results = [one, two];
    let moved = results.iter().find_map(|r| r.as_ref().ok()).unwrap();
    assert_eq!([moved[0].id, moved[1].id], [rent.id, phone.id]);
    let moved = moved[0];
    assert!(results.contains(&Err(Refused(VersionConflict))));

    // The late payment took 10 from the bank.
    let after = view().await;
    assert!(after.unfinished.is_empty());
    assert_eq!(left(&after), money("3860"));
    let item = after.items.iter().find(|i| i.id == rent.id).unwrap();
    assert_eq!((item.version, item.links.len()), (moved.version, 1));
    assert_eq!(item.fields.expected_date.to_string(), "2025-02-10");
    assert_eq!(item.template, None);
    assert_eq!(carry(user, moved).await, Err(Refused(NothingToCarryOver)));
    // January keeps the item as it was.
    let kept: (String, BigDecimal, String) = sqlx::query_as(
        "SELECT p.name,p.amount,p.expected_date::text FROM budget_item_past_month p
         JOIN budget_month m ON m.id=p.budget_month_id WHERE m.month='2025-01-01'",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!((kept.1, kept.2), (money("8000"), "2025-01-05".into()));
    assert_eq!(kept.0, item.fields.name);

    // It repeats once, and what February leaves can move again.
    let march = BudgetMonth::containing("2025-03-01".parse().unwrap()).unwrap();
    let now = "2025-03-10T18:00:00Z";
    start(march, "march", now).await;
    let view = f.db.month_budget(user.id, march, time(now)).await.unwrap();
    assert_eq!(view.items.len(), 1);
    assert_eq!(view.unfinished.len(), 3);

    // Each payment counts in the month of its date, and all of these are linked in March. The one of
    // December counts in January, the first month of the rent.
    let pay = async |key: &str, date: &str, amount: &str| {
        let mut draft = f.draft(user, TransactionType::Expense, amount);
        draft.transaction_date = time(date);
        let payment = f.record(user, draft).await;
        f.link(user, key, payment, rent, amount).await.unwrap();
        payment
    };
    pay("february", "2025-02-20T18:00:00Z", "1000").await;
    let results = async |month| {
        let past = f.db.past_month(user.id, month, time(now)).await.unwrap();
        let rent = past.items.iter().find(|i| i.id == rent.id).unwrap();
        let planned = rent.progress.planned.amount.clone();
        let part = (planned, rent.progress.linked.clone(), rent.carried_over);
        let totals = past.results().remove(&PESOS).unwrap();
        (part, totals.planned_expenses, totals.paid)
    };
    // January also has 100 planned and paid, and the phone's 30. The excluded 70 are in no total.
    let first = (money("8000"), money("5000"), true);
    let january_results = (first, money("8130"), money("5100"));
    assert_eq!(results(january()).await, january_results);
    // February has its own rent of 8,000 and the phone too.
    let february_results = |carried_over| {
        (
            (money("3000"), money("1000"), carried_over),
            money("11030"),
            money("1000"),
        )
    };
    assert_eq!(results(february).await, february_results(false));

    let again = f.db.carry_over(user.id, march, vec![moved], time(now));
    again.await.unwrap();
    pay("march", now, "500").await;
    assert_eq!(results(february).await, february_results(true));
    assert_eq!(results(january()).await, january_results);
    // The evening of January 31 in Mexico is already February in UTC.
    let evening = pay("evening", "2025-02-01T03:00:00Z", "200").await;
    assert_eq!(
        results(january()).await.0,
        (money("8000"), money("5200"), true)
    );
    assert_eq!(
        results(february).await.0,
        (money("2800"), money("1000"), true)
    );
    // Correcting its date moves it.
    let patch = TransactionPatch {
        transaction_date: Some(time("2025-02-02T18:00:00Z")),
        ..Default::default()
    };
    f.db.update(user.id, evening, patch).await.unwrap();
    assert_eq!(results(january()).await, january_results);
    assert_eq!(
        results(february).await.0,
        (money("3000"), money("1200"), true)
    );

    // The first payment was for another item. Unlinked, it counts for the rent in no month.
    let wrong = f.offered(user, payment).await.unwrap();
    let wrong = wrong.links.iter().find(|l| l.item_id == rent.id).unwrap();
    f.db.remove_link(user.id, wrong.id).await.unwrap();
    assert_eq!(
        results(january()).await,
        (
            (money("8000"), money("0"), true),
            money("8130"),
            money("100")
        )
    );
    assert_eq!(
        results(february).await.0,
        (money("8000"), money("1200"), true)
    );
    // Editing the item now does not change what January planned.
    let view = f.db.month_budget(user.id, march, time(now)).await.unwrap();
    let item = view.items.iter().find(|i| i.id == rent.id).unwrap();
    let rename = ItemPatch {
        name: Some("Other".into()),
        ..Default::default()
    };
    let saved = SavedItem {
        id: item.id,
        version: item.version,
    };
    f.db.change_item(user.id, saved, rename, Scope::ThisMonth, time(now))
        .await
        .unwrap();
    let past = f.db.past_month(user.id, january(), time(now));
    assert!(past.await.unwrap().items.iter().all(|i| i.name != "Other"));

    // Paying February's own rent late takes it off the list.
    assert_eq!(view.unfinished.len(), 2);
    let own = view.unfinished.iter().find(|i| i.id != phone.id).unwrap();
    let own = SavedItem {
        id: own.id,
        version: own.version,
    };
    let payment = f.pay(user, "8000").await;
    f.link(user, "own", payment, own, "8000").await.unwrap();
    let view = f.db.month_budget(user.id, march, time(now)).await.unwrap();
    assert_eq!(names(&view.unfinished), [phone.id]);

    // Nothing of the phone belongs to February once a payment of January covers all of it.
    let phone_in = async |month| {
        let past = f.db.past_month(user.id, month, time(now)).await.unwrap();
        past.items.iter().any(|item| item.id == phone.id)
    };
    assert!(phone_in(january()).await && phone_in(february).await);
    let mut draft = f.draft(user, TransactionType::Expense, "30");
    draft.transaction_date = time("2025-01-30T18:00:00Z");
    let late = f.record(user, draft).await;
    f.link(user, "phone", late, phone, "30").await.unwrap();
    assert!(phone_in(january()).await && !phone_in(february).await);

    let months = f.db.past_months(user.id, time(now)).await.unwrap();
    assert_eq!(months, [february, january()]);
    for (who, month) in [(user, march), (other, february)] {
        let refused = f.db.past_month(who.id, month, time(now)).await;
        assert_eq!(refused.unwrap_err(), Refused(PastMonthNotFound));
    }
}

#[sqlx::test(migrations = false)]
async fn a_final_payment_finishes_its_item_until_it_is_unlinked(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let user = f.planner("alice").await;
    let water = f.plan(user, ItemKind::Expense, PESOS, "500").await;
    let left = async || {
        let item = f.month(user).await.items.remove(0);
        let progress = item.progress();
        (progress.status(), progress.left(), progress.linked)
    };
    let bill = f.pay(user, "450").await;
    let link = |final_payment| {
        let link = Link {
            item_id: water.id,
            amount: money("450"),
        };
        f.db.add_link(user.id, "a", bill, link, final_payment)
    };
    let id = link(true).await.unwrap();
    assert_eq!(link(true).await, Ok(id));
    // It is part of the request.
    assert_eq!(link(false).await, Err(BudgetError::IdempotencyConflict));
    let paid = (ItemStatus::Paid, money("0"), money("450"));
    assert_eq!(left().await, paid);
    f.db.remove_link(user.id, id).await.unwrap();
    let unpaid = (ItemStatus::Unpaid, money("500"), money("0"));
    assert_eq!(left().await, unpaid);

    // The same, in one save with a new transaction.
    let create = |item, final_payment| TransactionCreate {
        fields: f.draft(user, TransactionType::Expense, "450"),
        installment_plan: None,
        budget_item_id: item,
        final_payment,
    };
    let transactions = Transactions::new(f.db.clone());
    let save = |create| transactions.create_with_plan(user.id, "k", create);
    let alone = save(create(None, true)).await;
    assert_eq!(alone, Err(TransactionError::InvalidInput));
    let saved = save(create(Some(water.id), true)).await.unwrap();
    assert_eq!(
        save(create(Some(water.id), true)).await.unwrap().id,
        saved.id
    );
    let other = save(create(Some(water.id), false)).await;
    assert_eq!(other, Err(TransactionError::IdempotencyConflict));
    assert_eq!(left().await, paid);

    // A request saved before this field existed did not have it, and can still be retried.
    let other = f.pay(user, "10").await;
    let link = || {
        let link = Link {
            item_id: water.id,
            amount: money("10"),
        };
        f.db.add_link(user.id, "old", other, link, false)
    };
    let id = link().await.unwrap();
    let request: serde_json::Value =
        sqlx::query_scalar("SELECT request FROM budget_create_receipt WHERE key='old'")
            .fetch_one(&f.pool)
            .await
            .unwrap();
    assert_eq!(request.get("final_payment"), None);
    assert_eq!(link().await, Ok(id));
}
