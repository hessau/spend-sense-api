//! Setting up budgets, starting a month, planning items and what the month then shows, on a real
//! database.
use bigdecimal::BigDecimal;
use chrono::{DateTime, Utc};
use spendsense_app::{
    account::{Accounts, CurrencySetup},
    budget::{AccountRole::*, BudgetError::Refused, BudgetRefusal::*, Scope::*, *},
    credit_card::*,
    identity::{CompleteFields, Identity, IdentityStore},
    transaction::*,
    transfer::{TransferDraft, TransferStore},
};
use spendsense_postgres::{Postgres, open_first_statement};
use sqlx::PgPool;
use std::sync::Arc;

const ZONE: &str = "America/Mexico_City";

fn time(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
}
fn money(amount: i64) -> BigDecimal {
    amount.into()
}
fn month(first_day: &str) -> BudgetMonth {
    BudgetMonth::containing(first_day.parse().unwrap()).unwrap()
}
fn setup() -> StartMonth {
    StartMonth::Setup {
        timezone: ZONE.into(),
    }
}

struct Fixture {
    db: Arc<Postgres>,
    pool: PgPool,
}

impl Fixture {
    async fn new(pool: PgPool) -> Self {
        let db = Arc::new(Postgres::from_pool(pool.clone()));
        db.migrate().await.unwrap();
        Self { db, pool }
    }

    async fn user(&self, name: &str) -> i64 {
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
        user.id
    }

    /// An account with an opening balance in one currency.
    async fn account(&self, user: i64, currency: i64, balance: i64) -> i64 {
        let mut money = CurrencySetup::zero(currency, true);
        money.opening_balance = balance.into();
        if balance != 0 {
            money.opening_balance_at = Some(time("2025-01-01T12:00:00Z"));
        }
        let accounts = Accounts::new(self.db.clone());
        let account = accounts.create(user, "Bank", None, 1, &[money]).await;
        account.unwrap().id
    }

    /// A card created on January 10, 2025. Its first bill closes on January 20 and is due February 9.
    async fn card(&self, user: i64) -> i64 {
        let mut tx = self.pool.begin().await.unwrap();
        let card: i64 = sqlx::query_scalar("INSERT INTO account(name,account_type_id,person_id) SELECT 'Card',t.id,p.id FROM account_type t CROSS JOIN person p WHERE t.category='credit' AND p.user_id=$1 AND p.is_self RETURNING account.id")
            .bind(user).fetch_one(&mut *tx).await.unwrap();
        sqlx::query(
            "INSERT INTO account_currency(account_id,currency_id,is_primary) VALUES($1,2,true)",
        )
        .bind(card)
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query("INSERT INTO credit_card_settings(account_id,credit_limit,closing_day,due_days_after_close,billing_timezone,created_at) VALUES($1,20000,20,20,$2,'2025-01-10T18:00:00Z')")
            .bind(card).bind(ZONE).execute(&mut *tx).await.unwrap();
        open_first_statement(&mut tx, user, card).await.unwrap();
        tx.commit().await.unwrap();
        card
    }

    async fn start(
        &self,
        user: i64,
        key: &str,
        start: StartMonth,
        roles: &[(i64, AccountRole)],
        now: &str,
    ) -> Result<SavedMonth, BudgetError> {
        let roles = roles.iter().copied().collect();
        self.db
            .start_month(user, key, start, roles, time(now))
            .await
    }

    async fn roles(&self, user: i64, first_day: &str) -> Vec<(i64, &'static str)> {
        let rows: Vec<(i64, String)> = sqlx::query_as("SELECT r.account_id,r.role FROM budget_account_role r JOIN budget_month m ON m.id=r.budget_month_id WHERE m.user_id=$1 AND m.month=$2 ORDER BY r.account_id")
            .bind(user).bind(month(first_day).first_day()).fetch_all(&self.pool).await.unwrap();
        rows.iter()
            .map(|(id, role)| (*id, AccountRole::parse(role).unwrap().as_str()))
            .collect()
    }
}

#[sqlx::test(migrations = false)]
async fn the_users_time_zone_decides_the_month(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let user = f.user("alice").await;
    // 23:30 on January 31 in Mexico City, already February in UTC.
    let late = "2027-02-01T05:30:00Z";
    assert!(
        f.db.budget_settings(user, time(late))
            .await
            .unwrap()
            .is_none()
    );
    let unknown_zone = StartMonth::Setup {
        timezone: "UTC".into(),
    };
    assert_eq!(
        f.start(user, "k", unknown_zone, &[], late).await,
        Err(BudgetError::InvalidInput)
    );
    let started = f.start(user, "k", setup(), &[], late).await.unwrap();
    assert_eq!(started.month, month("2027-01-01"));
    let settings = f.db.budget_settings(user, time(late)).await.unwrap();
    assert_eq!(settings.unwrap().current_month, month("2027-01-01"));
}

#[sqlx::test(migrations = false)]
async fn a_new_month_copies_roles_and_asks_about_new_accounts(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let user = f.user("alice").await;
    let bank = f.account(user, 1, 100).await;
    let current = |first_day| StartMonth::Current(month(first_day));
    let january = "2027-01-10T18:00:00Z";
    let february = "2027-02-10T18:00:00Z";
    assert_eq!(
        f.start(user, "a", current("2027-01-01"), &[], january)
            .await,
        Err(Refused(SetupRequired))
    );
    assert_eq!(
        f.start(user, "a", setup(), &[], january).await,
        Err(Refused(RolesRequired(vec![bank])))
    );
    // The refused setup saved nothing, so its key and the time zone are still free.
    let roles = [(bank, Available)];
    f.start(user, "a", setup(), &roles, january).await.unwrap();
    assert_eq!(
        f.start(user, "b", setup(), &roles, january).await,
        Err(Refused(AlreadySetUp))
    );
    let new = f.account(user, 1, 50).await;
    assert_eq!(
        f.start(user, "c", current("2027-02-01"), &[], february)
            .await,
        Err(Refused(RolesRequired(vec![new])))
    );
    assert_eq!(
        f.start(user, "c", current("2027-03-01"), &[], february)
            .await,
        Err(Refused(MonthNotCurrent))
    );
    f.start(
        user,
        "c",
        current("2027-02-01"),
        &[(new, Reserve)],
        february,
    )
    .await
    .unwrap();
    let february = f.roles(user, "2027-02-01").await;
    assert_eq!(february, [(bank, "available"), (new, "reserve")]);
}

