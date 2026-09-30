# Automatic account provisioning and linked Person creation

**Status:** In progress  
**Date:** 2026-09-29  
**Code state:** `integration-test` working tree. The Rust workspace, migrations, tests, README, and local test page are currently untracked. The PRD, ERD, and knowledge index have uncommitted changes. Preserve this working tree; do not reset or overwrite it.

## Goal and acceptance criteria

Every protected API request uses the existing JWT middleware to validate the token and resolve the configured issuer plus JWT `sub`, including requests after sign-in. An unknown valid identity creates one local `app_user` and one `user_identity` immediately, using a valid email from Auth0 UserInfo. The user then fills any missing username, first name, and last name through the existing `POST /v1/me/profile` completion endpoint. Completing those fields also creates exactly one linked self `Person`. Incomplete users can reach only their authenticated profile GET/POST; every other protected route requires all three fields. The API returns JSON errors and never redirects to completion. The frontend owns any navigation based on `needs_profile` or `profile_required`.

- An invalid, expired, wrong-issuer, or wrong-audience token creates no local row. An inactive identity returns 401 and creates nothing.
- The first valid request for an unknown identity with a valid UserInfo email creates one pending local user and identity mapping. Simultaneous requests for that identity return the same user. Later requests use the local record without a UserInfo call.
- Missing/invalid UserInfo email rejects creation. Email and username remain **individually** case-insensitive unique. The issuer and `sub` are unique **together**. A new subject whose email already belongs to another account receives an email conflict; email alone never links identities.
- GET `/v1/me/profile` always returns the persisted user, a `complete` or `needs_profile` state, and exactly the missing required field names. POST fills missing username, first name, and last name without changing an already stored value. A retry returns the same completed user.
- Every request to a complete-account route passes through the middleware, even for a user who signed in earlier. A complete user passes its completion gate; an incomplete user receives JSON 403 `profile_required` without a `Location` header or HTTP redirect. Public health endpoints remain public. Every future protected endpoint must be added to the guarded router group.
- Authenticated incomplete users can call `GET /v1/me/profile` to read their persisted state and `POST /v1/me/profile` to complete it. These are the only completion-gate exceptions; both still require a valid token and active identity. The backend never chooses a frontend destination.
- Profile completion creates one self `Person` with `user_id = app_user.id` and separate `first_name` and `last_name` copied from the required account fields. Retrying completion does not create another self `Person`. The existing ERD relationship `AppUser ||--o{ Person` remains the model for future account ownership.

## Decisions and facts

**Approved by the person:** Auth0 supplies email only; the user supplies username, first name, and last name. All four are required for a complete account, but only email is needed for the initial pending row. Reject initial provisioning if Auth0 has no valid email. Keep email and username individually unique; keep issuer/sub unique as a pair.

**Approved by the person:** Profile completion creates a linked `Person` using the supplied first and last names. `Person` stores those as separate required columns; it has no `name` or `alias`. The current ERD already links `AppUser ||--o{ Person` and gives `Person.user_id` a foreign key. PostgreSQL has no `person` table yet, so this plan includes its migration.

**Approved by the person:** Keep `POST /v1/me/profile` as the completion endpoint. Apply the completion gate in middleware on every protected request, with authenticated profile GET/POST as the only exceptions. Return a JSON 403 for incomplete users at other protected routes; frontend navigation is outside the API.

**Implementation assumptions to review:** Names are trimmed, contain at least one non-whitespace character, contain no control characters, and are at most 100 Unicode scalar values. Existing username validation remains 3–30 ASCII letters, digits, underscores, or hyphens. Existing local users gain nullable first/last names in the forward migration and therefore become pending until those names are supplied; their username and email are preserved. `Person.is_self` identifies the authenticated user's own record. No `Person` is created merely because a user signed in. Account and transaction routes remain future work.

**Verified code:** [`Oidc::validate`](../../crates/spendsense-http/src/oidc.rs) already validates RS256 signature, issuer, audience, expiry, and nonempty `sub`. [`Oidc::user_info`](../../crates/spendsense-http/src/oidc.rs) checks that UserInfo `sub` matches the token. [`require_auth`](../../crates/spendsense-http/src/auth.rs) is already applied to the protected route group in [`router_with_auth`](../../crates/spendsense-http/src/lib.rs), but currently an unknown identity is not inserted. [`app_user` and `user_identity`](../../crates/spendsense-postgres/migrations/20260928000001_identity.sql) already have separate email/username uniqueness and paired issuer/sub uniqueness; only email and username are non-null. The [PostgreSQL adapter](../../crates/spendsense-postgres/src/lib.rs) uses an advisory transaction lock for same-identity creation. The [ERD](../../entity-relationship-diagram.mmd) already links `AppUser` to `Person` through `Person.user_id`, but the current migrations have no `person` table. The [knowledge flow](../knowledge/flows/sign-in-and-profile.md) and [GET](../knowledge/api/endpoints/get__v1__me__profile.md) and [POST](../knowledge/api/endpoints/post__v1__me__profile.md) endpoint pages describe the old delayed-creation behavior.

## Change inventory and implementation boundary

Only these paths and areas are permitted. The two existing migrations remain unchanged; new migrations are forward-only. No generated files are expected.

