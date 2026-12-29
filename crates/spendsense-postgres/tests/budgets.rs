//! What the budget tables accept and refuse by themselves, whatever the application sends.
use spendsense_app::{
    account::{Accounts, CurrencySetup},
    category::{Categories, CategoryError, CategoryType},
    identity::{CompleteFields, Identity, IdentityStore},
};
use spendsense_postgres::Postgres;
use sqlx::PgPool;
use std::sync::Arc;

struct Fixture {
    db: Arc<Postgres>,
    pool: PgPool,
    user: i64,
    account: i64,
    month: i64,
}

async fn fixture(pool: PgPool) -> Fixture {
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    let identity = Identity {
        issuer: "https://budgets.test/".into(),
        subject: "alice".into(),
    };
    let user = db.provision(&identity, "alice@example.com").await.unwrap();
    let names = CompleteFields {
        username: "alice".into(),
        first_name: "Alice".into(),
        last_name: "Test".into(),
    };
    db.complete(&identity, &names).await.unwrap();
    let account = Accounts::new(db.clone())
        .create(user.id, "Bank", None, 1, &[CurrencySetup::zero(1, true)])
        .await
        .unwrap();
    let month = sqlx::query_scalar(
        "INSERT INTO budget_month(user_id,month) VALUES($1,'2027-01-01') RETURNING id",
    )
    .bind(user.id)
    .fetch_one(&pool)
    .await
    .unwrap();
    Fixture {
        db,
        pool,
        user: user.id,
        account: account.id,
        month,
    }
}

impl Fixture {
    /// Runs SQL with `:user`, `:account`, `:month` and `:food` filled in.
    /// Returns the name of the constraint that refused it.
    async fn run(&self, sql: &str) -> Result<(), String> {
        let food = "(SELECT id FROM category WHERE name='Food')";
        let sql = sql
            .replace(":user", &self.user.to_string())
            .replace(":account", &self.account.to_string())
            .replace(":month", &self.month.to_string())
            .replace(":food", food);
        match sqlx::raw_sql(&sql).execute(&self.pool).await {
            Ok(_) => Ok(()),
            Err(error) => {
                let refused = error.as_database_error().and_then(|e| e.constraint());
                Err(refused.unwrap_or(&error.to_string()).to_owned())
            }
        }
    }

    async fn accepts(&self, sql: &str) {
        assert_eq!(self.run(sql).await, Ok(()), "{sql}");
    }

    async fn refuses(&self, constraint: &str, sql: &str) {
        assert_eq!(self.run(sql).await, Err(constraint.to_owned()), "{sql}");
    }

    async fn refuses_item(&self, constraint: &str, values: &str) {
        self.refuses(constraint, &item(values)).await;
    }
}

/// Values in order: every, day, second day, month.
fn template(rhythm: &str) -> String {
    format!(
        "INSERT INTO budget_template(user_id,currency_id,kind,category_id,name,amount,every,day,second_day,month)
         VALUES(:user,1,'expense',:food,'Rent',1,{rhythm})"
    )
}

/// Values in order: kind, category, name, amount.
fn item(values: &str) -> String {
    format!(
        "INSERT INTO budget_item(budget_month_id,currency_id,expected_date,kind,category_id,name,amount)
         VALUES(:month,1,'2027-01-15',{values})"
    )
}

#[sqlx::test(migrations = false)]
async fn a_user_has_one_budget_for_each_month(pool: PgPool) {
    let f = fixture(pool).await;
    let month =
        |date: &str| format!("INSERT INTO budget_month(user_id,month) VALUES(:user,{date})");
    f.accepts(&month("'2027-02-01'")).await;
    f.refuses("budget_month_user_month_unique", &month("'2027-01-01'"))
        .await;
    f.refuses("budget_month_first_day", &month("'2027-03-02'"))
        .await;
    f.refuses(
        "budget_month_version_check",
        "UPDATE budget_month SET version=0",
    )
    .await;
}

