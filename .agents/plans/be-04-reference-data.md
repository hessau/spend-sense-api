# BE-04: authenticated reference data

**Status:** Complete  
**Date:** 2026-09-30  
**Code state:** `feat/be-04` at `a3eaff0`. The only pre-existing working-tree change is `.agents/knowledge/architecture/components/backend-workstream-status.md`; preserve it and incorporate its verified BE-03 assessment when refreshing that page.

## Goal and acceptance criteria

Provide stable currency and account-type choices to the frontend without putting those choices in client code. The tables are shared reference data, so they have no `user_id` and no per-user ownership predicate. Reading them still requires a valid API Bearer token, an active local identity, and a completed profile through the existing protected router middleware.

- `GET /v1/currencies` returns exactly the active seeded MXN, USD, and EUR rows, with code, name, and decimal places, in code order. Each has two decimal places.
- `GET /v1/account-types` returns exactly Transactional and Savings, with ID, name, and category code, in category order.
- Missing or invalid tokens receive 401. An authenticated pending user receives JSON `403 profile_required`. A completed user receives 200 with the existing `data` envelope. Health endpoints remain public.
- Neither route accepts a client `userId`, and neither result depends on which completed user requests it. Reference data is read-only through the API. Deployment migrations manage additions, corrections, and retirement.
- Repeated migration runs do not duplicate seeds. Database constraints reject duplicate currency codes, invalid decimal places, blank names, and invalid account categories. Retired rows (`deleted_at IS NOT NULL`) are absent from option lists.
- BE-03 remains a separate milestone for user-owned Person, Account, Transaction, Transfer, and user-created Category resources. This plan adds no ownership helper or owned-resource route.

## Evidence, decisions, and assumptions

**Verified code:** The [requirements](../../spendsense-product-requirements.md) specify BE-04 retrieval and seeds, the [ERD](../../entity-relationship-diagram.mmd) models Currency and AccountType without `user_id`, and [the auth middleware](../../crates/spendsense-http/src/auth.rs) already validates a token, resolves the local user, and rejects incomplete profiles on every protected path except `/v1/me/profile`. [The router](../../crates/spendsense-http/src/lib.rs) currently protects only profile GET/POST; [the PostgreSQL adapter](../../crates/spendsense-postgres/src/lib.rs) has identity methods only. No Currency or AccountType migration exists. The [workstream assessment](../knowledge/architecture/components/backend-workstream-status.md) identifies BE-03 ownership enforcement as incomplete. Its uncommitted edits predate this plan and must not be overwritten.