| Path | Action | Stage | Exact area and purpose |
| --- | --- | --- | --- |
| `crates/spendsense-postgres/migrations/20260929000000_pending_app_user.sql` | Create | 1 | Make username nullable; add nullable first/last names and checks. |
| `crates/spendsense-app/src/identity.rs` | Edit | 1 | `User`, `CompletionInput`, `CompleteFields`, `IdentityError`, `IdentityStore`, `UserProfiles`, field validation, unit tests. |
| `crates/spendsense-postgres/src/lib.rs` | Edit | 2 | Identity SELECT row shape, locked `provision` and `complete` transactions, unique-constraint mapping. |
| `crates/spendsense-postgres/tests/database.rs` | Edit | 2 | Pending/complete, concurrency, uniqueness, inactive identity, and linked-Person constraints. |
| `crates/spendsense-http/src/auth.rs` | Edit | 3 | `AuthenticatedProfile`, `require_auth`, `authenticate`, completion-gate response, error mapping and auth tests. |
| `crates/spendsense-http/src/profile.rs` | Edit | 3 | GET response, POST request/handler, handler tests. |
| `crates/spendsense-http/src/lib.rs` | Edit | 3 | Protected route group contract and route tests; health remains outside the guard. |
| `dev/profile-test.html` | Edit | 3 | Local profile display and missing-field form. |
| `crates/spendsense-postgres/migrations/20260929000001_person.sql` | Create | 1 | `person_status` reference values and user-linked `person` table with required first/last names and one self record per user. |
| `entity-relationship-diagram.mmd` | Edit | 4 | Add pending account fields; replace `Person.name`/`alias` with first/last names and `is_self`; retain `AppUser -> Person -> Account`. |
| `spendsense-product-requirements.md` | Edit | 4 | Profile, onboarding, and people fields in sections 3, 8.1, 8.3, 8.8, 8.9, BE-02/05, FE-02/03/05, and open decision 16.1; state frontend-only navigation. |
| `README.md` | Edit | 5 | Profile route contract and local sign-in/test instructions. |
| `.agents/knowledge/flows/sign-in-and-profile.md` | Edit | 5 | Verified sign-in, pending user, and completion flow. |
| `.agents/knowledge/api/endpoints/get__v1__me__profile.md` | Edit | 5 | GET persisted pending/complete response. |
| `.agents/knowledge/api/endpoints/post__v1__me__profile.md` | Edit | 5 | POST missing-fields request and errors. |

## Stage 1 — Represent pending and complete local users

**Outcome:** A user row can exist after Auth0 supplies email and before the user supplies the other required fields.

**Code map and preview**

| File and symbol | Step | Preview |
| --- | --- | --- |
| `20260929000000_pending_app_user.sql`, `app_user` | 1.1 | `ALTER TABLE app_user ALTER COLUMN username DROP NOT NULL;` |
| `20260929000001_person.sql`, `person_status`/`person` | 1.2 | `user_id BIGINT NOT NULL REFERENCES app_user(id)` and one self record per user. |
| `identity.rs`, `User`/`IdentityStore`/`UserProfiles` | 1.3–1.4 | `pub username: Option<String>` and `async fn provision(&self, identity: &Identity, email: &str)` |
| `identity.rs`, validation/tests | 1.4–1.5 | `merge_completion(&user, &input)?` and missing-field assertions |

### 1.1 New forward migration: `crates/spendsense-postgres/migrations/20260929000000_pending_app_user.sql`

```sql
ALTER TABLE app_user ALTER COLUMN username DROP NOT NULL;
ALTER TABLE app_user
    ADD COLUMN first_name VARCHAR(100),
    ADD COLUMN last_name VARCHAR(100),
    ADD CONSTRAINT app_user_first_name_nonblank
        CHECK (first_name IS NULL OR length(btrim(first_name)) > 0),
    ADD CONSTRAINT app_user_last_name_nonblank
        CHECK (last_name IS NULL OR length(btrim(last_name)) > 0);
```

PostgreSQL allows multiple nulls in the existing individual unique username index, so pending rows can coexist. Existing email and username indexes and the issuer/sub constraint remain intact. Existing users keep their data; null names mean they need completion. The migration never rewrites the applied identity migration.

### 1.2 New linked-person migration: `crates/spendsense-postgres/migrations/20260929000001_person.sql`

```sql
CREATE TABLE person_status (
    code VARCHAR(8) PRIMARY KEY
);
INSERT INTO person_status (code) VALUES ('active'), ('inactive');

CREATE TABLE person (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES app_user(id),
    first_name VARCHAR(100) NOT NULL CHECK (length(btrim(first_name)) > 0),
    last_name VARCHAR(100) NOT NULL CHECK (length(btrim(last_name)) > 0),
    is_self BOOLEAN NOT NULL DEFAULT false,
    status VARCHAR(8) NOT NULL DEFAULT 'active' REFERENCES person_status(code),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at TIMESTAMPTZ
);
CREATE INDEX person_user_id_idx ON person(user_id);
CREATE UNIQUE INDEX person_one_self_per_user
    ON person(user_id) WHERE is_self AND deleted_at IS NULL;
```

`user_id` is the ERD's user-to-person link. `is_self` identifies the Person created from the authenticated user's names and the partial unique index makes that creation idempotent. Other managed people can still be added later. `first_name` and `last_name` use the same 100-character limits as the account fields; `name` and `alias` are absent. `person_status` implements the ERD's status foreign key. It does not add Account or Transaction tables.

### 1.3 Domain data and store contract: `crates/spendsense-app/src/identity.rs`

Replace the current `User` and `ProfileInput` and change the store trait:

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct User {
    pub id: i64,
    pub email: String,
    pub username: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
}