#[sqlx::test(migrations = false)]
async fn an_account_has_at_most_one_known_role_in_a_month(pool: PgPool) {
    let f = fixture(pool).await;
    let role =
        |role: &str| format!("INSERT INTO budget_account_role VALUES(:month,:account,'{role}')");
    f.refuses("budget_account_role_check", &role("savings"))
        .await;
    f.accepts(&role("available")).await;
    f.refuses("budget_account_role_pkey", &role("reserve"))
        .await;
    for role in ["reserve", "excluded"] {
        f.accepts(&format!("UPDATE budget_account_role SET role='{role}'"))
            .await;
    }
}

#[sqlx::test(migrations = false)]
async fn items_need_a_name_a_positive_amount_and_a_category_of_their_kind(pool: PgPool) {
    let f = fixture(pool).await;
    f.accepts(&item("'expense',:food,'Rent',0.0001")).await;
    f.accepts(&item(
        "'income',(SELECT id FROM category WHERE name='Salary'),'Pay',999999999999999.9999",
    ))
    .await;
    f.refuses_item("budget_item_name_check", "'expense',:food,'  ',1")
        .await;
    for amount in ["0", "-1"] {
        f.refuses_item(
            "budget_item_amount_check",
            &format!("'expense',:food,'Rent',{amount}"),
        )
        .await;
    }
    for kind in ["income", "gift"] {
        f.refuses_item(
            "budget_item_category_kind_fkey",
            &format!("'{kind}',:food,'Rent',1"),
        )
        .await;
    }
    f.refuses(
        "budget_item_version_check",
        "UPDATE budget_item SET version=0",
    )
    .await;
}

#[sqlx::test(migrations = false)]
async fn a_template_has_the_parts_of_its_rhythm(pool: PgPool) {
    let f = fixture(pool).await;
    for rhythm in [
        "'month',31,NULL,NULL",
        "'half_month',15,31,NULL",
        "'year',29,NULL,2",
    ] {
        f.accepts(&template(rhythm)).await;
    }
    for rhythm in [
        "'week',1,NULL,NULL",
        "'month',1,15,NULL",
        "'month',1,NULL,1",
        "'half_month',1,NULL,NULL",
        "'half_month',1,15,1",
        "'year',1,NULL,NULL",
        "'year',1,15,1",
    ] {
        f.refuses("budget_template_rhythm_check", &template(rhythm))
            .await;
    }
    for (check, rhythm) in [
        ("budget_template_day_check", "'month',0,NULL,NULL"),
        ("budget_template_day_check", "'month',32,NULL,NULL"),
        ("budget_template_second_day_check", "'half_month',1,32,NULL"),
        ("budget_template_month_check", "'year',1,NULL,13"),
    ] {
        f.refuses(check, &template(rhythm)).await;
    }
    for (check, change) in [
        ("budget_template_amount_check", "amount=0"),
        ("budget_template_name_check", "name=' '"),
        ("budget_template_category_kind_fkey", "kind='income'"),
        ("budget_template_version_check", "version=0"),
    ] {
        let change = format!("UPDATE budget_template SET {change}");
        f.refuses(check, &change).await;
    }
}