#[sqlx::test(migrations = false)]
async fn repeating_a_start_returns_the_first_answer(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let user = f.user("alice").await;
    let bank = f.account(user, 1, 0).await;
    let january = "2027-01-10T18:00:00Z";
    let roles = [(bank, Available)];
    let (first, second) = tokio::join!(
        f.start(user, "a", setup(), &roles, january),
        f.start(user, "a", setup(), &roles, january)
    );
    assert_eq!(first, second);
    let first = first.unwrap();
    f.db.set_account_role(user, first.clone(), bank, Excluded, time(january))
        .await
        .unwrap();
    // Also after a change, and in a later month.
    let again = f.start(user, "a", setup(), &roles, "2027-02-10T18:00:00Z");
    assert_eq!(again.await, Ok(first));
    assert_eq!(
        f.start(user, "a", setup(), &[(bank, Reserve)], january)
            .await,
        Err(BudgetError::IdempotencyConflict)
    );
    let february = || StartMonth::Current(month("2027-02-01"));
    let (one, other) = tokio::join!(
        f.start(user, "b", february(), &[], "2027-02-10T18:00:00Z"),
        f.start(user, "c", february(), &[], "2027-02-10T18:00:00Z")
    );
    let refused = [one, other].into_iter().filter_map(Result::err);
    assert_eq!(refused.collect::<Vec<_>>(), [Refused(MonthExists)]);
}

#[sqlx::test(migrations = false)]
async fn a_role_change_needs_the_current_version_and_stays_in_its_month(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let user = f.user("alice").await;
    let bank = f.account(user, 1, 0).await;
    let january = "2027-01-10T18:00:00Z";
    let february = "2027-02-10T18:00:00Z";
    let roles = [(bank, Available)];
    let first = f.start(user, "a", setup(), &roles, january).await.unwrap();
    let next = StartMonth::Current(month("2027-02-01"));
    let second = f.start(user, "b", next, &[], february).await.unwrap();
    let set = |saved: &SavedMonth, account, role, now| {
        f.db.set_account_role(user, saved.clone(), account, role, time(now))
    };
    let (one, other) = tokio::join!(
        set(&second, bank, Reserve, february),
        set(&second, bank, Reserve, february)
    );
    let mut versions = Vec::new();
    for result in [one, other] {
        match result {
            Ok(saved) => versions.push(saved.version),
            Err(error) => assert_eq!(error, Refused(VersionConflict)),
        }
    }
    assert_eq!(versions, [2]);
    assert_eq!(f.roles(user, "2027-01-01").await, [(bank, "available")]);
    assert_eq!(f.roles(user, "2027-02-01").await, [(bank, "reserve")]);
    assert_eq!(
        set(&first, bank, Reserve, february).await,
        Err(Refused(MonthNotCurrent))
    );
    let march = SavedMonth {
        month: month("2027-03-01"),
        version: 1,
    };
    assert_eq!(
        set(&march, bank, Reserve, "2027-03-10T18:00:00Z").await,
        Err(Refused(MonthNotStarted))
    );
    // An account added later gets its role in the month that already started.
    let new = f.account(user, 1, 0).await;
    let changed = SavedMonth {
        version: 2,
        ..second
    };
    set(&changed, new, Excluded, february).await.unwrap();
    let roles = f.roles(user, "2027-02-01").await;
    assert_eq!(roles, [(bank, "reserve"), (new, "excluded")]);
}

#[sqlx::test(migrations = false)]
async fn cards_and_accounts_not_in_use_need_no_role_and_cannot_have_one(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let user = f.user("alice").await;
    let bank = f.account(user, 1, 0).await;
    let mut others = vec![f.card(user).await];
    for change in ["status='inactive'", "status='closed'", "deleted_at=now()"] {
        let account = f.account(user, 1, 0).await;
        let update = format!("UPDATE account SET {change} WHERE id={account}");
        sqlx::raw_sql(&update).execute(&f.pool).await.unwrap();
        others.push(account);
    }
    let january = "2027-01-10T18:00:00Z";
    for other in others {
        let roles = [(bank, Available), (other, Available)];
        assert_eq!(
            f.start(user, "k", setup(), &roles, january).await,
            Err(Refused(AccountNotFound))
        );
    }
    let roles = [(bank, Available)];
    f.start(user, "k", setup(), &roles, january).await.unwrap();
    assert_eq!(f.roles(user, "2027-01-01").await, [(bank, "available")]);
}

#[sqlx::test(migrations = false)]
async fn users_never_change_each_others_budgets(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let (alice, bob) = (f.user("alice").await, f.user("bob").await);
    let hers = f.account(alice, 1, 100).await;
    let his = f.account(bob, 1, 7).await;
    let january = "2027-01-10T18:00:00Z";
    f.start(alice, "k", setup(), &[(hers, Available)], january)
        .await
        .unwrap();
    let with_hers = [(his, Available), (hers, Available)];
    assert_eq!(
        f.start(bob, "k", setup(), &with_hers, january).await,
        Err(Refused(AccountNotFound))
    );
    // The same key belongs to each user separately.
    let started = f
        .start(bob, "k", setup(), &[(his, Available)], january)
        .await
        .unwrap();
    assert_eq!(
        f.db.set_account_role(bob, started, hers, Reserve, time(january))
            .await,
        Err(Refused(AccountNotFound))
    );
}