impl User {
    pub fn missing_fields(&self) -> Vec<&'static str> {
        let mut missing = Vec::new();
        if self.username.is_none() { missing.push("username"); }
        if self.first_name.is_none() { missing.push("first_name"); }
        if self.last_name.is_none() { missing.push("last_name"); }
        missing
    }
    pub fn is_complete(&self) -> bool { self.missing_fields().is_empty() }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompletionInput {
    pub username: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompleteFields {
    pub username: String,
    pub first_name: String,
    pub last_name: String,
}

#[async_trait]
pub trait IdentityStore: Send + Sync {
    async fn lookup(&self, identity: &Identity) -> Result<IdentityLookup, IdentityError>;
    async fn provision(&self, identity: &Identity, email: &str) -> Result<User, IdentityError>;
    async fn complete(
        &self, identity: &Identity, fields: &CompleteFields
    ) -> Result<User, IdentityError>;
}
```

`Identity` and `IdentityLookup` remain as they are. `Option<String>` represents a field absent from a pending row; `missing_fields` is the single source for the API state and gate. The store methods use borrowed inputs to avoid transferring ownership of the identity or fields to the adapter. `Result` separates expected validation/conflict failures from a returned user.

### 1.4 Domain validation and orchestration: `crates/spendsense-app/src/identity.rs`

Replace `UserProfiles::complete` and `validate_profile`; retain `valid_email` and `valid_username`. Add `MissingField` and `InvalidField` to `IdentityError`:

```rust
pub enum IdentityError {
    Storage, Inactive, EmailTaken, UsernameTaken, InvalidEmail,
    InvalidUsername, UsernameIsEmail,
    MissingField(&'static str), InvalidField(&'static str),
}

impl UserProfiles {
    pub async fn provision(
        &self, identity: &Identity, email: &str
    ) -> Result<User, IdentityError> {
        if !valid_email(email) { return Err(IdentityError::InvalidEmail); }
        self.store.provision(identity, email).await
    }

    pub async fn complete(
        &self, identity: &Identity, input: CompletionInput
    ) -> Result<User, IdentityError> {
        let user = match self.store.lookup(identity).await? {
            IdentityLookup::Active(user) => user,
            IdentityLookup::Inactive => return Err(IdentityError::Inactive),
            IdentityLookup::Unknown => return Err(IdentityError::Storage),
        };
        let fields = merge_completion(&user, &input)?;
        self.store.complete(identity, &fields).await
    }
}

fn merge_completion(
    user: &User, input: &CompletionInput
) -> Result<CompleteFields, IdentityError> {
    let username = user.username.as_ref().or(input.username.as_ref())
        .ok_or(IdentityError::MissingField("username"))?.clone();
    if !valid_username(&username) { return Err(IdentityError::InvalidUsername); }
    if username.eq_ignore_ascii_case(&user.email) {
        return Err(IdentityError::UsernameIsEmail);
    }
    let name = |stored: &Option<String>, supplied: &Option<String>, field| {
        let value = stored.as_ref().or(supplied.as_ref())
            .ok_or(IdentityError::MissingField(field))?.trim().to_owned();
        if value.is_empty() || value.chars().count() > 100
            || value.chars().any(char::is_control) {
            return Err(IdentityError::InvalidField(field));
        }
        Ok(value)
    };
    Ok(CompleteFields {
        username,
        first_name: name(&user.first_name, &input.first_name, "first_name")?,
        last_name: name(&user.last_name, &input.last_name, "last_name")?,
    })
}
```

Stored values win when the client submits a field that is already filled; completion cannot edit them. A missing field is an error only if neither storage nor request supplies it. Names are trimmed before saving. Even a complete user reaches the store completion method so it can ensure the linked self Person exists; this repairs a missing Person safely on retry. The database adapter rechecks state under its lock, so a concurrent completion cannot overwrite the winner.

### 1.5 Domain tests: `crates/spendsense-app/src/identity.rs`

Replace the `ProfileInput` validation test with focused cases:

```rust
#[test]
fn pending_user_reports_exact_missing_fields() {
    let user = User {
        id: 1, email: "a@example.com".into(),
        username: Some("alice".into()), first_name: None, last_name: None,
    };
    assert_eq!(user.missing_fields(), vec!["first_name", "last_name"]);
    assert!(!user.is_complete());
    let values = merge_completion(&user, &CompletionInput {
        username: Some("ignored".into()),
        first_name: Some(" Alice ".into()),
        last_name: Some(" Smith ".into()),
    }).unwrap();
    assert_eq!(values.username, "alice");
    assert_eq!(values.first_name, "Alice");
    assert_eq!(values.last_name, "Smith");
}
```

Also assert `MissingField("last_name")` for absent input, `InvalidField("first_name")` for blank/control/overlong input, invalid username, username equal to email, and valid/invalid Auth0 email. These cases exercise the actual merge rules rather than mirroring the struct layout.

**Stage 1 verification**

- [x] Migration applies to a database with existing `app_user` rows without changing their email or username.
- [x] The new `person` table enforces its user foreign key and at most one active self Person per user.
- [x] Pending rows can have null username and names; email and username indexes remain individually unique.
- [x] `User::missing_fields` and `merge_completion` tests pass for partial legacy rows, valid names, missing fields, and invalid fields.
- [x] `cargo fmt --all -- --check` passes for the domain changes.

## Stage 2 — Provision and complete atomically in PostgreSQL

**Outcome:** First-request provisioning and profile completion are idempotent under concurrent requests. Completion creates the linked self Person in the same transaction.

**Code map and preview**

| File and symbol | Step | Preview |
| --- | --- | --- |
| `crates/spendsense-postgres/src/lib.rs`, `IdentityStore::lookup` | 2.1 | SELECT includes nullable username/first/last. |
| `crates/spendsense-postgres/src/lib.rs`, `provision`/`complete` | 2.2 | Locked `INSERT INTO app_user (email)`, `COALESCE` update, and self Person insert. |
| `crates/spendsense-postgres/tests/database.rs` | 2.3 | Concurrent provision/completion, linked Person, and uniqueness assertions. |

### 2.1 Expand identity SELECTs: `crates/spendsense-postgres/src/lib.rs`

Replace both current four-column identity queries with the same six-column shape and convert it to `User`:

```rust
type IdentityRow = (bool, i64, String, Option<String>, Option<String>, Option<String>);

async fn find_identity<'e, E>(
    executor: E, identity: &Identity
) -> Result<Option<IdentityRow>, IdentityError>
where E: sqlx::Executor<'e, Database = sqlx::Postgres> {
    sqlx::query_as(
        "SELECT i.is_active, u.id, u.email, u.username, u.first_name, u.last_name
         FROM user_identity i JOIN app_user u ON u.id = i.user_id
         WHERE i.issuer = $1 AND i.subject = $2"
    ).bind(&identity.issuer).bind(&identity.subject)
     .fetch_optional(executor).await.map_err(|_| IdentityError::Storage)
}

fn as_user(row: IdentityRow) -> User {
    User { id: row.1, email: row.2, username: row.3,
           first_name: row.4, last_name: row.5 }
}
```

`lookup` returns `Unknown` for no row, `Inactive` when `is_active` is false, and `Active(as_user(row))` otherwise. The tuple types match nullable SQL columns. The helper keeps all three reads consistent.

### 2.2 Locked writes: `crates/spendsense-postgres/src/lib.rs`

Replace the current `create` implementation with `provision` and `complete`. Keep the existing advisory-lock expression, transaction, and `map_identity_insert_error`:

```rust
async fn provision(&self, identity: &Identity, email: &str)
    -> Result<User, IdentityError> {
    let mut tx = self.pool.begin().await.map_err(|_| IdentityError::Storage)?;
    lock_identity(&mut tx, identity).await?;
    if let Some(row) = find_identity(&mut *tx, identity).await? {
        return if row.0 { Ok(as_user(row)) } else { Err(IdentityError::Inactive) };
    }
    let user: (i64, String, Option<String>, Option<String>, Option<String>) =
        sqlx::query_as(
            "INSERT INTO app_user (email) VALUES ($1)
             RETURNING id, email, username, first_name, last_name"
        ).bind(email).fetch_one(&mut *tx).await.map_err(map_identity_insert_error)?;
    sqlx::query(
        "INSERT INTO user_identity (user_id, issuer, subject) VALUES ($1, $2, $3)"
    ).bind(user.0).bind(&identity.issuer).bind(&identity.subject)
     .execute(&mut *tx).await.map_err(|_| IdentityError::Storage)?;
    tx.commit().await.map_err(|_| IdentityError::Storage)?;
    Ok(User { id: user.0, email: user.1, username: user.2,
              first_name: user.3, last_name: user.4 })
}

