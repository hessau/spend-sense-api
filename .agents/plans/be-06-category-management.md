# BE-06: Category management

- Status: **Complete** — implemented and verified on 2026-10-03; all planned checks and knowledge updates passed. Transaction integration remains the documented BE-09 dependency.
- Date: 2026-10-03
- Baseline: detached HEAD `a3eaff0`; clean working tree before planning.
- Goal: implement [BE-06](../../spendsense-product-requirements.md), using the existing three-crate architecture, bearer authentication, local user provisioning, and complete-profile gate.

## Decisions, evidence, and scope

Confirmed by the user: category names are unique within a user, not globally across users; use the suggested starter set; PATCH can change name and income/expense type; users must be able to add more categories.

Implementation choices: active personal names are unique within `(user_id, type)` using PostgreSQL `lower(btrim(name))`. This follows section 8.13's same-type rule: income and expense may share a name. Inactive duplicates are allowed, and reactivation rechecks uniqueness. Personal names may match system names. Names are trimmed and contain 1–100 Unicode scalar values, with no control characters. Case folding follows PostgreSQL collation, without accent folding or Unicode normalization.

System seeds: income — Salary, Freelance, Investments, Other income; expense — Housing, Food, Transportation, Utilities, Healthcare, Entertainment, Other expense. The user confirmed the personal-category POST endpoint is enough for BE-06. Public POST creates personal categories only. More personal categories are supported immediately; more system categories can be added by a subsequent reviewed seed migration. An operator endpoint, roles, or system-editing UI is outside this proposal. If requested, replan before implementation.

Verified against current source:

- [Knowledge index](../knowledge/INDEX.md), [workspace](../knowledge/architecture/components/rust-workspace.md), and [backend status](../knowledge/architecture/components/backend-workstream-status.md) describe the existing identity/profile scope. No category or transaction tables, application ports, or finance routes exist.
- [Application identity port](../../crates/spendsense-app/src/identity.rs), [PostgreSQL adapter](../../crates/spendsense-postgres/src/lib.rs), [profile handlers](../../crates/spendsense-http/src/profile.rs), [router](../../crates/spendsense-http/src/lib.rs), and [startup](../../crates/spendsense-http/src/main.rs) establish the wiring conventions used below.
- [Authentication](../../crates/spendsense-http/src/auth.rs) supplies `AuthenticatedProfile.user.id` and rejects incomplete users outside `/v1/me/profile`. Categories reuse this middleware.
- [Validation](../../crates/spendsense-http/src/validation.rs) and [errors](../../crates/spendsense-http/src/error.rs) supply `ValidatedJson`, field errors, success/error envelopes and request IDs.
- [Existing database tests](../../crates/spendsense-postgres/tests/database.rs), [CI](../../.github/workflows/backend.yml), [testing knowledge](../knowledge/testing/github-actions.md), and [environment knowledge](../knowledge/operations/environment.md) establish SQLx isolated databases and existing verification commands. The CI knowledge page's old untracked-files note is historical; do not infer current Git status from it.
- [ERD](../../entity-relationship-diagram.mmd) specifies nullable category owner, origin, type/status reference tables, timestamps and `deleted_at`.

BE-03/04 are not complete prerequisites in this checkout. Implement category-specific ownership plus category type/status lookup tables in BE-06 without claiming their other resources are complete. BE-05 people routes are not required because the local user already exists.

**Transaction boundary:** BE-09 does not exist. This plan creates an active/visible/type-compatible resolver that BE-09 must call when writing income/expense transactions. BE-09 must still implement its foreign keys, write-transaction consistency, category counts, and historical-reference tests. BE-06 never deletes categories, preserving stable IDs for future history. Personal category types can change now. Before transaction writes ship, BE-09 must reject an actual type change on any category referenced by historical transactions, including soft-deleted transactions; name edits and status changes remain allowed. That future reference check and category update must use a shared locking strategy with transaction writes, so a concurrent transaction cannot attach an incompatible historical reference. Do not claim implemented transaction-write enforcement or return a fictitious associated-transaction count. These are explicit dependent deliverables from the broader requirement, not hidden missing behavior.

## Observable acceptance criteria

1. Fresh migration seeds exactly 4 income and 7 expense system categories. Migration rerun introduces no duplicates.
2. `GET /v1/categories` lists system rows plus only the caller's rows, including inactive rows by default; optional `type=income|expense` and `status=active|inactive` filters combine with ownership and sort by type, case-folded name, system origin, then ID.
3. `POST /v1/categories` takes `{ "name": "Food", "type": "expense" }`, creates a caller-owned active category, and returns 201.
4. `PATCH /v1/categories/{categoryId}` accepts name, type, or both, for example `{ "type": "income" }` or `{ "name": "Groceries", "type": "expense" }`. It updates active/inactive personal rows atomically and returns 200. At least one field is required; null is treated as omitted. Origin/owner/status remain uneditable. Invalid types fail with 400; conflicts in the resulting active `(user_id, type, normalized name)` fail with 409 without changing either field.
5. Deactivate/reactivate return 200 and are idempotent. Reactivation and name/type updates enforce active uniqueness; failed mutations leave the row unchanged.
6. Duplicate active names within one user/type return 409, including concurrent create/name-or-type-update/reactivation. Different users/types and personal/system names may coincide.
7. Missing and cross-user mutations both return 404; system mutations return 403. All five routes require existing authentication and profile completeness.
8. Invalid JSON, unknown fields, blank/overlong/control-character names, invalid enum values, malformed queries and nonpositive/overflow IDs return standard 400 envelopes with request IDs. Unexpected storage failures return sanitized 500.
9. Compatibility resolver accepts active shared/personal categories of the expected type and rejects missing/hidden/inactive/mismatched rows.
10. Mutations preserve IDs, ownership and origin; status transitions also preserve type and never physically delete or soft-delete categories. History integration remains a documented BE-09 dependency.

Responses use `{"data": ...}`; category fields are `id`, `name`, `type`, `status`, `is_system`. Error codes: existing `validation_error`, `invalid_json`, `unauthorized`, `profile_required`, `internal_error`; new `category_name_taken`, `system_category_immutable`; `not_found` for invisible/missing resources. List is unpaginated in this milestone.

## Single implementation change inventory

A material edit outside this inventory requires replanning. No manifests, dependencies, lockfiles, generated SQLx files, configuration, existing migrations, frontend, or CI files change. No removals are planned.

| Exact path | Action | Stage | Areas and purpose |
| --- | --- | --- | --- |
| `crates/spendsense-app/src/lib.rs` | Edit | 1 | Export category module. |
| `crates/spendsense-app/src/category.rs` | Create | 1,4 | Model, port, normalization, use cases, resolver and tests. |
| `crates/spendsense-postgres/migrations/20261003000000_category.sql` | Create | 2 | Tables, constraints, indexes, seeds. |
| `crates/spendsense-postgres/src/lib.rs` | Edit | 2 | Declare private category adapter module. |
| `crates/spendsense-postgres/src/category.rs` | Create | 2 | CategoryStore implementation, row conversion, SQL error mapping. |
| `crates/spendsense-http/src/category.rs` | Create | 3,4 | Feature router, DTOs, handlers, parsing/errors, routed tests. |
| `crates/spendsense-http/src/lib.rs` | Edit | 3,4 | State/router injection, all state fixtures, unauthenticated route test. |
| `crates/spendsense-http/src/main.rs` | Edit | 3 | Compose category service at startup. |
| `crates/spendsense-http/src/profile.rs` | Edit | 3 | Update one existing test state literal only. |
| `crates/spendsense-http/src/auth.rs` | Edit | 4 | Category assertions in existing profile-gate test only. |
| `crates/spendsense-postgres/tests/categories.rs` | Create | 4 | Real schema/adapter/lifecycle/ownership/concurrency tests. |
| `.agents/knowledge/domains/categories/rules.md` | Create | 5 | Verified domain rules, transaction boundary. |
| `.agents/knowledge/data/tables/category.md` | Create | 5 | Table/lookup schema, indexes and seeds. |
| `.agents/knowledge/api/endpoints/get__v1__categories.md` | Create | 5 | List contract. |
| `.agents/knowledge/api/endpoints/post__v1__categories.md` | Create | 5 | Create contract. |
| `.agents/knowledge/api/endpoints/patch__v1__categories__param-categoryid.md` | Create | 5 | Name/type update contract. |
| `.agents/knowledge/api/endpoints/post__v1__categories__param-categoryid__deactivate.md` | Create | 5 | Deactivate contract. |
| `.agents/knowledge/api/endpoints/post__v1__categories__param-categoryid__reactivate.md` | Create | 5 | Reactivate contract. |
| `.agents/knowledge/architecture/components/backend-workstream-status.md` | Edit | 5 | BE-06 coverage and BE-09 limits. |
| `.agents/knowledge/architecture/components/rust-workspace.md` | Edit | 5 | Category modules/port/router and fifth migration. |
| `.agents/knowledge/INDEX.md` | Edit | 5 | Reachability of seven new pages. |
| `.agents/knowledge/flows/sign-in-and-profile.md` | Edit | 5 | Documentation-only correction of obsolete route-availability statements; no sign-in behavior change. |
| `.agents/plans/be-06-category-management.md` | Edit | All | Decisions, checklist results, deviations, status. |
| `.agents/plans/INDEX.md` | Edit | All | Plan link/status. |