#[sqlx::test(migrations = false)]
async fn a_category_with_planned_items_keeps_its_type(pool: PgPool) {
    let f = fixture(pool).await;
    let categories = Categories::new(f.db.clone());
    let pets = categories
        .create(f.user, "Pets", CategoryType::Expense)
        .await
        .unwrap();
    f.accepts(&item(&format!("'expense',{},'Vet',50", pets.id)))
        .await;
    // A removed item still counts: its history must keep making sense.
    f.accepts("UPDATE budget_item SET removed_at=now()").await;
    let to_income = Some(CategoryType::Income);
    assert_eq!(
        categories.update(f.user, pets.id, None, to_income).await,
        Err(CategoryError::Referenced)
    );
    // So does one that only an earlier month still has.
    f.accepts("INSERT INTO budget_item_past_month(budget_item_id,budget_month_id,name,kind,category_id,currency_id,expected_date,amount)
         SELECT id,budget_month_id,name,kind,category_id,currency_id,expected_date,amount FROM budget_item").await;
    f.accepts("UPDATE budget_item SET category_id=:food").await;
    assert_eq!(
        categories.update(f.user, pets.id, None, to_income).await,
        Err(CategoryError::Referenced)
    );
    let renamed = categories
        .update(f.user, pets.id, Some("Animals"), None)
        .await
        .unwrap();
    assert_eq!(renamed.kind, CategoryType::Expense);
    f.accepts("DELETE FROM budget_item_past_month").await;
    // So does something that repeats, before any month has an item of it.
    f.accepts("DELETE FROM budget_item").await;
    let pets_repeat = template("'month',1,NULL,NULL").replace(":food", &pets.id.to_string());
    f.accepts(&pets_repeat).await;
    assert_eq!(
        categories.update(f.user, pets.id, None, to_income).await,
        Err(CategoryError::Referenced)
    );
    // Without items and templates, the type can still change.
    f.accepts("DELETE FROM budget_template").await;
    let changed = categories.update(f.user, pets.id, None, to_income).await;
    assert_eq!(changed.unwrap().kind, CategoryType::Income);
}

#[sqlx::test(migrations = false)]
async fn a_create_request_has_one_receipt(pool: PgPool) {
    let f = fixture(pool).await;
    let receipt = |operation: &str, key: &str| {
        format!(
            "INSERT INTO budget_create_receipt VALUES(:user,'{operation}','{key}','{{}}','{{}}')"
        )
    };
    f.accepts(&receipt("item", "a")).await;
    f.accepts(&receipt("month", "a")).await;
    f.refuses("budget_create_receipt_pkey", &receipt("item", "a"))
        .await;
    f.refuses("budget_create_receipt_key_check", &receipt("item", "a b"))
        .await;
}

#[sqlx::test(migrations = false)]
async fn the_time_zone_is_empty_until_the_user_chooses_one(pool: PgPool) {
    let f = fixture(pool).await;
    let saved: Option<String> = sqlx::query_scalar("SELECT reporting_timezone FROM app_user")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(saved, None);
    f.accepts("UPDATE app_user SET reporting_timezone='America/Mexico_City'")
        .await;
    f.refuses(
        "app_user_reporting_timezone_check",
        "UPDATE app_user SET reporting_timezone=' '",
    )
    .await;
}

#[sqlx::test(migrations = false)]
async fn a_transaction_and_an_item_have_one_link_above_zero(pool: PgPool) {
    let f = fixture(pool).await;
    f.accepts(&item("'expense',:food,'Rent',10")).await;
    f.accepts(
        "INSERT INTO financial_transaction(account_id,currency_id,type,category_id,amount,transaction_date,description)
         VALUES(:account,1,'expense',:food,10,now(),'Rent')",
    )
    .await;
    let link = |amount: &str| {
        format!(
            "INSERT INTO budget_link(transaction_id,budget_item_id,amount)
             SELECT t.id,i.id,{amount} FROM financial_transaction t CROSS JOIN budget_item i"
        )
    };
    for amount in ["0", "-1"] {
        f.refuses("budget_link_amount_check", &link(amount)).await;
    }
    f.accepts(&link("4")).await;
    f.refuses("budget_link_transaction_item_unique", &link("6"))
        .await;
    // After removing it, the two can be linked again.
    f.accepts("UPDATE budget_link SET removed_at=now()").await;
    f.accepts(&link("6")).await;
}

#[sqlx::test(migrations = false)]
async fn an_item_leaves_a_month_once(pool: PgPool) {
    let f = fixture(pool).await;
    f.accepts(&item("'expense',:food,'Rent',10")).await;
    let left = |amount: &str| {
        format!(
            "INSERT INTO budget_item_past_month(budget_item_id,budget_month_id,name,kind,category_id,currency_id,expected_date,amount)
             SELECT id,budget_month_id,name,kind,category_id,currency_id,expected_date,{amount} FROM budget_item"
        )
    };
    f.refuses("budget_item_past_month_amount_check", &left("0"))
        .await;
    f.accepts(&left("10")).await;
    f.refuses("budget_item_past_month_pkey", &left("10")).await;
}