async fn complete(&self, identity: &Identity, fields: &CompleteFields)
    -> Result<User, IdentityError> {
    let mut tx = self.pool.begin().await.map_err(|_| IdentityError::Storage)?;
    lock_identity(&mut tx, identity).await?;
    let row = find_identity(&mut *tx, identity).await?
        .ok_or(IdentityError::Storage)?;
    if !row.0 { return Err(IdentityError::Inactive); }
    let existing = as_user(row);
    if existing.is_complete() {
        ensure_self_person(&mut tx, &existing).await?;
        tx.commit().await.map_err(|_| IdentityError::Storage)?;
        return Ok(existing);
    }
    let updated: (i64, String, Option<String>, Option<String>, Option<String>) =
        sqlx::query_as(
            "UPDATE app_user SET username = COALESCE(username, $1),
             first_name = COALESCE(first_name, $2),
             last_name = COALESCE(last_name, $3), updated_at = now()
             WHERE id = $4 RETURNING id, email, username, first_name, last_name"
        ).bind(&fields.username).bind(&fields.first_name).bind(&fields.last_name)
         .bind(existing.id).fetch_one(&mut *tx).await.map_err(map_identity_insert_error)?;
    let completed = User {
        id: updated.0, email: updated.1, username: updated.2,
        first_name: updated.3, last_name: updated.4
    };
    ensure_self_person(&mut tx, &completed).await?;
    tx.commit().await.map_err(|_| IdentityError::Storage)?;
    Ok(completed)
}
```

Add this helper in the same file. It runs inside the completion transaction; if the user update or Person insert fails, neither persists:

```rust
async fn ensure_self_person(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user: &User,
) -> Result<(), IdentityError> {
    let first_name = user.first_name.as_deref().ok_or(IdentityError::Storage)?;
    let last_name = user.last_name.as_deref().ok_or(IdentityError::Storage)?;
    sqlx::query(
        "INSERT INTO person (user_id, first_name, last_name, is_self)
         VALUES ($1, $2, $3, true)
         ON CONFLICT (user_id) WHERE is_self AND deleted_at IS NULL DO NOTHING"
    )
    .bind(user.id).bind(first_name).bind(last_name)
    .execute(&mut **tx).await
    .map_err(|_| IdentityError::Storage)?;
    Ok(())
}
```

The extracted lock helper is the current query with the same key:

```rust
async fn lock_identity(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, identity: &Identity
) -> Result<(), IdentityError> {
    sqlx::query(
        "SELECT pg_advisory_xact_lock(
            hashtextextended(length($1)::text || ':' || $1 || $2, 0))"
    ).bind(&identity.issuer).bind(&identity.subject)
     .execute(&mut **tx).await.map_err(|_| IdentityError::Storage)?;
    Ok(())
}
```

PostgreSQL's transaction holds the lock until commit/rollback. The re-read handles retries and races. `COALESCE` fills only null columns and preserves existing values. `ensure_self_person` creates one linked Person even on a retry by a previously completed user. Keep the existing mapping from `app_user_email_unique` and `app_user_username_unique` to their distinct errors; no combined uniqueness rule is introduced. A second identity with the same email fails and rolls back its identity insert.

### 2.3 Database tests: `crates/spendsense-postgres/tests/database.rs`

Replace `ProfileInput`/`create` test calls with `provision` and `complete`, retaining the disposable-database setup. Add these assertions to the existing integration test:

```rust
let email = format!("user-{nonce}@example.com");
let username = format!("u{:x}", nonce % (1_u128 << 96));
let other = Identity {
    issuer: identity.issuer.clone(),
    subject: format!("other-{nonce}"),
};
let (a, b) = tokio::join!(
    database.provision(&identity, &email),
    database.provision(&identity, &email)
);
let pending = a.unwrap();
assert_eq!(pending, b.unwrap());
assert_eq!(pending.missing_fields(),
           vec!["username", "first_name", "last_name"]);
assert_eq!(database.lookup(&identity).await.unwrap(),
           IdentityLookup::Active(pending.clone()));

