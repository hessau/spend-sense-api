//! Setting up budgets, and starting a month, on a real database.
use chrono::{DateTime, Utc};
use spendsense_app::{
    account::{Accounts, CurrencySetup},
    budget::{AccountRole::*, BudgetError::Refused, BudgetRefusal::*, *},
    identity::{CompleteFields, Identity, IdentityStore},
};
use spendsense_postgres::{Postgres, open_first_statement};
use sqlx::PgPool;
use std::sync::Arc;

const ZONE: &str = "America/Mexico_City";

fn time(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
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
    let change = "UPDATE budget_month SET version=2";
    sqlx::query(change).execute(&f.pool).await.unwrap();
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
    f.start(bob, "k", setup(), &[(his, Available)], january)
        .await
        .unwrap();
    assert_eq!(f.roles(bob, "2027-01-01").await, [(his, "available")]);
}
