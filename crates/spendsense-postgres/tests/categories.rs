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
    categories
        .create(alice, "Food", CategoryType::Expense)
        .await
        .unwrap();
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