## Stage 1 — Application contract and rules

Outcome: framework-independent category behavior. No persistence or HTTP framework enters `spendsense-app`.

### Code map and per-file previews

| File / symbols | Preview | Full proposal |
| --- | --- | --- |
| `spendsense-app/src/lib.rs`: module export | `pub mod category;` | [1.1](#11-module-export) |
| `spendsense-app/src/category.rs`: enums/model/filter/port, Categories, normalize_name | `compatible(user_id, id, expected)` | [1.2](#12-category-module) |

### 1.1 Module export

Append alongside `pub mod identity;`:

```rust
pub mod category;
```

`pub mod` makes the model/use cases available to adapters without reversing dependency direction.

### 1.2 Category module

Create `crates/spendsense-app/src/category.rs`:

```rust
use async_trait::async_trait;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CategoryType { Income, Expense }
impl CategoryType {
    pub fn as_str(self) -> &'static str {
        match self { Self::Income => "income", Self::Expense => "expense" }
    }
    pub fn parse(value: &str) -> Result<Self, CategoryError> {
        match value {
            "income" => Ok(Self::Income), "expense" => Ok(Self::Expense),
            _ => Err(CategoryError::InvalidType),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Category {
    pub id: i64, pub user_id: Option<i64>, pub name: String,
    pub kind: CategoryType, pub active: bool, pub is_system: bool,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct CategoryFilter { pub kind: Option<CategoryType>, pub active: Option<bool> }
#[derive(Clone, Debug)]
pub enum CategoryChange { Update { name: Option<String>, kind: Option<CategoryType> }, SetActive(bool) }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CategoryError {
    Storage, NotFound, SystemImmutable, DuplicateName, InvalidName,
    InvalidType, InvalidUpdate, Inactive, Incompatible,
}
#[async_trait]
pub trait CategoryStore: Send + Sync {
    async fn list(&self, user_id: i64, filter: CategoryFilter) -> Result<Vec<Category>, CategoryError>;
    async fn visible(&self, user_id: i64, id: i64) -> Result<Option<Category>, CategoryError>;
    async fn create(&self, user_id: i64, name: &str, kind: CategoryType) -> Result<Category, CategoryError>;
    async fn change(&self, user_id: i64, id: i64, change: CategoryChange) -> Result<Category, CategoryError>;
}
pub fn normalize_name(name: &str) -> Result<String, CategoryError> {
    let name = name.trim();
    if !(1..=100).contains(&name.chars().count()) || name.chars().any(char::is_control) {
        return Err(CategoryError::InvalidName);
    }
    Ok(name.to_owned())
}
pub struct Categories { store: Arc<dyn CategoryStore> }
impl Categories {
    pub fn new(store: Arc<dyn CategoryStore>) -> Self { Self { store } }
    pub async fn list(&self, owner: i64, filter: CategoryFilter) -> Result<Vec<Category>, CategoryError> {
        self.store.list(owner, filter).await
    }
    pub async fn create(&self, owner: i64, name: &str, kind: CategoryType) -> Result<Category, CategoryError> {
        let name = normalize_name(name)?;
        self.store.create(owner, &name, kind).await
    }
    pub async fn update(&self, owner: i64, id: i64, name: Option<&str>, kind: Option<CategoryType>) -> Result<Category, CategoryError> {
        if name.is_none() && kind.is_none() { return Err(CategoryError::InvalidUpdate); }
        let name = name.map(normalize_name).transpose()?;
        self.store.change(owner, id, CategoryChange::Update { name, kind }).await
    }
    pub async fn set_active(&self, owner: i64, id: i64, active: bool) -> Result<Category, CategoryError> {
        self.store.change(owner, id, CategoryChange::SetActive(active)).await
    }
    pub async fn compatible(&self, owner: i64, id: i64, expected: CategoryType) -> Result<Category, CategoryError> {
        let category = self.store.visible(owner, id).await?.ok_or(CategoryError::NotFound)?;
        if !category.active { return Err(CategoryError::Inactive); }
        if category.kind != expected { return Err(CategoryError::Incompatible); }
        Ok(category)
    }
}
```

The trait is the persistence port; `Send + Sync` supports concurrent HTTP requests. `Arc<dyn CategoryStore>` shares an implementation. Normalization returns an owned `String`; borrowing it for the async call avoids unnecessary cloning. `Result` and `?` carry distinct failures. `Option<i64>` represents no owner for system rows. Partial updates use `Option` to distinguish supplied fields from omitted fields; `transpose()` validates an optional name, and an empty update returns `InvalidUpdate`. Compatibility receives an explicit income/expense type; BE-09 must decide when categories are required and make validation consistent with its transaction write. The resolver alone does not lock a category through a future transaction commit.

### Checklist

- [x] Add 1.1 export and 1.2 types, port and use cases.
- [x] Keep HTTP/database dependencies out of the application crate.
- [x] Verify Unicode length, trimming, invalid input and resolver branches in stage 4.

## Stage 2 — Database schema and adapter

Depends on stage 1. Outcome: owner-scoped storage and race-safe active-name uniqueness.

### Code map and per-file previews

| File / symbols | Preview | Full proposal |
| --- | --- | --- |
| New category migration: tables, indexes, seeds | `CHECK (is_system = (user_id IS NULL))` | [2.1](#21-migration) |
| `spendsense-postgres/src/lib.rs`: module | `mod category;` | [2.2](#22-adapter-module) |
| New `spendsense-postgres/src/category.rs`: Store, decode, map_error | `WHERE id=$1 AND user_id=$2 AND NOT is_system` | [2.3](#23-store-implementation) |

### 2.1 Migration

Create `crates/spendsense-postgres/migrations/20261003000000_category.sql`:

```sql
CREATE TABLE category_type (code VARCHAR(7) PRIMARY KEY);
INSERT INTO category_type (code) VALUES ('income'), ('expense');
CREATE TABLE category_status (code VARCHAR(8) PRIMARY KEY);
INSERT INTO category_status (code) VALUES ('active'), ('inactive');
CREATE TABLE category (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id BIGINT REFERENCES app_user(id),
    name VARCHAR(100) NOT NULL CHECK (length(btrim(name)) > 0),
    type VARCHAR(7) NOT NULL REFERENCES category_type(code),
    status VARCHAR(8) NOT NULL DEFAULT 'active' REFERENCES category_status(code),
    is_system BOOLEAN NOT NULL DEFAULT false,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at TIMESTAMPTZ,
    CONSTRAINT category_owner_origin CHECK (is_system = (user_id IS NULL))
);
CREATE INDEX category_user_id_idx ON category(user_id);
CREATE UNIQUE INDEX category_user_active_name_unique
    ON category(user_id, type, lower(btrim(name)))
    WHERE NOT is_system AND status = 'active' AND deleted_at IS NULL;
CREATE UNIQUE INDEX category_system_active_name_unique
    ON category(type, lower(btrim(name)))
    WHERE is_system AND status = 'active' AND deleted_at IS NULL;
INSERT INTO category (name, type, is_system) VALUES
    ('Salary', 'income', true), ('Freelance', 'income', true),
    ('Investments', 'income', true), ('Other income', 'income', true),
    ('Housing', 'expense', true), ('Food', 'expense', true),
    ('Transportation', 'expense', true), ('Utilities', 'expense', true),
    ('Healthcare', 'expense', true), ('Entertainment', 'expense', true),
    ('Other expense', 'expense', true);
```

The origin check rejects ownerless personal rows and owned system rows. Separate partial indexes handle null owners explicitly and allow inactive duplicates. SQLx records migration execution, so rerunning `migrate()` does not repeat seed INSERTs. Database length uses characters; application normalization additionally handles Unicode whitespace and control characters. Do not edit a released migration; later seed additions require a new migration.

### 2.2 Adapter module

Append to `crates/spendsense-postgres/src/lib.rs`:

```rust
mod category;
```

The child module can access `Postgres.pool`; no new public pool accessor is required.

### 2.3 Store implementation

Create `crates/spendsense-postgres/src/category.rs`:

```rust
use crate::Postgres;
use async_trait::async_trait;
use spendsense_app::category::{Category, CategoryChange, CategoryError, CategoryFilter, CategoryStore, CategoryType};
type Row = (i64, Option<i64>, String, String, String, bool);
fn decode(row: Row) -> Result<Category, CategoryError> {
    let active = match row.4.as_str() {
        "active" => true, "inactive" => false, _ => return Err(CategoryError::Storage),
    };
    Ok(Category { id: row.0, user_id: row.1, name: row.2,
        kind: CategoryType::parse(&row.3).map_err(|_| CategoryError::Storage)?,
        active, is_system: row.5 })
}
fn map_error(error: sqlx::Error) -> CategoryError {
    if error.as_database_error().is_some_and(|e|
        e.code().as_deref() == Some("23505") && e.constraint() == Some("category_user_active_name_unique")) {
        CategoryError::DuplicateName
    } else { CategoryError::Storage }
}
#[async_trait]
impl CategoryStore for Postgres {
    async fn list(&self, owner: i64, filter: CategoryFilter) -> Result<Vec<Category>, CategoryError> {
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT id,user_id,name,type,status,is_system FROM category
             WHERE deleted_at IS NULL AND (is_system OR user_id=$1)
             AND ($2::text IS NULL OR type=$2) AND ($3::text IS NULL OR status=$3)
             ORDER BY type,lower(name),is_system DESC,id")
            .bind(owner).bind(filter.kind.map(CategoryType::as_str))
            .bind(filter.active.map(|a| if a { "active" } else { "inactive" }))
            .fetch_all(&self.pool).await.map_err(map_error)?;
        rows.into_iter().map(decode).collect()
    }
    async fn visible(&self, owner: i64, id: i64) -> Result<Option<Category>, CategoryError> {
        let row: Option<Row> = sqlx::query_as(
            "SELECT id,user_id,name,type,status,is_system FROM category
             WHERE id=$1 AND deleted_at IS NULL AND (is_system OR user_id=$2)")
            .bind(id).bind(owner).fetch_optional(&self.pool).await.map_err(map_error)?;
        row.map(decode).transpose()
    }
    async fn create(&self, owner: i64, name: &str, kind: CategoryType) -> Result<Category, CategoryError> {
        let row: Row = sqlx::query_as(
            "INSERT INTO category(user_id,name,type) VALUES ($1,$2,$3)
             RETURNING id,user_id,name,type,status,is_system")
            .bind(owner).bind(name).bind(kind.as_str())
            .fetch_one(&self.pool).await.map_err(map_error)?;
        decode(row)
    }
    async fn change(&self, owner: i64, id: i64, change: CategoryChange) -> Result<Category, CategoryError> {
        let current = self.visible(owner,id).await?.ok_or(CategoryError::NotFound)?;
        if current.is_system { return Err(CategoryError::SystemImmutable); }
        let (name,status,kind) = match change {
            CategoryChange::Update { name, kind } => (name,None,kind.map(CategoryType::as_str)),
            CategoryChange::SetActive(active) => (None,Some(if active { "active" } else { "inactive" }),None),
        };
        let row: Option<Row> = sqlx::query_as(
            "UPDATE category SET name=COALESCE($3::text,name),status=COALESCE($4::text,status),type=COALESCE($5::text,type),
             updated_at=CASE WHEN name IS DISTINCT FROM COALESCE($3::text,name)
             OR status IS DISTINCT FROM COALESCE($4::text,status) OR type IS DISTINCT FROM COALESCE($5::text,type) THEN now() ELSE updated_at END
             WHERE id=$1 AND user_id=$2 AND NOT is_system AND deleted_at IS NULL
             RETURNING id,user_id,name,type,status,is_system")
            .bind(id).bind(owner).bind(name).bind(status).bind(kind)
            .fetch_optional(&self.pool).await.map_err(map_error)?;
        decode(row.ok_or(CategoryError::NotFound)?)
    }
}
```

Every read and update scopes ownership. The preliminary read classifies immutable visible system rows; the UPDATE still restricts the owner, protecting the mutation independently. Bind parameters avoid SQL interpolation. `transpose()` converts a fallible optional row into a `Result<Option<Category>, _>`. The unique index resolves concurrent conflicts atomically; there is no check-then-insert race. Name and type are changed in one SQL statement, so uniqueness checks the resulting combination and failures roll back both fields. Omitted fields retain their current values without a read/merge/write race. No-op updates and status transitions retain `updated_at`. Only the named personal index becomes `DuplicateName`; unexpected failures remain sanitized storage errors.

### Checklist

- [x] Add 2.1 migration and seeds without editing existing migration checksums.
- [x] Add 2.2 module and 2.3 store implementation.
- [x] Verify schema constraints, exact seeds and rerun behavior.
- [x] Verify list scoping/filtering, system immutability, stable IDs and atomic conflicts with real PostgreSQL tests.

## Stage 3 — Protected HTTP endpoints

Depends on stages 1–2. Outcome: the five category endpoints compose with existing authentication and error conventions.

### Code map and per-file previews

| File / symbols | Preview | Full proposal |
| --- | --- | --- |
| New HTTP category module: routes/DTOs/handlers/parsing | `get(list).post(create)` | [3.1](#31-http-feature-module) |
| HTTP lib: module/state/router and state fixtures | `categories: Option<Arc<Categories>>` | [3.2](#32-router-and-state-wiring) |
| HTTP main: startup injection | `Categories::new(database.clone())` | [3.3](#33-startup-and-profile-fixture) |
| HTTP profile: one test literal | `categories: None,` | [3.3](#33-startup-and-profile-fixture) |

### 3.1 HTTP feature module

Create `crates/spendsense-http/src/category.rs`:

```rust
use crate::{AppState, auth::AuthenticatedProfile,
    error::{ApiError, DataEnvelope, FieldError, RequestId},
    validation::{ValidateInput, ValidatedJson}};
use axum::{Extension,Json,Router,
    extract::{State,Path,Query,rejection::QueryRejection},
    http::StatusCode,routing::{get,patch,post}};
use serde::{Deserialize,Serialize};
use spendsense_app::category::{Categories,Category,CategoryError,CategoryFilter,CategoryType,normalize_name};
use std::sync::Arc;

pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new().route("/v1/categories",get(list).post(create))
        .route("/v1/categories/{categoryId}",patch(update))
        .route("/v1/categories/{categoryId}/deactivate",post(deactivate))
        .route("/v1/categories/{categoryId}/reactivate",post(reactivate))
}
#[derive(Serialize)]
struct CategoryResponse {
    id: i64,name: String,#[serde(rename="type")] kind: &'static str,
    status: &'static str,is_system: bool,
}
impl From<Category> for CategoryResponse {
    fn from(c: Category) -> Self {
        Self { id:c.id,name:c.name,kind:c.kind.as_str(),
            status:if c.active { "active" } else { "inactive" },is_system:c.is_system }
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateCategory { name:String,#[serde(rename="type")] kind:String }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateCategory { name:Option<String>,#[serde(rename="type")] kind:Option<String> }
fn name_errors(name:&str) -> Vec<FieldError> {
    if normalize_name(name).is_err() {
        vec![FieldError { field:"name".into(),message:"Must contain 1–100 characters and no control characters".into() }]
    } else { vec![] }
}
impl ValidateInput for CreateCategory {
    fn validate(&self) -> Vec<FieldError> {
        let mut errors=name_errors(&self.name);
        if CategoryType::parse(&self.kind).is_err() {
            errors.push(FieldError { field:"type".into(),message:"Must be income or expense".into() });
        }
        errors
    }
}
impl ValidateInput for UpdateCategory {
    fn validate(&self) -> Vec<FieldError> {
        let mut errors=self.name.as_deref().map(name_errors).unwrap_or_default();
        if self.name.is_none() && self.kind.is_none() {
            errors.push(FieldError { field:"input".into(),message:"Provide name or type".into() });
        }
        if self.kind.as_deref().is_some_and(|kind|CategoryType::parse(kind).is_err()) {
            errors.push(FieldError { field:"type".into(),message:"Must be income or expense".into() });
        }
        errors
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ListQuery { #[serde(rename="type")] kind:Option<String>,status:Option<String> }
fn invalid(field:&str,id:RequestId) -> ApiError {
    ApiError::validation(id,vec![FieldError { field:field.into(),message:"Invalid value".into() }])
}
fn category_id(raw:&str,id:RequestId) -> Result<i64,ApiError> {
    raw.parse::<i64>().ok().filter(|v| *v>0).ok_or_else(||invalid("categoryId",id))
}
fn service(state:&AppState) -> &Categories {
    state.categories.as_ref().expect("category router has a category service")
}
fn map_error(error:CategoryError,id:RequestId) -> ApiError {
    let (status,code,message)=match error {
        CategoryError::Storage => return ApiError::internal(id),
        CategoryError::InvalidName => return invalid("name",id),
        CategoryError::InvalidType => return invalid("type",id),
        CategoryError::InvalidUpdate => return invalid("input",id),
        CategoryError::NotFound => (StatusCode::NOT_FOUND,"not_found","Category not found"),
        CategoryError::SystemImmutable => (StatusCode::FORBIDDEN,"system_category_immutable","System categories cannot be changed"),
        CategoryError::DuplicateName => (StatusCode::CONFLICT,"category_name_taken","An active category already uses this name and type"),
        CategoryError::Inactive => (StatusCode::BAD_REQUEST,"category_inactive","Category is inactive"),
        CategoryError::Incompatible => (StatusCode::BAD_REQUEST,"category_type_mismatch","Category type is incompatible"),
    };
    ApiError::new(status,code,message,id)
}
async fn list(State(state):State<Arc<AppState>>,Extension(id):Extension<RequestId>,
    Extension(profile):Extension<AuthenticatedProfile>,query:Result<Query<ListQuery>,QueryRejection>)
    -> Result<Json<DataEnvelope<Vec<CategoryResponse>>>,ApiError> {
    let Query(query)=query.map_err(|_|invalid("query",id.clone()))?;
    let kind=query.kind.as_deref().map(CategoryType::parse).transpose()
        .map_err(|_|invalid("type",id.clone()))?;
    let active=match query.status.as_deref() {
        None=>None,Some("active")=>Some(true),Some("inactive")=>Some(false),
        _=>return Err(invalid("status",id)),
    };
    let rows=service(&state).list(profile.user.id,CategoryFilter { kind,active }).await
        .map_err(|e|map_error(e,id))?;
    Ok(Json(DataEnvelope { data:rows.into_iter().map(Into::into).collect() }))
}
async fn create(State(state):State<Arc<AppState>>,Extension(id):Extension<RequestId>,
    Extension(profile):Extension<AuthenticatedProfile>,ValidatedJson(input):ValidatedJson<CreateCategory>)
    -> Result<(StatusCode,Json<DataEnvelope<CategoryResponse>>),ApiError> {
    let kind=CategoryType::parse(&input.kind).map_err(|e|map_error(e,id.clone()))?;
    let row=service(&state).create(profile.user.id,&input.name,kind).await.map_err(|e|map_error(e,id))?;
    Ok((StatusCode::CREATED,Json(DataEnvelope { data:row.into() })))
}
async fn update(State(state):State<Arc<AppState>>,Extension(id):Extension<RequestId>,
    Extension(profile):Extension<AuthenticatedProfile>,Path(raw):Path<String>,
    ValidatedJson(input):ValidatedJson<UpdateCategory>) -> Result<Json<DataEnvelope<CategoryResponse>>,ApiError> {
    let cid=category_id(&raw,id.clone())?;
    let kind=input.kind.as_deref().map(CategoryType::parse).transpose().map_err(|e|map_error(e,id.clone()))?;
    let row=service(&state).update(profile.user.id,cid,input.name.as_deref(),kind).await.map_err(|e|map_error(e,id))?;
    Ok(Json(DataEnvelope { data:row.into() }))
}
async fn change_status(state:Arc<AppState>,id:RequestId,profile:AuthenticatedProfile,raw:String,active:bool)
    -> Result<Json<DataEnvelope<CategoryResponse>>,ApiError> {
    let cid=category_id(&raw,id.clone())?;
    let row=service(&state).set_active(profile.user.id,cid,active).await.map_err(|e|map_error(e,id))?;
    Ok(Json(DataEnvelope { data:row.into() }))
}
async fn deactivate(State(state):State<Arc<AppState>>,Extension(id):Extension<RequestId>,
    Extension(profile):Extension<AuthenticatedProfile>,Path(raw):Path<String>)
    -> Result<Json<DataEnvelope<CategoryResponse>>,ApiError> { change_status(state,id,profile,raw,false).await }
async fn reactivate(State(state):State<Arc<AppState>>,Extension(id):Extension<RequestId>,
    Extension(profile):Extension<AuthenticatedProfile>,Path(raw):Path<String>)
    -> Result<Json<DataEnvelope<CategoryResponse>>,ApiError> { change_status(state,id,profile,raw,true).await }
```

Ownership comes from the authenticated extension, not DTO fields. `deny_unknown_fields` rejects attempts to submit owner/origin/status changes. `ValidatedJson` produces the existing JSON/validation envelopes. A fallible query extractor converts query failures into the same envelope; parsing IDs inside handlers avoids default numeric path-rejection text. The response owns its name and uses static enum strings. Status endpoints require no body and ignore submitted bodies. The API intentionally exposes neither timestamps nor transaction counts.

### 3.2 Router and state wiring

Apply to `crates/spendsense-http/src/lib.rs`:

```diff
 mod auth;
+mod category;
-use spendsense_app::{Readiness, identity::UserProfiles};
+use spendsense_app::{Readiness, identity::UserProfiles, category::Categories};
 pub struct AppState {
     readiness: Arc<Readiness>,
     profiles: Option<Arc<UserProfiles>>,
     oidc: Option<Arc<Oidc>>,
+    categories: Option<Arc<Categories>>,
 }
 pub fn router_with_auth(
     readiness: Arc<Readiness>,
     profiles: Arc<UserProfiles>,
     oidc: Arc<Oidc>,
+    categories: Arc<Categories>,
 ) -> Router {
     let state = Arc::new(AppState {
         readiness,
         profiles: Some(profiles),
         oidc: Some(oidc),
+        categories: Some(categories),
     });
```

Insert `.merge(category::routes())` into the protected router immediately before `.route_layer(middleware::from_fn_with_state(...))`. Add `categories: None` to the state literals in `router`, `validation_and_json_errors_use_standard_shape`, and `internal_error_hides_details_and_preserves_request_id`.

The existing `profile_routes_require_bearer_access_token` test needs a fourth argument:

```rust
Arc::new(Categories::new(Arc::new(UnusedCategories))),
```

Add the following fixture to that test module:

```rust
struct UnusedCategories;
#[async_trait]
impl spendsense_app::category::CategoryStore for UnusedCategories {
    async fn list(&self,_:i64,_:spendsense_app::category::CategoryFilter)
        -> Result<Vec<spendsense_app::category::Category>,spendsense_app::category::CategoryError> { unreachable!() }
    async fn visible(&self,_:i64,_:i64)
        -> Result<Option<spendsense_app::category::Category>,spendsense_app::category::CategoryError> { unreachable!() }
    async fn create(&self,_:i64,_:&str,_:spendsense_app::category::CategoryType)
        -> Result<spendsense_app::category::Category,spendsense_app::category::CategoryError> { unreachable!() }
    async fn change(&self,_:i64,_:i64,_:spendsense_app::category::CategoryChange)
        -> Result<spendsense_app::category::Category,spendsense_app::category::CategoryError> { unreachable!() }
}
```

The protected routes are merged before installing auth, so all five are gated. `Option` keeps the health-only router usable. This unused fixture panics if an unauthenticated request mistakenly reaches the store.

### 3.3 Startup and profile fixture

In `crates/spendsense-http/src/main.rs`:

```diff
+    let categories = Arc::new(spendsense_app::category::Categories::new(database.clone()));
     let readiness = Arc::new(Readiness::new(database));
-    let mut app = router_with_auth(readiness, profiles, oidc);
+    let mut app = router_with_auth(readiness, profiles, oidc, categories);
```

In `crates/spendsense-http/src/profile.rs`, add to the state literal in `complete_profile_saves_username_chosen_by_client`:

```rust
categories: None,
```

Cloning an Arc shares the existing adapter/pool before the original Arc is moved into readiness. No second pool, new settings, or profile behavior change is needed.

### Checklist

- [x] Add 3.1 router/DTOs/handlers and preserve standard envelopes.
- [x] Apply 3.2 module, state and protected-route changes; update every named fixture/call.
- [x] Apply 3.3 startup/profile fixture edits.
- [x] Verify 201 create, 200 updates, validation errors, ownership and authentication in stage 4.

## Stage 4 — Verification

Depends on stages 1–3. Outcome: real database invariants, routed extraction/error behavior and auth regression evidence.

### Code map and per-file previews

| File / symbols | Preview | Full proposal |
| --- | --- | --- |
| App category: validation tests | `normalize_name(&"é".repeat(100))` | [4.1](#41-application-tests) |
| New PostgreSQL categories test: helpers and integration test | `tokio::join!(...)` | [4.2](#42-postgresql-tests) |
| HTTP category: fake store, test router and routed tests | `request("POST", "/v1/categories", ...)` | [4.3](#43-routed-http-tests) |
| HTTP lib: unauthenticated test expansion | `for (method, uri) in [...]` | [4.4](#44-auth-regressions) |
| Auth: profile gate test | `profile_required(&pending, "/v1/categories")` | [4.4](#44-auth-regressions) |

### 4.1 Application tests

Append to `crates/spendsense-app/src/category.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_name_boundaries() {
        assert_eq!(normalize_name(" Food "),Ok("Food".into()));
        assert_eq!(normalize_name("\u{2003}Food\u{2003}"),Ok("Food".into()));
        for name in ["","  ","Food\nDrink","Food\0"] {
            assert_eq!(normalize_name(name),Err(CategoryError::InvalidName));
        }
        assert!(normalize_name(&"é".repeat(100)).is_ok());
        assert_eq!(normalize_name(&"é".repeat(101)),Err(CategoryError::InvalidName));
        assert_eq!(CategoryType::parse("transfer_out"),Err(CategoryError::InvalidType));
    }
}
```

These assertions measure input rules, including Unicode character length, without mirroring a database implementation. Resolver branches are verified against PostgreSQL below.

### 4.2 PostgreSQL tests

Create `crates/spendsense-postgres/tests/categories.rs`:

```rust
use spendsense_app::{category::{Categories,Category,CategoryError,CategoryFilter,CategoryType},
    identity::{Identity,IdentityStore}};
use spendsense_postgres::Postgres;
use sqlx::PgPool;
use std::sync::Arc;

fn winner(a:Result<Category,CategoryError>,b:Result<Category,CategoryError>) -> Category {
    match (a,b) {
        (Ok(c),Err(CategoryError::DuplicateName)) | (Err(CategoryError::DuplicateName),Ok(c)) => c,
        other => panic!("expected one winner: {other:?}"),
    }
}
#[sqlx::test(migrations=false)]
async fn category_contract(pool:PgPool) {
    let db=Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    db.migrate().await.unwrap();
    let mut owners=Vec::new();
    for name in ["alice","bob"] {
        owners.push(db.provision(&Identity { issuer:"https://categories.example/".into(),subject:name.into() },
            &format!("{name}@example.com")).await.unwrap().id);
    }
    let (alice,bob)=(owners[0],owners[1]);
    let categories=Categories::new(db);
    let systems=categories.list(alice,CategoryFilter::default()).await.unwrap();
    let actual:Vec<_>=systems.iter().map(|c|(c.kind.as_str(),c.name.as_str())).collect();
    assert_eq!(actual,vec![("expense","Entertainment"),("expense","Food"),
        ("expense","Healthcare"),("expense","Housing"),("expense","Other expense"),
        ("expense","Transportation"),("expense","Utilities"),("income","Freelance"),
        ("income","Investments"),("income","Other income"),("income","Salary")]);
    assert!(systems.iter().all(|c|c.is_system && c.user_id.is_none() && c.active));
    for system in &systems {
        assert_eq!(categories.update(alice,system.id,Some("Changed"),None).await,Err(CategoryError::SystemImmutable));
        assert_eq!(categories.update(alice,system.id,None,Some(CategoryType::Income)).await,Err(CategoryError::SystemImmutable));
        for active in [false,true] {
            assert_eq!(categories.set_active(alice,system.id,active).await,Err(CategoryError::SystemImmutable));
        }
        assert_eq!(categories.compatible(bob,system.id,system.kind).await,Ok(system.clone()));
    }
    let (a,b)=tokio::join!(categories.create(alice,"Custom",CategoryType::Expense),
        categories.create(alice," custom ",CategoryType::Expense));
    let original=winner(a,b);
    let other=categories.create(bob,"CUSTOM",CategoryType::Expense).await.unwrap();
    categories.create(alice,"CUSTOM",CategoryType::Income).await.unwrap();
    categories.create(alice,"Food",CategoryType::Expense).await.unwrap();
    assert!(!categories.list(alice,CategoryFilter::default()).await.unwrap().iter().any(|c|c.id==other.id));
    for id in [original.id,i64::MAX] {
        assert_eq!(categories.update(bob,id,Some("Hidden"),None).await,Err(CategoryError::NotFound));
        assert_eq!(categories.update(bob,id,None,Some(CategoryType::Income)).await,Err(CategoryError::NotFound));
        assert_eq!(categories.set_active(bob,id,false).await,Err(CategoryError::NotFound));
        assert_eq!(categories.compatible(bob,id,CategoryType::Expense).await,Err(CategoryError::NotFound));
    }
    assert_eq!(categories.compatible(alice,original.id,CategoryType::Income).await,Err(CategoryError::Incompatible));
    assert_eq!(categories.compatible(alice,original.id,CategoryType::Expense).await,Ok(original.clone()));
    let inactive=categories.set_active(alice,original.id,false).await.unwrap();
    assert_eq!(categories.set_active(alice,original.id,false).await.unwrap(),inactive);
    assert_eq!(categories.compatible(alice,original.id,CategoryType::Expense).await,Err(CategoryError::Inactive));
    let replacement=categories.create(alice,"Custom",CategoryType::Expense).await.unwrap();
    assert_eq!(categories.set_active(alice,original.id,true).await,Err(CategoryError::DuplicateName));
    assert_eq!(categories.update(alice,replacement.id,Some("Food"),None).await,Err(CategoryError::DuplicateName));
    let current=categories.list(alice,CategoryFilter::default()).await.unwrap();
    assert_eq!(current.iter().find(|c|c.id==replacement.id).unwrap(),&replacement);
    categories.set_active(alice,replacement.id,false).await.unwrap();
    categories.update(alice,original.id,Some("Custom"),None).await.unwrap();
    let (a,b)=tokio::join!(categories.set_active(alice,original.id,true),
        categories.set_active(alice,replacement.id,true));
    let active=winner(a,b);
    assert_eq!(categories.set_active(alice,active.id,true).await.unwrap(),active);
    let left=categories.create(alice,"Left",CategoryType::Expense).await.unwrap();
    let right=categories.create(alice,"Right",CategoryType::Expense).await.unwrap();
    let (a,b)=tokio::join!(categories.update(alice,left.id,Some("Race"),None),categories.update(alice,right.id,Some(" race "),None));
    winner(a,b);
    let editable=categories.create(alice,"Editable",CategoryType::Expense).await.unwrap();
    let changed=categories.update(alice,editable.id,None,Some(CategoryType::Income)).await.unwrap();
    assert_eq!(changed.name,"Editable"); assert_eq!(changed.kind,CategoryType::Income);
    assert_eq!(categories.compatible(alice,editable.id,CategoryType::Expense).await,Err(CategoryError::Incompatible));
    categories.create(alice,"Taken",CategoryType::Expense).await.unwrap();
    assert_eq!(categories.update(alice,editable.id,Some("Taken"),Some(CategoryType::Expense)).await,
        Err(CategoryError::DuplicateName));
    let unchanged=categories.compatible(alice,editable.id,CategoryType::Income).await.unwrap();
    assert_eq!(unchanged,changed);
    assert_eq!(categories.update(alice,editable.id,None,None).await,Err(CategoryError::InvalidUpdate));
    categories.set_active(alice,editable.id,false).await.unwrap();
    let inactive_edit=categories.update(alice,editable.id,Some("Taken"),Some(CategoryType::Expense)).await.unwrap();
    assert!(!inactive_edit.active); assert_eq!(inactive_edit.kind,CategoryType::Expense);
    assert_eq!(categories.set_active(alice,editable.id,true).await,Err(CategoryError::DuplicateName));
    let target=categories.create(alice,"TypeRace",CategoryType::Income).await.unwrap();
    let contender=categories.create(alice,"TypeRace",CategoryType::Expense).await.unwrap();
    let (a,b)=tokio::join!(categories.update(alice,target.id,None,Some(CategoryType::Expense)),
        categories.update(alice,contender.id,None,Some(CategoryType::Expense)));
    // Already-expense row succeeds; converting the income row conflicts atomically.
    assert_eq!(a,Err(CategoryError::DuplicateName)); assert_eq!(b.unwrap(),contender);
    for kind in [CategoryType::Income,CategoryType::Expense] {
        for active in [true,false] {
            let rows=categories.list(alice,CategoryFilter { kind:Some(kind),active:Some(active) }).await.unwrap();
            assert!(rows.iter().all(|c|c.kind==kind && c.active==active && (c.is_system || c.user_id==Some(alice))));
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
    ] { assert!(sqlx::query(query).execute(&pool).await.is_err()); }
}
```

SQLx isolates the test database, permitting fixed fixture identities. `tokio::join!` creates races and `winner` accepts either scheduling outcome while requiring exactly one success. Direct SQL verifies constraints independently of application validation. Owner IDs use provisioned users; incomplete profiles are permitted at the application port because the profile gate belongs to HTTP. The row-preservation assertion proves lifecycle semantics, not future transaction foreign keys.

### 4.3 Routed HTTP tests

Append this test module to `crates/spendsense-http/src/category.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use axum::{body::Body,http::Request,response::{IntoResponse,Response}};
    use http_body_util::BodyExt;
    use spendsense_app::{DatabaseHealth,HealthError,Readiness,
        category::{CategoryStore,CategoryChange},identity::{Identity,User}};
    use tower::ServiceExt;
    struct Ready;
    #[async_trait]
    impl DatabaseHealth for Ready {
        async fn check(&self)->Result<(),HealthError> { Ok(()) }
    }
    struct Store;
    fn row(name:&str,active:bool)->Category {
        Category { id:7,user_id:Some(42),name:name.into(),kind:CategoryType::Expense,active,is_system:false }
    }
    fn failure(id:i64)->Result<(),CategoryError> {
        match id { 1=>Err(CategoryError::NotFound),2=>Err(CategoryError::SystemImmutable),
            3=>Err(CategoryError::DuplicateName),4=>Err(CategoryError::Storage),_=>Ok(()) }
    }
    #[async_trait]
    impl CategoryStore for Store {
        async fn list(&self,owner:i64,f:CategoryFilter)->Result<Vec<Category>,CategoryError> {
            assert_eq!(owner,42);
            if f.kind==Some(CategoryType::Income) { return Ok(vec![]); }
            Ok(vec![row("Food",f.active.unwrap_or(true))])
        }
        async fn visible(&self,_:i64,_:i64)->Result<Option<Category>,CategoryError> { unreachable!() }
        async fn create(&self,owner:i64,name:&str,kind:CategoryType)->Result<Category,CategoryError> {
            assert_eq!(owner,42); assert_eq!(kind,CategoryType::Expense);
            Ok(row(name,true))
        }
        async fn change(&self,owner:i64,id:i64,c:CategoryChange)->Result<Category,CategoryError> {
            assert_eq!(owner,42); failure(id)?;
            Ok(match c {
                CategoryChange::Update { name,kind } => {
                    let mut category=row(name.as_deref().unwrap_or("Food"),true);
                    category.kind=kind.unwrap_or(category.kind);
                    category
                },
                CategoryChange::SetActive(a)=>row("Food",a)
            })
        }
    }
    fn app()->Router {
        let state=Arc::new(AppState { readiness:Arc::new(Readiness::new(Arc::new(Ready))),
            profiles:None,oidc:None,categories:Some(Arc::new(Categories::new(Arc::new(Store)))) });
        // This fixture exercises routing/extraction, not JWT verification.
        let profile=AuthenticatedProfile { identity:Identity { issuer:"https://test.example/".into(),subject:"alice".into() },
            user:User { id:42,email:"alice@example.com".into(),username:Some("alice".into()),
                first_name:Some("Alice".into()),last_name:Some("Smith".into()) } };
        crate::build_router(state,routes().layer(Extension(profile)))
    }
    async fn request(method:&str,uri:&str,body:&str)->(StatusCode,serde_json::Value) {
        let response=app().oneshot(Request::builder().method(method).uri(uri)
            .header("content-type","application/json").body(Body::from(body.to_owned())).unwrap()).await.unwrap();
        let status=response.status();
        let id=response.headers().get("x-request-id").unwrap().to_str().unwrap().to_owned();
        let json:serde_json::Value=serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes()).unwrap();
        if !status.is_success() { assert_eq!(json["error"]["request_id"],id); }
        (status,json)
    }
    #[tokio::test]
    async fn routes_normalize_create_update_and_transition() {
        let (status,json)=request("POST","/v1/categories",r#"{"name":" Food ","type":"expense"}"#).await;
        assert_eq!(status,StatusCode::CREATED);
        assert_eq!(json["data"],serde_json::json!({"id":7,"name":"Food","type":"expense","status":"active","is_system":false}));
        let (status,json)=request("PATCH","/v1/categories/7",r#"{"name":" Groceries "}"#).await;
        assert_eq!(status,StatusCode::OK); assert_eq!(json["data"]["name"],"Groceries");
        assert_eq!(json["data"]["type"],"expense");
        let (status,json)=request("PATCH","/v1/categories/7",r#"{"type":"income"}"#).await;
        assert_eq!(status,StatusCode::OK); assert_eq!(json["data"]["type"],"income");
        assert_eq!(json["data"]["name"],"Food");
        let (status,json)=request("PATCH","/v1/categories/7",r#"{"name":" Salary ","type":"income"}"#).await;
        assert_eq!(status,StatusCode::OK); assert_eq!(json["data"]["name"],"Salary");
        assert_eq!(json["data"]["type"],"income");
        for (suffix,expected) in [("deactivate","inactive"),("reactivate","active")] {
            let (status,json)=request("POST",&format!("/v1/categories/7/{suffix}"),"").await;
            assert_eq!(status,StatusCode::OK); assert_eq!(json["data"]["status"],expected);
        }
        let (status,json)=request("GET","/v1/categories?type=expense&status=inactive","").await;
        assert_eq!(status,StatusCode::OK); assert_eq!(json["data"][0]["status"],"inactive");
        let (_,json)=request("GET","/v1/categories?type=income","").await;
        assert_eq!(json["data"],serde_json::json!([]));
    }
    #[tokio::test]
    async fn rejects_bad_input_and_maps_errors() {
        for (method,uri,body,code) in [
            ("POST","/v1/categories","{","invalid_json"),
            ("POST","/v1/categories",r#"{"name":"Food","type":"expense","user_id":2}"#,"invalid_json"),
            ("POST","/v1/categories",r#"{"name":"Food","type":"expense","is_system":true}"#,"invalid_json"),
            ("POST","/v1/categories",r#"{"name":"Food","type":"expense","status":"inactive"}"#,"invalid_json"),
            ("PATCH","/v1/categories/7",r#"{"name":"Food","user_id":2}"#,"invalid_json"),
            ("PATCH","/v1/categories/7",r#"{"type":"transfer"}"#,"validation_error"),
            ("PATCH","/v1/categories/7",r#"{}"#,"validation_error"),
            ("PATCH","/v1/categories/7",r#"{"name":null,"type":null}"#,"validation_error"),
            ("POST","/v1/categories",r#"{"name":" ","type":"expense"}"#,"validation_error"),
            ("POST","/v1/categories",r#"{"name":"Food","type":"transfer"}"#,"validation_error"),
            ("GET","/v1/categories?type=transfer","","validation_error"),
            ("GET","/v1/categories?status=closed","","validation_error"),
            ("GET","/v1/categories?other=1","","validation_error"),
            ("GET","/v1/categories?type=income&type=expense","","validation_error"),
            ("POST","/v1/categories/0/deactivate","","validation_error"),
            ("POST","/v1/categories/-1/deactivate","","validation_error"),
            ("POST","/v1/categories/abc/deactivate","","validation_error"),
            ("POST","/v1/categories/9223372036854775808/deactivate","","validation_error"),
        ] {
            let (status,json)=request(method,uri,body).await;
            assert_eq!(status,StatusCode::BAD_REQUEST); assert_eq!(json["error"]["code"],code);
        }
        for (id,status,code) in [(1,StatusCode::NOT_FOUND,"not_found"),
            (2,StatusCode::FORBIDDEN,"system_category_immutable"),
            (3,StatusCode::CONFLICT,"category_name_taken"),(4,StatusCode::INTERNAL_SERVER_ERROR,"internal_error")] {
            let (actual,json)=request("POST",&format!("/v1/categories/{id}/reactivate"),"").await;
            assert_eq!(actual,status); assert_eq!(json["error"]["code"],code);
            assert!(!json.to_string().contains("sqlx"));
        }
        for name in ["é".repeat(101),"Food\nDrink".into()] {
            let body=serde_json::json!({"name":name,"type":"expense"}).to_string();
            assert_eq!(request("POST","/v1/categories",&body).await.0,StatusCode::BAD_REQUEST);
        }
    }
    #[tokio::test]
    async fn compatibility_error_mapping_keeps_envelope() {
        for (error,code) in [(CategoryError::Inactive,"category_inactive"),
            (CategoryError::Incompatible,"category_type_mismatch")] {
            let response:Response=map_error(error,RequestId("test-id".into())).into_response();
            assert_eq!(response.status(),StatusCode::BAD_REQUEST);
            let json:serde_json::Value=serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes()).unwrap();
            assert_eq!(json["error"]["code"],code); assert_eq!(json["error"]["request_id"],"test-id");
        }
    }
}
```

This fake asserts the trusted owner reaches persistence, exercises actual extractors/routes/envelopes, and injects error variants without exposing database details. Real ownership/uniqueness/idempotence are proven by the PostgreSQL test. A complete-profile fixture bypasses JWT deliberately; auth verification remains in existing tests plus 4.4. No new dev-dependency is needed.

### 4.4 Auth regressions

In `crates/spendsense-http/src/lib.rs`, extend `profile_routes_require_bearer_access_token` before its final consumption of `app`:

```rust
for (method,uri) in [("GET","/v1/categories"),("POST","/v1/categories"),
    ("PATCH","/v1/categories/1"),("POST","/v1/categories/1/deactivate"),
    ("POST","/v1/categories/1/reactivate")] {
    for token in [None,Some("Bearer not-a-jwt")] {
        let mut builder=Request::builder().method(method).uri(uri);
        if let Some(token)=token { builder=builder.header("authorization",token); }
        let response=app.clone().oneshot(builder.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(response.status(),StatusCode::UNAUTHORIZED);
        assert_eq!(json(response).await["error"]["code"],"unauthorized");
    }
}
```

In `crates/spendsense-http/src/auth.rs`, add to the existing test that constructs `pending` and `complete` and calls `profile_required`:

```rust
for path in ["/v1/categories","/v1/categories/1","/v1/categories/1/deactivate","/v1/categories/1/reactivate"] {
    assert!(profile_required(&pending,path));
    assert!(!profile_required(&complete,path));
}
```

The route test uses the real authentication middleware and a panic-on-use store, proving unauthenticated requests stop before persistence. The pending-profile predicate test extends existing gate evidence; inspect router placement to confirm every category endpoint receives that same middleware. This is not a live Auth0 tenant test.

### Checklist and commands

- [x] Add 4.1 application tests, 4.2 PostgreSQL test, 4.3 routed tests and 4.4 auth regressions.
- [x] Verify exact seed content, visibility, filters, normalization, successful responses and all failure cases above.
- [x] Verify competing create/name/type-update/reactivation writes respect resulting active uniqueness.
- [x] Verify name-only, type-only and combined updates, inactive edits, empty/invalid patches, resolver behavior after type change and atomic rollback on conflicts.
- [x] Verify retained category rows and fixed owner/origin and unchanged type after status-only lifecycle changes.
- [x] Run `cargo test -p spendsense-app --locked` and `cargo test -p spendsense-http --locked`.
- [x] With test-capable `DATABASE_URL`, run `cargo test -p spendsense-postgres --test categories --locked`.
- [x] Run `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings`.
- [x] Run `make test` or the equivalent database-backed `cargo test --workspace --locked`.
- [x] Record actual results and environmental limitations; no check is complete merely because its test code was drafted.

## Stage 5 — Knowledge refresh

Depends on implemented and verified stages 1–4. Outcome: facts reachable from the knowledge index, with honest milestone boundaries.

### Code map and per-file previews

Paths below are relative to `.agents/knowledge/`; each preview is the proposed page heading/content and links to its numbered step.

| File | Preview | Proposal |
| --- | --- | --- |
| `domains/categories/rules.md` | `# Category rules` — visibility, names, editable type, lifecycle, resolver and BE-09 boundary. | [5.1](#51-create-seven-topic-pages) |
| `data/tables/category.md` | `# Category storage` — three tables, constraints, indexes and exact seeds. | [5.1](#51-create-seven-topic-pages) |
| `api/endpoints/get__v1__categories.md` | `# GET /v1/categories` — filters, default inactive inclusion, order. | [5.1](#51-create-seven-topic-pages) |
| `api/endpoints/post__v1__categories.md` | `# POST /v1/categories` — personal creation and 201. | [5.1](#51-create-seven-topic-pages) |
| `api/endpoints/patch__v1__categories__param-categoryid.md` | `# PATCH /v1/categories/{categoryId}` — name/type updates, 200 and conflict behavior. | [5.1](#51-create-seven-topic-pages) |
| `api/endpoints/post__v1__categories__param-categoryid__deactivate.md` | `# POST /v1/categories/{categoryId}/deactivate` — idempotent retained-row transition. | [5.1](#51-create-seven-topic-pages) |
| `api/endpoints/post__v1__categories__param-categoryid__reactivate.md` | `# POST /v1/categories/{categoryId}/reactivate` — idempotent transition subject to active uniqueness. | [5.1](#51-create-seven-topic-pages) |
| `architecture/components/backend-workstream-status.md` | BE-06 row and explicit BE-09 limitations. | [5.2](#52-refresh-existing-pages-and-index) |
| `architecture/components/rust-workspace.md` | Category port/adapter/router, fifth migration. | [5.2](#52-refresh-existing-pages-and-index) |
| `INDEX.md` | Five API links, one Domains link, one Data link. | [5.2](#52-refresh-existing-pages-and-index) |

### 5.1 Create seven topic pages

Use actual verification date, not the planning date. For each named file, write its exact heading above, a `Last verified: YYYY-MM-DD` line, and the following proposed content, expanded with supporting links rather than unverified claims:

```markdown
<!-- domains/categories/rules.md -->
System categories are shared and immutable through public routes. Personal categories
are visible and writable only by their owner. Active names are unique per owner/type
using database lower(btrim(name)); inactive duplicates and cross-owner/type names are allowed.
Names are trimmed, 1–100 Unicode scalar values, without control characters. Personal types can be updated to income/expense; system categories remain immutable.
Before BE-09 ships, actual type changes on categories with historical references must be rejected
under a locking strategy shared with transaction writes. This future guard is not implemented here.
Deactivation preserves IDs and rows. Reactivation can conflict. Compatibility resolution
requires a visible active category with the explicit expected income/expense type.
BE-09 still owns transaction-write integration, foreign keys and transaction counts.

<!-- data/tables/category.md -->
category_type contains income/expense; category_status contains active/inactive.
category stores nullable user_id, name, type, status, is_system, timestamps and deleted_at.
category_owner_origin equates system origin with no owner. Two partial unique indexes
protect active personal and system names separately. No management path deletes rows.
List the eleven confirmed seeds from step 2.1 and explain SQLx migration rerun behavior.

<!-- get__v1__categories.md -->
GET returns data as an array of id/name/type/status/is_system objects. Authentication
and a complete profile are required. Optional type/status filters combine with caller
visibility; omitted status includes inactive rows. Order is type, lower(name), system
origin descending, id. Bad query values return validation_error. No transaction count.

<!-- post__v1__categories.md -->
POST accepts only name/type, creates an active personal row for the authenticated user,
and returns 201 with data as one category object. Unknown fields/malformed JSON return
invalid_json; bad name/type return validation_error; active-name conflicts return 409
category_name_taken. Client-selected owner or system origin is unavailable.

<!-- patch__v1__categories__param-categoryid.md -->
PATCH accepts name, type, or both and returns 200 with one category object.
At least one nonnull field is required; null is treated as omitted. Both fields update atomically;
inactive personal rows can also be updated. Invalid IDs/names/types or empty updates return validation_error;
unknown fields return invalid_json; visible system rows return 403 system_category_immutable;
missing/hidden rows return 404 not_found; duplicate active names return 409 category_name_taken.

<!-- post__v1__categories__param-categoryid__deactivate.md -->
POST requires no body and returns 200 with the category's inactive status. Repeating the
request is idempotent. IDs/owner/type/origin remain stable and no deleted marker is set.
Invalid ID returns 400; visible system mutation 403; hidden/missing resource 404.

<!-- post__v1__categories__param-categoryid__reactivate.md -->
POST requires no body and returns 200 with the category's active status. Repeating an
already-active transition is idempotent. Active-name conflicts return 409; failed
activation preserves prior state. Invalid ID returns 400; system mutation 403;
hidden/missing resource 404.
```

All endpoint pages also document existing 401 authentication and incomplete-profile errors, sanitized 500 storage failures, request-ID error envelopes, and ignored bodies for status transitions. Link each endpoint to the domain page. Link domain rules to application/store/tests; storage to migration/adapter/test; endpoints to HTTP module/router/routed tests. These are prospective text proposals; assert facts only after checking final code and tests.

### 5.2 Refresh existing pages and index

In `backend-workstream-status.md`, update the verification date and opening sentence to describe BE-01/02 plus category management, retaining the remaining ownership/reference-data/people gaps. Replace the BE-04-onward catchall row with:

```markdown
| BE-04 / BE-05 | Category type/status reference tables exist for BE-06. Other reference-data resources and people-management routes remain absent; linked self Person remains implemented. |
| BE-06 | Seeds, listing, personal creation/name-and-type updates/status transitions, ownership, active-name uniqueness and compatibility resolver implemented and tested. Transaction-write enforcement, historical transaction foreign-key evidence and transaction counts await BE-09. |
| BE-07 onward | Account and transaction milestones remain absent. |
```

Update the verification paragraph with actual test results and source links; revise the BE-03 row to mention category ownership is implemented while broader resource ownership remains pending.

In `rust-workspace.md`, update verification date and replace profile-only/no-finance statements and the four-migration schema paragraph with:

```markdown
The application category module defines CategoryStore and Categories. The PostgreSQL
category module implements this port; the HTTP category module owns its DTOs, handlers
and protected feature router. Startup shares the adapter across profiles, categories
and readiness. The schema has five migrations, including category, category_type and
category_status. Category routes use the same authentication and profile-completion gate.
```

Link each mentioned module/router/migration. No unrelated architecture changes are authorized.

Add under the appropriate sections of `knowledge/INDEX.md`:

```markdown
<!-- API -->
- [GET /v1/categories](api/endpoints/get__v1__categories.md) — List shared/personal categories with type/status filters.
- [POST /v1/categories](api/endpoints/post__v1__categories.md) — Create a caller-owned category.
- [PATCH /v1/categories/{categoryId}](api/endpoints/patch__v1__categories__param-categoryid.md) — Update the name or type of a personal category.
- [Deactivate category](api/endpoints/post__v1__categories__param-categoryid__deactivate.md) — Preserve a category while making it inactive.
- [Reactivate category](api/endpoints/post__v1__categories__param-categoryid__reactivate.md) — Restore availability subject to active-name uniqueness.
<!-- Domains -->
- [Category rules](domains/categories/rules.md) — Ownership, names, lifecycle and compatibility.
<!-- Data -->
- [Category storage](data/tables/category.md) — Tables, seeds and constraints.
```

### Checklist

- [x] Create all seven exact pages with actual verification dates and current source/test links.
- [x] Update backend coverage without overstating BE-03/04 or transaction enforcement.
- [x] Update workspace feature/schema description.
- [x] Add all seven index entries under matching sections.
- [x] Verify each fact against final code/tests, every relative link, and index reachability.

## Final review, rollout and implementation boundary

- [x] Verify personal creation covers the confirmed endpoint scope; do not add an operator workflow.
- [x] Preserve the explicit BE-09 dependency for transaction-write enforcement/counts/history evidence in the implementation and documentation.
- [x] Verify acceptance criteria 1–10 and record the stage test results.
- [x] Confirm no path/behavior outside the inventory changed and no check was marked complete while drafting.
- [x] Check knowledge accuracy, source links, verification dates and reachability.

Migration adds tables/indexes/seeds without modifying profile data. Binary rollback can leave the new unused tables intact. Once personal categories exist, do not drop category tables as routine rollback: use a reviewed forward migration to repair problems. Adding system seeds after deployment also requires a new migration, explicit inventory extension and verification. No transaction integration is implied by this plan.

Implement only the documented paths/behavior. Small behavior-preserving deviations within listed areas must be recorded below. Material changes, including a global collision rule, operator roles/routes, transaction storage, pagination or dependency additions, require replanning and the person's agreement before implementation.

## Implementation notes

Implementation was explicitly authorized after planning. All five stages are complete within the listed application/test areas. The only scope addition is a documented, documentation-only correction to the sign-in flow, as permitted by the implementation skill.

### Stage verification results — 2026-10-03

| Stage | Implementation and verification |
| --- | --- |
| 1 | Category model/port/use cases added. Initial application tests passed (4); after planned category validation tests, application tests passed (5). Domain/resolver branches also passed against real PostgreSQL in stage 4. |
| 2 | Fifth migration, eleven system seeds and owner-scoped adapter added. `cargo check -p spendsense-postgres --locked` passed. Real PostgreSQL migration/constraint/owner/lifecycle/race checks passed in stage 4. |
| 3 | Five protected routes, PATCH name/type DTO, standard errors and shared startup/state wiring added. Existing HTTP regressions passed (16); category routed/auth additions subsequently passed (19 total HTTP tests). |
| 4 | Targeted application/HTTP tests passed (5 + 19), targeted category database test passed, and `make test` passed 24 unit tests and two PostgreSQL integration tests. `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` passed. |
| 5 | Seven knowledge topic pages created; architecture/backend status/index refreshed. Obsolete sign-in route statements corrected. No broken knowledge links; all seven pages reachable from knowledge index. Final changed-path audit found no changes outside the inventory; `git diff --check` passed. |

Docker was initially stopped and ordinary sandbox startup/access failed. Approved execution started Docker Desktop and the repository PostgreSQL test container; all database tests then passed. No unresolved test-environment limitation remains. No live Auth0 tenant, deployment, or transaction-write integration was tested; those were outside the plan's verification scope.

### Deviations

| Date | Stage and step | Planned code | Actual code | Reason | Verification |
| --- | --- | --- | --- | --- | --- |
| 2026-10-03 | Stages 1–4, listed source/test steps | Compact code proposals | rustfmt-formatted equivalent Rust in exactly the named areas | Standard formatting without behavior changes | Targeted/full tests, fmt and warnings-denied Clippy passed. |
| 2026-10-03 | Stage 5 | Original inventory omitted sign-in flow correction | Updated `.agents/knowledge/flows/sign-in-and-profile.md` route-availability statements only; added path to inventory | Necessary documentation-only correction because five finance routes now exist; permitted by implementation skill | Router/auth source and tests inspected; knowledge links/reachability passed. |

### Integration notes

2026-10-03: merged the newer BE-04 reference-data milestone during user-requested integration. Combined category/reference-data state, startup, routes and test fixtures without changing either feature contract. Preserved both knowledge/plans index entries and backend ownership assessment. Combined verification passed: 28 unit tests, all three PostgreSQL integration tests, formatting and warnings-denied Clippy. The completed API-documentation change at main commit `ed02c67` was also merged; its public docs test now supplies the category service as well as reference data. Existing OpenAPI coverage remains four health/profile operations; categories and reference-data operations are not included in that specification. Integration changes preserve existing feature behavior and schemas.
