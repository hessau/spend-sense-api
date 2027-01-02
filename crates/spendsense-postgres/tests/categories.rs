use spendsense_app::{
    category::{Categories, Category, CategoryError, CategoryFilter, CategoryType},
    identity::{Identity, IdentityStore},
};
use spendsense_postgres::Postgres;
use sqlx::PgPool;
use std::sync::Arc;

fn winner(a: Result<Category, CategoryError>, b: Result<Category, CategoryError>) -> Category {
    match (a, b) {
        (Ok(c), Err(CategoryError::DuplicateName)) | (Err(CategoryError::DuplicateName), Ok(c)) => {
            c
        }
        other => panic!("expected one winner: {other:?}"),
    }
}
#[sqlx::test(migrations = false)]
async fn category_contract(pool: PgPool) {
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    db.migrate().await.unwrap();
    let mut owners = Vec::new();
    for name in ["alice", "bob"] {
        owners.push(
            db.provision(
                &Identity {
                    issuer: "https://categories.example/".into(),
                    subject: name.into(),
                },
                &format!("{name}@example.com"),
            )
            .await
            .unwrap()
            .id,
        );
    }
    let (alice, bob) = (owners[0], owners[1]);
    let categories = Categories::new(db);
    let systems = categories
        .list(alice, CategoryFilter::default())
        .await
        .unwrap();
    let actual: Vec<_> = systems
        .iter()
        .map(|c| (c.kind.as_str(), c.name.as_str()))
        .collect();
    assert_eq!(
        actual,
        vec![
            ("expense", "Entertainment"),
            ("expense", "Food"),
            ("expense", "Healthcare"),
            ("expense", "Housing"),
            ("expense", "Other expense"),
            ("expense", "Transportation"),
            ("expense", "Utilities"),
            ("income", "Freelance"),
            ("income", "Investments"),
            ("income", "Other income"),
            ("income", "Salary")
        ]
    );
    assert!(
        systems
            .iter()
            .all(|c| c.is_system && c.user_id.is_none() && c.active)
    );
    for system in &systems {
        assert_eq!(
            categories
                .update(alice, system.id, Some("Changed"), None)
                .await,
            Err(CategoryError::SystemImmutable)
        );
        assert_eq!(
            categories
                .update(alice, system.id, None, Some(CategoryType::Income))
                .await,
            Err(CategoryError::SystemImmutable)
        );
        for active in [false, true] {
            assert_eq!(
                categories.set_active(alice, system.id, active).await,
                Err(CategoryError::SystemImmutable)
            );
        }
        assert_eq!(
            categories.compatible(bob, system.id, system.kind).await,
            Ok(system.clone())
        );
    }
    let (a, b) = tokio::join!(
        categories.create(alice, "Custom", CategoryType::Expense),
        categories.create(alice, " custom ", CategoryType::Expense)
    );
    let original = winner(a, b);
    let other = categories
        .create(bob, "CUSTOM", CategoryType::Expense)
        .await
        .unwrap();
    categories
        .create(alice, "CUSTOM", CategoryType::Income)
        .await
        .unwrap();
    // A system category is one of the person's active categories, so its name is taken (8.11).
    for name in ["Food", " food ", "FOOD"] {
        assert_eq!(
            categories.create(alice, name, CategoryType::Expense).await,
            Err(CategoryError::DuplicateName)
        );
    }
    // The same name for the other type is still free, and so is a system name that is inactive
    // for nobody: "Food" is an expense, never an income.
    categories
        .create(alice, "Food", CategoryType::Income)
        .await
        .unwrap();
    // Renaming onto a system name, and changing type onto one, are refused the same way.
    let spare = categories
        .create(alice, "Spare", CategoryType::Expense)
        .await
        .unwrap();
    assert_eq!(
        categories
            .update(alice, spare.id, Some("Housing"), None)
            .await,
        Err(CategoryError::DuplicateName)
    );
    let salary = categories
        .create(alice, "Salary", CategoryType::Expense)
        .await
        .unwrap();
    assert_eq!(
        categories
            .update(alice, salary.id, None, Some(CategoryType::Income))
            .await,
        Err(CategoryError::DuplicateName)
    );
    assert!(
        !categories
            .list(alice, CategoryFilter::default())
            .await
            .unwrap()
            .iter()
            .any(|c| c.id == other.id)
    );
    for id in [original.id, i64::MAX] {
        assert_eq!(
            categories.update(bob, id, Some("Hidden"), None).await,
            Err(CategoryError::NotFound)
        );
        assert_eq!(
            categories
                .update(bob, id, None, Some(CategoryType::Income))
                .await,
            Err(CategoryError::NotFound)
        );
        assert_eq!(
            categories.set_active(bob, id, false).await,
            Err(CategoryError::NotFound)
        );
        assert_eq!(
            categories.compatible(bob, id, CategoryType::Expense).await,
            Err(CategoryError::NotFound)
        );
    }
    assert_eq!(
        categories
            .compatible(alice, original.id, CategoryType::Income)
            .await,
        Err(CategoryError::Incompatible)
    );
    assert_eq!(
        categories
            .compatible(alice, original.id, CategoryType::Expense)
            .await,
        Ok(original.clone())
    );
    let inactive = categories
        .set_active(alice, original.id, false)
        .await
        .unwrap();
    assert_eq!(
        categories
            .set_active(alice, original.id, false)
            .await
            .unwrap(),
        inactive
    );
    assert_eq!(
        categories
            .compatible(alice, original.id, CategoryType::Expense)
            .await,
        Err(CategoryError::Inactive)
    );
    let replacement = categories
        .create(alice, "Custom", CategoryType::Expense)
        .await
        .unwrap();
    assert_eq!(
        categories.set_active(alice, original.id, true).await,
        Err(CategoryError::DuplicateName)
    );
    assert_eq!(
        categories
            .update(alice, replacement.id, Some("Food"), None)
            .await,
        Err(CategoryError::DuplicateName)
    );
    let current = categories
        .list(alice, CategoryFilter::default())
        .await
        .unwrap();
    assert_eq!(
        current.iter().find(|c| c.id == replacement.id).unwrap(),
        &replacement
    );
    categories
        .set_active(alice, replacement.id, false)
        .await
        .unwrap();
    categories
        .update(alice, original.id, Some("Custom"), None)
        .await
        .unwrap();
    let (a, b) = tokio::join!(
        categories.set_active(alice, original.id, true),
        categories.set_active(alice, replacement.id, true)
    );
    let active = winner(a, b);
    assert_eq!(
        categories.set_active(alice, active.id, true).await.unwrap(),
        active
    );
    let left = categories
        .create(alice, "Left", CategoryType::Expense)
        .await
        .unwrap();
    let right = categories
        .create(alice, "Right", CategoryType::Expense)
        .await
        .unwrap();
    let (a, b) = tokio::join!(
        categories.update(alice, left.id, Some("Race"), None),
        categories.update(alice, right.id, Some(" race "), None)
    );
    winner(a, b);
    let editable = categories
        .create(alice, "Editable", CategoryType::Expense)
        .await
        .unwrap();
    let changed = categories
        .update(alice, editable.id, None, Some(CategoryType::Income))
        .await
        .unwrap();
    assert_eq!(changed.name, "Editable");
    assert_eq!(changed.kind, CategoryType::Income);
    assert_eq!(
        categories
            .compatible(alice, editable.id, CategoryType::Expense)
            .await,
        Err(CategoryError::Incompatible)
    );
    categories
        .create(alice, "Taken", CategoryType::Expense)
        .await
        .unwrap();
    assert_eq!(
        categories
            .update(
                alice,
                editable.id,
                Some("Taken"),
                Some(CategoryType::Expense)
            )
            .await,
        Err(CategoryError::DuplicateName)
    );
    let unchanged = categories
        .compatible(alice, editable.id, CategoryType::Income)
        .await
        .unwrap();
    assert_eq!(unchanged, changed);
    assert_eq!(
        categories.update(alice, editable.id, None, None).await,
        Err(CategoryError::InvalidUpdate)
    );
    categories
        .set_active(alice, editable.id, false)
        .await
        .unwrap();
    let inactive_edit = categories
        .update(
            alice,
            editable.id,
            Some("Taken"),
            Some(CategoryType::Expense),
        )
        .await
        .unwrap();
    assert!(!inactive_edit.active);
    assert_eq!(inactive_edit.kind, CategoryType::Expense);
    assert_eq!(
        categories.set_active(alice, editable.id, true).await,
        Err(CategoryError::DuplicateName)
    );
    let target = categories
        .create(alice, "TypeRace", CategoryType::Income)
        .await
        .unwrap();
    let contender = categories
        .create(alice, "TypeRace", CategoryType::Expense)
        .await
        .unwrap();
    let (a, b) = tokio::join!(
        categories.update(alice, target.id, None, Some(CategoryType::Expense)),
        categories.update(alice, contender.id, None, Some(CategoryType::Expense))
    );
    // Already-expense row succeeds; converting the income row conflicts atomically.
    assert_eq!(a, Err(CategoryError::DuplicateName));
    assert_eq!(b.unwrap(), contender);
    for kind in [CategoryType::Income, CategoryType::Expense] {
        for active in [true, false] {
            let rows = categories
                .list(
                    alice,
                    CategoryFilter {
                        kind: Some(kind),
                        active: Some(active),
                    },
                )
                .await
                .unwrap();
            assert!(rows.iter().all(|c| c.kind == kind
                && c.active == active
                && (c.is_system || c.user_id == Some(alice))));
        }
    }
    let preserved:bool=sqlx::query_scalar("SELECT deleted_at IS NULL AND user_id=$2 AND type='expense' AND NOT is_system FROM category WHERE id=$1")
        .bind(original.id).bind(alice).fetch_one(&pool).await.unwrap();
    assert!(preserved);
    for query in [
        "INSERT INTO category(name,type) VALUES ('Bad','expense')",
        "INSERT INTO category(user_id,name,type,is_system) SELECT id,'Bad','expense',true FROM app_user LIMIT 1",
        "INSERT INTO category(name,type,is_system) VALUES ('Bad','transfer',true)",
        "INSERT INTO category(name,type,status,is_system) VALUES ('Bad','income','closed',true)",
        "INSERT INTO category(name,type,is_system) VALUES ('   ','income',true)",
        "INSERT INTO category(name,type,is_system) VALUES ('Salary','income',true)",
    ] {
        assert!(sqlx::query(query).execute(&pool).await.is_err());
    }
}