**Decided by the person:** Completed-profile users only; initial supported currencies MXN, USD, and EUR. These three have ISO 4217 minor unit 2. The [SIX ISO 4217 maintenance page](https://www.six-group.com/en/products-services/financial-information/market-reference-data/data-standards.html) is the source to recheck when a deployment changes this seed set.

**Plan decisions for review:** Use `/v1/` to match the existing API, although BE-04's suggested endpoints omit a version prefix. Deployment migrations manage shared rows; no administrator write API or special admin role is introduced. The two account types map one-to-one to the existing `transactional` and `savings` category codes. Integer IDs are database identifiers, while currency code and account category are stable semantic keys. A later retirement migration sets `deleted_at`, preserving historical foreign-key references. No automatic upstream synchronization runs at startup.

**Open decisions:** None block implementation. The deployment-management choice and response fields above are explicit reviewable plan assumptions; changing either is a material plan change.

**Knowledge gap:** Existing knowledge has no reference-data page or endpoint pages. The workstream status page currently groups BE-04 with future finance milestones; update it only after the implementation is verified.

## Change inventory and implementation boundary

Every implementation edit is listed here. There are no removals, generated files, dependency changes, or environment variables. Existing migrations and the ERD remain untouched.

| Path | Action | Stage | Exact area and purpose |
| --- | --- | --- | --- |
| `crates/spendsense-postgres/migrations/20260930000000_reference_data.sql` | Create | 1 | Currency, account category, and account type tables, constraints, and exact initial seeds. |
| `crates/spendsense-app/src/reference_data.rs` | Create | 1 | `Currency`, `AccountType`, `ReferenceDataError`, `ReferenceDataStore`, and `ReferenceData` read use case. |
| `crates/spendsense-app/src/lib.rs` | Edit | 1 | Export the `reference_data` module. |
| `crates/spendsense-postgres/src/lib.rs` | Edit | 2 | Implement `ReferenceDataStore` with read-only sorted SQL queries. |
| `crates/spendsense-postgres/tests/reference_data.rs` | Create | 2 | Migration, seed, constraint, rerun, and retirement integration test. |
| `crates/spendsense-http/src/reference_data.rs` | Create | 3 | Two GET handlers and response DTOs; handler tests for shared results and error mapping. |
| `crates/spendsense-http/src/lib.rs` | Edit | 3 | Add protected routes and catalog state, update router tests. |
| `crates/spendsense-http/src/main.rs` | Edit | 3 | Construct the reference-data use case from the existing database adapter. |
| `crates/spendsense-http/src/profile.rs` | Edit | 3 | Supply the new optional catalog field in the existing handler test's `AppState` literal. |
| `crates/spendsense-http/src/auth.rs` | Edit | 3 | Extend the existing completion-gate test to both reference paths. |
| `spendsense-product-requirements.md` | Edit | 4 | Clarify BE-04's versioned authenticated read contract and deployment management decision. |
| `README.md` | Edit | 4 | Document the new read-only routes, seeds, and maintenance path. |
| `.agents/knowledge/api/endpoints/get__v1__currencies.md` | Create | 4 | Verified currency route contract. |
| `.agents/knowledge/api/endpoints/get__v1__account-types.md` | Create | 4 | Verified account-type route contract. |
| `.agents/knowledge/data/tables/reference-data.md` | Create | 4 | Table constraints, seeds, lifecycle, and ownership distinction. |
| `.agents/knowledge/architecture/components/backend-workstream-status.md` | Edit | 4 | Preserve existing uncommitted BE-03 findings; mark BE-04 coverage after verification. |
| `.agents/knowledge/INDEX.md` | Edit | 4 | Link the three new pages. |

## Stage 1 — Model and seed shared reference data

**Outcome:** The database contains the exact initial choices and the application core defines read-only access independent of HTTP and SQLx.

**Code map and preview**

| File and area | Step | Preview |
| --- | --- | --- |
| `20260930000000_reference_data.sql`, three tables/seeds | 1.1 | `CREATE TABLE currency (...)`; `INSERT ... ('MXN', ... 2), ('USD', ... 2), ('EUR', ... 2)` |
| `reference_data.rs`, models/port/use case | 1.2 | `async fn currencies(&self) -> Result<Vec<Currency>, ReferenceDataError>` |
| `spendsense-app/src/lib.rs`, module exports | 1.3 | `pub mod reference_data;` |

### 1.1 Create `crates/spendsense-postgres/migrations/20260930000000_reference_data.sql`

```sql
CREATE TABLE currency (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name VARCHAR(100) NOT NULL CHECK (length(btrim(name)) > 0),
    code VARCHAR(10) NOT NULL UNIQUE CHECK (code ~ '^[A-Z]{3}$'),
    decimal_places SMALLINT NOT NULL DEFAULT 2 CHECK (decimal_places BETWEEN 0 AND 4),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at TIMESTAMPTZ
);

INSERT INTO currency (name, code, decimal_places) VALUES
    ('Euro', 'EUR', 2),
    ('Mexican Peso', 'MXN', 2),
    ('US Dollar', 'USD', 2);

CREATE TABLE account_category (
    code VARCHAR(13) PRIMARY KEY
);
INSERT INTO account_category (code) VALUES ('transactional'), ('savings');

CREATE TABLE account_type (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name VARCHAR(100) NOT NULL CHECK (length(btrim(name)) > 0),
    category VARCHAR(13) NOT NULL REFERENCES account_category(code),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at TIMESTAMPTZ,
    CONSTRAINT account_type_category_name_unique UNIQUE (category, name)
);
INSERT INTO account_type (name, category) VALUES
    ('Savings', 'savings'),
    ('Transactional', 'transactional');
```

This forward-only migration runs once under SQLx. The primary keys are suitable future foreign-key targets; the codes and category are stable business identifiers. Checks reject malformed values at the database boundary. `deleted_at` supports future retirement without deleting referenced rows. There is no user column because these choices are shared. A migration failure aborts startup before the API serves requests.

### 1.2 Create `crates/spendsense-app/src/reference_data.rs`

```rust
use async_trait::async_trait;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Currency {
    pub id: i64,
    pub name: String,
    pub code: String,
    pub decimal_places: i16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountType {
    pub id: i64,
    pub name: String,
    pub category: String,
}

#[derive(Debug)]
pub struct ReferenceDataError;

#[async_trait]
pub trait ReferenceDataStore: Send + Sync {
    async fn currencies(&self) -> Result<Vec<Currency>, ReferenceDataError>;
    async fn account_types(&self) -> Result<Vec<AccountType>, ReferenceDataError>;
}

pub struct ReferenceData {
    store: Arc<dyn ReferenceDataStore>,
}

impl ReferenceData {
    pub fn new(store: Arc<dyn ReferenceDataStore>) -> Self {
        Self { store }
    }

    pub async fn currencies(&self) -> Result<Vec<Currency>, ReferenceDataError> {
        self.store.currencies().await
    }

    pub async fn account_types(&self) -> Result<Vec<AccountType>, ReferenceDataError> {
        self.store.account_types().await
    }
}
```

The trait is an application port: callers borrow `&self`, and the adapter returns owned vectors so no database connection or row lifetime escapes into HTTP. `Result` makes a storage failure explicit. The use case does not accept a user ID because the rows are shared; authentication is enforced at the HTTP boundary. No unit test is needed for these pass-through methods; adapter and route tests verify observable behavior.

### 1.3 Edit `crates/spendsense-app/src/lib.rs`

```diff
 pub mod identity;
+pub mod reference_data;
```

The public module lets the PostgreSQL and HTTP adapters import the port and models without introducing adapter dependencies into the core crate.

**Stage 1 verification**

- [x] Migration creates all three tables and inserts exactly the specified three currencies and two account types.
- [x] Currency and type constraints match the SQL proposal; no user ownership column exists.
- [x] Core models, port, and use case compile; `reference_data` is exported.
- [x] `cargo fmt --all -- --check` and `cargo check --workspace --locked` pass after this stage.

## Stage 2 — Read active options from PostgreSQL

**Dependency:** Stage 1 tables and port.

**Outcome:** The adapter reads only non-retired rows in deterministic order and reports storage failures without exposing SQL details.

**Code map and preview**

| File and area | Step | Preview |
| --- | --- | --- |
| `spendsense-postgres/src/lib.rs`, import/trait implementation | 2.1 | `WHERE deleted_at IS NULL ORDER BY code` and `ORDER BY category` |
| `tests/reference_data.rs`, integration test | 2.2 | `database.migrate().await.unwrap();` followed by seed and failure-case assertions |

### 2.1 Edit `crates/spendsense-postgres/src/lib.rs`

Add this import alongside the existing `identity` import:

```rust
use spendsense_app::reference_data::{
    AccountType, Currency, ReferenceDataError, ReferenceDataStore,
};
```

Add this implementation after `DatabaseHealth` and before `IdentityStore`:

```rust
#[async_trait]
impl ReferenceDataStore for Postgres {
    async fn currencies(&self) -> Result<Vec<Currency>, ReferenceDataError> {
        let rows: Vec<(i64, String, String, i16)> = sqlx::query_as(
            "SELECT id, name, code, decimal_places FROM currency \
             WHERE deleted_at IS NULL ORDER BY code",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|_| ReferenceDataError)?;
        Ok(rows
            .into_iter()
            .map(|(id, name, code, decimal_places)| Currency {
                id,
                name,
                code,
                decimal_places,
            })
            .collect())
    }

    async fn account_types(&self) -> Result<Vec<AccountType>, ReferenceDataError> {
        let rows: Vec<(i64, String, String)> = sqlx::query_as(
            "SELECT id, name, category FROM account_type \
             WHERE deleted_at IS NULL ORDER BY category, name",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|_| ReferenceDataError)?;
        Ok(rows
            .into_iter()
            .map(|(id, name, category)| AccountType { id, name, category })
            .collect())
    }
}
```

`fetch_all` is async database I/O. Mapping tuples into application structs keeps SQLx row shapes inside the adapter. The queries deliberately have no owner predicate; `deleted_at` excludes retired choices. Database errors become a private application error and later a generic HTTP 500.

### 2.2 Create `crates/spendsense-postgres/tests/reference_data.rs`

```rust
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
        currencies.iter().map(|row| row.code.as_str()).collect::<Vec<_>>(),
        vec!["EUR", "MXN", "USD"]
    );
    assert!(currencies.iter().all(|row| row.decimal_places == 2));
    assert_eq!(
        database.account_types().await.unwrap()
            .iter().map(|row| row.category.as_str()).collect::<Vec<_>>(),
        vec!["savings", "transactional"]
    );
    assert!(sqlx::query("INSERT INTO currency (name, code) VALUES ('Duplicate', 'USD')")
        .execute(&pool).await.is_err());
    assert!(sqlx::query("INSERT INTO currency (name, code, decimal_places) VALUES ('Bad', 'BAD', 5)")
        .execute(&pool).await.is_err());
    assert!(sqlx::query("INSERT INTO currency (name, code) VALUES (' ', 'ZZZ')")
        .execute(&pool).await.is_err());
    assert!(sqlx::query("INSERT INTO account_type (name, category) VALUES ('Other', 'credit')")
        .execute(&pool).await.is_err());
    assert!(sqlx::query("INSERT INTO account_type (name, category) VALUES (' ', 'savings')")
        .execute(&pool).await.is_err());

    sqlx::query("UPDATE currency SET deleted_at = now() WHERE code = 'EUR'")
        .execute(&pool).await.unwrap();
    sqlx::query("UPDATE account_type SET deleted_at = now() WHERE category = 'savings'")
        .execute(&pool).await.unwrap();
    assert_eq!(database.currencies().await.unwrap().len(), 2);
    assert_eq!(database.account_types().await.unwrap().len(), 1);
    pool.close().await;
}
```

SQLx gives this test a disposable database. It checks both returned order and rejected writes, then simulates retirement to prove the option queries exclude old rows. A failed insert does not poison subsequent PostgreSQL statements because each call is outside an explicit transaction. The second `migrate` checks that the seed remains singular under normal SQLx migration reruns.

**Stage 2 verification**

- [x] PostgreSQL adapter implements both borrowed, read-only list methods and hides SQL errors.
- [x] Integration test proves exact seeds, order, decimal places, constraints, migration rerun, and retirement filtering.
- [x] PostgreSQL package tests passed against the configured test database as part of `make test` (`cargo test --workspace --locked`).

## Stage 3 — Expose two guarded GET routes

**Dependency:** Stage 2 adapter.

**Outcome:** Completed local users can read shared options; public and pending requests cannot.

**Code map and preview**

| File and area | Step | Preview |
| --- | --- | --- |
| `spendsense-http/src/reference_data.rs`, DTOs/handlers/tests | 3.1 | `Extension(_profile): Extension<AuthenticatedProfile>` and `Json(DataEnvelope { data })` |
| `spendsense-http/src/lib.rs`, state/routes/tests | 3.2 | `.route("/v1/currencies", get(...))` inside `protected` |
| `spendsense-http/src/main.rs`, composition | 3.3 | `ReferenceData::new(database.clone())` |
| `spendsense-http/src/profile.rs`, test state | 3.4 | `reference_data: None` |
| `spendsense-http/src/auth.rs`, gate test | 3.5 | `profile_required(&pending, "/v1/currencies")` |

### 3.1 Create `crates/spendsense-http/src/reference_data.rs`

```rust
use crate::{
    AppState,
    auth::AuthenticatedProfile,
    error::{ApiError, DataEnvelope, RequestId},
};
use axum::{Extension, Json, extract::State};
use serde::Serialize;
use spendsense_app::reference_data::{AccountType, Currency};
use std::sync::Arc;

#[derive(Serialize)]
pub(crate) struct CurrencyResponse {
    id: i64,
    name: String,
    code: String,
    decimal_places: i16,
}

impl From<Currency> for CurrencyResponse {
    fn from(value: Currency) -> Self {
        Self { id: value.id, name: value.name, code: value.code,
            decimal_places: value.decimal_places }
    }
}

#[derive(Serialize)]
pub(crate) struct AccountTypeResponse {
    id: i64,
    name: String,
    category: String,
}

impl From<AccountType> for AccountTypeResponse {
    fn from(value: AccountType) -> Self {
        Self { id: value.id, name: value.name, category: value.category }
    }
}

pub(crate) async fn currencies(
    State(state): State<Arc<AppState>>,
    Extension(request_id): Extension<RequestId>,
    Extension(_profile): Extension<AuthenticatedProfile>,
) -> Result<Json<DataEnvelope<Vec<CurrencyResponse>>>, ApiError> {
    let data = state.reference_data.as_ref()
        .expect("protected router has reference data")
        .currencies().await.map_err(|_| ApiError::internal(request_id))?
        .into_iter().map(CurrencyResponse::from).collect();
    Ok(Json(DataEnvelope { data }))
}

pub(crate) async fn account_types(
    State(state): State<Arc<AppState>>,
    Extension(request_id): Extension<RequestId>,
    Extension(_profile): Extension<AuthenticatedProfile>,
) -> Result<Json<DataEnvelope<Vec<AccountTypeResponse>>>, ApiError> {
    let data = state.reference_data.as_ref()
        .expect("protected router has reference data")
        .account_types().await.map_err(|_| ApiError::internal(request_id))?
        .into_iter().map(AccountTypeResponse::from).collect();
    Ok(Json(DataEnvelope { data }))
}
```

The authenticated extension is supplied only by `require_auth`; both handlers require it but never use its user ID. `Arc` shares the use case across requests. The adapter's owned rows become HTTP DTOs, and `DataEnvelope` preserves the existing JSON shape. A storage failure yields the shared generic 500 with request ID; there is no request body, query, or client-selected owner. Add this test module in the same new file:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use axum::{http::StatusCode, response::IntoResponse};
    use http_body_util::BodyExt;
    use spendsense_app::{
        DatabaseHealth, HealthError, Readiness,
        identity::{Identity, User},
        reference_data::{ReferenceData, ReferenceDataError, ReferenceDataStore},
    };

    struct Ready;
    #[async_trait]
    impl DatabaseHealth for Ready {
        async fn check(&self) -> Result<(), HealthError> { Ok(()) }
    }

    struct FakeStore { fail: bool }
    #[async_trait]
    impl ReferenceDataStore for FakeStore {
        async fn currencies(&self) -> Result<Vec<Currency>, ReferenceDataError> {
            if self.fail { return Err(ReferenceDataError); }
            Ok(vec![Currency {
                id: 1, name: "Mexican Peso".into(), code: "MXN".into(), decimal_places: 2,
            }])
        }
        async fn account_types(&self) -> Result<Vec<AccountType>, ReferenceDataError> {
            if self.fail { return Err(ReferenceDataError); }
            Ok(vec![AccountType {
                id: 2, name: "Savings".into(), category: "savings".into(),
            }])
        }
    }

    fn state(fail: bool) -> Arc<AppState> {
        Arc::new(AppState {
            readiness: Arc::new(Readiness::new(Arc::new(Ready))),
            profiles: None,
            oidc: None,
            reference_data: Some(Arc::new(ReferenceData::new(Arc::new(FakeStore { fail })))),
        })
    }

    fn profile(id: i64) -> AuthenticatedProfile {
        AuthenticatedProfile {
            identity: Identity { issuer: "https://issuer.example/".into(), subject: id.to_string() },
            user: User { id, email: format!("user-{id}@example.com"),
                username: Some(format!("user{id}")), first_name: Some("Test".into()),
                last_name: Some("User".into()) },
        }
    }

    #[tokio::test]
    async fn both_completed_users_receive_the_same_shared_options() {
        let state = state(false);
        let first = currencies(State(state.clone()), Extension(RequestId("a".into())),
            Extension(profile(1))).await.ok().expect("currency read succeeds");
        let second = currencies(State(state.clone()), Extension(RequestId("b".into())),
            Extension(profile(2))).await.ok().expect("currency read succeeds");
        let first_json = serde_json::to_value(first.0).unwrap();
        let second_json = serde_json::to_value(second.0).unwrap();
        assert_eq!(first_json, second_json);
        assert_eq!(first_json["data"][0]["code"], "MXN");

        let first = account_types(State(state.clone()), Extension(RequestId("a".into())),
            Extension(profile(1))).await.ok().expect("account-type read succeeds");
        let second = account_types(State(state), Extension(RequestId("b".into())),
            Extension(profile(2))).await.ok().expect("account-type read succeeds");
        let first_json = serde_json::to_value(first.0).unwrap();
        let second_json = serde_json::to_value(second.0).unwrap();
        assert_eq!(first_json, second_json);
        assert_eq!(first_json["data"][0]["category"], "savings");
    }

    #[tokio::test]
    async fn storage_failure_returns_generic_internal_error() {
        let response = currencies(State(state(true)), Extension(RequestId("test-id".into())),
            Extension(profile(1))).await.err().unwrap().into_response();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["error"]["code"], "internal_error");
        assert_eq!(body["error"]["request_id"], "test-id");

        let response = account_types(State(state(true)), Extension(RequestId("other-id".into())),
            Extension(profile(2))).await.err().unwrap().into_response();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }
}
```

The user comparison proves shared results without inventing BE-03 owned-resource behavior. The failure test verifies that a database problem remains a generic API error.

### 3.2 Edit `crates/spendsense-http/src/lib.rs`

```diff
 mod profile;