/// What a month needs to have something to show.
impl Fixture {
    async fn spend(&self, user: i64, account: i64, currency: i64, amount: i64, parts: Option<u16>) {
        let category = sqlx::query_scalar("SELECT id FROM category WHERE name='Food'");
        let fields = TransactionDraft {
            account_id: account,
            currency_id: currency,
            kind: TransactionType::Expense,
            category_id: Some(category.fetch_one(&self.pool).await.unwrap()),
            adjustment_direction: None,
            amount: amount.into(),
            transaction_date: time("2025-01-15T18:00:00Z"),
            description: "Purchase".into(),
            notes: None,
        };
        let installment_plan = parts.map(|installment_count| PlanInput {
            installment_count,
            first_billing_date: None,
            expected_settings_version: 1,
        });
        let create = TransactionCreate {
            budget_item_id: None,
            final_payment: false,
            fields,
            installment_plan,
        };
        let transactions = Transactions::new(self.db.clone());
        transactions
            .create_with_plan(user, "spend", create)
            .await
            .unwrap();
    }

    async fn item(&self, user: i64, kind: &str, amount: i64, included: bool) {
        sqlx::query("INSERT INTO budget_item(budget_month_id,kind,category_id,currency_id,name,amount,expected_date,included)
            SELECT m.id,$2,(SELECT min(id) FROM category WHERE type=$2),1,'Plan',$3,m.month,$4 FROM budget_month m WHERE m.user_id=$1")
            .bind(user).bind(kind).bind(amount).bind(included).execute(&self.pool).await.unwrap();
    }

    async fn view(&self, user: i64, first_day: &str) -> MonthBudget {
        let now = time(&format!("{first_day}T18:00:00Z"));
        let view = self.db.month_budget(user, month(first_day), now).await;
        view.unwrap()
    }

    async fn saved_rows(&self) -> i64 {
        sqlx::query_scalar("SELECT (SELECT count(*) FROM budget_month)+(SELECT count(*) FROM budget_account_role)+(SELECT count(*) FROM budget_create_receipt)")
            .fetch_one(&self.pool).await.unwrap()
    }
}

#[sqlx::test(migrations = false)]
async fn the_figures_follow_balances_roles_and_items_in_each_currency(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let user = f.user("alice").await;
    let bank = f.account(user, 1, 20_000).await;
    let savings = f.account(user, 1, 1_000).await;
    let dollars = f.account(user, 2, 70).await;
    let roles = [(bank, Available), (savings, Reserve), (dollars, Available)];
    f.start(user, "k", setup(), &roles, "2027-01-10T18:00:00Z")
        .await
        .unwrap();
    f.item(user, "income", 10_000, true).await;
    f.item(user, "expense", 8_000, true).await;
    f.item(user, "expense", 500, false).await;
    f.item(user, "expense", 300, true).await;
    let removed = "UPDATE budget_item SET removed_at=now() WHERE amount=300";
    sqlx::query(removed).execute(&f.pool).await.unwrap();
    let figures = f.view(user, "2027-01-10").await.figures();
    assert_eq!(figures[&1].available_now, money(20_000));
    assert_eq!(figures[&1].reserve, money(1_000));
    assert_eq!(figures[&1].projected_money_left(), money(22_000));
    assert_eq!(figures[&2].projected_money_left(), money(70));
    f.spend(user, bank, 1, 5_000, None).await;
    let figures = f.view(user, "2027-01-10").await.figures();
    assert_eq!(figures[&1].available_now, money(15_000));
    assert_eq!(figures[&1].projected_money_left(), money(17_000));
}

#[sqlx::test(migrations = false)]
async fn card_payments_are_due_once_until_they_are_paid(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let user = f.user("alice").await;
    let bank = f.account(user, 2, 5_000).await;
    let card = f.card(user).await;
    // The card needs no role, and cannot have one.
    let start = async |key, roles: &[(i64, AccountRole)]| {
        f.start(user, key, setup(), roles, "2025-02-05T18:00:00Z")
            .await
    };
    assert_eq!(
        start("a", &[(bank, Available), (card, Available)]).await,
        Err(Refused(AccountNotFound))
    );
    start("b", &[(bank, Available)]).await.unwrap();
    f.spend(user, card, 2, 3_000, Some(3)).await;
    let due = async || {
        let budget = f.view(user, "2025-02-05").await;
        let figures = budget.figures().remove(&2).unwrap();
        (figures.card_payments_due, budget.cards[0].closing_pending)
    };
    // Open and past its closing date: the first of three installments, counted once.
    assert_eq!(due().await, (money(1_000), true));
    let bill: (i64, i64) =
        sqlx::query_as("SELECT id,version FROM credit_card_statement WHERE account_id=$1")
            .bind(card)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    f.db.close_statement(user, bill.0, bill.1).await.unwrap();
    assert_eq!(due().await.0, money(1_000));
    let pay = PayStatement {
        statement_id: bill.0,
        source_account_id: bank,
        amount: 200.into(),
        transfer_date: time("2025-02-04T12:00:00Z"),
        description: None,
        notes: None,
    };
    f.db.pay_statement(user, "pay", pay).await.unwrap();
    assert_eq!(due().await.0, money(800));
    // Sent to the card without choosing a bill.
    let transfer = TransferDraft {
        source_account_id: bank,
        source_currency_id: 2,
        source_amount: 700.into(),
        destination_account_id: card,
        destination_currency_id: 2,
        destination_amount: 700.into(),
        exchange_rate: 1.into(),
        transfer_date: time("2025-02-04T12:00:00Z"),
        description: None,
        notes: None,
    };
    f.db.create_transfer(user, "send", transfer).await.unwrap();
    assert_eq!(due().await.0, money(100));
    let figures = f.view(user, "2025-02-05").await.figures();
    assert_eq!(figures[&2].available_now, money(4_100));
    assert_eq!(figures[&2].projected_money_left(), money(4_000));
}

#[sqlx::test(migrations = false)]
async fn inactive_cards_still_count_and_closed_ones_do_not(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let user = f.user("alice").await;
    let bank = f.account(user, 2, 5_000).await;
    let roles = [(bank, Available)];
    f.start(user, "k", setup(), &roles, "2025-02-05T18:00:00Z")
        .await
        .unwrap();
    // A card can only be closed when nothing is owed on it.
    let [owing, closed, deleted] = [f.card(user).await, f.card(user).await, f.card(user).await];
    f.spend(user, owing, 2, 300, None).await;
    let shown = async || {
        let budget = f.view(user, "2025-02-05").await;
        let cards: Vec<_> = budget.cards.iter().map(|c| c.account_id).collect();
        (cards, budget.figures()[&2].card_payments_due.clone())
    };
    assert_eq!(shown().await, (vec![owing, closed, deleted], money(300)));
    for (card, change) in [
        (owing, "status='inactive'"),
        (closed, "status='closed'"),
        (deleted, "deleted_at=now()"),
    ] {
        let update = format!("UPDATE account SET {change} WHERE id={card}");
        sqlx::raw_sql(&update).execute(&f.pool).await.unwrap();
    }
    assert_eq!(shown().await, (vec![owing], money(300)));
}

#[sqlx::test(migrations = false)]
async fn a_month_that_has_not_started_is_a_forecast(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let user = f.user("alice").await;
    let bank = f.account(user, 1, 100).await;
    let january = "2027-01-10T18:00:00Z";
    let read = |first_day, now| f.db.month_budget(user, month(first_day), time(now));
    assert_eq!(
        read("2027-01-01", january).await.unwrap_err(),
        Refused(SetupRequired)
    );
    f.start(user, "a", setup(), &[(bank, Available)], january)
        .await
        .unwrap();
    assert_eq!(
        read("2027-02-01", january).await.unwrap_err(),
        Refused(MonthNotCurrent)
    );
    let new = f.account(user, 1, 50).await;
    let rows = f.saved_rows().await;
    let forecast = f.view(user, "2027-02-10").await;
    assert_eq!(forecast.version, None);
    let roles: Vec<_> = forecast.accounts.iter().map(|a| (a.id, a.role)).collect();
    assert_eq!(roles, [(bank, Some(Available)), (new, None)]);
    // The new account has no role yet, so its money is not counted.
    assert_eq!(forecast.figures()[&1].available_now, money(100));
    assert_eq!(f.saved_rows().await, rows, "viewing saved something");
}

#[sqlx::test(migrations = false)]
async fn a_month_shows_only_its_own_users_data(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let (alice, bob) = (f.user("alice").await, f.user("bob").await);
    let hers = f.account(alice, 1, 100).await;
    let his = f.account(bob, 1, 7).await;
    f.card(alice).await;
    let january = "2027-01-10T18:00:00Z";
    for (user, account) in [(alice, hers), (bob, his)] {
        f.start(user, "k", setup(), &[(account, Available)], january)
            .await
            .unwrap();
    }
    f.item(alice, "expense", 10, true).await;
    let view = f.view(bob, "2027-01-10").await;
    assert_eq!(view.accounts.len(), 1);
    assert!(view.cards.is_empty() && view.items.is_empty());
    assert_eq!(view.figures()[&1].projected_money_left(), money(7));
}

const JANUARY: &str = "2027-01-10T18:00:00Z";

impl Fixture {
    /// A user whose January has started, and their own expense category.
    async fn planner(&self, name: &str) -> (i64, i64) {
        let user = self.user(name).await;
        let bank = self.account(user, 1, 1_000).await;
        self.start(user, "k", setup(), &[(bank, Available)], JANUARY)
            .await
            .unwrap();
        (user, self.category(user, "expense").await)
    }

