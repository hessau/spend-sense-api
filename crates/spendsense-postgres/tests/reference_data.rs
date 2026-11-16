use spendsense_app::reference_data::ReferenceDataStore;
use spendsense_postgres::Postgres;
use sqlx::PgPool;

#[sqlx::test(migrations = false)]
async fn seeded_reference_data_is_stable_and_retirement_is_filtered(pool: PgPool) {
    let database = Postgres::from_pool(pool.clone());
    database.migrate().await.unwrap();
    database.migrate().await.unwrap();

    let currencies = database.currencies().await.unwrap();
    assert_eq!(
        currencies
            .iter()
            .map(|row| row.code.as_str())
            .collect::<Vec<_>>(),
        vec!["EUR", "MXN", "USD"]
    );
    assert!(currencies.iter().all(|row| row.decimal_places == 2));
    assert_eq!(
        database
            .account_types()
            .await
            .unwrap()
            .iter()
            .map(|row| row.category.as_str())
            .collect::<Vec<_>>(),
        vec!["credit", "savings", "transactional"]
    );
    assert!(
        sqlx::query("INSERT INTO currency (name, code) VALUES ('Duplicate', 'USD')")
            .execute(&pool)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("INSERT INTO currency (name, code, decimal_places) VALUES ('Bad', 'BAD', 5)")
            .execute(&pool)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("INSERT INTO currency (name, code) VALUES (' ', 'ZZZ')")
            .execute(&pool)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("INSERT INTO account_type (name, category) VALUES ('Other', 'unknown')")
            .execute(&pool)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("INSERT INTO account_type (name, category) VALUES (' ', 'savings')")
            .execute(&pool)
            .await
            .is_err()
    );

    sqlx::query("UPDATE currency SET deleted_at = now() WHERE code = 'EUR'")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE account_type SET deleted_at = now() WHERE category = 'savings'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(database.currencies().await.unwrap().len(), 2);
    assert_eq!(database.account_types().await.unwrap().len(), 2);
    pool.close().await;
}