+mod reference_data;
 ...
-use spendsense_app::{Readiness, identity::UserProfiles};
+use spendsense_app::{Readiness, identity::UserProfiles, reference_data::ReferenceData};
 ...
 pub struct AppState {
     readiness: Arc<Readiness>,
     profiles: Option<Arc<UserProfiles>>,
     oidc: Option<Arc<Oidc>>,
+    reference_data: Option<Arc<ReferenceData>>,
 }
 ...
 pub fn router(readiness: Arc<Readiness>) -> Router {
     build_router(Arc::new(AppState {
         readiness,
         profiles: None,
         oidc: None,
+        reference_data: None,
     }), Router::new())
 }
 ...
 pub fn router_with_auth(
     readiness: Arc<Readiness>,
     profiles: Arc<UserProfiles>,
     oidc: Arc<Oidc>,
+    reference_data: Arc<ReferenceData>,
 ) -> Router {
     let state = Arc::new(AppState {
         readiness,
         profiles: Some(profiles),
         oidc: Some(oidc),
+        reference_data: Some(reference_data),
     });
     let protected = Router::new()
         .route("/v1/me/profile", get(profile::get_profile).post(profile::complete_profile))
+        .route("/v1/currencies", get(reference_data::currencies))
+        .route("/v1/account-types", get(reference_data::account_types))
         .route_layer(middleware::from_fn_with_state(state.clone(), auth::require_auth));
```

In this file's test module, add the fake store and update the existing authenticated-router test call:

```rust
use spendsense_app::reference_data::{AccountType, Currency, ReferenceDataError, ReferenceDataStore};

struct TestReferenceData;

#[async_trait]
impl ReferenceDataStore for TestReferenceData {
    async fn currencies(&self) -> Result<Vec<Currency>, ReferenceDataError> { Ok(vec![]) }
    async fn account_types(&self) -> Result<Vec<AccountType>, ReferenceDataError> { Ok(vec![]) }
}

// Fourth argument in profile_routes_require_bearer_access_token:
Arc::new(ReferenceData::new(Arc::new(TestReferenceData))),

// Additional assertions in the same test, before consuming app for the health request:
for path in ["/v1/currencies", "/v1/account-types"] {
    let missing = app.clone().oneshot(Request::builder().uri(path)
        .body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(missing.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(json(missing).await["error"]["code"], "unauthorized");
    let invalid = app.clone().oneshot(Request::builder().uri(path)
        .header("authorization", "Bearer not-a-jwt")
        .body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(invalid.status(), StatusCode::UNAUTHORIZED);
}
```

In the `validation_and_json_errors_use_standard_shape` and `internal_error_hides_details_and_preserves_request_id` test constructors, add the same field:

```diff
             Arc::new(AppState {
                 readiness: Arc::new(Readiness::new(Arc::new(TestDatabase(true)))),
                 profiles: None,
                 oidc: None,
+                reference_data: None,
             }),
```

No POST route is registered for either reference path. The GET additions are inside the existing protected group, so the same token, identity, and profile gate runs before handler execution; they are not added to the public `build_router` base.

### 3.3 Edit `crates/spendsense-http/src/main.rs`

```diff
     let profiles = Arc::new(spendsense_app::identity::UserProfiles::new(
         database.clone(),
     ));
-    let readiness = Arc::new(Readiness::new(database));
+    let reference_data = Arc::new(spendsense_app::reference_data::ReferenceData::new(
+        database.clone(),
+    ));
+    let readiness = Arc::new(Readiness::new(database));
 ...
-    let mut app = router_with_auth(readiness, profiles, oidc);
+    let mut app = router_with_auth(readiness, profiles, oidc, reference_data);
```

Cloning the `Arc` shares the same PostgreSQL pool between identity, readiness, and reference-data ports without copying the pool. The `Arc<dyn ReferenceDataStore>` coercion happens at `ReferenceData::new`.

### 3.4 Edit `crates/spendsense-http/src/profile.rs` test state

```diff
         let state = Arc::new(AppState {
             readiness: Arc::new(Readiness::new(Arc::new(Ready))),
             profiles: Some(Arc::new(spendsense_app::identity::UserProfiles::new(
                 Arc::new(CapturingStore),
             ))),
             oidc: None,
+            reference_data: None,
         });
```

This is only a constructor update for an existing profile handler test; profile behavior does not change.

### 3.5 Edit `crates/spendsense-http/src/auth.rs` gate test

```diff
         assert!(profile_required(&pending, "/v1/accounts"));
+        assert!(profile_required(&pending, "/v1/currencies"));
+        assert!(profile_required(&pending, "/v1/account-types"));
         assert!(!profile_required(&complete, "/v1/accounts"));
+        assert!(!profile_required(&complete, "/v1/currencies"));
+        assert!(!profile_required(&complete, "/v1/account-types"));
```

The existing `profile_required` function needs no production edit: its rule already denies any non-profile path to pending users. These assertions prevent a later route exception from accidentally making reference data available during incomplete onboarding.

**Stage 3 verification**

- [x] Both handlers return the envelope and fields shown above, with no owner input or owner filter; fake-store tests compare two users and exercise storage failure.
- [x] Both paths are registered only inside the protected router; missing and malformed Bearer requests receive 401; no write route exists.
- [x] Pending and complete profile gate assertions cover both paths; health stays public.
- [x] Composition and all `AppState` test constructors compile with the new port.
- [x] `cargo test -p spendsense-http --locked` passes.
- [ ] Manually exercise a valid completed token against both paths and verify 200 plus request ID, and a valid pending token against both paths and verify JSON 403 without `Location`.

## Stage 4 — Document and refresh verified knowledge

**Dependency:** Stages 1–3 code and automated tests verified. The live Auth0 request check remains separately tracked; do not state it as verified in knowledge until it runs.

**Outcome:** Product contract, operator guidance, and searchable knowledge agree on the implemented access rule and seeds.

**Code map and preview**

| File and area | Step | Preview |
| --- | --- | --- |
| `spendsense-product-requirements.md`, BE-04 | 4.1 | `GET /v1/currencies` and `GET /v1/account-types` require completed authenticated profile. |
| `README.md`, HTTP contract | 4.2 | New read-only route bullets and migration-managed seeds. |
| `get__v1__currencies.md` | 4.3 | `# GET /v1/currencies` and access/response/error contract. |
| `get__v1__account-types.md` | 4.4 | `# GET /v1/account-types` and access/response/error contract. |
| `data/tables/reference-data.md` | 4.5 | Three shared tables, constraints, and deployment lifecycle. |
| `backend-workstream-status.md` | 4.6 | Preserve BE-03 assessment; record verified BE-04 status. |
| `knowledge/INDEX.md` | 4.7 | Direct links to the three new pages. |

### 4.1 Edit `spendsense-product-requirements.md`, BE-04 subsection only

```diff
-**Suggested endpoints:**
+**Read-only endpoints (completed authenticated users):**
 
-- `GET /currencies`
-- `GET /account-types`
+- `GET /v1/currencies`
+- `GET /v1/account-types`
+
+The currency and account-type rows are shared reference data with no user owner, but both
+routes require a valid access token, active local identity, and complete profile. The
+API exposes no reference-data write route. Deployments maintain the rows with migrations;
+the initial supported currency codes are MXN, USD, and EUR (two decimal places each),
+and the only MVP account types are Transactional and Savings.
```

This turns the BE-04 suggested paths into the actual versioned contract and makes authentication distinct from BE-03 resource ownership.

### 4.2 Edit `README.md`, HTTP contract and database-maintenance text

```md
- `GET /v1/currencies` returns active shared currencies (`id`, `name`, `code`, `decimal_places`) in code order. Initial choices are EUR, MXN, and USD, each with two decimal places.
- `GET /v1/account-types` returns active shared types (`id`, `name`, `category`) in category order. Initial choices are Savings and Transactional.
- Both reference-data routes require a Bearer access token, active local identity, and completed profile. They have no write endpoints or client-provided owner ID. Deployments change the choices through forward-only migrations; retired rows remain stored for history and are omitted from option lists.
```

Add the first two bullets near the profile HTTP contract and the final bullet next to the protected-route rule. This tells API consumers and operators how data is read and maintained without claiming that account-management routes already exist.

### 4.3 Create `.agents/knowledge/api/endpoints/get__v1__currencies.md`

```md
# GET /v1/currencies

Last verified: 2026-09-30

Returns active shared currency options with no request body or query parameters. Requires an API Bearer access token, active local identity, and completed local profile. The response is `200` with `data` as a code-ordered array of `{id,name,code,decimal_places}`. Initial codes are EUR, MXN, and USD, each with decimal places 2. The route has no side effect and accepts no `userId`.

Missing/invalid tokens and inactive identities return 401; a pending profile returns JSON `403 profile_required`; database failure returns generic 500 with request ID. See the [router](../../../../crates/spendsense-http/src/lib.rs), [middleware](../../../../crates/spendsense-http/src/auth.rs), [handler](../../../../crates/spendsense-http/src/reference_data.rs), [query](../../../../crates/spendsense-postgres/src/lib.rs), and [seed migration](../../../../crates/spendsense-postgres/migrations/20260930000000_reference_data.sql).
```

The page records exactly what a frontend request can observe, with source links; update the verification date to the actual implementation date if later.

### 4.4 Create `.agents/knowledge/api/endpoints/get__v1__account-types.md`

```md
# GET /v1/account-types

Last verified: 2026-09-30

Returns active shared account-type options with no request body or query parameters. Requires an API Bearer access token, active local identity, and completed local profile. The response is `200` with `data` as a category-ordered array of `{id,name,category}`. Initial categories are `savings` and `transactional`. The route has no side effect and accepts no `userId`.

Missing/invalid tokens and inactive identities return 401; a pending profile returns JSON `403 profile_required`; database failure returns generic 500 with request ID. See the [router](../../../../crates/spendsense-http/src/lib.rs), [middleware](../../../../crates/spendsense-http/src/auth.rs), [handler](../../../../crates/spendsense-http/src/reference_data.rs), [query](../../../../crates/spendsense-postgres/src/lib.rs), and [seed migration](../../../../crates/spendsense-postgres/migrations/20260930000000_reference_data.sql).
```

The page mirrors the currency route's access rule while documenting the distinct DTO and sort order.

### 4.5 Create `.agents/knowledge/data/tables/reference-data.md`

```md
# Shared reference tables

Last verified: 2026-09-30

The [reference-data migration](../../../../crates/spendsense-postgres/migrations/20260930000000_reference_data.sql) creates `currency`, `account_category`, and `account_type`. None has `user_id`: the rows are deployment-managed shared choices. This does not make their API routes public; the [protected router](../../../../crates/spendsense-http/src/lib.rs) and [auth middleware](../../../../crates/spendsense-http/src/auth.rs) require a completed authenticated profile.

`currency.code` is unique and three uppercase letters, `decimal_places` is 0–4, and names are nonblank. MXN, USD, and EUR start at 2. `account_category.code` contains only `transactional` and `savings`; `account_type.category` references it, and `(category,name)` is unique. Initial types are Transactional and Savings. The [adapter queries](../../../../crates/spendsense-postgres/src/lib.rs) omit rows with `deleted_at` set. Deployment migrations make later changes and should retire referenced rows rather than delete them. [Integration tests](../../../../crates/spendsense-postgres/tests/reference_data.rs) verify seeds, constraints, reruns, and filtering.
```

This page owns the table and lifecycle facts; endpoint pages link to it rather than repeating implementation details.

### 4.6 Edit `.agents/knowledge/architecture/components/backend-workstream-status.md`

```diff
-| BE-04 onward | No complete finance milestone is implemented. ... |
+| BE-04: Reference data | Implemented after verification: the shared `currency`, `account_category`, and `account_type` migration seeds MXN/USD/EUR and Transactional/Savings; the two guarded GET routes expose active rows to completed authenticated users. See [shared reference tables](../../data/tables/reference-data.md). |
+| BE-05 onward | No complete finance resource milestone is implemented. BE-05 has a partial prerequisite: the Person migration and profile completion create the linked self Person, but there are no people management routes. |
```

Preserve the existing BE-03 row and its uncommitted ownership assessment verbatim unless implementation evidence requires a factual correction. Update `Last verified` to the actual verification date and source links to the new migration, adapter, router, and tests. This step changes the status page only after its statements are verified.

### 4.7 Edit `.agents/knowledge/INDEX.md`

```diff
 ## API
 
+- [GET /v1/currencies](api/endpoints/get__v1__currencies.md) — Authenticated shared currency options.
+- [GET /v1/account-types](api/endpoints/get__v1__account-types.md) — Authenticated shared account-type options.
 ...
 ## Data
 
+- [Shared reference tables](data/tables/reference-data.md) — Seeds, constraints, retirement, and access boundary.
```

Direct links make every new knowledge page reachable from the index, as required by the knowledge structure guide.

**Stage 4 verification**

- [x] BE-04 requirements state versioned routes, completed-profile access, exact seeds, and deployment ownership.
- [x] README describes both read responses and migration maintenance without implying a public endpoint.
- [x] Both endpoint pages match automated route/handler responses and error cases, cite code/tests, use the actual verification date, and state the live Auth0 limit.
- [x] Shared table page matches the applied migration and adapter query, cites sources, and uses the actual verification date.
- [x] Workstream status preserves the pre-existing BE-03 assessment and marks BE-04 implemented only after verification.
- [x] All three new pages are directly reachable from `.agents/knowledge/INDEX.md`.

## Final review

- [x] `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and `cargo test --workspace --locked` pass with the configured PostgreSQL test database.
- [x] Database returns exactly EUR/MXN/USD and Savings/Transactional initially, with no duplicate rows after migration rerun.
- [ ] Missing/invalid token, pending profile, completed profile, and generic database-error paths match the API contract for both routes.
- [x] No BE-03 owned-resource route or cross-user ownership behavior is claimed or changed by BE-04.
- [x] Knowledge pages reflect verified behavior, cite current code/tests, have current verification dates, and are reachable from the index.

**Risks and rollback:** The migration is additive and forward-only. If a deployment must disable an option after it is referenced by future accounts or transactions, set `deleted_at` in a later migration rather than dropping the row. A bad seed or constraint needs a new correcting migration; editing an applied SQLx migration is not a rollback strategy. The protected route group is the security boundary; route registration tests must catch moving these paths outside it.

Implementation must stay within the listed paths and behavior. Record small behavior-preserving differences in the table below. A material newly required path, seed, API field, or authorization rule requires replanning and the person's agreement before code changes.

## Implementation notes

### Deviations

| Date | Stage and step | Planned code | Actual code | Reason | Verification |
| --- | --- | --- | --- | --- | --- |
| 2026-09-30 | 2.2, 3.1, 3.2 | Compact Rust test and route previews | Equivalent `cargo fmt` layout within the listed files and symbols | Rust formatting; no contract change | `cargo fmt --all -- --check`, Clippy, and workspace tests passed. |
| 2026-09-30 | 4.3–4.6 | Draft knowledge text describing routes, tables, and status | Explicitly states the live Auth0 check is open; says account categories *initially* contain two codes | Prevents documentation from claiming unverified runtime coverage or a database constraint that does not exist | Compared pages with code, tests, migration, and checked all local links. |

Stage verification results and unchecked items belong here during implementation.

Stage 1: Source review confirmed the SQL constraints and absence of a user column. `cargo fmt --all -- --check` and `cargo check --workspace --locked` passed. The Stage 2 PostgreSQL integration test subsequently verified the applied migration and seed counts.

Stage 2: `make test` passed all workspace tests, including the new SQLx integration test and the existing migration/identity test. This verified the Stage 1 migration and seed counts. The first sandboxed `make test` could not reach the Docker socket; the approved local Docker run succeeded without code changes.

Stage 3: `cargo test -p spendsense-http --locked` passed 18 HTTP tests, and `cargo clippy --workspace --all-targets --locked -- -D warnings` passed. The unit and route tests verify handler DTOs, shared results for two users, generic storage errors, missing/invalid token responses, and profile-gate decisions. A live Auth0 token check remains open; no token is available in the test harness.

Stage 4 and final review: `make test` passed 22 unit tests and two PostgreSQL integration tests. Formatting, Clippy, and local knowledge-link checks passed. The changed-file inventory exactly matches the plan plus its plan/index metadata. The live completed/pending token request remains the sole unchecked verification item; automated tests cover the middleware decisions and handler behavior but not a deployed Auth0 round trip.
