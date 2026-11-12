# BE-07: Account management

- Status: **Complete — agreed metadata/lifecycle increment**, verified 2026-11-09. Full BE-07 currency/balance projections remain BE-08/09 dependencies.
- Date: 2026-10-03
- Code state: detached HEAD `6624a06`, initially clean working tree.
- Implementation authorized on 2026-11-09. The final exact-proposals section supersedes earlier draft-completion notes; no unresolved design decision blocks this increment.

## Outcome and agreed scope

Implement account **metadata and lifecycle first**: create, list, retrieve, update, deactivate, reactivate and close. The user selected this boundary on 2026-10-03. Currencies, opening balances and ledger-derived balances are dependencies on BE-08/BE-09 and are excluded from this increment.

Support filtering the two account kinds: transactional and savings. Code inspection confirms these already exist as `account_type.category`, referencing the shared `account_category` table. They are not transaction categories. The earlier clarification suggesting this was a requirements contradiction was corrected by inspecting the reference migration.

This is a BE-07 foundation increment, not the complete account/multi-currency workflow. Its account response omits currency and balance fields, and its list does not accept `currency_id` yet. Never invent zero balances or return empty currency arrays as if the complete contract existed. Public creation temporarily permits metadata-only accounts; BE-08 must provide atomic currency setup and an explicit upgrade/backfill policy for any such accounts before the full workflow ships.

### Observable acceptance criteria

1. All seven `/v1/accounts` operations require bearer authentication and a completed local profile.
2. Create resolves the caller's current, active self Person server-side. Missing/inactive/deleted self Person fails without creating an account. Requests cannot supply or change ownership.
3. Every read and mutation uses `account.person_id -> person.user_id`; missing and another user's account produce the same 404.
4. A selectable account type is a non-retired reference row in the transactional/savings grouping. Do not hardcode seeded numeric IDs.
5. Validate trimmed name (1–150 Unicode scalar values), alias (optional, at most 50), positive IDs and nonempty PATCHes. Unknown request/query fields are rejected.
6. Accounts have `active | inactive | closed` status. Closure preserves the row and historical ownership/type references.
7. List all owned, non-deleted accounts by default, including closed accounts, ordered by `lower(name), id`. Filter by `category`, `account_type_id` and `status`.
8. Mutations are atomic and concurrent status/metadata writes cannot reopen closed accounts or lose independent field edits. Idempotent transitions preserve `updated_at`.
9. Responses use established JSON envelopes/request IDs; generated OpenAPI includes all seven operations. Tests prove ownership, errors, lifecycle, filters and concurrency.

## Verified evidence and knowledge gaps

- [Requirements](../../spendsense-product-requirements.md), §§8.9, 10.4–10.6 and BE-07/08/09 establish ownership, types, lifecycle, currency invariants and transaction-derived balances.
- [ERD](../../entity-relationship-diagram.mmd): account name 150, alias 50, Person/type foreign keys, lifecycle and timestamps; AccountCurrency is distinct.
- [Reference-data knowledge](../knowledge/data/tables/reference-data.md) and [migration](../../crates/spendsense-postgres/migrations/20260930000000_reference_data.sql): shared `account_category`/`account_type`, seeded Transactional/Savings, retirement via `deleted_at`.
- [Sign-in flow](../knowledge/flows/sign-in-and-profile.md), [Person migration](../../crates/spendsense-postgres/migrations/20260929000001_person.sql) and [profile adapter](../../crates/spendsense-postgres/src/lib.rs): completion creates one current self Person. The unique index does not guarantee active status.
- [Workspace architecture](../knowledge/architecture/components/rust-workspace.md) and [category rules](../knowledge/domains/categories/rules.md): feature modules split application ports, PostgreSQL adapters and HTTP adapters. Categories supply a useful pattern, but their read-then-update lifecycle must not be copied for terminal account closure.
- [Router](../../crates/spendsense-http/src/lib.rs) and [auth](../../crates/spendsense-http/src/auth.rs): the protected router and existing profile gate can protect accounts without a new authorization framework.
- [Documentation coverage](../knowledge/api/documentation-coverage.md) matches `docs.rs`: only health/profile operations are registered. Add account operations without silently expanding category/reference documentation scope.
- No account, account-currency or transaction tables exist. Account knowledge pages are missing. Existing knowledge is accurate about this absence; reported checks are historical, not checks run during this planning task.

## Proposed policies and dependencies

These are design proposals, not existing behavior. They are defaults for review rather than additional scope questions:

- Closed is terminal and metadata is read-only. Closing an already closed account succeeds; deactivate/reactivate on a closed account returns 409. No zero-balance precondition is introduced because balances do not exist in this increment and the requirements do not specify that rule.
- Inactive accounts may be edited/reactivated. Create always starts active; PATCH cannot set status. No DELETE route or public `deleted_at` write exists.
- Omitted/null name or type means unchanged. Omitted alias means unchanged, null clears it, blank alias normalizes to null. An alias-only null PATCH is valid. Names and aliases need not be unique; account-name uniqueness is not required.
- Creation without an active self Person returns `409 self_person_required`. Do not create another Person automatically. Reads/history check Person ownership/non-deletion, not active status; future people retirement must preserve history access.
- Create and actual type changes reject retired types. Existing accounts retain readable retired-type metadata; a name/alias edit or unchanged type ID does not fail solely because the type was retired. Both kinds share asset behavior.
- Snake-case JSON follows existing HTTP DTOs. No pagination in this increment; unbounded lists are an acknowledged limitation.
- BE-08 extends the create transaction with required currency pairs/primary designation and opening adjustments; BE-09 supplies ledger-derived balances and transaction status checks. Those changes need their own explicit plans, migrations, money representation and tests. No decimal dependency is needed here.

## Single change inventory

Every future permitted path is listed here. No Cargo/lockfile/environment/CI/ERD/requirements edits or incidental refactors are implied.

| Exact path | Action | Stage | Affected code areas |
| --- | --- | --- | --- |
| `crates/spendsense-postgres/migrations/20261003000001_account.sql` | Create | 1 | account_status/account/foreign keys/indexes |
| `crates/spendsense-app/src/account.rs` | Create | 1, 4 | domain types, AccountStore, Accounts, validation and unit tests |
| `crates/spendsense-app/src/lib.rs` | Edit | 1 | public account module export |
| `crates/spendsense-postgres/src/account.rs` | Create | 2 | AccountStore impl, decoding, ownership queries and transactions |
| `crates/spendsense-postgres/src/lib.rs` | Edit | 2 | private account module registration only |
| `crates/spendsense-http/src/account.rs` | Create | 3, 4 | DTOs, validators, handlers, errors, routes, annotations and routed tests |
| `crates/spendsense-http/src/lib.rs` | Edit | 3, 4 | AppState/router wiring, every local fixture/caller, auth/OpenAPI tests |
| `crates/spendsense-http/src/main.rs` | Edit | 3 | construct/inject Accounts |
| `crates/spendsense-http/src/category.rs` | Edit | 3 | existing test AppState: accounts: None only |
| `crates/spendsense-http/src/profile.rs` | Edit | 3 | existing test AppState: accounts: None only |
| `crates/spendsense-http/src/reference_data.rs` | Edit | 3 | existing test AppState: accounts: None only |
| `crates/spendsense-http/src/docs.rs` | Edit | 3 | account operation registration/tag/introduction |
| `crates/spendsense-http/src/auth.rs` | Edit | 4 | account paths in existing profile-gate tests only |
| `crates/spendsense-postgres/tests/accounts.rs` | Create | 4 | database constraints, ownership, filters, lifecycle, rollback, races |
| `README.md` | Edit | 5 | metadata/lifecycle contract and dependency limits |
| `.agents/knowledge/domains/accounts/rules.md` | Create | 5 | verified validation/ownership/lifecycle |
| `.agents/knowledge/data/tables/account.md` | Create | 5 | verified storage/locks/indexes |
| `.agents/knowledge/api/endpoints/get__v1__accounts.md` | Create | 5 | list/filter contract |
| `.agents/knowledge/api/endpoints/post__v1__accounts.md` | Create | 5 | server-owned creation |
| `.agents/knowledge/api/endpoints/get__v1__accounts__param-accountid.md` | Create | 5 | detail visibility |
| `.agents/knowledge/api/endpoints/patch__v1__accounts__param-accountid.md` | Create | 5 | metadata/null semantics |
| `.agents/knowledge/api/endpoints/post__v1__accounts__param-accountid__deactivate.md` | Create | 5 | deactivation |
| `.agents/knowledge/api/endpoints/post__v1__accounts__param-accountid__reactivate.md` | Create | 5 | reactivation |
| `.agents/knowledge/api/endpoints/post__v1__accounts__param-accountid__close.md` | Create | 5 | closure |
| `.agents/knowledge/architecture/components/backend-workstream-status.md` | Edit | 5 | BE-03 account ownership and BE-07 increment/dependencies |
| `.agents/knowledge/architecture/components/rust-workspace.md` | Edit | 5 | account modules/runtime/seventh migration |
| `.agents/knowledge/flows/sign-in-and-profile.md` | Edit | 5 | financial account ownership after completion |
| `.agents/knowledge/api/documentation-coverage.md` | Edit | 5 | account operations and verification evidence |
| `.agents/knowledge/INDEX.md` | Edit | 5 | all new account links |
| `.agents/plans/be-07-account-management.md` | Edit | all | status/decisions/deviations/results |
| `.agents/plans/INDEX.md` | Edit | all | status |

## Stage 1 — Schema and application contract

**Outcome:** model financial accounts independently from login identities, following existing crate boundaries.

### Code map and preview