    async fn category(&self, user: i64, kind: &str) -> i64 {
        sqlx::query_scalar(
            "INSERT INTO category(user_id,name,type) VALUES($1,'Own',$2) RETURNING id",
        )
        .bind(user)
        .bind(kind)
        .fetch_one(&self.pool)
        .await
        .unwrap()
    }

    async fn add(&self, user: i64, key: &str, item: ItemFields) -> Result<SavedItem, BudgetError> {
        let january = month("2027-01-01");
        self.db
            .add_item(user, key, january, item, time(JANUARY))
            .await
    }

    async fn change(
        &self,
        user: i64,
        item: SavedItem,
        patch: ItemPatch,
    ) -> Result<SavedItem, BudgetError> {
        self.db
            .change_item(user, item, patch, ThisMonth, time(JANUARY))
            .await
    }

    async fn remove(&self, user: i64, item: SavedItem) -> Result<(), BudgetError> {
        self.db
            .remove_item(user, item, ThisMonth, time(JANUARY))
            .await
    }
}

/// 40 pesos of rent on January 5.
fn rent(category_id: i64) -> ItemFields {
    ItemFields {
        name: " Rent ".into(),
        category_id,
        expected_date: "2027-01-05".parse().unwrap(),
        planned: PlannedItem {
            currency_id: 1,
            kind: ItemKind::Expense,
            amount: 40.into(),
            included: true,
        },
    }
}
fn amount(value: &str) -> ItemPatch {
    ItemPatch {
        amount: Some(value.parse().unwrap()),
        ..Default::default()
    }
}

#[sqlx::test(migrations = false)]
async fn planned_items_change_the_projection_but_never_a_balance(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let (user, food) = f.planner("alice").await;
    let left = async || {
        let figures = f.view(user, "2027-01-10").await.figures().remove(&1);
        let figures = figures.unwrap();
        assert_eq!(figures.available_now, money(1_000));
        figures.projected_money_left()
    };
    let item = f.add(user, "a", rent(food)).await.unwrap();
    assert_eq!(left().await, money(960));
    let item = f.change(user, item, amount("50.25")).await.unwrap();
    assert_eq!(left().await, "949.75".parse::<BigDecimal>().unwrap());
    let exclude = ItemPatch {
        included: Some(false),
        ..Default::default()
    };
    let item = f.change(user, item, exclude).await.unwrap();
    assert_eq!(left().await, money(1_000));
    // Everything can change at once, also from an expense to income.
    let everything = ItemPatch {
        kind: Some(ItemKind::Income),
        name: Some(" Salary ".into()),
        category_id: Some(f.category(user, "income").await),
        currency_id: Some(2),
        amount: Some(700.into()),
        expected_date: Some("2027-01-31".parse().unwrap()),
        included: Some(true),
    };
    let salary = everything.category_id.unwrap();
    let item = f.change(user, item, everything).await.unwrap();
    let view = f.view(user, "2027-01-10").await;
    let saved = &view.items[0];
    assert_eq!((saved.id, saved.version), (item.id, 4));
    assert_eq!(saved.fields.name, "Salary");
    assert_eq!(saved.fields.category_id, salary);
    assert_eq!(saved.fields.expected_date.to_string(), "2027-01-31");
    assert_eq!(saved.template, None);
    assert_eq!(view.figures()[&2].income_expected, money(700));
    assert_eq!(left().await, money(1_000));
    f.remove(user, item).await.unwrap();
    assert!(f.view(user, "2027-01-10").await.items.is_empty());
}

#[sqlx::test(migrations = false)]
async fn the_same_add_request_sent_twice_adds_one_item(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let (user, food) = f.planner("alice").await;
    let mut late = rent(food);
    late.expected_date = "2027-02-01".parse().unwrap();
    let refused = f.add(user, "a", late).await;
    assert_eq!(refused, Err(Refused(DateOutsideMonth)));
    // A refused request leaves its key free.
    let (first, second) = tokio::join!(f.add(user, "a", rent(food)), f.add(user, "a", rent(food)));
    assert_eq!(first, second);
    let first = first.unwrap();
    f.change(user, first, amount("50")).await.unwrap();
    assert_eq!(f.add(user, "a", rent(food)).await, Ok(first));
    let mut other = rent(food);
    other.planned.included = false;
    assert_eq!(
        f.add(user, "a", other).await,
        Err(BudgetError::IdempotencyConflict)
    );
    assert_eq!(f.view(user, "2027-01-10").await.items.len(), 1);
}

#[sqlx::test(migrations = false)]
async fn items_need_a_usable_category_a_known_currency_and_an_exact_amount(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let (user, food) = f.planner("alice").await;
    let (_, foreign) = f.planner("bob").await;
    let item = f.add(user, "a", rent(food)).await.unwrap();
    let income = f.category(user, "income").await;
    let category = |id| ItemPatch {
        category_id: Some(id),
        ..Default::default()
    };
    let to_income = ItemPatch {
        kind: Some(ItemKind::Income),
        ..Default::default()
    };
    let currency = ItemPatch {
        currency_id: Some(999),
        ..Default::default()
    };
    let name = ItemPatch {
        name: Some("  ".into()),
        ..Default::default()
    };
    let invalid = BudgetError::InvalidInput;
    for (patch, error) in [
        (category(foreign), Refused(CategoryUnavailable)),
        (category(income), Refused(CategoryUnavailable)),
        (to_income, Refused(CategoryUnavailable)),
        (currency, invalid.clone()),
        (name, invalid.clone()),
        (amount("0"), invalid.clone()),
        (amount("-1"), invalid.clone()),
        (amount("1.005"), invalid),
    ] {
        // Adding and changing follow the same rules.
        let added = patch.clone().apply_to(rent(food));
        assert_eq!(
            f.add(user, "b", added).await,
            Err(error.clone()),
            "{patch:?}"
        );
        let changed = f.change(user, item, patch.clone()).await;
        assert_eq!(changed, Err(error), "{patch:?}");
    }
    let other = sqlx::query_scalar(
        "INSERT INTO category(user_id,name,type) VALUES($1,'Other','expense') RETURNING id",
    );
    let other: i64 = other.bind(user).fetch_one(&f.pool).await.unwrap();
    sqlx::query("UPDATE category SET status='inactive' WHERE user_id=$1")
        .bind(user)
        .execute(&f.pool)
        .await
        .unwrap();
    // An item keeps its category after that becomes inactive, but no new one can choose it.
    let item = f.change(user, item, amount("50")).await.unwrap();
    assert_eq!(item.version, 2);
    let moved = f.change(user, item, category(other)).await;
    assert_eq!(moved, Err(Refused(CategoryUnavailable)));
    let new = f.add(user, "b", rent(food)).await;
    assert_eq!(new, Err(Refused(CategoryUnavailable)));
}

#[sqlx::test(migrations = false)]
async fn an_item_changes_only_from_its_current_version(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let (user, food) = f.planner("alice").await;
    let first = f.add(user, "a", rent(food)).await.unwrap();
    let (one, other) = tokio::join!(
        f.change(user, first, amount("50")),
        f.change(user, first, amount("60"))
    );
    let (saved, refused) = match (one, other) {
        (Ok(saved), Err(refused)) | (Err(refused), Ok(saved)) => (saved, refused),
        both => panic!("one of the two must be refused: {both:?}"),
    };
    assert_eq!(refused, Refused(VersionConflict));
    let stale = f.remove(user, first).await;
    assert_eq!(stale, Err(Refused(VersionConflict)));
    f.remove(user, saved).await.unwrap();
    // The answer may have been lost, so the same request succeeds again.
    f.remove(user, saved).await.unwrap();
    let gone = f.change(user, saved, amount("70")).await;
    assert_eq!(gone, Err(Refused(ItemNotFound)));
}

#[sqlx::test(migrations = false)]
async fn items_are_only_changed_by_their_user_in_their_month(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let (alice, food) = f.planner("alice").await;
    let (bob, _) = f.planner("bob").await;
    let item = f.add(alice, "a", rent(food)).await.unwrap();
    let not_found = || Err(Refused(ItemNotFound));
    assert_eq!(f.change(bob, item, amount("1")).await, not_found());
    assert_eq!(f.remove(bob, item).await, Err(Refused(ItemNotFound)));
    let outside = ItemPatch {
        expected_date: Some("2026-12-31".parse().unwrap()),
        ..Default::default()
    };
    assert_eq!(
        f.change(alice, item, outside).await,
        Err(Refused(DateOutsideMonth))
    );
    let february = time("2027-02-10T18:00:00Z");
    let add = async |first_day| {
        let mut fields = rent(food);
        fields.expected_date = month(first_day).first_day();
        let month = month(first_day);
        f.db.add_item(alice, "b", month, fields, february).await
    };
    assert_eq!(add("2027-01-01").await, Err(Refused(MonthNotCurrent)));
    assert_eq!(add("2027-02-01").await, Err(Refused(MonthNotStarted)));
    let late =
        f.db.change_item(alice, item, amount("1"), ThisMonth, february)
            .await;
    assert_eq!(late, Err(Refused(MonthNotCurrent)));
    let late = f.db.remove_item(alice, item, ThisMonth, february).await;
    assert_eq!(late, Err(Refused(MonthNotCurrent)));
    assert_eq!(f.view(alice, "2027-01-10").await.items[0].version, 1);
}

const FEBRUARY: &str = "2027-02-10T18:00:00Z";

/// 40 pesos of the user's own expense category.
fn template(category_id: i64, name: &str, schedule: Schedule) -> TemplateFields {
    TemplateFields {
        name: name.into(),
        category_id,
        currency_id: 1,
        kind: ItemKind::Expense,
        amount: 40.into(),
        schedule,
    }
}

fn day(day: u8) -> RepeatDay {
    RepeatDay::from_day(day).unwrap()
}

impl Fixture {
    /// Adds a template, and its items to January.
    async fn repeat(&self, user: i64, fields: TemplateFields) -> SavedItem {
        let key = fields.name.replace(' ', "-");
        let january = Some(month("2027-01-01"));
        let saved = self
            .db
            .add_template(user, &key, fields, january, time(JANUARY));
        saved.await.unwrap()
    }