#[sqlx::test(migrations = false)]
async fn historically_used_category_type_is_protected(pool: PgPool) {
    use spendsense_app::{
        account::{Accounts, CurrencySetup},
        identity::CompleteFields,
        transaction::*,
    };
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    let identity = Identity {
        issuer: "https://category-history.test/".into(),
        subject: "history".into(),
    };
    let u = db
        .provision(&identity, "history@example.com")
        .await
        .unwrap()
        .id;
    db.complete(
        &identity,
        &CompleteFields {
            username: "history".into(),
            first_name: "History".into(),
            last_name: "Test".into(),
        },
    )
    .await
    .unwrap();
    let a = Accounts::new(db.clone())
        .create(u, "Wallet", None, 1, &[CurrencySetup::zero(1, true)])
        .await
        .unwrap();
    let categories = Categories::new(db.clone());
    let category = categories
        .create(u, "Personal", CategoryType::Expense)
        .await
        .unwrap();
    let svc = Transactions::new(db.clone());
    let t = svc
        .create(
            u,
            "expense",
            TransactionDraft {
                account_id: a.id,
                currency_id: 1,
                kind: TransactionType::Expense,
                category_id: Some(category.id),
                adjustment_direction: None,
                amount: 10.into(),
                transaction_date: chrono::Utc::now(),
                description: "Expense".into(),
                notes: None,
            },
        )
        .await
        .unwrap();
    for deleted in [false, true] {
        if deleted {
            svc.delete(u, t.id).await.unwrap();
        }
        assert_eq!(
            categories
                .update(u, category.id, None, Some(CategoryType::Income))
                .await,
            Err(CategoryError::Referenced)
        );
        assert!(
            categories
                .update(u, category.id, Some("Renamed"), Some(CategoryType::Expense))
                .await
                .is_ok()
        );
        assert!(
            sqlx::query("UPDATE category SET type='income' WHERE id=$1")
                .bind(category.id)
                .execute(&pool)
                .await
                .is_err()
        );
    }
    categories.set_active(u, category.id, false).await.unwrap();
    // Recreate another row using a new category and exercise a raw SQL type-edit wait.
    let c = categories
        .create(u, "Raced", CategoryType::Income)
        .await
        .unwrap();
    let mut writer = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM category WHERE id=$1 FOR SHARE")
        .bind(c.id)
        .execute(&mut *writer)
        .await
        .unwrap();
    let worker_pool = pool.clone();
    let id = c.id;
    let task = tokio::spawn(async move {
        sqlx::query("UPDATE category SET type='expense' WHERE id=$1")
            .bind(id)
            .execute(&worker_pool)
            .await
    });
    let start = std::time::Instant::now();
    loop {
        let waiting:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND pid<>pg_backend_pid())").fetch_one(&pool).await.unwrap();
        if waiting {
            break;
        }
        assert!(start.elapsed().as_secs() < 10);
        tokio::task::yield_now().await;
    }
    sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,category_id,amount,description) VALUES($1,1,'income',$2,1,'Concurrent')").bind(a.id).bind(c.id).execute(&mut *writer).await.unwrap();
    writer.commit().await.unwrap();
    let error = task.await.unwrap().unwrap_err();
    assert_eq!(
        error.as_database_error().unwrap().constraint(),
        Some("category_type_referenced")
    );
}