| Exact file | Symbols | Detailed step | Preview |
| --- | --- | --- | --- |
| `crates/spendsense-postgres/migrations/20261003000001_account.sql` | account_status/account/indexes | [1.1](#11-schema) | `person_id BIGINT NOT NULL REFERENCES person(id)` |
| `crates/spendsense-app/src/account.rs` | models/port/use cases | [1.2](#12-domain-and-port) | `pub struct Accounts { store: Arc<dyn AccountStore> }` |
| `crates/spendsense-app/src/lib.rs` | export | [1.3](#13-module-export) | `pub mod account;` |

### 1.1 Schema

Complete proposed migration:

```sql
CREATE TABLE account_status (code VARCHAR(8) PRIMARY KEY);
INSERT INTO account_status(code) VALUES ('active'), ('inactive'), ('closed');
CREATE TABLE account (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name VARCHAR(150) NOT NULL CHECK (length(btrim(name)) > 0),
    alias VARCHAR(50),
    account_type_id BIGINT NOT NULL REFERENCES account_type(id),
    person_id BIGINT NOT NULL REFERENCES person(id),
    status VARCHAR(8) NOT NULL DEFAULT 'active' REFERENCES account_status(code),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at TIMESTAMPTZ
);
CREATE INDEX account_person_id_idx ON account(person_id);
CREATE INDEX account_account_type_id_idx ON account(account_type_id);
```

Foreign keys ensure owners/types exist and prevent deletion while referenced. They cannot check the caller or type retirement: the adapter does that. No account category column or balance column is added. Apply only this new additive migration; never rewrite applied migrations.

### 1.2 Domain and port

Proposed core types and use cases in new `crates/spendsense-app/src/account.rs`:

```rust
use async_trait::async_trait;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountStatus { Active, Inactive, Closed }
impl AccountStatus {
    pub fn as_str(self) -> &'static str {
        match self { Self::Active => "active", Self::Inactive => "inactive", Self::Closed => "closed" }
    }
    pub fn parse(s: &str) -> Result<Self, AccountError> {
        match s { "active" => Ok(Self::Active), "inactive" => Ok(Self::Inactive),
            "closed" => Ok(Self::Closed), _ => Err(AccountError::InvalidInput) }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub id: i64, pub person_id: i64, pub name: String, pub alias: Option<String>,
    pub account_type_id: i64, pub account_type_name: String,
    pub category: String, pub status: AccountStatus,
}
#[derive(Clone, Debug, Default)]
pub struct AccountFilter {
    pub category: Option<String>, pub account_type_id: Option<i64>,
    pub status: Option<AccountStatus>,
}
#[derive(Clone, Debug, Default)]
pub enum AliasPatch { #[default] Keep, Set(Option<String>) }
#[derive(Clone, Debug)]
pub enum AccountChange {
    Update { name: Option<String>, alias: AliasPatch, account_type_id: Option<i64> },
    SetStatus(AccountStatus),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccountError { Storage, NotFound, SelfPersonRequired, InvalidType, InvalidInput, Closed }
#[async_trait]
pub trait AccountStore: Send + Sync {
    async fn list(&self, user_id: i64, filter: AccountFilter) -> Result<Vec<Account>, AccountError>;
    async fn get(&self, user_id: i64, id: i64) -> Result<Option<Account>, AccountError>;
    async fn create(&self, user_id: i64, name: &str, alias: Option<&str>,
        account_type_id: i64) -> Result<Account, AccountError>;
    async fn change(&self, user_id: i64, id: i64,
        change: AccountChange) -> Result<Account, AccountError>;
}
pub fn normalize_text(s: &str, limit: usize) -> Result<String, AccountError> {
    let s = s.trim();
    if s.is_empty() || s.chars().count() > limit || s.chars().any(char::is_control) {
        return Err(AccountError::InvalidInput);
    }
    Ok(s.to_owned())
}
pub fn normalize_alias(s: Option<&str>) -> Result<Option<String>, AccountError> {
    s.filter(|v| !v.trim().is_empty()).map(|v| normalize_text(v, 50)).transpose()
}
pub struct Accounts { store: Arc<dyn AccountStore> }
impl Accounts {
    pub fn new(store: Arc<dyn AccountStore>) -> Self { Self { store } }
    pub async fn list(&self, user: i64, f: AccountFilter) -> Result<Vec<Account>, AccountError> {
        if f.account_type_id.is_some_and(|id| id <= 0)
            || f.category.as_deref().is_some_and(|c| !matches!(c, "transactional" | "savings")) {
            return Err(AccountError::InvalidInput);
        }
        self.store.list(user, f).await
    }
    pub async fn get(&self, user: i64, id: i64) -> Result<Account, AccountError> {
        if id <= 0 { return Err(AccountError::InvalidInput); }
        self.store.get(user, id).await?.ok_or(AccountError::NotFound)
    }
    pub async fn create(&self, user: i64, name: &str, alias: Option<&str>,
        type_id: i64) -> Result<Account, AccountError> {
        if type_id <= 0 { return Err(AccountError::InvalidInput); }
        let name = normalize_text(name, 150)?;
        let alias = normalize_alias(alias)?;
        self.store.create(user, &name, alias.as_deref(), type_id).await
    }
    pub async fn update(&self, user: i64, id: i64, name: Option<&str>,
        alias: AliasPatch, type_id: Option<i64>) -> Result<Account, AccountError> {
        if id <= 0 || type_id.is_some_and(|v| v <= 0)
            || (name.is_none() && matches!(alias, AliasPatch::Keep) && type_id.is_none()) {
            return Err(AccountError::InvalidInput);
        }
        let name = name.map(|v| normalize_text(v, 150)).transpose()?;
        let alias = match alias {
            AliasPatch::Keep => AliasPatch::Keep,
            AliasPatch::Set(v) => AliasPatch::Set(normalize_alias(v.as_deref())?),
        };
        self.store.change(user, id, AccountChange::Update {
            name, alias, account_type_id: type_id }).await
    }
    pub async fn set_status(&self, user: i64, id: i64,
        status: AccountStatus) -> Result<Account, AccountError> {
        if id <= 0 { return Err(AccountError::InvalidInput); }
        self.store.change(user, id, AccountChange::SetStatus(status)).await
    }
}
```

`Arc<dyn AccountStore>` shares a database-independent interface; the app crate never imports SQLx. Borrowed input strings become owned normalized strings before the asynchronous store call. `Result` and `?` propagate failure; `Option` describes nullable/optional fields. `AliasPatch` distinguishes omission from clearing. Terminal status must be enforced inside the locked database transaction rather than a racing application read.

### 1.3 Module export

Add to `crates/spendsense-app/src/lib.rs`:

```rust
pub mod account;
```

The public module lets both adapters import its types without moving existing modules.

### Verification checklist

- [x] Add Step 1.1 migration; verify fresh migration and migration-runner retry.
- [x] Add Step 1.2 models/port/use cases and Step 1.3 export; compile the application crate.
- [x] Verify schema rejects nonexistent owner/type and unknown status, permits duplicate names and preserves referenced rows.
- [x] Verify Unicode name/alias boundaries, trimming, blank/control-character inputs and alias clearing.

## Stage 2 — Owner-scoped persistence

**Outcome:** atomic creation, owner-scoped retrieval/filtering and serialized metadata/lifecycle changes. Depends on Stage 1.

### Code map and preview

| Exact file | Symbols | Detailed step | Preview |
| --- | --- | --- | --- |
| `crates/spendsense-postgres/src/account.rs` | decode/AccountStore impl | [2.1](#21-query-and-transaction-proposals) | `SELECT ... FOR UPDATE OF a` |
| `crates/spendsense-postgres/src/lib.rs` | registration | [2.2](#22-adapter-registration) | `mod account;` |

### 2.1 Query and transaction proposals

New adapter imports `Postgres`, the account domain types and `async_trait`. Decode a tuple `(i64, i64, String, Option<String>, i64, String, String, String)` into Account; invalid stored status or SQLx errors map to `Storage` and never leak SQL to HTTP.

Exact shared projection for reads and mutations:

```sql
SELECT a.id,a.person_id,a.name,a.alias,a.account_type_id,t.name,t.category,a.status
FROM account a JOIN person p ON p.id=a.person_id
JOIN account_type t ON t.id=a.account_type_id
WHERE p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL
```

`list` appends/binds category/type/status in this order:

```sql
AND ($2::text IS NULL OR t.category=$2)
AND ($3::bigint IS NULL OR a.account_type_id=$3)
AND ($4::text IS NULL OR a.status=$4)
ORDER BY lower(a.name),a.id
```

`get` appends `AND a.id=$2`, uses `fetch_optional` and returns None for missing/foreign IDs. Reads do not exclude closed accounts or retired types.

`create` begins a transaction, resolves and share-locks the active self Person, then validates/share-locks the selected type:

```sql
SELECT id FROM person WHERE user_id=$1 AND is_self AND status='active'
AND deleted_at IS NULL FOR SHARE;
-- Missing -> SelfPersonRequired
SELECT id FROM account_type WHERE id=$1 AND deleted_at IS NULL
AND category IN ('transactional','savings') FOR SHARE;
-- Missing -> InvalidType
INSERT INTO account(name,alias,account_type_id,person_id)
VALUES($1,$2,$3,$4) RETURNING id;
```

These are three separate parameterized SQLx statements, not one multi-statement query. Bind insert name/alias/type/Person in that order. Read/decode the inserted projection in the transaction, commit and return it. Missing/retired references cannot leave an inserted account. Shared locks prevent simultaneous retirement from invalidating creation before commit. BE-08 will extend this transaction, not append currency writes after committing the account.

`change` begins a transaction, runs the owner-scoped projection with `AND a.id=$2 FOR UPDATE OF a`, then decodes the locked account or returns NotFound. Proposed branch:

```rust
if current.status == AccountStatus::Closed {
    match change {
        AccountChange::SetStatus(AccountStatus::Closed) => {
            tx.commit().await.map_err(|_| AccountError::Storage)?;
            return Ok(current);
        }
        _ => return Err(AccountError::Closed),
    }
}
let (name, alias, type_id, status) = match change {
    AccountChange::Update { name, alias, account_type_id } => {
        let alias = match alias { AliasPatch::Keep => current.alias.clone(), AliasPatch::Set(v) => v };
        (name.unwrap_or_else(|| current.name.clone()), alias,
            account_type_id.unwrap_or(current.account_type_id), current.status)
    }
    AccountChange::SetStatus(status) =>
        (current.name.clone(), current.alias.clone(), current.account_type_id, status),
};
```

Only if `type_id != current.account_type_id`, validate/share-lock the new type with the creation query. Then bind account ID/name/alias/type/status:

```sql
UPDATE account SET name=$2,alias=$3,account_type_id=$4,status=$5,
updated_at=CASE WHEN name IS DISTINCT FROM $2 OR alias IS DISTINCT FROM $3
 OR account_type_id IS DISTINCT FROM $4 OR status IS DISTINCT FROM $5
 THEN now() ELSE updated_at END
WHERE id=$1;
```

Read/decode final projection in the same transaction, commit, return. The private update by ID is valid only after locking the caller-owned row in that transaction. Separate-field PATCHes serialize and merge against the latest row. Close/reactivate cannot reopen a closed row. No operation writes `deleted_at`.

**Resolved 2026-11-09:** complete code/diff proposals are in the exact-proposals section; the corresponding implementation and checks passed as recorded above.

### 2.2 Adapter registration

Add to `crates/spendsense-postgres/src/lib.rs`:

```rust
mod account;
```

The module is private; its trait implementation is available through the public Postgres adapter.

### Verification checklist

- [x] Complete/review Step 2.1 method bodies before plan readiness.
- [x] Implement Step 2.1 and Step 2.2, keeping validation and writes in one transaction.
- [x] Verify two-owner list/get/all mutation isolation with identical missing/foreign errors.
- [x] Verify self Person/type retirement checks, failed-create counts and atomic PATCH rollback.
- [x] Verify deterministic combined filters, closed history visibility and idempotent timestamps.
- [x] Verify concurrent independent PATCHes and close/reactivate races against PostgreSQL.

## Stage 3 — HTTP and generated documentation

**Outcome:** seven metadata/lifecycle operations behind existing guards. Depends on Stages 1–2.

### Code map and preview

| Exact file | Symbols | Detailed step | Preview |
| --- | --- | --- | --- |
| `crates/spendsense-http/src/account.rs` | DTOs/validation/routes/handlers/errors/annotations | [3.1](#31-http-contract) | `.route("/v1/accounts", get(list).post(create))` |
| `crates/spendsense-http/src/lib.rs` | AppState/router/fixtures | [3.2](#32-composition) | `accounts: Option<Arc<Accounts>>` |
| `crates/spendsense-http/src/main.rs` | service construction | [3.2](#32-composition) | `Accounts::new(database.clone())` |
| `crates/spendsense-http/src/category.rs` | test AppState | [3.2](#32-composition) | `accounts: None,` |
| `crates/spendsense-http/src/profile.rs` | test AppState | [3.2](#32-composition) | `accounts: None,` |
| `crates/spendsense-http/src/reference_data.rs` | test AppState | [3.2](#32-composition) | `accounts: None,` |
| `crates/spendsense-http/src/docs.rs` | ApiDoc | [3.3](#33-openapi-registration) | `(name = "Accounts", ...)` |

### 3.1 HTTP contract

Proposed router and DTOs in new `crates/spendsense-http/src/account.rs`:

```rust
pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/v1/accounts", get(list).post(create))
        .route("/v1/accounts/{accountId}", get(detail).patch(update))
        .route("/v1/accounts/{accountId}/deactivate", post(deactivate))
        .route("/v1/accounts/{accountId}/reactivate", post(reactivate))
        .route("/v1/accounts/{accountId}/close", post(close))
}
#[derive(Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
struct CreateAccount { name: String, alias: Option<String>, account_type_id: i64 }
#[derive(Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
struct UpdateAccount {
    name: Option<String>,
    #[serde(default, deserialize_with = "alias_patch")]
    #[schema(value_type = Option<String>)]
    alias: AliasPatch,
    account_type_id: Option<i64>,
}
fn alias_patch<'de, D: serde::Deserializer<'de>>(d: D) -> Result<AliasPatch, D::Error> {
    Option::<String>::deserialize(d).map(AliasPatch::Set)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ListQuery { category: Option<String>, account_type_id: Option<i64>, status: Option<String> }
#[derive(Serialize, utoipa::ToSchema)]
struct AccountResponse {
    id: i64, name: String, alias: Option<String>, account_type_id: i64,
    account_type_name: String, category: String, status: String,
}
```

Serde's `default` supplies Keep for omission; explicit null runs the deserializer and becomes Set(None). This preserves PATCH meaning. The schema override represents the wire string/null rather than the application's enum. Check required/nullable schema output in tests.

`ValidatedJson` and `ValidateInput` validate names/aliases/type IDs and empty effective PATCH. Use the application normalization helpers. Unknown fields reject all ownership spellings (`person_id`, `personId`, `owner_id`, `user_id`), status, balances, currencies and transaction-category IDs. Strict list queries reject repeated/unknown filters, including future `currency_id`.

Handlers extract `State<Arc<AppState>>`, `RequestId` and `AuthenticatedProfile`; derive caller solely from `profile.user.id`. Parse paths via `Path<String>` with a shared positive-i64 helper so malformed/overflow IDs receive the JSON validation envelope. List extracts `Result<Query<ListQuery>, QueryRejection>`; parse status with AccountStatus::parse.

Create returns `201 DataEnvelope<AccountResponse>`; list returns `200 DataEnvelope<Vec<AccountResponse>>`; detail/PATCH/transitions return `200 DataEnvelope<AccountResponse>`. DTO conversion excludes internal Person ID. The three lifecycle handlers call one helper with explicit Active/Inactive/Closed targets.

| Error | Status/code |
| --- | --- |
| missing/foreign account | 404 `not_found` |
| missing active self Person | 409 `self_person_required` |
| unknown/retired/non-MVP type | 400 `account_type_unavailable` |
| invalid inputs | 400 `validation_error` with extraction field errors |
| malformed JSON/unknown body fields | 400 `invalid_json` |
| closed edit/reopen/deactivate | 409 `account_closed` |
| storage failure | 500 `internal_error` |
| missing/invalid bearer | existing 401 `unauthorized` |
| pending profile | existing 403 `profile_required` |

**Resolved 2026-11-09:** complete code/diff proposals are in the exact-proposals section; the corresponding implementation and checks passed as recorded above.

### 3.2 Composition

Focused additions in `crates/spendsense-http/src/lib.rs` (retain all existing fields/parameters):

```diff
+mod account;
+use spendsense_app::account::Accounts;
 pub struct AppState {
+    accounts: Option<Arc<Accounts>>,
 }
 pub fn router_with_auth(
     reference_data: Arc<ReferenceData>,
+    accounts: Arc<Accounts>,
 ) -> Router {
     let state = Arc::new(AppState {
+        accounts: Some(accounts),
     });
     let protected = Router::new()
+        .merge(account::routes())
         // Retain existing routes and shared auth route_layer.
```

Add `accounts: None` to `router()` and both direct local test AppState constructions in lib.rs. Add an unused AccountStore stub and pass its Accounts service to both existing router_with_auth test calls; Stage 4 must specify that stub's exact methods before readiness.

In `crates/spendsense-http/src/main.rs`:

```diff
+    let accounts = Arc::new(spendsense_app::account::Accounts::new(database.clone()));
     let readiness = Arc::new(Readiness::new(database));
-    let mut app = router_with_auth(readiness, profiles, oidc, categories, reference_data);
+    let mut app = router_with_auth(readiness, profiles, oidc, categories, reference_data, accounts);
```

Arc cloning shares the pool-backed adapter. Construct Accounts before readiness consumes the local database variable.

Each existing test AppState construction in `crates/spendsense-http/src/category.rs`, `crates/spendsense-http/src/profile.rs` and `crates/spendsense-http/src/reference_data.rs` receives this exact field:

```rust
accounts: None,
```

No behavior changes in these three feature modules.

### 3.3 OpenAPI registration

Add to the existing ApiDoc paths in `crates/spendsense-http/src/docs.rs`:

```rust
crate::account::list, crate::account::create, crate::account::detail,
crate::account::update, crate::account::deactivate,
crate::account::reactivate, crate::account::close
```

Add tag:

```rust
(name = "Accounts", description = "Caller-owned financial account metadata and lifecycle")
```

Replace introduction sentence fragment `future protected resources enforce 403 profile_required` with `Category, reference-data and account resources enforce 403 profile_required`. Account annotations declare bearer security, correct request/success/error schemas, 400/401/403/500, 404 on detail/mutations, 409 self-Person failure on create and 409 closed failures on mutations as applicable. Examples document nullable alias, filters, closure and currency/balance deferral. Do not register unrelated existing routes implicitly.

### Verification checklist

- [x] Complete Step 3.1 bodies/schema/annotation proposals before readiness.
- [x] Implement routes/DTOs/helpers/validation/errors and conversion.
- [x] Apply Step 3.2 to every listed composition/fixture location; compile all targets.
- [x] Register Step 3.3 paths/tag/description and verify all schema references.
- [x] Verify all seven envelopes/request IDs, strict input, alias semantics and error statuses.
- [x] Verify middleware rejects bearer/pending requests before the store and closed accounts remain readable.

## Stage 4 — Behavioral tests

**Outcome:** evidence of isolation, atomicity, lifecycle concurrency and the documented contract. Depends on Stages 1–3.

### Code map and preview

| Exact file | Symbols | Detailed step | Preview |
| --- | --- | --- | --- |
| `crates/spendsense-app/src/account.rs` | unit tests/recording store | [4.1](#41-test-proposals) | `assert!(normalize_text(&"é".repeat(150), 150).is_ok());` |
| `crates/spendsense-postgres/tests/accounts.rs` | real database tests | [4.1](#41-test-proposals) | `#[sqlx::test(migrations = false)]` |
| `crates/spendsense-http/src/account.rs` | routed tests/fake store | [4.1](#41-test-proposals) | `assert_eq!(body["error"]["request_id"], header_id);` |
| `crates/spendsense-http/src/lib.rs` | stub/bearer/OpenAPI assertions | [4.1](#41-test-proposals) | `("POST", "/v1/accounts/1/close")` |
| `crates/spendsense-http/src/auth.rs` | gate predicate coverage | [4.1](#41-test-proposals) | `assert!(profile_required(&pending, "/v1/accounts/1"));` |

### 4.1 Test proposals

Application preview:

```rust
#[test]
fn account_text_boundaries() {
    assert_eq!(normalize_text(" Wallet ", 150), Ok("Wallet".into()));
    assert!(normalize_text(&"é".repeat(150), 150).is_ok());
    assert_eq!(normalize_text(&"é".repeat(151), 150), Err(AccountError::InvalidInput));
    assert_eq!(normalize_alias(Some("  ")), Ok(None));
    assert_eq!(normalize_text("Wallet\nX", 150), Err(AccountError::InvalidInput));
}
```

This test checks externally meaningful validation boundaries rather than mirroring every internal branch. Add alias 50/51, Unicode/control cases and a recording store for IDs/filter/normalized fields and error propagation.

Database tests use the existing `#[sqlx::test(migrations = false)]` pattern, `Postgres::from_pool`, migration runner, IdentityStore provisioning **and completion** for Alice/Bob; category tests' pending-user fixture alone is insufficient. Resolve type IDs by category, never assumed numeric values. Required test bodies:

- Schema/migration retries: foreign-key/status failures, duplicate names allowed, referenced deletion blocked.
- Two-user create/list/detail/PATCH/deactivate/reactivate/close isolation and identical foreign/missing errors. Confirm server-assigned Person ID through independent SQL.
- Name/alias/type edits, type retirement, unchanged retired type, combined filters, inactive/closed visibility and deleted account invisibility.
- Missing/inactive/deleted self Person and invalid type create failures leave count unchanged. Invalid type PATCH leaves name/alias unchanged.
- Idempotent lifecycle/no-op PATCH timestamps checked across separate committed transactions. Closed ID/owner/type survive with `deleted_at IS NULL`.
- Concurrent separate-field PATCHes preserve both fields. Coordinate close/reactivate against actual row locks so final closed is deterministic; prove later reopen failure. Concurrent creates use the same unique self Person. No sleep-based race assertions.

Routed tests in account.rs use a recording fake AccountStore, fake completed profile, existing build_router/request-ID layer and `tower::ServiceExt`. Assert caller=42, actual normalized inputs/filters, every successful operation and 400/404/409/500 mappings without SQL leakage. Cases include omitted/null/string alias, empty effective PATCH, unknown/owner/status/currency/balance fields, repeated filters, malformed JSON, bad positive IDs and error/header request-ID agreement.

In lib.rs add an unused AccountStore stub (all four methods `unreachable!()`) for existing auth/docs fixtures. Append all seven account method/path pairs to missing/invalid bearer assertions. Extend existing OpenAPI operation/status/schema assertions to include account operations without weakening the original health/profile checks; all local references must resolve and bearer security must be declared.

In auth.rs extend existing pending/complete predicate test with account collection/detail/deactivate/reactivate/close paths. Distinguish predicate/router-composition evidence from end-to-end JWT verification; fake-profile routed tests do not verify OIDC.

**Resolved 2026-11-09:** complete code/diff proposals are in the exact-proposals section; the corresponding implementation and checks passed as recorded above.

### Verification checklist

- [x] Expand exact test bodies/fixtures for all five paths before readiness.
- [x] Implement application tests; run `cargo test -p spendsense-app --locked account`.
- [x] Implement PostgreSQL tests; run against the disposable test database.
- [x] Implement routed/bearer/profile/OpenAPI tests; run `cargo test -p spendsense-http --locked`.
- [x] Run `make test`, `cargo fmt --all -- --check`, and `cargo clippy --workspace --all-targets --locked -- -D warnings`.
- [x] Verify generated `/openapi.json` and public Scalar route through routed contract tests.
- [ ] Optional: browser smoke test of the new Scalar account operations (not performed).
- [x] Record live Auth0 limits separately: not performed; fixture tests do not prove a live tenant.

## Stage 5 — Documentation and verified knowledge

**Outcome:** readers can find the delivered contract and its currency/ledger dependencies. Depends on verified Stages 1–4.

### Code map and preview

The exact seven endpoint-page paths appear in the inventory and are enumerated again in Step 5.1; no directory-wide permission is implied.

| Exact file | Preview / edit area | Detailed step |
| --- | --- | --- |
| `README.md` | `### Account management` | [5.1](#51-content-proposals) |
| `.agents/knowledge/domains/accounts/rules.md` | `# Account rules` | [5.1](#51-content-proposals) |
| `.agents/knowledge/data/tables/account.md` | `# Account storage` | [5.1](#51-content-proposals) |
| `.agents/knowledge/api/endpoints/get__v1__accounts.md` | `# GET /v1/accounts` | [5.1](#51-content-proposals) |
| `.agents/knowledge/api/endpoints/post__v1__accounts.md` | `# POST /v1/accounts` | [5.1](#51-content-proposals) |
| `.agents/knowledge/api/endpoints/get__v1__accounts__param-accountid.md` | `# GET /v1/accounts/{accountId}` | [5.1](#51-content-proposals) |
| `.agents/knowledge/api/endpoints/patch__v1__accounts__param-accountid.md` | `# PATCH /v1/accounts/{accountId}` | [5.1](#51-content-proposals) |
| `.agents/knowledge/api/endpoints/post__v1__accounts__param-accountid__deactivate.md` | `# POST /v1/accounts/{accountId}/deactivate` | [5.1](#51-content-proposals) |
| `.agents/knowledge/api/endpoints/post__v1__accounts__param-accountid__reactivate.md` | `# POST /v1/accounts/{accountId}/reactivate` | [5.1](#51-content-proposals) |
| `.agents/knowledge/api/endpoints/post__v1__accounts__param-accountid__close.md` | `# POST /v1/accounts/{accountId}/close` | [5.1](#51-content-proposals) |
| `.agents/knowledge/architecture/components/backend-workstream-status.md` | `BE-07 foundation implemented; BE-08/09 pending` | [5.1](#51-content-proposals) |
| `.agents/knowledge/architecture/components/rust-workspace.md` | `Accounts / AccountStore / account migration` | [5.1](#51-content-proposals) |
| `.agents/knowledge/flows/sign-in-and-profile.md` | `Active self Person owns financial accounts` | [5.1](#51-content-proposals) |
| `.agents/knowledge/api/documentation-coverage.md` | `Seven account operations registered` | [5.1](#51-content-proposals) |
| `.agents/knowledge/INDEX.md` | account endpoint/domain/data links | [5.1](#51-content-proposals) |
| `.agents/plans/be-07-account-management.md` | verification/status/deviations | [5.1](#51-content-proposals) |
| `.agents/plans/INDEX.md` | agreed increment status | [5.1](#51-content-proposals) |

### 5.1 Content proposals

Proposed README addition:

```markdown
### Account management

`/v1/accounts` requires a Bearer access token and a complete local profile.
The server assigns the caller's active self Person. Create accepts name,
optional alias and account_type_id. PATCH accepts these metadata fields;
omitted alias is preserved and null clears it. List accepts category
(transactional/savings), account_type_id and status, and includes closed
accounts by default. Lifecycle routes use /deactivate, /reactivate and /close.
Closure retains the row and is terminal; closed metadata cannot be edited.
This increment does not implement currencies, opening balances, currency
filters or ledger-derived balances. The complete workflow awaits BE-08/09.
```

Create domain page with verified name/alias limits, ownership, PATCH null rules, missing-self error, type retirement, lifecycle/idempotence and duplicate-name policy. Create storage page with exact migration/constraints/indexes, ownership traversal, creation shared locks, mutation row locks and historical retention. Cite source symbols and independent database tests.

Create these endpoint pages with exact method/path, DTO/query examples, envelopes/request IDs, authentication/profile gate, errors, source/test links and currency/balance limits:

```text
.agents/knowledge/api/endpoints/get__v1__accounts.md
.agents/knowledge/api/endpoints/post__v1__accounts.md
.agents/knowledge/api/endpoints/get__v1__accounts__param-accountid.md
.agents/knowledge/api/endpoints/patch__v1__accounts__param-accountid.md
.agents/knowledge/api/endpoints/post__v1__accounts__param-accountid__deactivate.md
.agents/knowledge/api/endpoints/post__v1__accounts__param-accountid__reactivate.md
.agents/knowledge/api/endpoints/post__v1__accounts__param-accountid__close.md
```

Update backend status BE-03 with tested account isolation and replace accounts-absent claims with the delivered foundation and explicit BE-08/09 gaps. Update workspace with account modules/port/composition/seventh migration. Update sign-in flow with ownership resolution after profile completion; do not confuse financial Account with login provisioning. Update documentation coverage with the seven registered account operations and actual evidence, keeping unrelated exclusions accurate.

Add all nine new domain/data/endpoint links to knowledge INDEX in existing areas. Record actual verification dates and test limits. Change plan/index status only after the agreed metadata/lifecycle increment passes; retain the full BE-07 currency/balance dependency note.

**Resolved 2026-11-09:** complete code/diff proposals are in the exact-proposals section; the corresponding implementation and checks passed as recorded above.

### Verification checklist

- [x] Expand exact Markdown proposals before readiness.
- [x] Add README and nine verified knowledge pages.
- [x] Revise all four existing knowledge pages in the mapped areas.
- [x] Add all links to knowledge INDEX; verify index reachability and source links.
- [x] Check endpoint examples/status/error claims against tests and OpenAPI.
- [x] Record dates/results/dependencies and update plan/index status accurately.

## Final review and risks

- [x] Finish complete adapter/HTTP/test/Markdown code proposals before changing Draft to Ready for review.
- [x] Review proposed terminal closure, alias semantics, duplicate-name and type-retirement policies.
- [x] Verify every original acceptance criterion against code/tests.
- [x] Verify ownership and all failed writes leave correct persisted state.
- [x] Verify required workspace checks and OpenAPI consistency.
- [x] Verify knowledge accuracy, source links, dates and index reachability.
- [x] Keep full BE-07/BE-08/BE-09 dependencies visible; do not claim real balances or minimum-currency invariants exist.

The migration is additive. Roll back the application release while retaining populated account rows; dropping financial records is not a rollback procedure. Metadata-only accounts require a deliberate BE-08 upgrade policy. Future transaction writes must check/lock account status atomically, and Person/reference retirement must coordinate with ownership/history. Pagination is future work.

Implementation must stay within the finalized paths and behavior. Record only small behavior-preserving deviations inside listed areas. Material missing changes require replanning and agreement before coding.

## Implementation notes

Implementation and verification completed on 2026-11-09. Checkboxes reflect executed checks, with the optional browser smoke check left open. Earlier draft-completion notes are historical and resolved by the exact proposals below.

### Deviations

| Date | Stage and step | Planned code | Actual code | Reason | Verification |
| --- | --- | --- | --- | --- | --- |
| 2026-11-09 | 1/4 | Application/database tests in Stage 4 | Ran the already-proposed tests alongside Stages 1/2 | Verify behavior before wiring HTTP; no code/contract change | Application 2 targeted tests and database 3 account tests passed |
| 2026-11-09 | 3.1 | Private DTO types on crate-visible handlers | CreateAccount/UpdateAccount/ListQuery/AccountResponse use pub(crate) | Match handler visibility and existing profile module; wire schema unchanged | HTTP contract tests and Clippy with warnings denied passed |
| 2026-11-09 | 4.1 | AccountChange import in database tests | Removed unused import | Compiler hygiene, no test behavior change | Full workspace tests and Clippy passed |
| 2026-11-09 | all | Compact proposed Rust and documentation diffs | Applied rustfmt; reconciled stale knowledge sentences inside listed pages | Formatting and documentation accuracy only | fmt, link traversal and diff/inventory checks passed |

### Verification results

- Baseline remained 6624a06 with only the preexisting draft plan/index changes before implementation. No application behavior outside the inventory was changed.
- `cargo test -p spendsense-app --locked account`: 2 passed.
- `DATABASE_URL=... cargo test -p spendsense-postgres --test accounts --locked`: 3 passed, including actual PostgreSQL row-lock contention and rollback/ownership assertions.
- `cargo test -p spendsense-http --locked`: 25 passed.
- `make test`: 32 unit tests (7 application + 25 HTTP) and 6 PostgreSQL integration tests passed; doc tests passed.
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and `git diff --check`: passed.
- Knowledge traversal from INDEX reached every new account page; no missing knowledge/source links. Nine account pages added; four existing topic pages refreshed plus the knowledge index and README.
- Generated OpenAPI contract checks cover all 11 operations/eight paths, all references, account statuses/security, strict request schemas and required nullable alias output. Public Scalar HTML route remains covered. New account operations were not manually exercised in a browser or against a live Auth0 tenant.
- Docker Desktop was started and the repository's local PostgreSQL container used for disposable SQLx tests. The test database was used, not application data. No deployment, commit or pull request was created.
- Remaining product dependencies: BE-08 currencies/primary/setup/backfill/opening adjustments; BE-09 ledger-derived balances and transaction write rules. Metadata-only accounts must be upgraded deliberately before the complete currency workflow ships.


## Exact implementation proposals (2026-11-09)

The following full files and focused diffs complete the numbered stage proposals above. They supersede the earlier draft-completion notes. The user authorized this same metadata/lifecycle scope on 2026-11-09; the code baseline is still 6624a06. No additional feature behavior or dependency is introduced. Read each file with its stage's explanation and verification checklist; full code includes the specified helper methods, error paths and tests. Rust Result propagates failure; database transactions borrow their executor until commit, and the HTTP adapter translates domain errors into existing envelopes. Documentation states the delivered scope and links verification results instead of predicting them.


### Exact proposal 1: `crates/spendsense-app/src/account.rs`

This full proposed file implements the symbols and success/failure paths specified in its stage above.

```rust
use async_trait::async_trait;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountStatus {
    Active,
    Inactive,
    Closed,
}
impl AccountStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Inactive => "inactive",
            Self::Closed => "closed",
        }
    }
    pub fn parse(s: &str) -> Result<Self, AccountError> {
        match s {
            "active" => Ok(Self::Active),
            "inactive" => Ok(Self::Inactive),
            "closed" => Ok(Self::Closed),
            _ => Err(AccountError::InvalidInput),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub id: i64,
    pub person_id: i64,
    pub name: String,
    pub alias: Option<String>,
    pub account_type_id: i64,
    pub account_type_name: String,
    pub category: String,
    pub status: AccountStatus,
}
#[derive(Clone, Debug, Default)]
pub struct AccountFilter {
    pub category: Option<String>,
    pub account_type_id: Option<i64>,
    pub status: Option<AccountStatus>,
}
#[derive(Clone, Debug, Default)]
pub enum AliasPatch {
    #[default]
    Keep,
    Set(Option<String>),
}
#[derive(Clone, Debug)]
pub enum AccountChange {
    Update {
        name: Option<String>,
        alias: AliasPatch,
        account_type_id: Option<i64>,
    },
    SetStatus(AccountStatus),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccountError {
    Storage,
    NotFound,
    SelfPersonRequired,
    InvalidType,
    InvalidInput,
    Closed,
}
#[async_trait]
pub trait AccountStore: Send + Sync {
    async fn list(&self, user_id: i64, filter: AccountFilter)
    -> Result<Vec<Account>, AccountError>;
    async fn get(&self, user_id: i64, id: i64) -> Result<Option<Account>, AccountError>;
    async fn create(
        &self,
        user_id: i64,
        name: &str,
        alias: Option<&str>,
        account_type_id: i64,
    ) -> Result<Account, AccountError>;
    async fn change(
        &self,
        user_id: i64,
        id: i64,
        change: AccountChange,
    ) -> Result<Account, AccountError>;
}
pub fn normalize_text(s: &str, limit: usize) -> Result<String, AccountError> {
    let s = s.trim();
    if s.is_empty() || s.chars().count() > limit || s.chars().any(char::is_control) {
        return Err(AccountError::InvalidInput);
    }
    Ok(s.to_owned())
}
pub fn normalize_alias(s: Option<&str>) -> Result<Option<String>, AccountError> {
    s.filter(|v| !v.trim().is_empty())
        .map(|v| normalize_text(v, 50))
        .transpose()
}
pub struct Accounts {
    store: Arc<dyn AccountStore>,
}
impl Accounts {
    pub fn new(store: Arc<dyn AccountStore>) -> Self {
        Self { store }
    }
    pub async fn list(&self, user: i64, f: AccountFilter) -> Result<Vec<Account>, AccountError> {
        if f.account_type_id.is_some_and(|id| id <= 0)
            || f.category
                .as_deref()
                .is_some_and(|c| !matches!(c, "transactional" | "savings"))
        {
            return Err(AccountError::InvalidInput);
        }
        self.store.list(user, f).await
    }
    pub async fn get(&self, user: i64, id: i64) -> Result<Account, AccountError> {
        if id <= 0 {
            return Err(AccountError::InvalidInput);
        }
        self.store
            .get(user, id)
            .await?
            .ok_or(AccountError::NotFound)
    }
    pub async fn create(
        &self,
        user: i64,
        name: &str,
        alias: Option<&str>,
        type_id: i64,
    ) -> Result<Account, AccountError> {
        if type_id <= 0 {
            return Err(AccountError::InvalidInput);
        }
        let name = normalize_text(name, 150)?;
        let alias = normalize_alias(alias)?;
        self.store
            .create(user, &name, alias.as_deref(), type_id)
            .await
    }
    pub async fn update(
        &self,
        user: i64,
        id: i64,
        name: Option<&str>,
        alias: AliasPatch,
        type_id: Option<i64>,
    ) -> Result<Account, AccountError> {
        if id <= 0
            || type_id.is_some_and(|v| v <= 0)
            || (name.is_none() && matches!(alias, AliasPatch::Keep) && type_id.is_none())
        {
            return Err(AccountError::InvalidInput);
        }
        let name = name.map(|v| normalize_text(v, 150)).transpose()?;
        let alias = match alias {
            AliasPatch::Keep => AliasPatch::Keep,
            AliasPatch::Set(v) => AliasPatch::Set(normalize_alias(v.as_deref())?),
        };
        self.store
            .change(
                user,
                id,
                AccountChange::Update {
                    name,
                    alias,
                    account_type_id: type_id,
                },
            )
            .await
    }
    pub async fn set_status(
        &self,
        user: i64,
        id: i64,
        status: AccountStatus,
    ) -> Result<Account, AccountError> {
        if id <= 0 {
            return Err(AccountError::InvalidInput);
        }
        self.store
            .change(user, id, AccountChange::SetStatus(status))
            .await
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    #[test]
    fn text_and_alias_boundaries() {
        assert_eq!(
            normalize_text("\u{2003}Wallet\u{2003}", 150),
            Ok("Wallet".into())
        );
        for (value, limit) in [("é".repeat(150), 150), ("é".repeat(50), 50)] {
            assert!(normalize_text(&value, limit).is_ok());
            assert!(normalize_text(&(value + "x"), limit).is_err());
        }
        for value in ["", "  ", "A\nB", "A\0B"] {
            assert!(normalize_text(value, 150).is_err());
        }
        assert_eq!(normalize_alias(None), Ok(None));
        assert_eq!(normalize_alias(Some("  ")), Ok(None));
        assert_eq!(normalize_alias(Some(" Cash ")), Ok(Some("Cash".into())));
        assert!(normalize_alias(Some("A\nB")).is_err());
        assert_eq!(
            AccountStatus::parse("other"),
            Err(AccountError::InvalidInput)
        );
    }
    #[derive(Default)]
    struct Recording(Mutex<Vec<String>>);
    #[async_trait]
    impl AccountStore for Recording {
        async fn list(&self, user: i64, f: AccountFilter) -> Result<Vec<Account>, AccountError> {
            assert_eq!(user, 42);
            assert_eq!(f.category.as_deref(), Some("savings"));
            assert_eq!(f.account_type_id, Some(9));
            assert_eq!(f.status, Some(AccountStatus::Inactive));
            self.0.lock().unwrap().push("list".into());
            Ok(vec![])
        }
        async fn get(&self, user: i64, id: i64) -> Result<Option<Account>, AccountError> {
            assert_eq!((user, id), (42, 7));
            self.0.lock().unwrap().push("get".into());
            Ok(None)
        }
        async fn create(
            &self,
            user: i64,
            name: &str,
            alias: Option<&str>,
            type_id: i64,
        ) -> Result<Account, AccountError> {
            assert_eq!(
                (user, name, alias, type_id),
                (42, "Wallet", Some("Cash"), 9)
            );
            self.0.lock().unwrap().push("create".into());
            Err(AccountError::Storage)
        }
        async fn change(
            &self,
            user: i64,
            id: i64,
            c: AccountChange,
        ) -> Result<Account, AccountError> {
            assert_eq!((user, id), (42, 7));
            let label = match c {
                AccountChange::Update {
                    name,
                    alias,
                    account_type_id,
                } => {
                    assert_eq!(name.as_deref(), Some("Wallet"));
                    assert_eq!(account_type_id, Some(9));
                    match alias {
                        AliasPatch::Set(None) => "clear",
                        AliasPatch::Keep => "keep",
                        AliasPatch::Set(Some(v)) => {
                            assert_eq!(v, "Cash");
                            "set"
                        }
                    }
                }
                AccountChange::SetStatus(s) => {
                    assert_eq!(s, AccountStatus::Closed);
                    "close"
                }
            };
            self.0.lock().unwrap().push(label.into());
            Err(AccountError::Closed)
        }
    }
    #[tokio::test]
    async fn validates_before_store_and_preserves_normalization_and_failures() {
        let store = Arc::new(Recording::default());
        let accounts = Accounts::new(store.clone());
        assert_eq!(
            accounts.create(42, " ", None, 9).await,
            Err(AccountError::InvalidInput)
        );
        assert_eq!(
            accounts.create(42, "Wallet", None, 0).await,
            Err(AccountError::InvalidInput)
        );
        assert_eq!(accounts.get(42, 0).await, Err(AccountError::InvalidInput));
        assert_eq!(
            accounts.update(42, 7, None, AliasPatch::Keep, None).await,
            Err(AccountError::InvalidInput)
        );
        assert_eq!(
            accounts
                .update(42, 7, Some("Wallet"), AliasPatch::Keep, Some(-1))
                .await,
            Err(AccountError::InvalidInput)
        );
        assert_eq!(
            accounts.set_status(42, 0, AccountStatus::Closed).await,
            Err(AccountError::InvalidInput)
        );
        assert_eq!(
            accounts
                .list(
                    42,
                    AccountFilter {
                        category: Some("investment".into()),
                        ..Default::default()
                    }
                )
                .await,
            Err(AccountError::InvalidInput)
        );
        assert_eq!(
            accounts
                .list(
                    42,
                    AccountFilter {
                        account_type_id: Some(0),
                        ..Default::default()
                    }
                )
                .await,
            Err(AccountError::InvalidInput)
        );
        assert!(store.0.lock().unwrap().is_empty());
        assert_eq!(
            accounts.create(42, " Wallet ", Some(" Cash "), 9).await,
            Err(AccountError::Storage)
        );
        assert_eq!(accounts.get(42, 7).await, Err(AccountError::NotFound));
        assert_eq!(
            accounts
                .list(
                    42,
                    AccountFilter {
                        category: Some("savings".into()),
                        account_type_id: Some(9),
                        status: Some(AccountStatus::Inactive)
                    }
                )
                .await,
            Ok(vec![])
        );
        for alias in [
            AliasPatch::Keep,
            AliasPatch::Set(Some(" Cash ".into())),
            AliasPatch::Set(None),
            AliasPatch::Set(Some(" ".into())),
        ] {
            assert_eq!(
                accounts
                    .update(42, 7, Some(" Wallet "), alias, Some(9))
                    .await,
                Err(AccountError::Closed)
            );
        }
        assert_eq!(
            accounts.set_status(42, 7, AccountStatus::Closed).await,
            Err(AccountError::Closed)
        );
        assert_eq!(
            *store.0.lock().unwrap(),
            vec![
                "create", "get", "list", "keep", "set", "clear", "clear", "close"
            ]
        );
    }
}
```

### Exact proposal 2: `crates/spendsense-postgres/migrations/20261003000001_account.sql`

This full proposed file implements the symbols and success/failure paths specified in its stage above.

```sql
CREATE TABLE account_status (code VARCHAR(8) PRIMARY KEY);
INSERT INTO account_status(code) VALUES ('active'), ('inactive'), ('closed');
CREATE TABLE account (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name VARCHAR(150) NOT NULL CHECK (length(btrim(name)) > 0),
    alias VARCHAR(50),
    account_type_id BIGINT NOT NULL REFERENCES account_type(id),
    person_id BIGINT NOT NULL REFERENCES person(id),
    status VARCHAR(8) NOT NULL DEFAULT 'active' REFERENCES account_status(code),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at TIMESTAMPTZ
);
CREATE INDEX account_person_id_idx ON account(person_id);
CREATE INDEX account_account_type_id_idx ON account(account_type_id);
```

### Exact proposal 3: `crates/spendsense-postgres/src/account.rs`

This full proposed file implements the symbols and success/failure paths specified in its stage above.

```rust
use crate::Postgres;
use async_trait::async_trait;
use spendsense_app::account::{
    Account, AccountChange, AccountError, AccountFilter, AccountStatus, AccountStore, AliasPatch,
};
use sqlx::{Postgres as Pg, Transaction};

type Row = (
    i64,
    i64,
    String,
    Option<String>,
    i64,
    String,
    String,
    String,
);
const SELECT: &str =
    "SELECT a.id,a.person_id,a.name,a.alias,a.account_type_id,t.name,t.category,a.status
 FROM account a JOIN person p ON p.id=a.person_id JOIN account_type t ON t.id=a.account_type_id
 WHERE p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL";
fn storage(_: sqlx::Error) -> AccountError {
    AccountError::Storage
}
fn decode(r: Row) -> Result<Account, AccountError> {
    Ok(Account {
        id: r.0,
        person_id: r.1,
        name: r.2,
        alias: r.3,
        account_type_id: r.4,
        account_type_name: r.5,
        category: r.6,
        status: AccountStatus::parse(&r.7).map_err(|_| AccountError::Storage)?,
    })
}
async fn check_type(tx: &mut Transaction<'_, Pg>, id: i64) -> Result<(), AccountError> {
    sqlx::query_scalar::<_, i64>(
        "SELECT id FROM account_type WHERE id=$1 AND deleted_at IS NULL
        AND category IN ('transactional','savings') FOR SHARE",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?
    .ok_or(AccountError::InvalidType)?;
    Ok(())
}
async fn read_tx(
    tx: &mut Transaction<'_, Pg>,
    user: i64,
    id: i64,
) -> Result<Account, AccountError> {
    let r: Row = sqlx::query_as(&format!("{SELECT} AND a.id=$2"))
        .bind(user)
        .bind(id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    decode(r)
}
#[async_trait]
impl AccountStore for Postgres {
    async fn list(&self, user: i64, f: AccountFilter) -> Result<Vec<Account>, AccountError> {
        let rows: Vec<Row> = sqlx::query_as(&format!(
            "{SELECT}
            AND ($2::text IS NULL OR t.category=$2)
            AND ($3::bigint IS NULL OR a.account_type_id=$3)
            AND ($4::text IS NULL OR a.status=$4) ORDER BY lower(a.name),a.id"
        ))
        .bind(user)
        .bind(f.category)
        .bind(f.account_type_id)
        .bind(f.status.map(AccountStatus::as_str))
        .fetch_all(&self.pool)
        .await
        .map_err(storage)?;
        rows.into_iter().map(decode).collect()
    }
    async fn get(&self, user: i64, id: i64) -> Result<Option<Account>, AccountError> {
        let row: Option<Row> = sqlx::query_as(&format!("{SELECT} AND a.id=$2"))
            .bind(user)
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(storage)?;
        row.map(decode).transpose()
    }
    async fn create(
        &self,
        user: i64,
        name: &str,
        alias: Option<&str>,
        type_id: i64,
    ) -> Result<Account, AccountError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let person: i64 = sqlx::query_scalar(
            "SELECT id FROM person WHERE user_id=$1 AND is_self
            AND status='active' AND deleted_at IS NULL FOR SHARE",
        )
        .bind(user)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?
        .ok_or(AccountError::SelfPersonRequired)?;
        check_type(&mut tx, type_id).await?;
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO account(name,alias,account_type_id,person_id)
            VALUES($1,$2,$3,$4) RETURNING id",
        )
        .bind(name)
        .bind(alias)
        .bind(type_id)
        .bind(person)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        let account = read_tx(&mut tx, user, id).await?;
        tx.commit().await.map_err(storage)?;
        Ok(account)
    }
    async fn change(
        &self,
        user: i64,
        id: i64,
        change: AccountChange,
    ) -> Result<Account, AccountError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let row: Option<Row> = sqlx::query_as(&format!("{SELECT} AND a.id=$2 FOR UPDATE OF a"))
            .bind(user)
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?;
        let current = decode(row.ok_or(AccountError::NotFound)?)?;
        if current.status == AccountStatus::Closed {
            match change {
                AccountChange::SetStatus(AccountStatus::Closed) => {
                    tx.commit().await.map_err(storage)?;
                    return Ok(current);
                }
                _ => return Err(AccountError::Closed),
            }
        }
        let (name, alias, type_id, status) = match change {
            AccountChange::Update {
                name,
                alias,
                account_type_id,
            } => {
                let alias = match alias {
                    AliasPatch::Keep => current.alias.clone(),
                    AliasPatch::Set(v) => v,
                };
                (
                    name.unwrap_or_else(|| current.name.clone()),
                    alias,
                    account_type_id.unwrap_or(current.account_type_id),
                    current.status,
                )
            }
            AccountChange::SetStatus(status) => (
                current.name.clone(),
                current.alias.clone(),
                current.account_type_id,
                status,
            ),
        };
        if type_id != current.account_type_id {
            check_type(&mut tx, type_id).await?;
        }
        sqlx::query(
            "UPDATE account SET name=$2,alias=$3,account_type_id=$4,status=$5,
            updated_at=CASE WHEN name IS DISTINCT FROM $2 OR alias IS DISTINCT FROM $3
            OR account_type_id IS DISTINCT FROM $4 OR status IS DISTINCT FROM $5
            THEN now() ELSE updated_at END WHERE id=$1",
        )
        .bind(id)
        .bind(name)
        .bind(alias)
        .bind(type_id)
        .bind(status.as_str())
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        let account = read_tx(&mut tx, user, id).await?;
        tx.commit().await.map_err(storage)?;
        Ok(account)
    }
}
```

### Exact proposal 4: `crates/spendsense-http/src/account.rs`

This full proposed file implements the symbols and success/failure paths specified in its stage above.

```rust
use crate::{
    AppState,
    auth::AuthenticatedProfile,
    error::{ApiError, DataEnvelope, FieldError, RequestId},
    validation::{ValidateInput, ValidatedJson},
};
use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State, rejection::QueryRejection},
    http::StatusCode,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use spendsense_app::account::{
    Account, AccountError, AccountFilter, AccountStatus, Accounts, AliasPatch, normalize_alias,
    normalize_text,
};
use std::sync::Arc;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/v1/accounts", get(list).post(create))
        .route("/v1/accounts/{accountId}", get(detail).patch(update))
        .route("/v1/accounts/{accountId}/deactivate", post(deactivate))
        .route("/v1/accounts/{accountId}/reactivate", post(reactivate))
        .route("/v1/accounts/{accountId}/close", post(close))
}
#[derive(Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
struct CreateAccount {
    name: String,
    alias: Option<String>,
    account_type_id: i64,
}
#[derive(Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
struct UpdateAccount {
    name: Option<String>,
    #[serde(default, deserialize_with = "alias_patch")]
    #[schema(value_type=Option<String>,required=false)]
    alias: AliasPatch,
    account_type_id: Option<i64>,
}
fn alias_patch<'de, D: serde::Deserializer<'de>>(d: D) -> Result<AliasPatch, D::Error> {
    Option::<String>::deserialize(d).map(AliasPatch::Set)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ListQuery {
    category: Option<String>,
    account_type_id: Option<i64>,
    status: Option<String>,
}
#[derive(Serialize, utoipa::ToSchema)]
struct AccountResponse {
    id: i64,
    name: String,
    #[schema(required = true)]
    alias: Option<String>,
    account_type_id: i64,
    account_type_name: String,
    category: String,
    status: String,
}
impl From<Account> for AccountResponse {
    fn from(a: Account) -> Self {
        Self {
            id: a.id,
            name: a.name,
            alias: a.alias,
            account_type_id: a.account_type_id,
            account_type_name: a.account_type_name,
            category: a.category,
            status: a.status.as_str().into(),
        }
    }
}
fn field(name: &str, message: &str) -> FieldError {
    FieldError {
        field: name.into(),
        message: message.into(),
    }
}
fn text_errors(name: Option<&str>, alias: Option<&str>, type_id: Option<i64>) -> Vec<FieldError> {
    let mut errors = Vec::new();
    if name.is_some_and(|n| normalize_text(n, 150).is_err()) {
        errors.push(field(
            "name",
            "Must contain 1–150 characters and no control characters",
        ));
    }
    if normalize_alias(alias).is_err() {
        errors.push(field(
            "alias",
            "Must contain at most 50 characters and no control characters",
        ));
    }
    if type_id.is_some_and(|id| id <= 0) {
        errors.push(field("account_type_id", "Must be a positive integer"));
    }
    errors
}
impl ValidateInput for CreateAccount {
    fn validate(&self) -> Vec<FieldError> {
        text_errors(
            Some(&self.name),
            self.alias.as_deref(),
            Some(self.account_type_id),
        )
    }
}
impl ValidateInput for UpdateAccount {
    fn validate(&self) -> Vec<FieldError> {
        let alias = match &self.alias {
            AliasPatch::Keep => None,
            AliasPatch::Set(v) => v.as_deref(),
        };
        let mut errors = text_errors(self.name.as_deref(), alias, self.account_type_id);
        if self.name.is_none()
            && matches!(self.alias, AliasPatch::Keep)
            && self.account_type_id.is_none()
        {
            errors.push(field("input", "Provide name, alias or account_type_id"));
        }
        errors
    }
}
fn service(state: &AppState) -> &Accounts {
    state
        .accounts
        .as_deref()
        .expect("account service is configured")
}
fn invalid(name: &str, id: RequestId) -> ApiError {
    ApiError::validation(id, vec![field(name, "Invalid value")])
}
fn account_id(raw: &str, id: RequestId) -> Result<i64, ApiError> {
    raw.parse::<i64>()
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| invalid("accountId", id))
}
fn map_error(e: AccountError, id: RequestId) -> ApiError {
    let (status, code, message) = match e {
        AccountError::Storage => return ApiError::internal(id),
        AccountError::InvalidInput => return invalid("input", id),
        AccountError::NotFound => (StatusCode::NOT_FOUND, "not_found", "Resource not found"),
        AccountError::SelfPersonRequired => (
            StatusCode::CONFLICT,
            "self_person_required",
            "An active self Person is required",
        ),
        AccountError::InvalidType => (
            StatusCode::BAD_REQUEST,
            "account_type_unavailable",
            "Account type is unavailable",
        ),
        AccountError::Closed => (
            StatusCode::CONFLICT,
            "account_closed",
            "Closed accounts cannot be changed",
        ),
    };
    ApiError::new(status, code, message, id)
}
#[utoipa::path(get,path="/v1/accounts",tag="Accounts",security(("bearer_auth"=[])),
    description="Owned account metadata only; currencies and balances await BE-08/09. Includes all statuses by default. Category is account-type grouping. Ordered by name then ID.",
    params(("category"=Option<String>,Query,description="transactional or savings"),("account_type_id"=Option<i64>,Query,description="Positive account type ID"),("status"=Option<String>,Query,description="active, inactive or closed")),
    responses((status=200,description="Owned accounts",body=DataEnvelope<Vec<AccountResponse>>),
        (status=400,description="validation_error",body=crate::error::ErrorEnvelope),
        (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
        (status=403,description="profile_required",body=crate::error::ErrorEnvelope),
        (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn list(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    query: Result<Query<ListQuery>, QueryRejection>,
) -> Result<Json<DataEnvelope<Vec<AccountResponse>>>, ApiError> {
    let Query(q) = query.map_err(|_| invalid("query", id.clone()))?;
    if q.category
        .as_deref()
        .is_some_and(|s| !matches!(s, "transactional" | "savings"))
    {
        return Err(invalid("category", id));
    }
    if q.account_type_id.is_some_and(|n| n <= 0) {
        return Err(invalid("account_type_id", id));
    }
    let status = q
        .status
        .as_deref()
        .map(AccountStatus::parse)
        .transpose()
        .map_err(|_| invalid("status", id.clone()))?;
    let rows = service(&state)
        .list(
            profile.user.id,
            AccountFilter {
                category: q.category,
                account_type_id: q.account_type_id,
                status,
            },
        )
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope {
        data: rows.into_iter().map(Into::into).collect(),
    }))
}
#[utoipa::path(post,path="/v1/accounts",tag="Accounts",security(("bearer_auth"=[])),request_body=CreateAccount,
    description="Create active metadata-only account for the caller's active self Person. Ownership/status/currency/balance fields are rejected. Example: {\"name\":\"Wallet\",\"alias\":null,\"account_type_id\":2}. Type ID must come from reference data. BE-08 will add required currency setup.",
    responses((status=201,description="Account created",body=DataEnvelope<AccountResponse>),
        (status=400,description="invalid_json, validation_error or account_type_unavailable",body=crate::error::ErrorEnvelope),
        (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
        (status=409,description="self_person_required",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn create(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    ValidatedJson(input): ValidatedJson<CreateAccount>,
) -> Result<(StatusCode, Json<DataEnvelope<AccountResponse>>), ApiError> {
    let a = service(&state)
        .create(
            profile.user.id,
            &input.name,
            input.alias.as_deref(),
            input.account_type_id,
        )
        .await
        .map_err(|e| map_error(e, id))?;
    Ok((StatusCode::CREATED, Json(DataEnvelope { data: a.into() })))
}
#[utoipa::path(get,path="/v1/accounts/{accountId}",tag="Accounts",security(("bearer_auth"=[])),
    params(("accountId"=i64,Path,description="Positive account ID")),
    description="Read owned metadata, including inactive/closed accounts and retired type metadata. Missing and foreign IDs have identical responses. No currency/balance projection yet.",
    responses((status=200,description="Account metadata",body=DataEnvelope<AccountResponse>),(status=400,description="validation_error",body=crate::error::ErrorEnvelope),
        (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
        (status=404,description="not_found",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn detail(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
) -> Result<Json<DataEnvelope<AccountResponse>>, ApiError> {
    let aid = account_id(&raw, id.clone())?;
    let a = service(&state)
        .get(profile.user.id, aid)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope { data: a.into() }))
}
#[utoipa::path(patch,path="/v1/accounts/{accountId}",tag="Accounts",security(("bearer_auth"=[])),request_body=UpdateAccount,
    params(("accountId"=i64,Path,description="Positive account ID")),
    description="Edit active/inactive metadata atomically. Omitted alias is preserved; null/blank clears it. Null name/type are unchanged. No effective fields is invalid. Changed types must be available; unchanged retired type is allowed. Example: {\"alias\":null}. Closed accounts are read-only.",
    responses((status=200,description="Updated account",body=DataEnvelope<AccountResponse>),(status=400,description="invalid_json, validation_error or account_type_unavailable",body=crate::error::ErrorEnvelope),
        (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
        (status=404,description="not_found",body=crate::error::ErrorEnvelope),(status=409,description="account_closed",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn update(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
    ValidatedJson(input): ValidatedJson<UpdateAccount>,
) -> Result<Json<DataEnvelope<AccountResponse>>, ApiError> {
    let aid = account_id(&raw, id.clone())?;
    let a = service(&state)
        .update(
            profile.user.id,
            aid,
            input.name.as_deref(),
            input.alias,
            input.account_type_id,
        )
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope { data: a.into() }))
}
async fn change_status(
    state: Arc<AppState>,
    id: RequestId,
    profile: AuthenticatedProfile,
    raw: String,
    status: AccountStatus,
) -> Result<Json<DataEnvelope<AccountResponse>>, ApiError> {
    let aid = account_id(&raw, id.clone())?;
    let a = service(&state)
        .set_status(profile.user.id, aid, status)
        .await
        .map_err(|e| map_error(e, id))?;
    Ok(Json(DataEnvelope { data: a.into() }))
}

#[utoipa::path(post,path="/v1/accounts/{accountId}/deactivate",tag="Accounts",security(("bearer_auth"=[])),
    description="Idempotently deactivate an active/inactive account. Closed accounts reject this operation.",
    params(("accountId"=i64,Path,description="Positive account ID")),
    responses((status=200,description="Account status",body=DataEnvelope<AccountResponse>),(status=400,description="validation_error",body=crate::error::ErrorEnvelope),
        (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
        (status=404,description="not_found",body=crate::error::ErrorEnvelope),(status=409,description="account_closed",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn deactivate(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
) -> Result<Json<DataEnvelope<AccountResponse>>, ApiError> {
    change_status(state, id, profile, raw, AccountStatus::Inactive).await
}

#[utoipa::path(post,path="/v1/accounts/{accountId}/reactivate",tag="Accounts",security(("bearer_auth"=[])),
    description="Idempotently reactivate an active/inactive account. Closed accounts cannot reopen.",
    params(("accountId"=i64,Path,description="Positive account ID")),
    responses((status=200,description="Account status",body=DataEnvelope<AccountResponse>),(status=400,description="validation_error",body=crate::error::ErrorEnvelope),
        (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
        (status=404,description="not_found",body=crate::error::ErrorEnvelope),(status=409,description="account_closed",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn reactivate(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
) -> Result<Json<DataEnvelope<AccountResponse>>, ApiError> {
    change_status(state, id, profile, raw, AccountStatus::Active).await
}

#[utoipa::path(post,path="/v1/accounts/{accountId}/close",tag="Accounts",security(("bearer_auth"=[])),
    description="Terminal, idempotent closure preserves metadata and ownership. No balance precondition in this increment.",
    params(("accountId"=i64,Path,description="Positive account ID")),
    responses((status=200,description="Account status",body=DataEnvelope<AccountResponse>),(status=400,description="validation_error",body=crate::error::ErrorEnvelope),
        (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
        (status=404,description="not_found",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn close(
    State(state): State<Arc<AppState>>,
    Extension(id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    Path(raw): Path<String>,
) -> Result<Json<DataEnvelope<AccountResponse>>, ApiError> {
    change_status(state, id, profile, raw, AccountStatus::Closed).await
}
#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use axum::{body::Body, http::Request, response::Response};
    use http_body_util::BodyExt;
    use spendsense_app::{
        DatabaseHealth, HealthError, Readiness,
        account::{AccountChange, AccountStore},
        identity::{Identity, User},
    };
    use tower::ServiceExt;
    struct Ready;
    #[async_trait]
    impl DatabaseHealth for Ready {
        async fn check(&self) -> Result<(), HealthError> {
            Ok(())
        }
    }
    struct Store;
    fn row() -> Account {
        Account {
            id: 7,
            person_id: 3,
            name: "Wallet".into(),
            alias: Some("Cash".into()),
            account_type_id: 9,
            account_type_name: "Savings".into(),
            category: "savings".into(),
            status: AccountStatus::Active,
        }
    }
    fn failure(id: i64) -> Result<(), AccountError> {
        match id {
            1 | 99 => Err(AccountError::NotFound),
            2 => Err(AccountError::Closed),
            3 => Err(AccountError::Storage),
            _ => Ok(()),
        }
    }
    #[async_trait]
    impl AccountStore for Store {
        async fn list(&self, user: i64, f: AccountFilter) -> Result<Vec<Account>, AccountError> {
            assert_eq!(user, 42);
            if f.account_type_id == Some(3) {
                return Err(AccountError::Storage);
            }
            if f.category.as_deref() == Some("transactional") {
                return Ok(vec![]);
            }
            if let Some(id) = f.account_type_id {
                assert_eq!(id, 9);
            }
            let mut a = row();
            if let Some(s) = f.status {
                a.status = s;
            }
            Ok(vec![a])
        }
        async fn get(&self, user: i64, id: i64) -> Result<Option<Account>, AccountError> {
            assert_eq!(user, 42);
            failure(id)?;
            Ok(Some(row()))
        }
        async fn create(
            &self,
            user: i64,
            name: &str,
            alias: Option<&str>,
            type_id: i64,
        ) -> Result<Account, AccountError> {
            assert_eq!(user, 42);
            match type_id {
                1 => return Err(AccountError::InvalidType),
                2 => return Err(AccountError::SelfPersonRequired),
                3 => return Err(AccountError::Storage),
                _ => assert_eq!(type_id, 9),
            }
            let mut a = row();
            a.name = name.into();
            a.alias = alias.map(Into::into);
            Ok(a)
        }
        async fn change(
            &self,
            user: i64,
            id: i64,
            c: AccountChange,
        ) -> Result<Account, AccountError> {
            assert_eq!(user, 42);
            failure(id)?;
            let mut a = row();
            match c {
                AccountChange::Update {
                    name,
                    alias,
                    account_type_id,
                } => {
                    if let Some(name) = name {
                        a.name = name;
                    }
                    if let AliasPatch::Set(v) = alias {
                        a.alias = v;
                    }
                    if let Some(t) = account_type_id {
                        if t == 1 {
                            return Err(AccountError::InvalidType);
                        }
                        assert_eq!(t, 9);
                    }
                }
                AccountChange::SetStatus(s) => a.status = s,
            };
            Ok(a)
        }
    }
    fn app() -> Router {
        let state = Arc::new(AppState {
            readiness: Arc::new(Readiness::new(Arc::new(Ready))),
            profiles: None,
            oidc: None,
            categories: None,
            reference_data: None,
            accounts: Some(Arc::new(Accounts::new(Arc::new(Store)))),
        });
        let profile = AuthenticatedProfile {
            identity: Identity {
                issuer: "https://accounts.test/".into(),
                subject: "alice".into(),
            },
            user: User {
                id: 42,
                email: "alice@example.com".into(),
                username: Some("alice".into()),
                first_name: Some("Alice".into()),
                last_name: Some("Smith".into()),
            },
        };
        crate::build_router(state, routes().layer(Extension(profile)))
    }
    async fn request(method: &str, uri: &str, body: &str) -> (StatusCode, serde_json::Value) {
        let response: Response = app()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(uri)
                    .header("content-type", "application/json")
                    .body(Body::from(body.to_owned()))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let id = response.headers()["x-request-id"]
            .to_str()
            .unwrap()
            .to_owned();
        let json: serde_json::Value =
            serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes())
                .unwrap();
        if !status.is_success() {
            assert_eq!(json["error"]["request_id"], id);
            assert!(!json.to_string().contains("sqlx"));
        }
        (status, json)
    }
    #[tokio::test]
    async fn contract_successes_and_alias_semantics() {
        let (s, j) = request(
            "POST",
            "/v1/accounts",
            r#"{"name":" Wallet ","alias":" Cash ","account_type_id":9}"#,
        )
        .await;
        assert_eq!(s, StatusCode::CREATED);
        assert_eq!(
            j["data"],
            serde_json::json!({"id":7,"name":"Wallet","alias":"Cash","account_type_id":9,"account_type_name":"Savings","category":"savings","status":"active"})
        );
        let (s, j) = request("GET", "/v1/accounts/7", "").await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(j["data"]["id"], 7);
        for (body, expected) in [
            (r#"{"name":" New "}"#, serde_json::json!("Cash")),
            (r#"{"alias":null}"#, serde_json::Value::Null),
            (r#"{"alias":" "}"#, serde_json::Value::Null),
            (r#"{"alias":" New "}"#, serde_json::json!("New")),
            (r#"{"account_type_id":9}"#, serde_json::json!("Cash")),
        ] {
            let (s, j) = request("PATCH", "/v1/accounts/7", body).await;
            assert_eq!(s, StatusCode::OK);
            assert_eq!(j["data"]["alias"], expected);
        }
        for (action, status) in [
            ("deactivate", "inactive"),
            ("reactivate", "active"),
            ("close", "closed"),
        ] {
            let (s, j) = request("POST", &format!("/v1/accounts/7/{action}"), "").await;
            assert_eq!(s, StatusCode::OK);
            assert_eq!(j["data"]["status"], status);
        }
        let (s, j) = request(
            "GET",
            "/v1/accounts?category=savings&account_type_id=9&status=closed",
            "",
        )
        .await;
        assert_eq!(s, StatusCode::OK);
        assert_eq!(j["data"][0]["status"], "closed");
        assert_eq!(
            request("GET", "/v1/accounts?category=transactional", "")
                .await
                .1["data"],
            serde_json::json!([])
        );
        assert_eq!(request("GET", "/v1/accounts", "").await.0, StatusCode::OK);
    }
    #[tokio::test]
    async fn rejects_invalid_inputs_and_maps_domain_errors() {
        for query in [
            "status=bad",
            "category=investment",
            "account_type_id=0",
            "account_type_id=x",
            "other=1",
            "currency_id=1",
            "status=active&status=closed",
            "category=savings&category=transactional",
        ] {
            assert_eq!(
                request("GET", &format!("/v1/accounts?{query}"), "").await.0,
                StatusCode::BAD_REQUEST
            );
        }
        for raw in ["0", "-1", "x", "9223372036854775808"] {
            for (method, suffix) in [("GET", ""), ("PATCH", ""), ("POST", "/close")] {
                assert_eq!(
                    request(
                        method,
                        &format!("/v1/accounts/{raw}{suffix}"),
                        r#"{"alias":null}"#
                    )
                    .await
                    .0,
                    StatusCode::BAD_REQUEST
                );
            }
        }
        for body in [
            "{",
            r#"{}"#,
            r#"{"name":null,"account_type_id":null}"#,
            r#"{"name":" "}"#,
            r#"{"account_type_id":0}"#,
            r#"{"alias":7}"#,
        ] {
            assert_eq!(
                request("PATCH", "/v1/accounts/7", body).await.0,
                StatusCode::BAD_REQUEST
            );
        }
        for (field, value) in [
            ("person_id", serde_json::json!(3)),
            ("personId", serde_json::json!(3)),
            ("owner_id", serde_json::json!(3)),
            ("user_id", serde_json::json!(3)),
            ("status", serde_json::json!("inactive")),
            ("balance", serde_json::json!(0)),
            ("currencies", serde_json::json!([])),
            ("category_id", serde_json::json!(1)),
        ] {
            let mut body = serde_json::json!({"name":"Wallet","account_type_id":9});
            body[field] = value;
            for (method, path) in [("POST", "/v1/accounts"), ("PATCH", "/v1/accounts/7")] {
                let (s, j) = request(method, path, &body.to_string()).await;
                assert_eq!(s, StatusCode::BAD_REQUEST);
                assert_eq!(j["error"]["code"], "invalid_json");
            }
        }
        for (key, value) in [
            ("name", "é".repeat(151)),
            ("alias", "é".repeat(51)),
            ("name", "A\nB".into()),
            ("alias", "A\0B".into()),
        ] {
            let mut b = serde_json::json!({"name":"Wallet","account_type_id":9});
            b[key] = serde_json::json!(value);
            assert_eq!(
                request("POST", "/v1/accounts", &b.to_string()).await.0,
                StatusCode::BAD_REQUEST
            );
        }
        for (id, status, code) in [
            (1, 404, "not_found"),
            (99, 404, "not_found"),
            (2, 409, "account_closed"),
            (3, 500, "internal_error"),
        ] {
            for (method, suffix) in [
                ("GET", ""),
                ("PATCH", ""),
                ("POST", "/deactivate"),
                ("POST", "/reactivate"),
                ("POST", "/close"),
            ] {
                let (s, j) = request(
                    method,
                    &format!("/v1/accounts/{id}{suffix}"),
                    r#"{"alias":null}"#,
                )
                .await;
                assert_eq!(s.as_u16(), status);
                assert_eq!(j["error"]["code"], code);
            }
        }
        for (id, status, code) in [
            (1, 400, "account_type_unavailable"),
            (2, 409, "self_person_required"),
            (3, 500, "internal_error"),
        ] {
            let b = serde_json::json!({"name":"Wallet","account_type_id":id});
            let (s, j) = request("POST", "/v1/accounts", &b.to_string()).await;
            assert_eq!(s.as_u16(), status);
            assert_eq!(j["error"]["code"], code);
        }
        assert_eq!(
            request("PATCH", "/v1/accounts/7", r#"{"account_type_id":1}"#)
                .await
                .1["error"]["code"],
            "account_type_unavailable"
        );
        assert_eq!(
            request("GET", "/v1/accounts?account_type_id=3", "").await.0,
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }
}
```

### Exact proposal 5: `crates/spendsense-postgres/tests/accounts.rs`

This full proposed file implements the symbols and success/failure paths specified in its stage above.

```rust
use spendsense_app::{
    account::{
        AccountChange, AccountError, AccountFilter, AccountStatus, AccountStore, Accounts,
        AliasPatch,
    },
    identity::{CompleteFields, Identity, IdentityStore},
};
use spendsense_postgres::Postgres;
use sqlx::PgPool;
use std::sync::Arc;

async fn owner(db: &Postgres, name: &str, complete: bool) -> i64 {
    let identity = Identity {
        issuer: "https://accounts.test/".into(),
        subject: name.into(),
    };
    let user = db
        .provision(&identity, &format!("{name}@example.com"))
        .await
        .unwrap();
    if complete {
        db.complete(
            &identity,
            &CompleteFields {
                username: name.into(),
                first_name: name.into(),
                last_name: "Test".into(),
            },
        )
        .await
        .unwrap();
    }
    user.id
}
async fn type_id(pool: &PgPool, category: &str) -> i64 {
    sqlx::query_scalar("SELECT id FROM account_type WHERE category=$1")
        .bind(category)
        .fetch_one(pool)
        .await
        .unwrap()
}
async fn stamp(pool: &PgPool, id: i64) -> String {
    sqlx::query_scalar("SELECT updated_at::text FROM account WHERE id=$1")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}
async fn count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM account")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = false)]
async fn account_contract(pool: PgPool) {
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    db.migrate().await.unwrap();
    let alice = owner(&db, "alice", true).await;
    let bob = owner(&db, "bob", true).await;
    let savings = type_id(&pool, "savings").await;
    let transactional = type_id(&pool, "transactional").await;
    let accounts = Accounts::new(db.clone());
    assert!(
        accounts
            .list(alice, AccountFilter::default())
            .await
            .unwrap()
            .is_empty()
    );
    let a = accounts
        .create(alice, " Wallet ", Some(" Cash "), transactional)
        .await
        .unwrap();
    assert_eq!(a.name, "Wallet");
    assert_eq!(a.alias.as_deref(), Some("Cash"));
    assert_eq!(a.status, AccountStatus::Active);
    let person:(i64,i64,bool)=sqlx::query_as("SELECT a.person_id,p.user_id,p.is_self FROM account a JOIN person p ON p.id=a.person_id WHERE a.id=$1").bind(a.id).fetch_one(&pool).await.unwrap();
    assert_eq!(person, (a.person_id, alice, true));
    let other = accounts.create(bob, "Wallet", None, savings).await.unwrap();
    let duplicate = accounts
        .create(alice, "Wallet", None, transactional)
        .await
        .unwrap();
    let early = accounts
        .create(alice, "Alpha", None, savings)
        .await
        .unwrap();
    assert_eq!(
        accounts
            .list(alice, AccountFilter::default())
            .await
            .unwrap()
            .iter()
            .map(|a| a.id)
            .collect::<Vec<_>>(),
        vec![early.id, a.id, duplicate.id]
    );
    assert_eq!(
        accounts
            .list(bob, AccountFilter::default())
            .await
            .unwrap()
            .len(),
        1
    );
    for id in [other.id, i64::MAX] {
        assert_eq!(accounts.get(alice, id).await, Err(AccountError::NotFound));
        assert_eq!(
            accounts
                .update(alice, id, Some("Stolen"), AliasPatch::Keep, None)
                .await,
            Err(AccountError::NotFound)
        );
        for s in [
            AccountStatus::Active,
            AccountStatus::Inactive,
            AccountStatus::Closed,
        ] {
            assert_eq!(
                accounts.set_status(alice, id, s).await,
                Err(AccountError::NotFound)
            );
        }
    }
    let changed = accounts
        .update(
            alice,
            a.id,
            Some("New"),
            AliasPatch::Set(None),
            Some(savings),
        )
        .await
        .unwrap();
    assert_eq!(changed.name, "New");
    assert_eq!(changed.alias, None);
    assert_eq!(changed.category, "savings");
    assert_eq!(
        accounts
            .update(
                alice,
                a.id,
                Some("Rollback"),
                AliasPatch::Set(Some("Bad".into())),
                Some(i64::MAX)
            )
            .await,
        Err(AccountError::InvalidType)
    );
    assert_eq!(accounts.get(alice, a.id).await.unwrap(), changed);
    let before = stamp(&pool, a.id).await;
    accounts
        .update(alice, a.id, Some("New"), AliasPatch::Keep, Some(savings))
        .await
        .unwrap();
    assert_eq!(stamp(&pool, a.id).await, before);
    accounts
        .set_status(alice, a.id, AccountStatus::Inactive)
        .await
        .unwrap();
    let before = stamp(&pool, a.id).await;
    accounts
        .set_status(alice, a.id, AccountStatus::Inactive)
        .await
        .unwrap();
    assert_eq!(stamp(&pool, a.id).await, before);
    accounts
        .update(
            alice,
            a.id,
            None,
            AliasPatch::Set(Some("Inactive".into())),
            None,
        )
        .await
        .unwrap();
    let filtered = accounts
        .list(
            alice,
            AccountFilter {
                category: Some("savings".into()),
                account_type_id: Some(savings),
                status: Some(AccountStatus::Inactive),
            },
        )
        .await
        .unwrap();
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].id, a.id);
    assert!(
        accounts
            .list(
                alice,
                AccountFilter {
                    category: Some("transactional".into()),
                    account_type_id: Some(savings),
                    status: None
                }
            )
            .await
            .unwrap()
            .is_empty()
    );
    accounts
        .set_status(alice, a.id, AccountStatus::Active)
        .await
        .unwrap();
    let before = stamp(&pool, a.id).await;
    accounts
        .set_status(alice, a.id, AccountStatus::Active)
        .await
        .unwrap();
    assert_eq!(stamp(&pool, a.id).await, before);
    sqlx::query("UPDATE account_type SET deleted_at=now() WHERE id=$1")
        .bind(savings)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        accounts.get(alice, a.id).await.unwrap().account_type_id,
        savings
    );
    accounts
        .update(
            alice,
            a.id,
            Some("Retired"),
            AliasPatch::Keep,
            Some(savings),
        )
        .await
        .unwrap();
    let initial = count(&pool).await;
    assert_eq!(
        accounts.create(alice, "Retired", None, savings).await,
        Err(AccountError::InvalidType)
    );
    assert_eq!(
        accounts.create(alice, "Missing", None, i64::MAX).await,
        Err(AccountError::InvalidType)
    );
    assert_eq!(count(&pool).await, initial);
    assert_eq!(
        accounts
            .update(
                alice,
                duplicate.id,
                Some("Rollback"),
                AliasPatch::Keep,
                Some(savings)
            )
            .await,
        Err(AccountError::InvalidType)
    );
    assert_eq!(
        accounts.get(alice, duplicate.id).await.unwrap().name,
        "Wallet"
    );
    sqlx::query("INSERT INTO account_category(code) VALUES ('investment')")
        .execute(&pool)
        .await
        .unwrap();
    let non_mvp: i64 = sqlx::query_scalar(
        "INSERT INTO account_type(name,category) VALUES ('Investment','investment') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        accounts.create(alice, "Unsupported", None, non_mvp).await,
        Err(AccountError::InvalidType)
    );
    let closed = accounts
        .set_status(alice, a.id, AccountStatus::Closed)
        .await
        .unwrap();
    let before = stamp(&pool, a.id).await;
    assert_eq!(
        accounts
            .set_status(alice, a.id, AccountStatus::Closed)
            .await
            .unwrap(),
        closed
    );
    assert_eq!(stamp(&pool, a.id).await, before);
    assert_eq!(
        accounts
            .update(alice, a.id, None, AliasPatch::Set(None), None)
            .await,
        Err(AccountError::Closed)
    );
    for s in [AccountStatus::Active, AccountStatus::Inactive] {
        assert_eq!(
            accounts.set_status(alice, a.id, s).await,
            Err(AccountError::Closed)
        );
    }
    assert_eq!(accounts.get(alice, a.id).await.unwrap(), closed);
    assert!(
        accounts
            .list(alice, AccountFilter::default())
            .await
            .unwrap()
            .iter()
            .any(|v| v.id == a.id)
    );
    let retained: (i64, i64, bool) = sqlx::query_as(
        "SELECT person_id,account_type_id,deleted_at IS NULL FROM account WHERE id=$1",
    )
    .bind(a.id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(retained, (a.person_id, savings, true));
    assert!(sqlx::query("INSERT INTO account(name,person_id,account_type_id) VALUES ('Bad',9223372036854775807,$1)").bind(transactional).execute(&pool).await.is_err());
    assert!(sqlx::query("INSERT INTO account(name,person_id,account_type_id) VALUES ('Bad',$1,9223372036854775807)").bind(a.person_id).execute(&pool).await.is_err());
    assert!(sqlx::query("INSERT INTO account(name,person_id,account_type_id,status) VALUES ('Bad',$1,$2,'other')").bind(a.person_id).bind(transactional).execute(&pool).await.is_err());
    assert!(
        sqlx::query("DELETE FROM person WHERE id=$1")
            .bind(a.person_id)
            .execute(&pool)
            .await
            .is_err()
    );
    assert!(
        sqlx::query("DELETE FROM account_type WHERE id=$1")
            .bind(savings)
            .execute(&pool)
            .await
            .is_err()
    );
    sqlx::query("UPDATE account SET deleted_at=now() WHERE id=$1")
        .bind(duplicate.id)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        accounts.get(alice, duplicate.id).await,
        Err(AccountError::NotFound)
    );
    assert!(
        !accounts
            .list(alice, AccountFilter::default())
            .await
            .unwrap()
            .iter()
            .any(|v| v.id == duplicate.id)
    );
    // Inactive Person still permits historical reads, but cannot own newly created accounts.
    sqlx::query("UPDATE person SET status='inactive' WHERE id=$1")
        .bind(a.person_id)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(accounts.get(alice, a.id).await.unwrap(), closed);
}

#[sqlx::test(migrations = false)]
async fn creation_requires_active_self_person(pool: PgPool) {
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    let t = type_id(&pool, "savings").await;
    let missing = owner(&db, "pending", false).await;
    let inactive = owner(&db, "inactive", true).await;
    let deleted = owner(&db, "deleted", true).await;
    sqlx::query("UPDATE person SET status='inactive' WHERE user_id=$1")
        .bind(inactive)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE person SET deleted_at=now() WHERE user_id=$1")
        .bind(deleted)
        .execute(&pool)
        .await
        .unwrap();
    // A non-self Person cannot be substituted for the missing self Person.
    sqlx::query("INSERT INTO person(user_id,first_name,last_name) VALUES ($1,'Other','Person')")
        .bind(missing)
        .execute(&pool)
        .await
        .unwrap();
    let accounts = Accounts::new(db);
    for user in [missing, inactive, deleted] {
        assert_eq!(
            accounts.create(user, "No account", None, t).await,
            Err(AccountError::SelfPersonRequired)
        );
    }
    assert_eq!(count(&pool).await, 0);
}

// Hold the row lock until both adapter mutations are visibly waiting on PostgreSQL.
async fn wait_for_two_locks(pool: &PgPool) {
    for _ in 0..1000 {
        let waiting:i64=sqlx::query_scalar("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND query LIKE '%FOR UPDATE OF a%'").fetch_one(pool).await.unwrap();
        if waiting >= 2 {
            return;
        }
        tokio::task::yield_now().await;
    }
    panic!("both account mutations did not reach their row locks");
}
#[sqlx::test(migrations = false)]
async fn concurrent_mutations_preserve_metadata_and_terminal_close(pool: PgPool) {
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    let user = owner(&db, "racer", true).await;
    let t = type_id(&pool, "savings").await;
    let accounts = Arc::new(Accounts::new(db.clone()));
    let a = accounts.create(user, "Original", None, t).await.unwrap();
    let mut held = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM account WHERE id=$1 FOR UPDATE")
        .bind(a.id)
        .execute(&mut *held)
        .await
        .unwrap();
    let left = accounts.clone();
    let right = accounts.clone();
    let id = a.id;
    let name = tokio::spawn(async move {
        left.update(user, id, Some("Changed"), AliasPatch::Keep, None)
            .await
    });
    let alias = tokio::spawn(async move {
        right
            .update(user, id, None, AliasPatch::Set(Some("Alias".into())), None)
            .await
    });
    wait_for_two_locks(&pool).await;
    held.commit().await.unwrap();
    name.await.unwrap().unwrap();
    alias.await.unwrap().unwrap();
    let final_row = accounts.get(user, id).await.unwrap();
    assert_eq!(final_row.name, "Changed");
    assert_eq!(final_row.alias.as_deref(), Some("Alias"));
    let mut held = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM account WHERE id=$1 FOR UPDATE")
        .bind(id)
        .execute(&mut *held)
        .await
        .unwrap();
    let left = accounts.clone();
    let right = accounts.clone();
    let close = tokio::spawn(async move { left.set_status(user, id, AccountStatus::Closed).await });
    let reactivate =
        tokio::spawn(async move { right.set_status(user, id, AccountStatus::Active).await });
    wait_for_two_locks(&pool).await;
    held.commit().await.unwrap();
    assert_eq!(close.await.unwrap().unwrap().status, AccountStatus::Closed);
    match reactivate.await.unwrap() {
        Ok(v) => assert_eq!(v.status, AccountStatus::Active),
        Err(e) => assert_eq!(e, AccountError::Closed),
    }
    assert_eq!(
        accounts.get(user, id).await.unwrap().status,
        AccountStatus::Closed
    );
    assert_eq!(
        accounts.set_status(user, id, AccountStatus::Active).await,
        Err(AccountError::Closed)
    );
    let (one, two) = tokio::join!(
        accounts.create(user, "One", None, t),
        accounts.create(user, "Two", None, t)
    );
    assert_eq!(one.unwrap().person_id, two.unwrap().person_id);
    // The port's nullable read uses the same caller scope.
    assert!(
        AccountStore::get(db.as_ref(), i64::MAX, id)
            .await
            .unwrap()
            .is_none()
    );
}
```

### Exact proposal 6: `.agents/knowledge/domains/accounts/rules.md`

This full proposed file implements the symbols and success/failure paths specified in its stage above.

```markdown
# Account rules

Last verified: 2026-11-09

Financial accounts belong to a Person, independently from login profiles. Create resolves the caller's active, current self Person and returns 409 self_person_required if none exists. Clients cannot select/change ownership. Every read/mutation traverses Person.user_id; foreign and missing IDs have the same 404. Reads require a non-deleted Person, but allow an inactive Person for history.

Trimmed names contain 1–150 Unicode scalar values and no remaining control characters. Alias is nullable, at most 50 characters after trimming, and blank becomes null. No name/alias uniqueness is imposed. Create starts active. PATCH accepts name, alias and account_type_id: null/omitted name/type keep their values; omitted alias keeps it, null clears it. Empty effective PATCH fails.

Types must be non-retired transactional/savings choices on create or actual type change. Existing retired types remain readable and may be retained during other metadata edits. Account category is the type grouping, not a transaction category.

Active and inactive accounts can be edited, deactivated, reactivated or closed. Closed is terminal/read-only, repeated closure is idempotent, and other closed mutations return 409 account_closed. No-op updates preserve updated_at. Rows and foreign-key references survive closure; no public DELETE or deleted_at mutation exists. Mutations lock the account row to serialize PATCHes and prevent reopening after closure.

List includes all statuses unless filtered by category, account_type_id or status, with lower(name)/ID ordering and no pagination. Responses contain metadata only. Currency filtering/setup, primary currency, opening adjustments and ledger balances await BE-08/09. Metadata-only accounts need an explicit BE-08 upgrade policy. No zero-balance close precondition exists in this increment.

Sources: [application](../../../../crates/spendsense-app/src/account.rs), [HTTP and routed tests](../../../../crates/spendsense-http/src/account.rs), [adapter](../../../../crates/spendsense-postgres/src/account.rs), [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs). Verification results and runtime limits are recorded in the [implementation plan](../../../plans/be-07-account-management.md). No live Auth0 tenant was verified.
```

### Exact proposal 7: `.agents/knowledge/data/tables/account.md`

This full proposed file implements the symbols and success/failure paths specified in its stage above.

```markdown
# Account storage

Last verified: 2026-11-09

The [account migration](../../../../crates/spendsense-postgres/migrations/20261003000001_account.sql) creates account_status (active/inactive/closed) and account. Account stores a generated BIGINT ID, name VARCHAR(150) with nonblank check, nullable alias VARCHAR(50), required account_type_id and person_id foreign keys, status default active, created_at/updated_at and nullable deleted_at. Separate indexes support Person/type traversal. Foreign keys prevent deleting referenced Persons/types. There is no balance column, currency table or account-name uniqueness constraint here.

The [adapter](../../../../crates/spendsense-postgres/src/account.rs) scopes reads through account.person_id -> person.user_id and excludes deleted accounts/Persons. Retired account types and closed accounts remain readable. Creation share-locks the active self Person and selectable type, inserts the account and reads its projection before committing. Errors roll back. Metadata/status changes lock the caller-owned account FOR UPDATE before merging fields and checking terminal closure; type changes share-lock the new type. No-op updates preserve updated_at and no public mutation sets deleted_at.

BE-08 must extend the creation transaction for currency invariants/opening adjustments and handle existing metadata-only accounts. BE-09 must implement ledger/history relations and atomic status checks for transaction writes; current tests cannot prove preservation of nonexistent transaction records.

Sources: [application](../../../../crates/spendsense-app/src/account.rs), [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs), [account rules](../../domains/accounts/rules.md). Verification results are recorded in the [plan](../../../plans/be-07-account-management.md).
```

### Exact proposal 8: `.agents/knowledge/api/endpoints/get__v1__accounts.md`

This full proposed file implements the symbols and success/failure paths specified in its stage above.

```markdown
# GET /v1/accounts

Last verified: 2026-11-09

Returns data as an array of caller-owned, non-deleted accounts, including inactive/closed by default. Optional category=transactional|savings, positive account_type_id and status=active|inactive|closed filters combine. Ordered by lower(name), id; unpaginated. Unknown/repeated/malformed filters return 400 validation_error. Currency_id is unsupported. No side effects. Example query: /v1/accounts?category=savings&status=active.

Requires bearer authentication and a completed local profile (401 unauthorized / 403 profile_required). Success is wrapped in data. Errors use error.code/message/request_id and optional fields; request_id matches x-request-id. Storage failures return 500 internal_error without database details.

Metadata includes id, name, nullable alias (always present), account_type_id, account_type_name, category and status. Ownership IDs, timestamps, currencies and balances are omitted. Currency filters/setup, opening adjustments and ledger balances await BE-08/09.

Sources: [application](../../../../crates/spendsense-app/src/account.rs), [HTTP and routed tests](../../../../crates/spendsense-http/src/account.rs), [adapter](../../../../crates/spendsense-postgres/src/account.rs), [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs), [protected router/bearer/OpenAPI tests](../../../../crates/spendsense-http/src/lib.rs), [profile gate](../../../../crates/spendsense-http/src/auth.rs). Shared rules: [accounts](../../domains/accounts/rules.md). Verification results and limits: [plan](../../../plans/be-07-account-management.md).
```

### Exact proposal 9: `.agents/knowledge/api/endpoints/post__v1__accounts.md`

This full proposed file implements the symbols and success/failure paths specified in its stage above.

```markdown
# POST /v1/accounts

Last verified: 2026-11-09

Accepts {"name":"Wallet","alias":null,"account_type_id":2}; obtain the actual type ID from reference data. Returns 201 with the created active metadata-only account. Server resolves active self Person; missing/inactive/deleted self returns 409 self_person_required. Invalid/retired/non-MVP type returns 400 account_type_unavailable. Validation returns 400 validation_error; malformed JSON/unknown fields return 400 invalid_json. Ownership/status/currency/balance fields are rejected. Creation is atomic.

Requires bearer authentication and a completed local profile (401 unauthorized / 403 profile_required). Success is wrapped in data. Errors use error.code/message/request_id and optional fields; request_id matches x-request-id. Storage failures return 500 internal_error without database details.

Metadata includes id, name, nullable alias (always present), account_type_id, account_type_name, category and status. Ownership IDs, timestamps, currencies and balances are omitted. Currency filters/setup, opening adjustments and ledger balances await BE-08/09.

Sources: [application](../../../../crates/spendsense-app/src/account.rs), [HTTP and routed tests](../../../../crates/spendsense-http/src/account.rs), [adapter](../../../../crates/spendsense-postgres/src/account.rs), [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs), [protected router/bearer/OpenAPI tests](../../../../crates/spendsense-http/src/lib.rs), [profile gate](../../../../crates/spendsense-http/src/auth.rs). Shared rules: [accounts](../../domains/accounts/rules.md). Verification results and limits: [plan](../../../plans/be-07-account-management.md).
```

### Exact proposal 10: `.agents/knowledge/api/endpoints/get__v1__accounts__param-accountid.md`

This full proposed file implements the symbols and success/failure paths specified in its stage above.

```markdown
# GET /v1/accounts/{accountId}

Last verified: 2026-11-09

Returns 200 with caller-owned metadata, including closed/inactive accounts and retired type metadata. Positive i64 accountId required; malformed/zero/negative/overflow returns 400 validation_error. Missing/foreign/deleted resource returns identical 404 not_found. No side effects.

Requires bearer authentication and a completed local profile (401 unauthorized / 403 profile_required). Success is wrapped in data. Errors use error.code/message/request_id and optional fields; request_id matches x-request-id. Storage failures return 500 internal_error without database details.

Metadata includes id, name, nullable alias (always present), account_type_id, account_type_name, category and status. Ownership IDs, timestamps, currencies and balances are omitted. Currency filters/setup, opening adjustments and ledger balances await BE-08/09.

Sources: [application](../../../../crates/spendsense-app/src/account.rs), [HTTP and routed tests](../../../../crates/spendsense-http/src/account.rs), [adapter](../../../../crates/spendsense-postgres/src/account.rs), [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs), [protected router/bearer/OpenAPI tests](../../../../crates/spendsense-http/src/lib.rs), [profile gate](../../../../crates/spendsense-http/src/auth.rs). Shared rules: [accounts](../../domains/accounts/rules.md). Verification results and limits: [plan](../../../plans/be-07-account-management.md).
```

### Exact proposal 11: `.agents/knowledge/api/endpoints/patch__v1__accounts__param-accountid.md`

This full proposed file implements the symbols and success/failure paths specified in its stage above.

```markdown
# PATCH /v1/accounts/{accountId}

Last verified: 2026-11-09

Accepts name, alias and/or account_type_id. Example {"alias":null} clears alias. Omitted alias preserves it; blank clears it; omitted/null name/type preserve values. Empty effective PATCH returns 400 validation_error. Unknown fields/malformed JSON return 400 invalid_json. Actual type change requires a selectable type (400 account_type_unavailable); unchanged retired type is allowed. Positive ID required (400 validation_error); foreign/missing is 404 not_found; closed is 409 account_closed. Returns 200 metadata. Updates serialize and commit atomically; no-op preserves updated_at.

Requires bearer authentication and a completed local profile (401 unauthorized / 403 profile_required). Success is wrapped in data. Errors use error.code/message/request_id and optional fields; request_id matches x-request-id. Storage failures return 500 internal_error without database details.

Metadata includes id, name, nullable alias (always present), account_type_id, account_type_name, category and status. Ownership IDs, timestamps, currencies and balances are omitted. Currency filters/setup, opening adjustments and ledger balances await BE-08/09.

Sources: [application](../../../../crates/spendsense-app/src/account.rs), [HTTP and routed tests](../../../../crates/spendsense-http/src/account.rs), [adapter](../../../../crates/spendsense-postgres/src/account.rs), [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs), [protected router/bearer/OpenAPI tests](../../../../crates/spendsense-http/src/lib.rs), [profile gate](../../../../crates/spendsense-http/src/auth.rs). Shared rules: [accounts](../../domains/accounts/rules.md). Verification results and limits: [plan](../../../plans/be-07-account-management.md).
```

### Exact proposal 12: `.agents/knowledge/api/endpoints/post__v1__accounts__param-accountid__deactivate.md`

This full proposed file implements the symbols and success/failure paths specified in its stage above.

```markdown
# POST /v1/accounts/{accountId}/deactivate

Last verified: 2026-11-09

No body fields are consumed. Sets active/inactive account to inactive and returns 200 metadata. Already inactive is idempotent. Closed returns 409 account_closed. Positive ID required (400 validation_error); missing/foreign returns 404 not_found. Preserves row/history and no-op updated_at.

Requires bearer authentication and a completed local profile (401 unauthorized / 403 profile_required). Success is wrapped in data. Errors use error.code/message/request_id and optional fields; request_id matches x-request-id. Storage failures return 500 internal_error without database details.

Metadata includes id, name, nullable alias (always present), account_type_id, account_type_name, category and status. Ownership IDs, timestamps, currencies and balances are omitted. Currency filters/setup, opening adjustments and ledger balances await BE-08/09.

Sources: [application](../../../../crates/spendsense-app/src/account.rs), [HTTP and routed tests](../../../../crates/spendsense-http/src/account.rs), [adapter](../../../../crates/spendsense-postgres/src/account.rs), [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs), [protected router/bearer/OpenAPI tests](../../../../crates/spendsense-http/src/lib.rs), [profile gate](../../../../crates/spendsense-http/src/auth.rs). Shared rules: [accounts](../../domains/accounts/rules.md). Verification results and limits: [plan](../../../plans/be-07-account-management.md).
```

### Exact proposal 13: `.agents/knowledge/api/endpoints/post__v1__accounts__param-accountid__reactivate.md`

This full proposed file implements the symbols and success/failure paths specified in its stage above.

```markdown
# POST /v1/accounts/{accountId}/reactivate

Last verified: 2026-11-09

No body fields are consumed. Sets inactive/active account to active and returns 200 metadata. Already active is idempotent. Closed cannot reopen (409 account_closed). Positive ID required (400 validation_error); missing/foreign returns 404 not_found. No-op preserves updated_at.

Requires bearer authentication and a completed local profile (401 unauthorized / 403 profile_required). Success is wrapped in data. Errors use error.code/message/request_id and optional fields; request_id matches x-request-id. Storage failures return 500 internal_error without database details.

Metadata includes id, name, nullable alias (always present), account_type_id, account_type_name, category and status. Ownership IDs, timestamps, currencies and balances are omitted. Currency filters/setup, opening adjustments and ledger balances await BE-08/09.

Sources: [application](../../../../crates/spendsense-app/src/account.rs), [HTTP and routed tests](../../../../crates/spendsense-http/src/account.rs), [adapter](../../../../crates/spendsense-postgres/src/account.rs), [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs), [protected router/bearer/OpenAPI tests](../../../../crates/spendsense-http/src/lib.rs), [profile gate](../../../../crates/spendsense-http/src/auth.rs). Shared rules: [accounts](../../domains/accounts/rules.md). Verification results and limits: [plan](../../../plans/be-07-account-management.md).
```

### Exact proposal 14: `.agents/knowledge/api/endpoints/post__v1__accounts__param-accountid__close.md`

This full proposed file implements the symbols and success/failure paths specified in its stage above.

```markdown
# POST /v1/accounts/{accountId}/close

Last verified: 2026-11-09

No body fields are consumed. Permanently closes owned active/inactive account and returns 200 metadata. Already closed succeeds idempotently and preserves updated_at. Positive ID required (400 validation_error); missing/foreign returns 404 not_found. Row/ownership/type survive; no deleted_at write or balance precondition. Future edits/reactivation/deactivation fail with 409 account_closed.

Requires bearer authentication and a completed local profile (401 unauthorized / 403 profile_required). Success is wrapped in data. Errors use error.code/message/request_id and optional fields; request_id matches x-request-id. Storage failures return 500 internal_error without database details.

Metadata includes id, name, nullable alias (always present), account_type_id, account_type_name, category and status. Ownership IDs, timestamps, currencies and balances are omitted. Currency filters/setup, opening adjustments and ledger balances await BE-08/09.

Sources: [application](../../../../crates/spendsense-app/src/account.rs), [HTTP and routed tests](../../../../crates/spendsense-http/src/account.rs), [adapter](../../../../crates/spendsense-postgres/src/account.rs), [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs), [protected router/bearer/OpenAPI tests](../../../../crates/spendsense-http/src/lib.rs), [profile gate](../../../../crates/spendsense-http/src/auth.rs). Shared rules: [accounts](../../domains/accounts/rules.md). Verification results and limits: [plan](../../../plans/be-07-account-management.md).
```

### Exact proposal 15: `crates/spendsense-http/src/lib.rs`

This focused diff completes the mapped edit while preserving code outside the shown areas.

```diff
--- crates/spendsense-http/src/lib.rs
+++ crates/spendsense-http/src/lib.rs
@@ -1,3 +1,5 @@
+mod account;
+use spendsense_app::account::Accounts;
 mod auth;
 mod category;
 pub mod config;
@@ -38,6 +40,7 @@
     oidc: Option<Arc<Oidc>>,
     categories: Option<Arc<Categories>>,
     reference_data: Option<Arc<ReferenceData>>,
+    accounts: Option<Arc<Accounts>>,
 }

 pub fn router(readiness: Arc<Readiness>) -> Router {
@@ -48,6 +51,7 @@
             oidc: None,
             categories: None,
             reference_data: None,
+            accounts: None,
         }),
         Router::new(),
     )
@@ -59,6 +63,7 @@
     oidc: Arc<Oidc>,
     categories: Arc<Categories>,
     reference_data: Arc<ReferenceData>,
+    accounts: Arc<Accounts>,
 ) -> Router {
     let state = Arc::new(AppState {
         readiness,
@@ -66,6 +71,7 @@
         oidc: Some(oidc),
         categories: Some(categories),
         reference_data: Some(reference_data),
+        accounts: Some(accounts),
     });
     let protected = Router::new()
         .route(
@@ -73,6 +79,7 @@
             get(profile::get_profile).post(profile::complete_profile),
         )
         .merge(category::routes())
+        .merge(account::routes())
         .route("/v1/currencies", get(reference_data::currencies))
         .route("/v1/account-types", get(reference_data::account_types))
         .route_layer(middleware::from_fn_with_state(
@@ -194,6 +201,15 @@
         }
     }

+    struct UnusedAccounts;
+    #[async_trait]
+    impl spendsense_app::account::AccountStore for UnusedAccounts {
+        async fn list(&self,_:i64,_:spendsense_app::account::AccountFilter)->Result<Vec<spendsense_app::account::Account>,spendsense_app::account::AccountError>{unreachable!()}
+        async fn get(&self,_:i64,_:i64)->Result<Option<spendsense_app::account::Account>,spendsense_app::account::AccountError>{unreachable!()}
+        async fn create(&self,_:i64,_:&str,_:Option<&str>,_:i64)->Result<spendsense_app::account::Account,spendsense_app::account::AccountError>{unreachable!()}
+        async fn change(&self,_:i64,_:i64,_:spendsense_app::account::AccountChange)->Result<spendsense_app::account::Account,spendsense_app::account::AccountError>{unreachable!()}
+    }
+
     struct UnusedCategories;
     #[async_trait]
     impl spendsense_app::category::CategoryStore for UnusedCategories {
@@ -285,6 +301,7 @@
             Arc::new(crate::oidc::test_stub()),
             Arc::new(Categories::new(Arc::new(UnusedCategories))),
             Arc::new(ReferenceData::new(Arc::new(TestReferenceData))),
+            Arc::new(Accounts::new(Arc::new(UnusedAccounts))),
         );
         let missing = app
             .clone()
@@ -326,6 +343,13 @@
             .unwrap();
         assert_eq!(invalid.status(), StatusCode::UNAUTHORIZED);
         for (method, uri) in [
+            ("GET", "/v1/accounts"),
+            ("POST", "/v1/accounts"),
+            ("GET", "/v1/accounts/1"),
+            ("PATCH", "/v1/accounts/1"),
+            ("POST", "/v1/accounts/1/deactivate"),
+            ("POST", "/v1/accounts/1/reactivate"),
+            ("POST", "/v1/accounts/1/close"),
             ("GET", "/v1/categories"),
             ("POST", "/v1/categories"),
             ("PATCH", "/v1/categories/1"),
@@ -475,6 +499,7 @@
                 oidc: None,
                 categories: None,
                 reference_data: None,
+                accounts: None,
             }),
             Router::new().route("/sample", post(sample)),
         );
@@ -521,6 +546,7 @@
                 oidc: None,
                 categories: None,
                 reference_data: None,
+                accounts: None,
             }),
             Router::new().route("/fails", get(fails)),
         );
@@ -583,6 +609,7 @@
             Arc::new(crate::oidc::test_stub()),
             Arc::new(Categories::new(Arc::new(UnusedCategories))),
             Arc::new(ReferenceData::new(Arc::new(TestReferenceData))),
+            Arc::new(Accounts::new(Arc::new(UnusedAccounts))),
         );
         for path in ["/docs", "/openapi.json"] {
             let response = app
@@ -657,7 +684,7 @@
         let spec = json(response).await;
         assert_eq!(spec["openapi"], "3.1.0");
         assert_local_references(&spec, &spec);
-        assert_eq!(spec["paths"].as_object().unwrap().len(), 3);
+        assert_eq!(spec["paths"].as_object().unwrap().len(), 8);
         let expected = [
             ("/v1/health/live", "get", vec!["200"]),
             ("/v1/health/ready", "get", vec!["200", "503"]),
@@ -709,7 +736,28 @@
                 .count()
             })
             .sum();
-        assert_eq!(operation_count, 4);
+        assert_eq!(operation_count, 11);
+        for (path,method,statuses) in [
+            ("/v1/accounts","get",vec!["200","400","401","403","500"]),
+            ("/v1/accounts","post",vec!["201","400","401","403","409","500"]),
+            ("/v1/accounts/{accountId}","get",vec!["200","400","401","403","404","500"]),
+            ("/v1/accounts/{accountId}","patch",vec!["200","400","401","403","404","409","500"]),
+            ("/v1/accounts/{accountId}/deactivate","post",vec!["200","400","401","403","404","409","500"]),
+            ("/v1/accounts/{accountId}/reactivate","post",vec!["200","400","401","403","404","409","500"]),
+            ("/v1/accounts/{accountId}/close","post",vec!["200","400","401","403","404","500"]),
+        ] {
+            let operation=&spec["paths"][path][method];
+            assert_eq!(operation["security"],serde_json::json!([{"bearer_auth":[]}]));
+            let mut actual:Vec<_>=operation["responses"].as_object().unwrap().keys().map(String::as_str).collect();actual.sort();assert_eq!(actual,statuses);
+        }
+        for name in ["CreateAccount","UpdateAccount"] {assert_eq!(spec["components"]["schemas"][name]["additionalProperties"],false);}
+        let update=&spec["components"]["schemas"]["UpdateAccount"];
+        assert!(update.get("required").is_none_or(|r|r.as_array().unwrap().is_empty()));
+        let alias=&update["properties"]["alias"];
+        assert!(alias["type"].as_array().is_some_and(|types|types.contains(&serde_json::json!("null"))));
+        let response=&spec["components"]["schemas"]["AccountResponse"];
+        assert!(response["required"].as_array().unwrap().contains(&serde_json::json!("alias")));
+        for excluded in ["person_id","currencies","balance"] {assert!(response["properties"].get(excluded).is_none());}
         assert_eq!(
             spec["components"]["securitySchemes"]["bearer_auth"]["scheme"],
             "bearer"
```

### Exact proposal 16: `crates/spendsense-http/src/main.rs`

This focused diff completes the mapped edit while preserving code outside the shown areas.

```diff
--- crates/spendsense-http/src/main.rs
+++ crates/spendsense-http/src/main.rs
@@ -49,10 +49,11 @@
         database.clone(),
     ));
     let categories = Arc::new(spendsense_app::category::Categories::new(database.clone()));
+    let accounts = Arc::new(spendsense_app::account::Accounts::new(database.clone()));
     let readiness = Arc::new(Readiness::new(database));
     let listener = tokio::net::TcpListener::bind(config.bind).await?;
     tracing::info!(environment = ?config.environment, address = %listener.local_addr()?, "service started");
-    let mut app = router_with_auth(readiness, profiles, oidc, categories, reference_data);
+    let mut app = router_with_auth(readiness, profiles, oidc, categories, reference_data, accounts);
     if config.environment == Environment::Local {
         let auth_config = serde_json::json!({
             "domain": config.oidc_issuer.trim_start_matches("https://").trim_end_matches('/'),
```

### Exact proposal 17: `crates/spendsense-http/src/category.rs`

This focused diff completes the mapped edit while preserving code outside the shown areas.

```diff
--- crates/spendsense-http/src/category.rs
+++ crates/spendsense-http/src/category.rs
@@ -343,6 +343,7 @@
             profiles: None,
             oidc: None,
             reference_data: None,
+            accounts: None,
             categories: Some(Arc::new(Categories::new(Arc::new(Store)))),
         });
         // This fixture exercises routing/extraction, not JWT verification.
```

### Exact proposal 18: `crates/spendsense-http/src/profile.rs`

This focused diff completes the mapped edit while preserving code outside the shown areas.

```diff
--- crates/spendsense-http/src/profile.rs
+++ crates/spendsense-http/src/profile.rs
@@ -209,6 +209,7 @@
             oidc: None,
             categories: None,
             reference_data: None,
+            accounts: None,
         });
         let profile = AuthenticatedProfile {
             identity: Identity {
```

### Exact proposal 19: `crates/spendsense-http/src/reference_data.rs`

This focused diff completes the mapped edit while preserving code outside the shown areas.

```diff
--- crates/spendsense-http/src/reference_data.rs
+++ crates/spendsense-http/src/reference_data.rs
@@ -138,6 +138,7 @@
             oidc: None,
             categories: None,
             reference_data: Some(Arc::new(ReferenceData::new(Arc::new(FakeStore { fail })))),
+            accounts: None,
         })
     }
```

### Exact proposal 20: `crates/spendsense-http/src/auth.rs`

This focused diff completes the mapped edit while preserving code outside the shown areas.

```diff
--- crates/spendsense-http/src/auth.rs
+++ crates/spendsense-http/src/auth.rs
@@ -263,6 +263,11 @@
         assert!(profile_required(&pending, "/v1/account-types"));
         assert!(!profile_required(&complete, "/v1/accounts"));
         for path in [
+            "/v1/accounts",
+            "/v1/accounts/1",
+            "/v1/accounts/1/deactivate",
+            "/v1/accounts/1/reactivate",
+            "/v1/accounts/1/close",
             "/v1/categories",
             "/v1/categories/1",
             "/v1/categories/1/deactivate",
```

### Exact proposal 21: `crates/spendsense-http/src/docs.rs`

This focused diff completes the mapped edit while preserving code outside the shown areas.

```diff
--- crates/spendsense-http/src/docs.rs
+++ crates/spendsense-http/src/docs.rs
@@ -7,13 +7,14 @@
 #[openapi(
     info(
         title = "SpendSense API", version = "0.1.0",
-        description = "All API responses carry a server-generated x-request-id header. JSON successes use data; errors use error with code, message, request_id, and optional fields. Unknown routes return 404 not_found; unsupported methods return 405 method_not_allowed. Profile GET/POST allow pending users; future protected resources enforce 403 profile_required. The API never redirects to onboarding. Use an Auth0 RS256 access token, not an ID token."
+        description = "All API responses carry a server-generated x-request-id header. JSON successes use data; errors use error with code, message, request_id, and optional fields. Unknown routes return 404 not_found; unsupported methods return 405 method_not_allowed. Profile GET/POST allow pending users; Category, reference-data and account resources enforce 403 profile_required. The API never redirects to onboarding. Use an Auth0 RS256 access token, not an ID token."
     ),
-    paths(crate::live, crate::ready, crate::profile::get_profile, crate::profile::complete_profile),
+    paths(crate::live, crate::ready, crate::profile::get_profile, crate::profile::complete_profile, crate::account::list, crate::account::create, crate::account::detail, crate::account::update, crate::account::deactivate, crate::account::reactivate, crate::account::close),
     modifiers(&BearerSecurity),
     tags(
         (name = "Health", description = "Public process/database checks"),
-        (name = "Profile", description = "Authenticated provisioning/completion")
+        (name = "Profile", description = "Authenticated provisioning/completion"),
+        (name = "Accounts", description = "Caller-owned financial account metadata and lifecycle")
     )
 )]
 struct ApiDoc;
```

### Exact proposal 22: `crates/spendsense-app/src/lib.rs`

This focused diff completes the mapped edit while preserving code outside the shown areas.

```diff
--- crates/spendsense-app/src/lib.rs
+++ crates/spendsense-app/src/lib.rs
@@ -1,3 +1,4 @@
+pub mod account;
 use async_trait::async_trait;
 use std::sync::Arc;
```

### Exact proposal 23: `crates/spendsense-postgres/src/lib.rs`

This focused diff completes the mapped edit while preserving code outside the shown areas.

```diff
--- crates/spendsense-postgres/src/lib.rs
+++ crates/spendsense-postgres/src/lib.rs
@@ -1,3 +1,4 @@
+mod account;
 mod category;

 use async_trait::async_trait;
```

### Exact proposal 24: `README.md`

This focused diff completes the mapped edit while preserving code outside the shown areas.

```diff
--- README.md
+++ README.md
@@ -89,3 +89,23 @@
 ## Tests

 Run `make test` to start the PostgreSQL Docker container, ensure a separate `spendsense_test` database exists, and run `cargo test --workspace --locked` against it. Local application data remains in `spendsense`. The target loads `.env` when present and uses `TEST_DATABASE_URL` for tests; set that variable to override the default. SQLx creates a disposable database for the integration test and removes it after a successful run. The PostgreSQL user needs permission to create databases. Run `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` for the other workspace checks.
+
+## Account metadata and lifecycle (BE-07 increment)
+
+All seven operations require a Bearer access token and a completed profile:
+GET/POST `/v1/accounts`, GET/PATCH `/v1/accounts/{accountId}`, and POST
+`/v1/accounts/{accountId}/deactivate`, `/reactivate`, `/close`.
+
+Create accepts `{"name":"Wallet","alias":null,"account_type_id":2}`; retrieve
+the real type ID from `/v1/account-types`. The server assigns the active self
+Person. PATCH accepts name, alias and type ID; omitted alias is preserved,
+null/blank clears it. Ownership and status fields are rejected in request DTOs.
+List filters combine `category=transactional|savings`, `account_type_id` and
+`status=active|inactive|closed`; default includes all statuses, ordered by name/ID.
+Missing and foreign accounts share 404. Closure is terminal and preserves the
+row; repeated lifecycle operations are idempotent. Closed metadata is read-only.
+
+Responses contain metadata only, with no currencies or balances. BE-08/09 must
+add currency setup/filtering, opening adjustments and ledger-derived balances;
+BE-08 also needs an upgrade policy for metadata-only accounts. See the
+[account rules](.agents/knowledge/domains/accounts/rules.md) and generated API docs.
```

### Exact proposal 25: `.agents/knowledge/INDEX.md`

This focused diff completes the mapped edit while preserving code outside the shown areas.

```diff
--- .agents/knowledge/INDEX.md
+++ .agents/knowledge/INDEX.md
@@ -5,6 +5,14 @@
 As discovery questions are answered, list each new page below under its area with a short description and a direct link. If an area becomes too large to scan, add an `INDEX.md` in that area's folder and link to it here. Every topic page must be reachable from this index.

 ## API
+
+- [GET /v1/accounts](api/endpoints/get__v1__accounts.md) — Account metadata/lifecycle contract.
+- [POST /v1/accounts](api/endpoints/post__v1__accounts.md) — Account metadata/lifecycle contract.
+- [GET /v1/accounts/{accountId}](api/endpoints/get__v1__accounts__param-accountid.md) — Account metadata/lifecycle contract.
+- [PATCH /v1/accounts/{accountId}](api/endpoints/patch__v1__accounts__param-accountid.md) — Account metadata/lifecycle contract.
+- [POST /v1/accounts/{accountId}/deactivate](api/endpoints/post__v1__accounts__param-accountid__deactivate.md) — Account metadata/lifecycle contract.
+- [POST /v1/accounts/{accountId}/reactivate](api/endpoints/post__v1__accounts__param-accountid__reactivate.md) — Account metadata/lifecycle contract.
+- [POST /v1/accounts/{accountId}/close](api/endpoints/post__v1__accounts__param-accountid__close.md) — Account metadata/lifecycle contract.

 - [GET /v1/currencies](api/endpoints/get__v1__currencies.md) — Authenticated shared currency options.
 - [GET /v1/account-types](api/endpoints/get__v1__account-types.md) — Authenticated shared account-type options.
@@ -22,6 +30,8 @@

 ## Domains

+- [Account rules](domains/accounts/rules.md) — Ownership, metadata, filtering and terminal closure.
+
 - [Category rules](domains/categories/rules.md) — Ownership, names, lifecycle and compatibility.

 ## Flows
@@ -29,6 +39,8 @@
 - [Sign-in and local profile onboarding](flows/sign-in-and-profile.md) — Auth0 browser login, first-request account provisioning, completion gate, and self Person creation.

 ## Data
+
+- [Account storage](data/tables/account.md) — Schema, owner traversal, locks and preservation.

 - [Category storage](data/tables/category.md) — Tables, seeds and constraints.
```

### Exact proposal 26: `.agents/knowledge/architecture/components/backend-workstream-status.md`

This focused diff completes the mapped edit while preserving code outside the shown areas.

```diff
--- .agents/knowledge/architecture/components/backend-workstream-status.md
+++ .agents/knowledge/architecture/components/backend-workstream-status.md
@@ -1,6 +1,6 @@
 # Backend workstream status against the MVP requirements

-Last verified: 2026-10-03
+Last verified: 2026-11-09

 The implemented backend includes **BE-01/BE-02/BE-04** and the **BE-06 category-management scope** in [section 14.1 of the product requirements](../../../../spendsense-product-requirements.md). This is a code coverage assessment, not verification of a deployed Auth0 tenant or all deployment environments.

@@ -8,11 +8,12 @@
 | --- | --- |
 | BE-01: Application foundation | Implemented: the [HTTP composition root](../../../../crates/spendsense-http/src/main.rs) loads environment configuration, connects to PostgreSQL, runs migrations, initializes OIDC, and starts the server. The [router](../../../../crates/spendsense-http/src/lib.rs) has liveness/readiness routes, request IDs, tracing, and JSON success/error envelopes. [Validation](../../../../crates/spendsense-http/src/validation.rs) and [CI](../../../../.github/workflows/backend.yml) are present. |
 | BE-02: OIDC integration and local profiles | Implemented in the backend: [OIDC validation](../../../../crates/spendsense-http/src/oidc.rs) checks JWT signature, issuer, audience, expiration, and subject; [auth middleware](../../../../crates/spendsense-http/src/auth.rs) resolves identities and obtains UserInfo email only for unknown identities; [profile routes](../../../../crates/spendsense-http/src/profile.rs) return and complete the local profile. The [PostgreSQL adapter](../../../../crates/spendsense-postgres/src/lib.rs) atomically provisions users and identities and creates one self Person on profile completion. See the [sign-in flow](../../flows/sign-in-and-profile.md) for details. |
-| BE-03: Authorization and ownership enforcement | Category ownership and cross-user isolation are implemented and tested; people, account, transaction and transfer ownership remain pending. The [router](../../../../crates/spendsense-http/src/lib.rs) applies bearer authentication and the profile gate to categories. |
+| BE-03: Authorization and ownership enforcement | Category ownership and cross-user isolation are implemented and tested; Account ownership is implemented in the metadata/lifecycle increment; people, transaction and transfer APIs remain pending. The [router](../../../../crates/spendsense-http/src/lib.rs) applies bearer authentication and the profile gate to categories. |
 | BE-04: Reference data | Implemented in code and automated tests: the [shared reference-data migration](../../../../crates/spendsense-postgres/migrations/20260930000000_reference_data.sql) seeds MXN/USD/EUR and Transactional/Savings; the [PostgreSQL adapter](../../../../crates/spendsense-postgres/src/lib.rs) reads active rows, and the [guarded GET routes](../../../../crates/spendsense-http/src/lib.rs) expose them to completed authenticated users. See [shared reference tables](../../data/tables/reference-data.md). A live Auth0 token request remains unverified. |
 | BE-05 | Linked self Person is implemented; people-management routes remain pending. |
 | BE-06 | [Category routes](../../../../crates/spendsense-http/src/category.rs) and [storage](../../../../crates/spendsense-postgres/src/category.rs) implement seeds, listing, personal creation/name-and-type updates/status transitions, owner isolation, active-name uniqueness and compatibility resolution. Transaction-write enforcement, historical foreign-key evidence, type-change history guard and counts await BE-09. See [rules](../../domains/categories/rules.md). |
-| BE-07 onward | Account and transaction milestones remain absent. |
+| BE-07 | Metadata/lifecycle foundation: server-assigned active self Person, owner-scoped reads/writes, type/category/status filters and terminal closure. Currency filtering/projections remain BE-08/09 dependencies. See [account rules](../../domains/accounts/rules.md). |
+| BE-08 onward | Account currencies, opening adjustments, transactions and balances remain absent. |

 The repository includes a [local profile test page](../../../../dev/profile-test.html), but no frontend application or FE-01 through FE-14 deliverables. The external Auth0 API/SPA registration described in the [setup instructions](../../../../README.md) cannot be confirmed from repository code.

@@ -21,9 +22,11 @@
 ## BE-03 ownership assessment


-The [Person migration](../../../../crates/spendsense-postgres/migrations/20260929000001_person.sql) gives each Person a required `user_id` foreign key and an index on it. [Profile completion](../../../../crates/spendsense-postgres/src/lib.rs) inserts the self Person using the authenticated local user's ID. This establishes the first ownership link, but a foreign key only ensures that a user exists; it does not check which authenticated user is making a request. The current PostgreSQL adapter has identity/profile, category and shared reference-data methods, and the migrations have no Account, Transaction, or Transfer tables.
+The [Person migration](../../../../crates/spendsense-postgres/migrations/20260929000001_person.sql) gives each Person a required `user_id` foreign key and an index on it. [Profile completion](../../../../crates/spendsense-postgres/src/lib.rs) inserts the self Person using the authenticated local user's ID. This establishes the first ownership link, but a foreign key only ensures that a user exists; it does not check which authenticated user is making a request. The current PostgreSQL adapter has identity/profile, category and shared reference-data methods, and the migrations now include [Account](../../data/tables/account.md); Transaction and Transfer tables remain absent.

-To complete BE-03 as the resource APIs arrive, add reusable user-scoped data access for Person IDs and for Account and Transaction IDs through the ownership chain in the [requirements](../../../../spendsense-product-requirements.md). Scope list and detail reads, creates using referenced IDs, updates, deletes, and status changes to the authenticated user. Check all referenced resources in multi-resource operations, including both sides of a transfer when those features are introduced; category operations already enforce ownership. Use one consistent response for a nonexistent ID and another user's ID so the API does not reveal another user's financial data. Extend the existing category two-user integration coverage to each new protected resource and operation. These are proposed changes, not current behavior; Account and Transaction traversal cannot be implemented against the current schema.
+To complete BE-03 as the resource APIs arrive, add reusable user-scoped data access for Person IDs and for Account and Transaction IDs through the ownership chain in the [requirements](../../../../spendsense-product-requirements.md). Scope list and detail reads, creates using referenced IDs, updates, deletes, and status changes to the authenticated user. Check all referenced resources in multi-resource operations, including both sides of a transfer when those features are introduced; category operations already enforce ownership. Use one consistent response for a nonexistent ID and another user's ID so the API does not reveal another user's financial data. Extend the existing category two-user integration coverage to each new protected resource and operation. These are proposed changes, not current behavior; Account traversal is now implemented by the account adapter; Transaction traversal awaits its schema.


-Integration includes the public [Scalar/OpenAPI documentation](../../api/documentation-coverage.md) from the API-documentation increment; its generated specification currently covers health/profile operations only. Category and reference-data routes are implemented but are not registered in that specification.
+Integration includes the public [Scalar/OpenAPI documentation](../../api/documentation-coverage.md) from the API-documentation increment; its generated specification currently covers health/profile operations only. Category and reference-data routes remain excluded; all seven account operations are registered.
+
+BE-07 source verification: [account application](../../../../crates/spendsense-app/src/account.rs), [HTTP](../../../../crates/spendsense-http/src/account.rs), [storage](../../../../crates/spendsense-postgres/src/account.rs) and [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs). Current test results and runtime limits are recorded in the [plan](../../../plans/be-07-account-management.md). Earlier test counts above describe the pre-account baseline.
```

### Exact proposal 27: `.agents/knowledge/architecture/components/rust-workspace.md`

This focused diff completes the mapped edit while preserving code outside the shown areas.

```diff
--- .agents/knowledge/architecture/components/rust-workspace.md
+++ .agents/knowledge/architecture/components/rust-workspace.md
@@ -1,6 +1,6 @@
 # Rust workspace and crates

-Last verified: 2026-10-03
+Last verified: 2026-11-09

 The root [`Cargo.toml`](../../../../Cargo.toml) declares a Cargo workspace with three members under `crates/`. Each member has its own `Cargo.toml` and is a Rust package (commonly called a crate). The root also centralizes the edition, minimum Rust version, license, and shared dependency versions.

@@ -20,4 +20,6 @@

 For a protected request, [authentication middleware](../../../../crates/spendsense-http/src/auth.rs) validates the Bearer access token through the [OIDC component](../../../../crates/spendsense-http/src/oidc.rs), resolves the issuer and subject to a local user, and provisions an unknown identity from UserInfo. It blocks an incomplete profile from other protected paths. The [profile handlers](../../../../crates/spendsense-http/src/profile.rs) pass completion to the application [`UserProfiles` use case](../../../../crates/spendsense-app/src/identity.rs). The [PostgreSQL adapter](../../../../crates/spendsense-postgres/src/lib.rs) implements the application `IdentityStore`, `CategoryStore` and `DatabaseHealth` ports; profile completion and self Person creation share a database transaction. See the [sign-in flow](../../flows/sign-in-and-profile.md) for the detailed behavior.

-The schema is created by [six migrations](../../../../crates/spendsense-postgres/migrations/): baseline, identity, pending profile, Person, shared reference data, and [categories](../../../../crates/spendsense-postgres/migrations/20261003000000_category.sql). The category migration adds `category`, `category_type` and `category_status` with shared seeds and active-name constraints. The router now exposes category management and currency/account-type reference data; accounts/transactions remain absent. See [backend status](backend-workstream-status.md) and [category storage](../../data/tables/category.md).
+The schema is created by [seven migrations](../../../../crates/spendsense-postgres/migrations/): baseline, identity, pending profile, Person, shared reference data, and [categories](../../../../crates/spendsense-postgres/migrations/20261003000000_category.sql). The category migration adds `category`, `category_type` and `category_status` with shared seeds and active-name constraints. The router now exposes category management and currency/account-type reference data; account metadata/lifecycle is now implemented; account currencies and transactions remain absent. See [backend status](backend-workstream-status.md) and [category storage](../../data/tables/category.md).
+
+Account management follows the same flat feature-module structure: [application AccountStore/Accounts](../../../../crates/spendsense-app/src/account.rs), [PostgreSQL implementation](../../../../crates/spendsense-postgres/src/account.rs), and [HTTP feature router](../../../../crates/spendsense-http/src/account.rs). main injects Accounts backed by the shared Postgres Arc; the protected router merges its seven operations. The seventh migration adds account_status/account. See [account storage](../../data/tables/account.md) and [rules](../../domains/accounts/rules.md).
```

### Exact proposal 28: `.agents/knowledge/flows/sign-in-and-profile.md`

This focused diff completes the mapped edit while preserving code outside the shown areas.

```diff
--- .agents/knowledge/flows/sign-in-and-profile.md
+++ .agents/knowledge/flows/sign-in-and-profile.md
@@ -1,6 +1,6 @@
 # Sign-in and local profile onboarding

-Last verified: 2026-10-03
+Last verified: 2026-11-09

 The current API has no credential or password endpoint. The local [profile test page](../../../dev/profile-test.html) sends the browser to Auth0 Universal Login using authorization code with PKCE. It creates a random verifier and state, stores them temporarily in session storage, requests the configured API audience and `openid profile email` scopes, then checks the returned state and exchanges the code for an access token. It keeps the token in the page's input field and sends it as `Authorization: Bearer ...` to the profile routes. The page can also accept a pasted token. This page is served only when `APP_ENV=local` by [`main`](../../../crates/spendsense-http/src/main.rs).

@@ -12,4 +12,6 @@

 Every guarded request checks the persisted user's completeness. Only authenticated profile GET and POST can proceed while fields are missing; other guarded routes receive JSON `403 profile_required` without a redirect. The frontend decides whether and where to navigate after `needs_profile` or `profile_required`. This is verified by [middleware tests](../../../crates/spendsense-http/src/auth.rs); category routes are now registered under the same gate; its category paths are covered by the predicate test and router composition.

-The [HTTP router](../../../crates/spendsense-http/src/lib.rs) registers health, profile GET/POST, currency/account-type reference data, and five protected category-management endpoints. See [category rules](../domains/categories/rules.md) and [GET categories](../api/endpoints/get__v1__categories.md). Accounts and transactions remain future work; sign-in/profile provisioning behavior is unchanged. Verification on 2026-10-03: the full workspace tests passed; no live Auth0 tenant was tested.
+The [HTTP router](../../../crates/spendsense-http/src/lib.rs) registers health, profile GET/POST, currency/account-type reference data, and five protected category-management endpoints. See [category rules](../domains/categories/rules.md) and [GET categories](../api/endpoints/get__v1__categories.md). Account metadata/lifecycle is implemented; currencies/transactions remain future work. Sign-in/profile provisioning behavior is unchanged. Verification on 2026-10-03: the full workspace tests passed; no live Auth0 tenant was tested.
+
+After profile completion, [account creation](../api/endpoints/post__v1__accounts.md) resolves the active current self Person and assigns it server-side. It returns 409 self_person_required when the Person is missing/inactive/deleted; it never creates another Person as a fallback. Financial accounts are separate from local login provisioning. All account routes share the existing completed-profile gate. See [rules](../domains/accounts/rules.md), [HTTP](../../../crates/spendsense-http/src/account.rs) and [adapter](../../../crates/spendsense-postgres/src/account.rs).
```

### Exact proposal 29: `.agents/knowledge/api/documentation-coverage.md`

This focused diff completes the mapped edit while preserving code outside the shown areas.

```diff
--- .agents/knowledge/api/documentation-coverage.md
+++ .agents/knowledge/api/documentation-coverage.md
@@ -1,6 +1,6 @@
 # API response documentation coverage

-Last verified: 2026-10-03
+Last verified: 2026-11-09

 The API serves [Scalar](endpoints/get__docs.md) and a generated [OpenAPI document](endpoints/get__openapi.json.md). It covers health live/ready GET and profile GET/POST with schemas derived from existing HTTP DTOs, Bearer security on profile, success/error examples, and operation-specific errors. See [router and contract tests](../../../crates/spendsense-http/src/lib.rs), [profile annotations](../../../crates/spendsense-http/src/profile.rs), [error schemas](../../../crates/spendsense-http/src/error.rs), and [aggregation](../../../crates/spendsense-http/src/docs.rs).

@@ -15,3 +15,5 @@
 Main-checkout integration verification passed all 26 workspace tests, formatting and Clippy using its own target directory.

 BE-06 integration preserves the same four documented health/profile operations. Five category-management routes are implemented but not included in this specification. The public documentation test supplies category and reference-data services; the combined workspace passed 28 unit tests and three PostgreSQL integration tests, formatting and Clippy.
+
+BE-07 extends generated documentation with seven bearer-protected account operations across five paths: collection GET/POST, detail GET/PATCH, and deactivate/reactivate/close POST. The combined specification has 11 operations across eight paths; original health/profile contracts are preserved. Account DTOs document strict inputs, nullable alias, terminal closure, type filtering and metadata-only scope. Currency/category reference-data routes remain excluded. Sources: [annotations](../../../crates/spendsense-http/src/account.rs), [aggregation](../../../crates/spendsense-http/src/docs.rs), [contract tests](../../../crates/spendsense-http/src/lib.rs). Verification results and limits: [plan](../../plans/be-07-account-management.md). Earlier coverage counts in this page describe prior increments.
```
<!-- exact-proposals-end -->