    /// Each item's name, date and amount.
    async fn planned(&self, user: i64, today: &str) -> Vec<String> {
        let view = self.view(user, today).await;
        let items = view.items.iter().map(|item| &item.fields);
        items
            .chain(&view.repeating)
            .map(|i| {
                format!(
                    "{} {} {}",
                    i.name,
                    i.expected_date,
                    i.planned.amount.normalized()
                )
            })
            .collect()
    }

    async fn named(&self, user: i64, name: &str) -> BudgetItem {
        let items = self.view(user, "2027-01-10").await.items;
        items.into_iter().find(|i| i.fields.name == name).unwrap()
    }
}

fn saved(item: &BudgetItem) -> SavedItem {
    SavedItem {
        id: item.id,
        version: item.version,
    }
}

#[sqlx::test(migrations = false)]
async fn a_new_month_starts_with_the_items_of_the_templates(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let (user, food) = f.planner("alice").await;
    let (bob, _) = f.planner("bob").await;
    f.add(user, "once", rent(food)).await.unwrap();
    let twice = Schedule::TwiceMonthly(day(15), day(31));
    f.repeat(user, template(food, " Twice ", twice)).await;
    f.repeat(user, template(food, "Monthly", Schedule::Monthly(day(10))))
        .await;
    let yearly = |month| Schedule::Yearly(month, day(29));
    f.repeat(user, template(food, "Yearly", yearly(2))).await;
    f.repeat(user, template(food, "Other month", yearly(3)))
        .await;
    let january = [
        "Rent 2027-01-05 40",
        "Monthly 2027-01-10 40",
        "Twice 2027-01-15 40",
        "Twice 2027-01-31 40",
    ];
    assert_eq!(f.planned(user, "2027-01-10").await, january);
    let exclude = ItemPatch {
        included: Some(false),
        ..Default::default()
    };
    let excluded = f.named(user, "Monthly").await;
    f.change(user, saved(&excluded), exclude).await.unwrap();

    // February before it starts: counted and listed, with nothing saved.
    let february = [
        "Monthly 2027-02-10 40",
        "Twice 2027-02-15 40",
        "Twice 2027-02-28 40",
        "Yearly 2027-02-28 40",
    ];
    assert_eq!(f.planned(user, "2027-02-10").await, february);
    let forecast = f.view(user, "2027-02-10").await;
    assert!(forecast.items.is_empty());
    assert_eq!(forecast.figures()[&1].projected_money_left(), money(840));
    let start = async || {
        let start = StartMonth::Current(month("2027-02-01"));
        f.start(user, "feb", start, &[], FEBRUARY).await
    };
    let first = start().await;
    assert_eq!(start().await, first);
    assert_eq!(f.planned(user, "2027-02-10").await, february);
    let view = f.view(user, "2027-02-10").await;
    assert!(view.repeating.is_empty());
    assert_eq!(view.figures(), forecast.figures());
    assert!(view.items.iter().all(|i| i.template.is_some()));
    // Months that were never started change nothing, and other users get nothing.
    let march_2028 = f.planned(user, "2028-03-10").await;
    assert_eq!(march_2028[2], "Other month 2028-03-29 40");
    assert_eq!(f.planned(user, "2027-01-10").await, january);
    assert!(f.planned(bob, "2027-02-10").await.is_empty());
}

#[sqlx::test(migrations = false)]
async fn an_item_changes_for_its_month_or_from_now_on(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let (user, food) = f.planner("alice").await;
    f.repeat(user, template(food, "Rent", Schedule::Monthly(day(31))))
        .await;
    let from_now_on = |item, patch| {
        f.db.change_item(user, item, patch, FromNowOn, time(JANUARY))
    };
    let item = saved(&f.named(user, "Rent").await);
    let item = f.change(user, item, amount("55")).await.unwrap();
    let february = async || f.planned(user, "2027-02-10").await;
    assert_eq!(february().await, ["Rent 2027-02-28 40"]);
    // The amount was only for January, so another name does not carry it on.
    let rename = ItemPatch {
        name: Some(" Flat ".into()),
        amount: Some(55.into()),
        ..Default::default()
    };
    let item = from_now_on(item, rename).await.unwrap();
    assert_eq!(february().await, ["Flat 2027-02-28 40"]);
    let everything = ItemPatch {
        kind: Some(ItemKind::Income),
        category_id: Some(f.category(user, "income").await),
        currency_id: Some(2),
        amount: Some(60.into()),
        expected_date: Some("2027-01-20".parse().unwrap()),
        ..Default::default()
    };
    let item = from_now_on(item, everything).await.unwrap();
    assert_eq!(february().await, ["Flat 2027-02-20 60"]);
    let next = &f.view(user, "2027-02-10").await.repeating[0].planned;
    assert_eq!((next.kind, next.currency_id), (ItemKind::Income, 2));

    // Removed for January only, and then from now on.
    f.remove(user, item).await.unwrap();
    let late = f.db.remove_item(user, item, FromNowOn, time(JANUARY)).await;
    assert_eq!(late, Err(Refused(VersionConflict)));
    assert_eq!(february().await.len(), 1);
    f.repeat(user, template(food, "Gym", Schedule::Monthly(day(1))))
        .await;
    let gym = saved(&f.named(user, "Gym").await);
    let remove = || f.db.remove_item(user, gym, FromNowOn, time(JANUARY));
    remove().await.unwrap();
    remove().await.unwrap();
    assert_eq!(february().await, ["Flat 2027-02-20 60"]);

    // Two items on the same day are not twice a month, but this month can have them.
    let twice = Schedule::TwiceMonthly(day(5), day(25));
    f.repeat(user, template(food, "Twice", twice)).await;
    let first = saved(&f.named(user, "Twice").await);
    let same_day = || ItemPatch {
        expected_date: Some("2027-01-25".parse().unwrap()),
        ..Default::default()
    };
    let refused = from_now_on(first, same_day()).await;
    assert_eq!(refused, Err(BudgetError::InvalidInput));
    f.change(user, first, same_day()).await.unwrap();

    let once = f.add(user, "once", rent(food)).await.unwrap();
    let refused = from_now_on(once, amount("1")).await;
    assert_eq!(refused, Err(Refused(DoesNotRepeat)));
    let refused = f.db.remove_item(user, once, FromNowOn, time(JANUARY)).await;
    assert_eq!(refused, Err(Refused(DoesNotRepeat)));
}

#[sqlx::test(migrations = false)]
async fn templates_change_only_the_months_to_come(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let (user, food) = f.planner("alice").await;
    let (bob, his) = f.planner("bob").await;
    let monthly = |name| template(food, name, Schedule::Monthly(day(5)));
    let first = f.repeat(user, monthly("Rent")).await;
    assert_eq!(f.repeat(user, monthly("Rent")).await, first);
    let add = async |key, fields, first_day| {
        let month = Some(month(first_day));
        f.db.add_template(user, key, fields, month, time(JANUARY))
            .await
    };
    let other = add("Rent", monthly("Other"), "2027-01-01").await;
    assert_eq!(other, Err(BudgetError::IdempotencyConflict));
    let late = add("late", monthly("Late"), "2027-02-01").await;
    assert_eq!(late, Err(Refused(MonthNotCurrent)));
    let foreign = add(
        "x",
        template(his, "X", Schedule::Monthly(day(1))),
        "2027-01-01",
    );
    assert_eq!(foreign.await, Err(Refused(CategoryUnavailable)));
    let mut decimals = monthly("X");
    decimals.amount = "1.005".parse().unwrap();
    let decimals = add("x", decimals, "2027-01-01").await;
    assert_eq!(decimals, Err(BudgetError::InvalidInput));

    // Without a month, it only comes with the next one.
    let later =
        f.db.add_template(user, "b", monthly("Later"), None, time(JANUARY));
    let later = later.await.unwrap();
    assert_eq!(f.planned(user, "2027-01-10").await, ["Rent 2027-01-05 40"]);
    let names: Vec<_> = f.db.templates(user).await.unwrap();
    let names: Vec<_> = names.into_iter().map(|t| t.fields.name).collect();
    assert_eq!(names, ["Later", "Rent"]);
    assert!(f.db.templates(bob).await.unwrap().is_empty());

    let mut raised = template(food, "Rent", Schedule::TwiceMonthly(day(1), day(2)));
    raised.amount = 45.into();
    let changed = f.db.change_template(user, first, raised.clone()).await;
    let changed = changed.unwrap();
    assert_eq!(changed.version, 2);
    assert_eq!(f.planned(user, "2027-01-10").await, ["Rent 2027-01-05 40"]);
    let february = [
        "Rent 2027-02-01 45",
        "Rent 2027-02-02 45",
        "Later 2027-02-05 40",
    ];
    assert_eq!(f.planned(user, "2027-02-10").await, february);
    let stale = f.db.change_template(user, first, raised.clone()).await;
    assert_eq!(stale, Err(Refused(VersionConflict)));
    let foreign = f.db.change_template(bob, changed, raised.clone()).await;
    assert_eq!(foreign, Err(Refused(TemplateNotFound)));
    let foreign = f.db.remove_template(bob, changed).await;
    assert_eq!(foreign, Err(Refused(TemplateNotFound)));

    // A category that is no longer active stays, but nothing new gets it.
    sqlx::query("UPDATE category SET status='inactive' WHERE user_id=$1")
        .bind(user)
        .execute(&f.pool)
        .await
        .unwrap();
    let changed = f.db.change_template(user, changed, raised.clone()).await;
    let changed = changed.unwrap();
    assert_eq!(f.planned(user, "2027-02-10").await, february);
    let refused = add("old", monthly("X"), "2027-01-01").await;
    assert_eq!(refused, Err(Refused(CategoryUnavailable)));

    let stale = f.db.remove_template(user, first).await;
    assert_eq!(stale, Err(Refused(VersionConflict)));
    f.db.remove_template(user, changed).await.unwrap();
    // The answer may have been lost, so the same request succeeds again.
    f.db.remove_template(user, changed).await.unwrap();
    let gone = f.db.change_template(user, changed, raised).await;
    assert_eq!(gone, Err(Refused(TemplateNotFound)));
    f.db.remove_template(user, later).await.unwrap();
    assert!(f.planned(user, "2027-02-10").await.is_empty());
    // January keeps its item, which no longer repeats.
    let item = f.named(user, "Rent").await;
    assert_eq!(item.template, None);
}

#[sqlx::test(migrations = false)]
async fn the_outlook_counts_repeating_items_and_each_installment_once(pool: PgPool) {
    let f = Fixture::new(pool).await;
    let user = f.user("alice").await;
    let now = time("2025-01-16T18:00:00Z");
    let read = async |user| f.db.outlook(user, now).await;
    assert_eq!(read(user).await.unwrap_err(), Refused(SetupRequired));
    let bank = f.account(user, 2, 5_000).await;
    let card = f.card(user).await;
    let roles = [(bank, Available)];
    let started = f.start(user, "k", setup(), &roles, "2025-01-16T18:00:00Z");
    let january = started.await.unwrap().month;
    // The open bill closes on January 20 and is due on February 9; the others a month apart.
    f.spend(user, card, 2, 3_000, Some(3)).await;
    let income = f.category(user, "income").await;
    let twice = Schedule::TwiceMonthly(day(15), day(31));
    let mut salary = template(income, "Salary", twice);
    (salary.kind, salary.currency_id, salary.amount) = (ItemKind::Income, 2, 20.into());
    let mut bonus = template(income, "Bonus", Schedule::Yearly(5, day(1)));
    (bonus.kind, bonus.currency_id, bonus.amount) = (ItemKind::Income, 2, 7.into());
    f.db.add_template(user, "bonus", bonus, None, now)
        .await
        .unwrap();
    f.db.add_template(user, "salary", salary, Some(january), now)
        .await
        .unwrap();
    // Excluding this month's skips one month only.
    sqlx::query("UPDATE budget_item SET included=false")
        .execute(&f.pool)
        .await
        .unwrap();
    let rows = f.saved_rows().await;
    let outlook = read(user).await.unwrap();
    assert_eq!(f.saved_rows().await, rows, "reading saved something");
    let shown: Vec<_> = outlook
        .months(4)
        .iter()
        .map(|ahead| {
            let f = &ahead.figures[&2];
            let day = ahead.month.first_day().to_string();
            (day, f.card_payments.clone(), f.money_left.clone())
        })
        .collect();
    let month = |day: &str, payment, left| (day.to_owned(), money(payment), money(left));
    assert_eq!(
        shown,
        [
            month("2025-02-01", 1_000, 4_040),
            month("2025-03-01", 1_000, 3_080),
            month("2025-04-01", 1_000, 2_120),
            month("2025-05-01", 0, 2_167)
        ]
    );
    // 900 now and in the next month, on top of what is already planned.
    let plan = PurchasePlan {
        currency_id: 2,
        amount: money(1_800),
        paid_with: PaidWith::Money(january),
        payment_count: 2,
    };
    let preview = async |plan| preview_purchase(f.db.as_ref(), user, plan, now).await;
    let with_card = |account_id| PurchasePlan {
        paid_with: PaidWith::CreditCard {
            account_id,
            bought: "2025-01-16".parse().unwrap(),
        },
        amount: money(18_000),
        ..plan.clone()
    };
    let on_card = preview(with_card(card)).await.unwrap();
    let payments: Vec<_> = on_card.months.iter().map(|m| m.payment.clone()).collect();
    assert_eq!(payments[..4], [0, 9_000, 9_000, 0].map(money));
    // 3,000 of the limit of 20,000 are used.
    let (used, impact) = on_card.card.unwrap();
    assert_eq!((used.name.as_str(), used.balance), ("Card", money(-3_000)));
    assert_eq!(impact.projected_over_limit_amount, Some(money(1_000)));
    let bob = f.user("bob").await;
    for foreign in [bank, f.card(bob).await] {
        let refused = preview(with_card(foreign)).await;
        assert_eq!(refused.unwrap_err(), Refused(AccountNotFound));
    }
    // Nor with a card that is no longer active.
    let set = async |status: &str| {
        sqlx::query("UPDATE account SET status=$2 WHERE id=$1")
            .bind(card)
            .bind(status)
            .execute(&f.pool)
            .await
            .unwrap();
    };
    set("inactive").await;
    let refused = preview(with_card(card)).await;
    assert_eq!(refused.unwrap_err(), Refused(AccountNotFound));
    set("active").await;
    let preview = preview(plan).await.unwrap();
    let left: Vec<_> = preview.months.iter().map(|m| m.left_with.clone()).collect();
    assert_eq!(left[..3], [4_100, 2_240, 1_280].map(money));
    assert_eq!((preview.currency_code.as_str(), left.len()), ("MXN", 7));
    assert_eq!(f.saved_rows().await, rows, "the preview saved something");
    assert!(f.db.currency_places(99_999).await.is_err());

    // A month that has not started counts its copies once.
    let february = time("2025-02-01T18:00:00Z");
    let forecast = f.db.outlook(user, february).await.unwrap();
    let gaps = |o: &Outlook| (o.closing_pending(), o.roles_missing());
    // Whether a bill can be closed follows the real clock, so this one waits in every month here.
    assert_eq!(gaps(&outlook), (true, false));
    assert_eq!(gaps(&forecast), (true, false));
    // February was not started, so March has no roles to copy.
    let march = time("2025-03-01T18:00:00Z");
    let later = f.db.outlook(user, march).await.unwrap();
    assert_eq!(gaps(&later), (true, true));
    let march = &forecast.months(1)[0].figures[&2];
    assert_eq!(
        (&march.income, &march.card_payments),
        (&money(40), &money(1_000))
    );
    assert_eq!(march.money_left, money(3_080));
}