let fields = CompleteFields {
    username: username.clone(), first_name: "Alice".into(), last_name: "Smith".into()
};
let (a, b) = tokio::join!(
    database.complete(&identity, &fields),
    database.complete(&identity, &fields)
);
assert_eq!(a.unwrap(), b.unwrap());
let self_people: i64 = sqlx::query_scalar(
    "SELECT count(*) FROM person WHERE user_id = $1 AND is_self AND deleted_at IS NULL"
).bind(pending.id).fetch_one(&pool).await.unwrap();
assert_eq!(self_people, 1);
let self_names: (String, String) = sqlx::query_as(
    "SELECT first_name, last_name FROM person
     WHERE user_id = $1 AND is_self AND deleted_at IS NULL"
).bind(pending.id).fetch_one(&pool).await.unwrap();
assert_eq!(self_names, ("Alice".into(), "Smith".into()));
assert_eq!(
    database.provision(&other, &email).await,
    Err(IdentityError::EmailTaken)
);
assert_eq!(database.lookup(&other).await.unwrap(), IdentityLookup::Unknown);
```

Also construct a second identity with a different email and the same username and assert `UsernameTaken` on completion; its transaction must leave no self Person. Provision the original identity with a changed email and assert its original `User` is returned. Set `user_identity.is_active = false` and assert lookup/provision/complete never reactivates. Insert a pre-migration-style row with a username but null names and assert completion retains its username and creates its self Person with separate first and last names. Repeat completion and assert the same single Person remains. Direct SQL inserts with blank first or last names must fail. These are observable SQL constraints and race behavior.

**Stage 2 verification**

- [x] The database test creates one user/identity for simultaneous first requests and one completed result for simultaneous POSTs.
- [x] Completion atomically creates exactly one self Person linked by `person.user_id` with the two names stored separately, including retry and legacy-row cases.
- [x] Duplicate email and username errors map separately and leave no partial second identity.
- [x] Inactive identities never regain access; existing username survives partial completion.
- [x] `cargo test -p spendsense-postgres --test database --locked` passes against the test PostgreSQL database.

## Stage 3 — Guard routes and expose the completion flow

**Outcome:** Every protected request validates and resolves the identity, then blocks incomplete users before any complete-account handler runs. Authenticated profile GET and POST remain available for reading and completing the account. The API returns JSON and never redirects.

**Code map and preview**

| File and symbol | Step | Preview |
| --- | --- | --- |
| `crates/spendsense-http/src/auth.rs`, `AuthenticatedProfile`/`authenticate`/`require_auth`/`incomplete_profile_response` | 3.1 | `if profile_required(...) { return incomplete_profile_response(request_id); }` on every guarded request |
| `crates/spendsense-http/src/profile.rs`, GET/POST DTOs and handlers | 3.2 | `missing_fields: user.missing_fields()`; POST remains the completion endpoint |
| `crates/spendsense-http/src/lib.rs`, guarded router/tests | 3.3 | `.route_layer(... auth::require_auth)` retained on the protected route group; health stays outside |
| `dev/profile-test.html`, form/render/submit | 3.4 | First/last inputs and POST of only missing fields. |

### 3.1 Middleware and errors: `crates/spendsense-http/src/auth.rs`

Replace the `New`/`Existing` enum with a wrapper for a persisted user. Change the unknown branch and gate:

```rust
#[derive(Clone)]
pub(crate) struct AuthenticatedProfile {
    pub identity: Identity,
    pub user: User,
}

// In authenticate, after token validation and issuer/sub lookup:
let user = match profiles.lookup(&identity).await
    .map_err(|error| map_identity_error(error, request_id.clone()))? {
    IdentityLookup::Active(user) => user,
    IdentityLookup::Inactive => return Err(unauthorized(request_id.clone())),
    IdentityLookup::Unknown => {
        let provider = oidc.user_info(token, &identity.subject).await
            .map_err(|error| map_oidc_error(error, request_id.clone()))?;
        let email = required_email(&provider, request_id.clone())?;
        profiles.provision(&identity, &email).await
            .map_err(|error| map_identity_error(error, request_id.clone()))?
    }
};
Ok(AuthenticatedProfile { identity, user })

fn profile_required(user: &User, path: &str) -> bool {
    !user.is_complete() && path != "/v1/me/profile"
}

fn incomplete_profile_response(request_id: RequestId) -> Response {
    ApiError::new(StatusCode::FORBIDDEN, "profile_required",
        "Complete your profile before accessing this resource", request_id)
        .into_response()
}

// In require_auth:
if profile_required(&profile.user, request.uri().path()) {
    return incomplete_profile_response(request_id);
}
request.extensions_mut().insert(profile);
next.run(request).await
```

Change the relevant `map_identity_error` arms to:

```rust
EmailTaken => {
    return ApiError::new(StatusCode::CONFLICT, "email_conflict",
        "Email is already in use", request_id)
        .with_fields(vec![FieldError {
            field: "email".into(),
            message: "This email belongs to another account".into(),
        }]);
}
MissingField(field) => (field, "This field is required"),
InvalidField(field) => (field, "Enter a nonblank name of at most 100 characters"),
```

Keep the existing Bearer parsing, JWT validation, UserInfo-sub match, and `required_email` 502 behavior. `UsernameTaken` stays 409 `username_conflict`. The middleware runs on every request in the protected router, before any handler; even a first profile GET creates the pending row. It inserts the owned identity and `User` into Axum request extensions for handlers. The exact path exception permits only the registered profile GET/POST methods through the completion gate; it does not bypass authentication. The JSON `ApiError` response contains no redirect or `Location` header. Retain the tests for invalid tokens and missing Auth0 email; add a field-error mapping test for names and email conflict. Add this completion-gate test in `auth.rs`:

```rust
#[tokio::test]
async fn incomplete_profile_is_blocked_except_at_profile() {
    use http_body_util::BodyExt;
    let pending = User {
        id: 1, email: "alice@example.com".into(),
        username: None, first_name: None, last_name: None,
    };
    let complete = User {
        username: Some("alice".into()),
        first_name: Some("Alice".into()),
        last_name: Some("Smith".into()),
        ..pending.clone()
    };
    assert!(!profile_required(&pending, "/v1/me/profile"));
    assert!(profile_required(&pending, "/v1/accounts"));
    assert!(!profile_required(&complete, "/v1/accounts"));
    let blocked = incomplete_profile_response(RequestId("test-id".into()));
    assert_eq!(blocked.status(), StatusCode::FORBIDDEN);
    assert!(blocked.headers().get(header::LOCATION).is_none());
    let bytes = blocked.into_body().collect().await.unwrap().to_bytes();
    let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["error"]["code"], "profile_required");
}
```

`User::is_complete` makes the same decision for every guarded route, rather than recording a one-time sign-in flag. The path check preserves the one place where an incomplete user can read or submit missing fields. `Response` is an HTTP response value; `ApiError::into_response` serializes the standard JSON error, so the browser can interpret its code and choose any navigation itself.

### 3.2 Profile DTOs and handlers: `crates/spendsense-http/src/profile.rs`

Replace the old email suggestion/new-identity response and email-bearing completion request:

```rust
#[derive(Serialize)]
pub(crate) struct ProfileResponse {
    state: &'static str,
    user: UserResponse,
    missing_fields: Vec<&'static str>,
}

