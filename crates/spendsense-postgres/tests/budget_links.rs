//! Linking transactions to planned items, on a real database.
use bigdecimal::BigDecimal;
use chrono::{DateTime, Utc};
use spendsense_app::{
    account::{Accounts, CurrencySetup},
    budget::{AccountRole::Available, BudgetError::Refused, BudgetRefusal::*, *},
    identity::{CompleteFields, Identity, IdentityStore},
    transaction::*,
};
use spendsense_postgres::Postgres;
use sqlx::PgPool;
use std::sync::Arc;

const PESOS: i64 = 1;
const DOLLARS: i64 = 2;
const JANUARY: &str = "2027-01-10T18:00:00Z";
const FEBRUARY: &str = "2027-02-10T18:00:00Z";

fn time(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
}
fn money(text: &str) -> BigDecimal {
    text.parse().unwrap()
}
fn january() -> BudgetMonth {
    BudgetMonth::containing("2027-01-01".parse().unwrap()).unwrap()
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
        pesos.opening_balance_at = Some(time("2025-01-01T12:00:00Z"));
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
            expected_date: "2027-01-05".parse().unwrap(),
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
            transaction_date: time("2026-12-30T18:00:00Z"),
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
            .add_link(user.id, key, transaction, link, time(JANUARY))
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
        let page = self
            .db
            .linkable_transactions(user.id, item.id, page, time(JANUARY))
            .await;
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
        f.db.linkable_transactions(user.id, pesos.id, page, time(JANUARY))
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
    let offered =
        f.db.linkable_transactions(bob.id, hers.id, page, time(JANUARY))
            .await;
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
    let change = |item, patch| f.db.change_item(user.id, item, patch, time(JANUARY));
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
    f.db.remove_item(user.id, item, time(JANUARY))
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
async fn links_are_added_in_the_current_month_and_removed_in_any(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let user = f.planner("alice").await;
    let item = f.plan(user, ItemKind::Expense, PESOS, "100").await;
    let paid = f.pay(user, "100").await;
    let link = f.link(user, "a", paid, item, "60").await.unwrap();
    let late = Link {
        item_id: item.id,
        amount: money("1"),
    };
    let another = f.pay(user, "1").await;
    let refused = f.db.add_link(user.id, "b", another, late, time(FEBRUARY));
    assert_eq!(refused.await, Err(Refused(MonthNotCurrent)));
    let page = Page {
        limit: 1,
        offset: 0,
    };
    let offered =
        f.db.linkable_transactions(user.id, item.id, page, time(FEBRUARY))
            .await;
    assert_eq!(offered.unwrap_err(), Refused(MonthNotCurrent));
    f.db.remove_link(user.id, link).await.unwrap();
    let links = f.offered(user, paid).await.unwrap();
    assert_eq!((links.links.len(), links.unlinked), (0, money("100")));
}