#[derive(Serialize)]
pub(crate) struct UserResponse {
    id: i64, email: String, username: Option<String>,
    first_name: Option<String>, last_name: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompleteProfile {
    username: Option<String>,
    first_name: Option<String>,
    last_name: Option<String>,
}

impl ValidateInput for CompleteProfile {
    fn validate(&self) -> Vec<FieldError> { Vec::new() }
}

impl From<User> for UserResponse {
    fn from(user: User) -> Self {
        Self { id: user.id, email: user.email, username: user.username,
            first_name: user.first_name, last_name: user.last_name }
    }
}

pub async fn get_profile(
    Extension(profile): Extension<AuthenticatedProfile>
) -> Json<DataEnvelope<ProfileResponse>> {
    let missing_fields = profile.user.missing_fields();
    Json(DataEnvelope { data: ProfileResponse {
        state: if missing_fields.is_empty() { "complete" } else { "needs_profile" },
        user: profile.user.into(), missing_fields,
    }})
}

pub async fn complete_profile(
    State(state): State<Arc<AppState>>,
    Extension(request_id): Extension<RequestId>,
    Extension(profile): Extension<AuthenticatedProfile>,
    ValidatedJson(input): ValidatedJson<CompleteProfile>,
) -> Result<Json<DataEnvelope<UserResponse>>, ApiError> {
    let completed = state.profiles.as_ref().expect("protected router has a profile store")
        .complete(&profile.identity, CompletionInput {
            username: input.username,
            first_name: input.first_name,
            last_name: input.last_name,
        }).await.map_err(|error| map_identity_error(error, request_id))?;
    Ok(Json(DataEnvelope { data: completed.into() }))
}
```

`AuthenticatedProfile` carries the validated identity and persisted user to the handler without parsing the token twice. `ValidateInput` for `CompleteProfile` remains empty because validation needs stored state; the application layer validates missing fields. Remove `Suggestions`. `From<User> for UserResponse` copies all five values. Existing values remain visible in GET, but POST only needs fields listed by `missing_fields`. Update handler tests to assert pending user with non-null id/email, exact missing fields, completed response, first/last names, and rejection of an email key.

The existing `CapturingStore` test fake must implement the new store contract. Its lookup returns the pending user, and completion returns the fields passed by the application service:

```rust
async fn lookup(&self, _: &Identity) -> Result<IdentityLookup, IdentityError> {
    Ok(IdentityLookup::Active(User {
        id: 42, email: "alice@example.com".into(),
        username: None, first_name: None, last_name: None,
    }))
}
async fn provision(&self, _: &Identity, _: &str) -> Result<User, IdentityError> {
    unreachable!()
}
async fn complete(&self, _: &Identity, fields: &CompleteFields)
    -> Result<User, IdentityError> {
    Ok(User {
        id: 42, email: "alice@example.com".into(),
        username: Some(fields.username.clone()),
        first_name: Some(fields.first_name.clone()),
        last_name: Some(fields.last_name.clone()),
    })
}
```

The handler test passes `CompleteProfile { username: Some("alice".into()), first_name: Some("Alice".into()), last_name: Some("Smith".into()) }` and asserts all three returned values. The GET test passes a pending and a complete `AuthenticatedProfile` and asserts state plus exact missing-field list. The JSON extractor test sends `email` in the POST body and asserts `invalid_json` because unknown fields are denied.

### 3.3 Protected router: `crates/spendsense-http/src/lib.rs`

Keep the `route_layer` on the entire protected group and update the `IdentityStore` test fake for the new trait:

```rust
#[async_trait]
impl IdentityStore for TestIdentities {
    async fn lookup(&self, _: &Identity) -> Result<IdentityLookup, IdentityError> {
        Ok(IdentityLookup::Unknown)
    }
    async fn provision(&self, _: &Identity, _: &str) -> Result<User, IdentityError> {
        unreachable!()
    }
    async fn complete(&self, _: &Identity, _: &CompleteFields)
        -> Result<User, IdentityError> {
        unreachable!()
    }
}

let protected = Router::new()
    .route("/v1/me/profile",
        get(profile::get_profile).post(profile::complete_profile))
    .route_layer(middleware::from_fn_with_state(
        state.clone(), auth::require_auth));
```

The existing profile route needs no public bypass: POST is the completion endpoint, and both methods still run through JWT authentication. Keep the router test showing GET and POST profile return 401 without a Bearer token and both health routes work without one. The `profile_required` test from 3.1 verifies the completion gate and non-redirect response; there is no finance route to exercise through the router yet. Every future protected route must be registered on `protected` before the shared `route_layer`, not on the public router.

### 3.4 Local test page: `dev/profile-test.html`

Replace email editing and username-only completion with saved email and three possible missing fields:

```html
<label for="username">Username</label><input id="username" autocomplete="username">
<label for="first-name">First name</label><input id="first-name" autocomplete="given-name">
<label for="last-name">Last name</label><input id="last-name" autocomplete="family-name">
```

```javascript
const missing = new Set(data.missing_fields);
for (const [field, id] of [
  ['username', 'username'], ['first_name', 'first-name'], ['last_name', 'last-name']
]) {
  const input = byId(id);
  input.value = data.user[field] || '';
  input.required = missing.has(field);
  input.disabled = !missing.has(field);
}
const body = Object.fromEntries(
  [...missing].map(field => [field, byId({
    username: 'username', first_name: 'first-name', last_name: 'last-name'
  }[field]).value.trim()])
);
await profileRequest('POST', body);
```

Change the profile status text to say the local account already exists and name the missing fields. Show the persisted id and email; no longer render `suggestions.email` or send an email in POST. The page remains a local development aid, not the future production frontend.

**Stage 3 verification**

- [x] Invalid/missing Bearer tokens and inactive identities are denied before handlers; health routes remain public.
- [ ] A first valid profile GET provisions a user and returns `needs_profile` with id/email and exactly three missing fields.
- [x] POST fills only missing fields; missing/invalid names and username report field errors; retry returns the saved user.
- [x] The `profile_required` test blocks a pending user for a representative non-profile path, allows a complete user, and permits the pending user's authenticated profile path.
- [x] The incomplete response is JSON 403 `profile_required` with no `Location` header; no API route returns an onboarding redirect.
- [x] Route audit confirms profile GET/POST are inside the protected router, health is outside it, and there is no other protected route currently registered. Future route-level checks belong with each new route.
- [ ] `cargo test -p spendsense-http --locked` and a manual local test-page round trip pass.

## Stage 4 — Align the ERD and product requirements

**Outcome:** The design documents show the approved pending user and one linked self Person created at profile completion. The current AppUser-to-Person-to-Account ownership model remains in place.

**Code map and preview**

| File and area | Step | Preview |
| --- | --- | --- |
| `entity-relationship-diagram.mmd`, `AppUser` and `Person` | 4.1 | Account names can be null while pending; `Person` has required first/last names and `is_self`. |
| `spendsense-product-requirements.md`, sign-up, onboarding, people screens, BE-02/05, FE-02/03/05, open decision | 4.2 | First valid request creates a pending user; completion creates its self Person with two name fields. |

### 4.1 ERD: `entity-relationship-diagram.mmd`

Apply this focused change to the existing entities, retaining all other nodes and the `AppUser ||--o{ Person` and `Person ||--o{ Account` relationships:

```diff
 AppUser {
     int id PK
     string email UK "varchar 255"
-    string username UK "varchar 30"
+    string username UK "varchar 30, nullable until complete"
+    string first_name "varchar 100, nullable until complete"
+    string last_name "varchar 100, nullable until complete"
 }
 Person {
     int id PK
     int user_id FK
-    string name "varchar 150"
-    string alias "varchar 50, nullable"
+    string first_name "varchar 100"
+    string last_name "varchar 100"
+    boolean is_self "one current self Person per user"
     string status FK "person_status.code"
 }
 AppUser ||--o{ Person : "manages"
 Person ||--o{ Account : "owns"
```

The `user_id` foreign key links the completion-created Person to the authenticated user. `first_name` and `last_name` are stored separately and are required on every Person; `name` and `alias` are removed from this entity. The current account ownership relation is preserved; this plan does not create Account or Transaction tables. The Account entity's separate `name` and `alias` fields remain unchanged.

### 4.2 PRD: `spendsense-product-requirements.md`

Make only these focused replacements in sections 3, 8.1, 8.3, 8.8, 8.9, BE-02/05, FE-02/03/05, and the first onboarding open decision:

```diff
-- Create one app_user and one user_identity after the required local profile fields are complete.
+- Create one pending app_user and one user_identity on the first valid protected request
+  after matching UserInfo sub and obtaining a valid email. Reject missing or duplicate email.
+- Require the user to supply a unique username, first name, and last name.
+- Completing those fields creates one self Person with user_id = app_user.id and
+  separate required first_name and last_name in the same transaction.
-- Create a default person such as Me, or ask for the first person's name during onboarding.
+- Reuse the linked self Person from profile completion when creating the first account.
-- The profile endpoint returns an email suggestion for an identity with no local user.
+- The profile endpoint returns the persisted pending user and its missing fields.
```

In the People list (`8.8`) and add/edit Person form (`8.9`), make these specific replacements:

```diff
 #### Information displayed
-- Name.
-- Alias.
+- First name.
+- Last name.
 #### Fields
-- Name.
-- Alias, optional.
+- First name.
+- Last name.
 #### Validation and acceptance criteria
-- Name is required.
-- Alias is optional.
+- First name and last name are required.
```

In FE-05 replace `Display alias, account count, balances by currency, and status` with `Display first name, last name, account count, balances by currency, and status`. In BE-05 state that Person create/update requests use `first_name` and `last_name`, both required, with no `name` or `alias`. In BE-02 and FE-02, remove the old editable-email POST contract and delayed account creation. State that email and username remain individually unique, while issuer/sub is unique as a pair. In BE-05 and FE-03, treat the linked self Person as already present when onboarding begins; future people management can create additional Persons for the same user. Account `name` and `alias` requirements are outside this change. In section 8.3's flowchart, use `Sign up -> pending user -> complete profile and self Person -> first account`. Resolve the open question about automatically creating `Me`: this flow creates the self Person at profile completion. Keep the existing ownership chain and all unrelated finance requirements.

Clarify the existing redirect wording in sections 8.1, BE-02, and FE-02 without adding a backend navigation feature:

```diff
- Redirect a new user to onboarding.
+ The frontend may navigate a user to profile completion after a `needs_profile`
  response or JSON 403 `profile_required`. The API does not redirect or choose a URL.
+ The existing authenticated POST /v1/me/profile completes missing account fields.
```

**Stage 4 verification**

- [x] ERD still links `AppUser` to `Person` by `Person.user_id` and `Person` to `Account`.
- [x] ERD Person fields match the new migration: no `name` or `alias`, required `first_name`/`last_name`, and `is_self`.
- [x] PRD Person forms and lists use first and last names without Person aliases; Account aliases remain untouched.
- [x] PRD describes first-request pending account creation and atomic self Person creation without a later default `Me` step.
- [x] PRD assigns navigation to the frontend and describes a JSON completion gate on every non-profile protected request, with no API redirect.
- [x] No approved finance ownership relationship is replaced.

## Stage 5 — Publish the updated local contract and verify end to end

**Outcome:** A developer can use the new pending-account API, completion endpoint, and non-redirecting completion gate.

**Code map and preview**

| File | Step | Preview |
| --- | --- | --- |
| `README.md` | 5.1 | `GET /v1/me/profile creates a pending user on first valid request; 403 profile_required never redirects.` |
| `.agents/knowledge/flows/sign-in-and-profile.md` | 5.2 | `Every guarded request checks completion; frontend chooses any navigation.` |
| `.agents/knowledge/api/endpoints/get__v1__me__profile.md` | 5.3 | `data.missing_fields = ["username", "first_name", "last_name"]` |
| `.agents/knowledge/api/endpoints/post__v1__me__profile.md` | 5.4 | `{"username":"alice","first_name":"Alice","last_name":"Smith"}` |

### 5.1 README: `README.md`

Replace the current profile-flow bullets and local-page instructions with:

```markdown
- Every protected API request validates the Bearer access token and resolves issuer plus sub.
  First use provisions a local user with the matching Auth0 UserInfo email. The user is
  pending until username, first name, and last name are provided.
- GET /v1/me/profile returns the saved user, state, and missing_fields. POST /v1/me/profile
  supplies only missing username/first_name/last_name. Email comes from Auth0 and cannot
  be submitted in this request. Completion creates one linked self Person with separate
  first_name and last_name columns; Person has no name or alias column.
  Email and username are individually unique.
- Missing Auth0 email prevents creation. Duplicate email or username returns 409. An
  incomplete user receives JSON 403 profile_required at every other protected resource.
  The API never redirects or sets a completion URL; the frontend chooses navigation.
```

Update the local page walkthrough to say the account already exists after first GET and the form fills its missing fields. Remove the old email-editing and delayed-insert statements.

### 5.2 Knowledge flow: `.agents/knowledge/flows/sign-in-and-profile.md`

Replace the unknown-identity/POST paragraphs with:

```markdown
For an unknown validated issuer/sub, middleware reads UserInfo, checks its sub and email,
and atomically inserts app_user plus user_identity. GET returns this persisted pending user.
On every protected request the middleware checks the persisted user's completeness. Only
authenticated GET/POST /v1/me/profile can proceed while fields are missing; other guarded
routes receive JSON 403 profile_required without a redirect. The frontend decides whether
and where to navigate after reading that response or the profile's needs_profile state.
Profile completion fills null username, first_name, and last_name and creates one self Person
with person.user_id equal to app_user.id and separate first_name and last_name columns
in the same transaction. Existing non-null values
are preserved. An inactive mapping returns 401; duplicate email returns 409 and inserts
no identity. A missing valid provider email returns 502 and inserts no user.
```

Retain the verified PKCE, JWT-validation, and local test-page details that remain true. Update the last-verified date only after implementation checks.

### 5.3 GET knowledge page: `.agents/knowledge/api/endpoints/get__v1__me__profile.md`

Replace the unknown-user response paragraph with:

```markdown
Authenticated first valid GET provisions the user and returns 200 with
data = {state:"needs_profile", user:{id,email,username:null,first_name:null,last_name:null},
missing_fields:["username","first_name","last_name"]}. A known complete user returns
state:"complete" and an empty missing_fields array. No email suggestion or redirect is returned.
```

Keep and update the error list: 401 invalid/inactive, 502 missing UserInfo email, 503 provider unavailable, 409 duplicate email, 500 storage failure.

### 5.4 POST knowledge page: `.agents/knowledge/api/endpoints/post__v1__me__profile.md`

Replace the old request/creation paragraph with:

```markdown
POST accepts a JSON object containing only missing username, first_name, and last_name.
For a new pending user this is
{"username":"alice","first_name":"Alice","last_name":"Smith"}.
It fills null fields in the existing app_user row, creates the linked self Person with
separate first_name and last_name columns in the same transaction, and returns the completed user.
Already stored values are unchanged; a retry returns the same user. Email is not accepted.
This authenticated endpoint is exempt from the completion gate so a pending user can finish;
it does not redirect the browser.
```

Document 400 field validation, 409 username conflict, 401 invalid/inactive, and 500 storage failure; middleware can still return 502/503 only if first-request provisioning was not yet possible. Update the last-verified date after implementation.

**Stage 5 verification**

- [x] README, test page, knowledge flow, and endpoint pages agree on first-request creation, POST field names, and the linked Person's separate names.
- [x] README and knowledge flow say the completion gate runs on every protected request and that the frontend alone handles navigation; endpoint pages continue to identify POST as the completion endpoint.
- [x] `rg` finds no statement in these files that an unknown validated identity remains without a local row or that POST accepts email.
- [x] `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and `cargo test --workspace --locked` pass with the repository's test PostgreSQL setup.

## Final review, risks, and rollback

- [ ] Verify all original acceptance criteria: token rejection, first-request creation, idempotency, exact completion fields, protected-route gate, unique constraints, and one linked self Person.
- [x] Verify the completion gate is evaluated per protected request, profile GET/POST remain authenticated exceptions, and a blocked response is JSON 403 without a redirect or `Location` header.
- [x] Verify the final diff touches only inventory paths. Any material discovery outside them requires replanning and agreement before implementation.
- [x] Confirm the migration does not modify applied migration files and that existing users remain addressable by the same `app_user.id` and issuer/sub.

The main compatibility change is that GET now writes a pending user and returns a non-null user instead of an email suggestion; clients must update with this release. Unique email means a different subject with a reused email cannot be provisioned automatically and must receive an explicit conflict; it must never be silently linked. The migrations are additive except for relaxing username nullability. Reverting the application after pending rows exist would leave old code unable to read them reliably, so rollback requires restoring the new application or a deliberate data migration rather than simply reverting binaries.

## Implementation notes

| Date | Stage and step | Planned code | Actual code | Reason | Verification |
| --- | --- | --- | --- | --- | --- |
| 2026-09-29 | 1.5 | Reject a control character in a name test. | Used an embedded newline (`A\\nB`) instead of a trailing newline (`A\\n`). | The planned trim removes a trailing newline before validation; an embedded control character exercises the rule. | `cargo test -p spendsense-app --locked` passes. |
| 2026-09-29 | 1.5 | Assert `UsernameIsEmail` for a username equal to email. | Assert the email-shaped username fails `InvalidUsername`. | Existing username syntax forbids `@`, so the equality branch cannot be reached by valid input; this keeps the existing validation order. | Domain tests pass and username validation is unchanged. |
| 2026-09-29 | 2.1–2.2 | Use `sqlx::Postgres` in the generic query and transaction helpers. | Import it as `PgDatabase`. | The adapter's existing struct is named `Postgres`; the alias avoids a name collision. | Clippy and PostgreSQL integration test pass. |
| 2026-09-29 | 1–3 formatting | Code previews use compact formatting. | Applied `cargo fmt` to the listed Rust code areas. | Repository formatting convention. | `cargo fmt --all -- --check` passes. |

Verification limitation: The Auth0 browser round trip has not been run. The configured tenant still requires an interactive user sign-in, so Stage 3's first-GET end-to-end check and combined test-page check remain open. The middleware, handler, database, and OIDC unit tests pass independently. The working tree already contained uncommitted changes outside this plan's inventory; this implementation edited only inventory paths and the required plan and knowledge indexes.

2026-09-30 follow-up: The local API responds on `127.0.0.1:3001` (`HTTP_BIND` in `.env`), but Auth0 rejects sign-in before returning to the API test page: `Callback URL mismatch` for `http://127.0.0.1:3001/dev/profile-test`. The Auth0 Single Page Application must allow that exact callback URL and origin, or the API and page must use an already allowed address. The live flow remains unchecked until the Auth0 setting and round trip are verified.

2026-09-30 resolution: The Auth0 SPA already allowed `http://127.0.0.1:3002/dev/profile-test` and the 3002 origin. Changed local `HTTP_BIND` to `127.0.0.1:3002` and restarted the API. Health returned 200, and Sign in reached the Auth0 login form without a callback mismatch. The authenticated return and profile database effects still await an interactive user sign-in.
