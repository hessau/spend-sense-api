# BE-09: Income, expense, and adjustment transactions

- **Status:** Complete — implemented and verified 2026-11-13; concrete revision and final verification below supersede historical Draft/amendment notes.
- **Date:** 2026-11-12.
- **Code state:** detached HEAD `5021890`; working tree clean before planning.
- **Implementation:** completed within the amended inventory; no dependency/lockfile changes. Local main integration requested 2026-11-13.

## Outcome and acceptance criteria

Implement owner-scoped transaction CRUD/history using the existing BE-08 ledger. Keep transactions as the balance source; do not add a mutable balance cache or reversal rows for edits.

1. Income adds, expense subtracts, adjustment direction controls its sign. Amounts are positive exact decimals below 10^15 and respect currency precision. Negative account balances are allowed.
2. Income/expense require a visible compatible category. Direction is required exactly for adjustments. Ordinary writes require an active account and active currency position.
3. Ownership, lifecycle, category selection and persistence are validated atomically. Missing and foreign resources return indistinguishable 404s.
4. Updates remove the old effect and apply the new effect atomically, including direction and account/currency changes. Deleted transactions disappear from normal reads and balance inputs.
5. Combined date/type/account/currency/category filters, bounded pagination and deterministic sorting work together. Opening entries appear in history as read-only adjustments.
6. Concurrent/retried creates produce one ledger row. Same key/different request returns 409; failures do not consume the key.
7. Category type changes cannot invalidate historical references, including soft-deleted transactions.
8. All five routes are protected, documented in generated OpenAPI and covered by HTTP/application/real PostgreSQL tests.

Transfers, dashboard/report endpoints, category transaction counts, refunds policy, frontend and broad BE-03 completion remain outside this increment. BE-11 reports must exclude tombstones and exclude adjustments from income/expense totals. This plan supplies the ledger foundation, not report endpoints.

## Evidence checked against current code

- [Requirements](../../spendsense-product-requirements.md): sections 8.5, 8.6, 9, 10, 11, BE-09 and shared contracts.
- [Ledger knowledge](../knowledge/data/tables/financial-transaction.md), [opening migration](../../crates/spendsense-postgres/migrations/20261112000001_opening_balance.sql): adjustment-only type check, required direction, positive NUMERIC(19,4), no category FK, opening marker uniqueness including deleted rows, insert-only parent lock/precision guard.
- [Account adapter](../../crates/spendsense-postgres/src/account.rs): `SELECT` currently signs all amounts using adjustment direction only. **Income would subtract unless this changes with the new writer.** Currency deactivation uses the same projection under a parent-account lock.
- [Category rules](../knowledge/domains/categories/rules.md), [application](../../crates/spendsense-app/src/category.rs), [adapter](../../crates/spendsense-postgres/src/category.rs): `Categories::compatible` is available but is an unlocked read; category type updates currently have no historical-reference guard. BE-06 explicitly delegates that guard to BE-09.
- [Account rules](../knowledge/domains/accounts/rules.md), [application](../../crates/spendsense-app/src/account.rs): exact `parse_money`/`validate_money` already exist; closed accounts are terminal. BE-08 configuration/openings may run on inactive accounts; preserve that exception.
- [HTTP composition](../../crates/spendsense-http/src/lib.rs), [main](../../crates/spendsense-http/src/main.rs), [account HTTP](../../crates/spendsense-http/src/account.rs), [category HTTP](../../crates/spendsense-http/src/category.rs): feature modules, optional state services, protected router/profile gate, snake_case JSON, data/error envelopes and request IDs.
- [Generated docs](../../crates/spendsense-http/src/docs.rs): runtime OpenAPI; no committed generated specification. Existing contract tests expect 12 paths/15 operations; BE-09 adds two paths/five operations.
- [Account database tests](../../crates/spendsense-postgres/tests/accounts.rs), [category database tests](../../crates/spendsense-postgres/tests/categories.rs), [CI](../../.github/workflows/backend.yml): SQLx real database tests; workspace formatting, Clippy and tests.

Stale knowledge to fix in the final stage: transaction/category pages defer this work; architecture runtime paragraphs omit some account wiring; workstream status groups BE-09 onward as pending. No implementation has been verified in this planning session.

## Agreed contract and proposed defaults

**Agreed by the user in this planning conversation:** require `Idempotency-Key` on creates; ordinary writes only on active accounts; opening-balance adjustments are read-only in history. BE-08's separate opening/configuration path retains its existing inactive-account behavior.

Recommended defaults below are assumptions to review, not claims of previous product agreement:

- Adjustments have `category_id=null`; reject nonnull adjustment categories. Income/expense require active compatible categories when newly assigned. Preserve a retained inactive category if both category and type are unchanged on an edit.
- Allow ordinary transactions to move between owned active account/currency positions and change type, validating the complete resulting record. Opening rows cannot move or change.
- Require active self Person on new financial writes. All old/new account-currency positions must be active for edits/deletion: deleting a credit from a zero-balance inactive position must not give that position a negative balance. Reactivate first. Read inactive/closed history normally.
- Use `/v1/transactions` and `/v1/transactions/{transactionId}`. JSON stays snake_case like existing APIs; product `adjustmentDirection` maps to `adjustment_direction`.
- POST: type, account_id, currency_id, positive amount **string**, transaction_date (required RFC3339 offset), description (trimmed 1–300 Unicode scalar values, no controls), category/direction as applicable, optional notes (up to 4,000 scalar values, newlines allowed, NUL rejected). Deny unknown/server-owned fields.
- Store UTC instants. List `from` inclusive / `to` exclusive require RFC3339 offsets; reject `from >= to`. Date-only inputs are invalid. BE-11 reporting timezone remains an independent open product decision.
- List query: `type`, `account_id`, `currency_id`, `category_id`, `from`, `to`, `limit` default 50/range 1–100, `offset` default 0/nonnegative i64, `sort=date_desc|date_asc`. Combine filters with AND. Order `(transaction_date,id)` in the selected direction. Foreign filters return empty lists.
- Offset pagination uses limit+1, without a total count: `{"data":[],"pagination":{"limit":50,"offset":0,"has_more":false}}`. Deterministic ordering does not prevent pages shifting during concurrent mutations; document this MVP tradeoff. Cursor paging is an alternative if stable scrolling is required.
- POST returns 201; detail/PATCH 200; DELETE 204 with no JSON. Repeated DELETE of an owned tombstone returns 204 before lifecycle checks; unknown/foreign returns 404. GET/PATCH tombstones return 404.
- PATCH omission keeps values. Null clears category/direction/notes; null for required fields is invalid. Empty PATCH invalid. Type changes never silently clear fields; merge under lock and validate the final record. No-op effective updates preserve updated_at.
- Key: 1–128 ASCII letters/digits or `-_.:`, no trimming; scoped to user and create operation; retained indefinitely. Successful replay returns original 201 creation snapshot, including after later PATCH/DELETE, with a fresh request ID. Different normalized content is 409. Failed attempts roll back their reservation. PATCH uses absolute setters and DELETE is repeatable, so no creation key on these operations. Stale concurrent PATCH protection via version/If-Match is outside this scope; last committed edit wins.
- Already-active pairs can use retained reference-currency metadata even if reference currency retired, matching BE-08. New pair activation remains governed by BE-08.

## Single change inventory

The Draft is not yet ready for implementation. No dependency, lockfile, CI, environment, historical migration or generated JSON changes are proposed. No wildcard or incidental refactor allowance.

| Exact path | Action | Stage | Code area |
| --- | --- | --- | --- |
| `crates/spendsense-postgres/migrations/20261112000002_transactions.sql` | Create | 1 | Ledger/category/receipt schema, indexes and guards |
| `crates/spendsense-postgres/src/account.rs` | Edit | 1 | `SELECT` signed balance expression |
| `crates/spendsense-app/src/transaction.rs` | Create | 2 | Types, validation, store port, service, unit tests |
| `crates/spendsense-app/src/lib.rs` | Edit | 2 | Module export |
| `crates/spendsense-postgres/src/transaction.rs` | Create | 3 | CRUD, ownership, locks, receipts, decoding |
| `crates/spendsense-postgres/src/lib.rs` | Edit | 3 | Adapter module registration |
| `crates/spendsense-app/src/category.rs` | Edit | 3 | Referenced error |
| `crates/spendsense-postgres/src/category.rs` | Edit | 3 | Lock/check/write and error mapping |
| `crates/spendsense-http/src/category.rs` | Edit | 3,4 | Reference conflict mapping; state fixture |
| `crates/spendsense-http/src/transaction.rs` | Create | 4,5 | DTOs, handlers, validation, schemas, routed tests |
| `crates/spendsense-http/src/lib.rs` | Edit | 4,5 | Service state/router, auth/spec tests and fixtures |
| `crates/spendsense-http/src/main.rs` | Edit | 4 | Construct/inject service |
| `crates/spendsense-http/src/profile.rs` | Edit | 4 | AppState test fixture only: transactions: None |
| `crates/spendsense-http/src/reference_data.rs` | Edit | 4 | AppState test fixture only: transactions: None |
| `crates/spendsense-http/src/auth.rs` | Edit | 5 | Add transaction paths to existing profile-gate test |
| `crates/spendsense-http/src/account.rs` | Edit | 4 | State fixture only |
| `crates/spendsense-http/src/docs.rs` | Edit | 4 | Five paths and transaction tag |
| `README.md` | Edit | 4,5 | Contract/examples/verification instructions |
| `crates/spendsense-postgres/tests/transactions.rs` | Create | 5 | Real CRUD/filter/idempotency/race tests |
| `crates/spendsense-postgres/tests/accounts.rs` | Edit | 5 | Mixed-ledger/lifecycle regression |
| `crates/spendsense-postgres/tests/categories.rs` | Edit | 5 | Historical type/race regression |
| `spendsense-product-requirements.md` | Edit | 6 | Record agreed decisions and API defaults |
| `.agents/knowledge/domains/transactions/rules.md` | Create | 6 | Canonical transaction rules |
| `.agents/knowledge/data/tables/financial-transaction.md` | Edit | 6 | Expanded ledger/receipt schema |
| `.agents/knowledge/domains/categories/rules.md` | Edit | 6 | Integration and historical guard |
| `.agents/knowledge/domains/accounts/rules.md` | Edit | 6 | Mixed ledger and financial lifecycle |
| `.agents/knowledge/architecture/components/rust-workspace.md` | Edit | 6 | Feature wiring and tenth migration |
| `.agents/knowledge/architecture/components/backend-workstream-status.md` | Edit | 6 | BE-09 evidence and remaining gaps |
| `.agents/knowledge/api/documentation-coverage.md` | Edit | 6 | Transaction operation coverage |
| `.agents/knowledge/api/endpoints/get__v1__transactions.md` | Create | 6 | List contract |
| `.agents/knowledge/api/endpoints/post__v1__transactions.md` | Create | 6 | Create/receipt contract |
| `.agents/knowledge/api/endpoints/get__v1__transactions__param-transactionid.md` | Create | 6 | Detail contract |
| `.agents/knowledge/api/endpoints/patch__v1__transactions__param-transactionid.md` | Create | 6 | Partial-update contract |
| `.agents/knowledge/api/endpoints/delete__v1__transactions__param-transactionid.md` | Create | 6 | Soft-delete contract |
| `.agents/knowledge/INDEX.md` | Edit | 6 | Six new links |
| `.agents/plans/be-09-transactions.md` | Edit | All | Complete draft; later verification/deviations |
| `.agents/plans/INDEX.md` | Edit | All | Plan entry and accurate status |

## Stage 1 — Extend the existing ledger and balance query

**Outcome:** three transaction kinds, shape constraints and correct signed balances without losing existing opening history. Do not deploy income writers without this projection.

**Code map / previews:** new migration: `ADD COLUMN category_id ...`, direction/category CHECKs and receipt/write guards (steps 1.1–1.3); account adapter `SELECT`: sign by `ft.type` first (1.4).

### 1.1 Ledger schema — new migration

```sql
INSERT INTO transaction_type(code) VALUES ('income'), ('expense');
ALTER TABLE financial_transaction
    DROP CONSTRAINT financial_transaction_type_check,
    ALTER COLUMN adjustment_direction DROP NOT NULL,
    ADD COLUMN category_id BIGINT REFERENCES category(id),
    ADD CONSTRAINT transaction_direction_shape CHECK (
        (type='adjustment' AND adjustment_direction IS NOT NULL)
        OR (type IN ('income','expense') AND adjustment_direction IS NULL)),
    ADD CONSTRAINT transaction_category_shape CHECK (
        (type IN ('income','expense') AND category_id IS NOT NULL)
        OR (type='adjustment' AND category_id IS NULL)),
    ADD CONSTRAINT transaction_opening_shape CHECK (
        NOT is_opening_balance OR type='adjustment');
CREATE INDEX financial_transaction_live_date_idx
    ON financial_transaction(transaction_date DESC,id DESC) WHERE deleted_at IS NULL;
CREATE INDEX financial_transaction_live_account_date_idx
    ON financial_transaction(account_id,transaction_date DESC,id DESC) WHERE deleted_at IS NULL;
CREATE INDEX financial_transaction_live_currency_date_idx
    ON financial_transaction(currency_id,transaction_date DESC,id DESC) WHERE deleted_at IS NULL;
CREATE INDEX financial_transaction_live_type_date_idx
    ON financial_transaction(type,transaction_date DESC,id DESC) WHERE deleted_at IS NULL;
CREATE INDEX financial_transaction_category_idx ON financial_transaction(category_id);
```

Keep positive/range amount check, direction lookup FK, composite position FK and one-opening-ever index. The explicit nonnull adjustment test matters because SQL CHECK accepts NULL. Category index includes tombstones so historical guard remains efficient. Verify generated old CHECK constraint name via migration tests. Existing opening rows already satisfy the new shape; no database reset or destructive backfill.

### 1.2 Create receipt — same migration

```sql
CREATE TABLE transaction_create_receipt (
    user_id BIGINT NOT NULL REFERENCES app_user(id),
    key VARCHAR(128) NOT NULL CHECK (length(key)>0),
    request JSONB NOT NULL,
    transaction_id BIGINT REFERENCES financial_transaction(id),
    snapshot JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY(user_id,key),
    CHECK ((transaction_id IS NULL) = (snapshot IS NULL))
);
```

Reserve, insert movement and fill snapshot within one database transaction. Add a deferred commit guard preventing a reservation without transaction_id/snapshot from committing. Snapshot is `to_jsonb(financial_transaction)`; decode with `jsonb_populate_record(NULL::financial_transaction,snapshot)` and the normal row decoder. This avoids introducing serde dependencies in the application/PostgreSQL crates. No TTL/job/configuration proposed.

**Draft code gap:** provide complete deferred guard body/trigger. It must inspect final receipt state at commit, not merely the NEW tuple captured at reservation time.

### 1.3 Write/category guards — same migration

Replace insert-only ledger trigger with INSERT/UPDATE guard. Proposed trigger registration change:

```sql
DROP TRIGGER financial_transaction_insert_guard ON financial_transaction;
-- Replace guard_transaction_insert with guard_transaction_write, complete body pending.
-- BEFORE INSERT OR UPDATE ON financial_transaction
-- FOR EACH ROW EXECUTE FUNCTION guard_transaction_write();
```

Required behavior: lock old/new account parents in ascending ID order; validate closed/deleted status; preserve BE-08 inactive-account opening creation; ordinary writes require active parents; financial edit/delete requires active old/new pairs; validate precision and category shape/owner/type under category SHARE lock. Retain unchanged historical inactive category. Opening rows cannot update content, move, change marker or soft-delete. API validates caller ownership; database guard validates stored relationships, not an authenticated session identity.

Add BEFORE UPDATE OF type category guard, named `category_type_referenced`: reject actual type changes when any ledger row references the category, including deleted rows. Same-type/name/status edits remain legal. Foreign key already prevents deleting referenced category rows.

**Draft concurrency/code gap:** complete both guard functions and verify READ COMMITTED visibility after lock waits. Adapter category writes must lock first then query references in a separate statement; a trigger must not rely on a pre-wait snapshot. Application paths acquire parents before ledger-row locks. Direct SQL trigger claims must be proven by database race tests; do not claim arbitrary SQL is the HTTP money-input validation boundary because PostgreSQL NUMERIC typmod coercion precedes triggers.

### 1.4 Signed aggregate — PostgreSQL account.rs `SELECT`

```diff
- SUM(CASE WHEN ft.adjustment_direction='increase' THEN ft.amount ELSE -ft.amount END)
+ SUM(CASE
+   WHEN ft.type='income' THEN ft.amount
+   WHEN ft.type='expense' THEN -ft.amount
+   WHEN ft.type='adjustment' AND ft.adjustment_direction='increase' THEN ft.amount
+   WHEN ft.type='adjustment' AND ft.adjustment_direction='decrease' THEN -ft.amount
+ END)
```

Preserve `deleted_at IS NULL`, pair scoping and unrestricted NUMERIC aggregation. Category never determines direction. Updating/deleting a ledger source row changes the next balance projection without a second mutable balance write.

- [x] Complete and implement all SQL proposals, named constraints and guard bodies.
- [x] Preserve pre-BE09 opening rows and one-opening-ever uniqueness, including tombstones.
- [x] Reject invalid category/direction shapes and unfinished receipt commits.
- [x] Implement aggregate change and verify mixed-ledger balances per currency.
- [x] Existing account/category database tests still pass.

## Stage 2 — Application contract and validation

**Outcome:** framework-free transaction model, store port and use cases. Depends on agreed stage 1 schema.

**Code map / previews:** app lib.rs `pub mod transaction;` (2.1); new app transaction.rs: `TransactionDraft`, `TransactionPatch`, `TransactionStore`, `Transactions`, errors/filter/page and unit tests (2.2–2.4).

### 2.1 Module export — app lib.rs

```rust
pub mod transaction;
```

Both adapters depend on this public application contract; application imports neither Axum nor SQLx.

### 2.2 Types/port — new app transaction.rs

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransactionType { Income, Expense, Adjustment }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdjustmentDirection { Increase, Decrease }
#[derive(Clone, Debug, Default)]
pub enum NullablePatch<T> { #[default] Keep, Set(Option<T>) }
#[derive(Clone, Debug)]
pub struct TransactionDraft {
    pub account_id: i64, pub currency_id: i64,
    pub kind: TransactionType, pub category_id: Option<i64>,
    pub adjustment_direction: Option<AdjustmentDirection>,
    pub amount: BigDecimal, pub transaction_date: DateTime<Utc>,
    pub description: String, pub notes: Option<String>,
}
#[derive(Clone, Debug)]
pub struct Transaction {
    pub id: i64, pub fields: TransactionDraft, pub is_opening_balance: bool,
    pub created_at: DateTime<Utc>, pub updated_at: DateTime<Utc>,
}
#[derive(Clone, Debug, Default)]
pub struct TransactionPatch {
    pub account_id: Option<i64>, pub currency_id: Option<i64>,
    pub kind: Option<TransactionType>, pub category_id: NullablePatch<i64>,
    pub adjustment_direction: NullablePatch<AdjustmentDirection>,
    pub amount: Option<BigDecimal>, pub transaction_date: Option<DateTime<Utc>>,
    pub description: Option<String>, pub notes: NullablePatch<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransactionError {
    Storage, NotFound, InvalidInput, AccountInactive, AccountClosed,
    SelfPersonRequired, CurrencyInactive, InvalidCategory, OpeningImmutable,
    IdempotencyConflict, ConcurrentChange,
}
#[async_trait]
pub trait TransactionStore: Send + Sync {
    async fn list(&self, owner: i64, filter: TransactionFilter)
        -> Result<TransactionPage, TransactionError>;
    async fn get(&self, owner: i64, id: i64)
        -> Result<Option<Transaction>, TransactionError>;
    async fn create(&self, owner: i64, key: &str, draft: TransactionDraft)
        -> Result<Transaction, TransactionError>;
    async fn update(&self, owner: i64, id: i64, patch: TransactionPatch)
        -> Result<Transaction, TransactionError>;
    async fn delete(&self, owner: i64, id: i64) -> Result<(), TransactionError>;
}
```

`Option` represents null data; `NullablePatch` also distinguishes omission. `Result` exposes expected typed failures; `async_trait` permits `Arc<dyn TransactionStore>`, following existing ports. Add enum parse/as_str, DateSort, TransactionFilter with all agreed fields/defaults, and TransactionPage (items/limit/offset/has_more). **Draft gap:** show these complete definitions and all merge logic before implementation.

### 2.3 Pure validation — same file

```rust
pub fn validate_draft(v: &TransactionDraft) -> Result<(), TransactionError> {
    use bigdecimal::Zero;
    if v.account_id <= 0 || v.currency_id <= 0
        || v.category_id.is_some_and(|id| id <= 0)
        || v.amount <= BigDecimal::zero() {
        return Err(TransactionError::InvalidInput);
    }
    crate::account::validate_money(&v.amount, 4)
        .map_err(|_| TransactionError::InvalidInput)?;
    match v.kind {
        TransactionType::Adjustment
            if v.category_id.is_none() && v.adjustment_direction.is_some() => {},
        TransactionType::Income | TransactionType::Expense
            if v.category_id.is_some() && v.adjustment_direction.is_none() => {},
        _ => return Err(TransactionError::InvalidInput),
    }
    crate::account::normalize_text(&v.description, 300)
        .map_err(|_| TransactionError::InvalidInput)?;
    if v.notes.as_ref().is_some_and(|n| n.chars().count()>4000 || n.contains('\0')) {
        return Err(TransactionError::InvalidInput);
    }
    Ok(())
}
```

Reuse plain-decimal parse_money for HTTP strings; require positive values afterward. Normalize description before storing/fingerprinting. Per-currency precision is checked inside the database transaction. Merge PATCH into the locked current record and validate the complete result, including explicit null clears. No preflight read/merge outside the adapter transaction.

### 2.4 Use cases/tests — same file

```rust
pub struct Transactions { store: Arc<dyn TransactionStore> }
impl Transactions {
    pub fn new(store: Arc<dyn TransactionStore>) -> Self { Self { store } }
    pub async fn create(&self, owner: i64, key: &str, mut value: TransactionDraft)
        -> Result<Transaction, TransactionError> {
        validate_key(key)?;
        value.description = crate::account::normalize_text(&value.description, 300)
            .map_err(|_| TransactionError::InvalidInput)?;
        validate_draft(&value)?;
        self.store.create(owner, key, value).await
    }
}
```

Complete validate_key, list/get/update/delete wrappers, filter/patch validation and tests. Validate positive IDs, explicit offsets/date ordering, bounded paging, enums, empty patch, key alphabet/length and each nullable field. get maps missing to NotFound. Test expense→adjustment requires category clear plus direction, exact monetary boundaries/trailing zeros, text/notes and rejection before store calls. **Draft gap:** full wrapper/merge/test bodies.

- [x] Complete and implement 2.1–2.4 with every type and method specified.
- [x] Unit tests cover amount grammar/range/precision and category/direction combinations.
- [x] PATCH omission/null/empty and query/key boundaries are tested.
- [x] `cargo test -p spendsense-app --locked` passes.

## Stage 3 — Atomic PostgreSQL CRUD and category history

**Outcome:** owner-scoped persistence, ordered locks and durable idempotency. Depends on stages 1–2.

**Code map / previews:** PostgreSQL lib.rs `mod transaction;` (3.1); new PostgreSQL transaction.rs owner SELECT, row decoder, TransactionStore implementation, receipt/lock helpers (3.2–3.3); app category.rs `Referenced`; PostgreSQL category.rs transactional change/reference guard; HTTP category.rs 409 mapping (3.4).

### 3.1 Adapter registration — PostgreSQL lib.rs

```rust
mod transaction;
```

### 3.2 Reads — new PostgreSQL transaction.rs

```sql
SELECT ft.id,ft.account_id,ft.currency_id,ft.type,ft.category_id,
       ft.adjustment_direction,ft.amount,ft.transaction_date,ft.description,
       ft.notes,ft.is_opening_balance,ft.created_at,ft.updated_at
FROM financial_transaction ft
JOIN account a ON a.id=ft.account_id JOIN person p ON p.id=a.person_id
WHERE p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL
  AND ft.deleted_at IS NULL
```

Detail adds bound ID. List adds optional bound predicates for all filters and LIMIT limit+1/OFFSET; choose one of two static sort variants with enum, never interpolate user SQL. Keep inactive/closed account history and historical categories visible. Decode nullable fields and stored enum errors; return Storage for corrupt values. **Draft gap:** complete row type, decoder, bound queries and page construction bodies.

### 3.3 Mutations — same file

Create sequence in one SQLx transaction:

1. Reserve user/key with INSERT ON CONFLICT DO NOTHING. A duplicate waits for its conflicting transaction, then reads the receipt in a subsequent statement, compares normalized request JSONB and returns original snapshot or IdempotencyConflict.
2. Lock owned account FOR UPDATE and mutable validation dependencies as needed: active self Person, parent status, active pair, currency precision. Successful receipt replay precedes current lifecycle validation but still requires authenticated/profile-gated caller.
3. Lock selected category FOR SHARE; validate owner/shared visibility, type, status.
4. INSERT bound fields, server opening flag false; fill receipt snapshot and commit. Any failure rolls back reservation and movement.

```sql
INSERT INTO transaction_create_receipt(user_id,key,request)
VALUES ($1,$2,jsonb_build_object(
 'account_id',$3::bigint,'currency_id',$4::bigint,'type',$5::text,
 'category_id',$6::bigint,'adjustment_direction',$7::text,
 'amount',$8::text,'transaction_date',$9::text,
 'description',$10::text,'notes',$11::text))
ON CONFLICT(user_id,key) DO NOTHING;

UPDATE transaction_create_receipt r
SET transaction_id=ft.id,snapshot=to_jsonb(ft)
FROM financial_transaction ft
WHERE r.user_id=$1 AND r.key=$2 AND ft.id=$3;
```

Canonical amount uses normalized plain decimal text, timestamps canonical UTC text, description normalized, omitted/null optional fields identical after validation. Equivalent decimal scales/offsets compare equal. Do not fingerprint Debug output or raw request bytes.

PATCH/DELETE first discover owner-scoped source account ID; lock source/destination parents in ascending ID order **before** ledger row FOR UPDATE. Re-read under lock. If parent moved since discovery, rollback and rediscover (at most three attempts, then ConcurrentChange); never acquire an extra parent out of order. Merge/validate under lock; check both old/new positions before removing/applying effects. UPDATE all mutable fields atomically; retain updated_at on no-op. DELETE sets deleted_at/updated_at once. Owned tombstone repeat-delete succeeds before lifecycle checks. Reject opening edits/deletes, foreign destinations and invalid categories without partial writes.

No reversal rows, manual balance cache, marker clearing or physical deletion. Unexpected SQLx errors become Storage; named guard violations become typed errors. No new logging dependency. Use `&mut Transaction<'_, Pg>` helper signatures and `&mut **tx` executors like account adapter.

**Draft gap:** write complete trait methods, normalized JSON/snapshot decode, owner/lock helpers, update bind order and named error map. Prove rediscovery behavior and direct SQL/category trigger snapshots before claiming safety.

### 3.4 Referenced category type guard — three category files

```diff
// app/category.rs — CategoryError
+    Referenced,
```

```sql
-- postgres/category.rs — explicit transaction, before existing UPDATE
SELECT id FROM category
WHERE id=$1 AND user_id=$2 AND NOT is_system AND deleted_at IS NULL
FOR UPDATE;
-- Separate statement after the lock returns:
SELECT EXISTS(SELECT 1 FROM financial_transaction WHERE category_id=$1);
```

Only reject actual type changes when referenced; include tombstones. Preserve visible system 403, invisible/missing 404, same-type/name/status updates and atomic active-name conflicts. Run existing UPDATE on that transaction, map named category_type_referenced violation to Referenced, then commit. Categories need no account lock, avoiding account/category lock cycles.

```rust
// http/category.rs — map_error
CategoryError::Referenced => (
    StatusCode::CONFLICT, "category_type_referenced",
    "A historically used category cannot change type",
),
```

`Categories::compatible` may remain available, but cannot be the unlocked security/consistency boundary for ledger writes. **Draft gap:** focused complete Rust change body and error mapping in PostgreSQL category.rs.

- [x] Complete and implement adapter CRUD/receipts/lock ordering and category changes.
- [x] Two-owner read/write/move/delete isolation passes.
- [x] Concurrent same-key creates commit one movement; rollback releases failed key reservations.
- [x] Replay after edit/delete returns original creation snapshot without resurrection.
- [x] Category type/lifecycle and account close/currency deactivate races serialize correctly.

## Stage 4 — Protected HTTP contract and generated docs

**Outcome:** five routes in the existing auth/profile/request-ID path. Depends on stage 3.

**Code map / previews:** new HTTP transaction.rs routes/DTOs/handlers/errors/schemas (4.1–4.2); lib.rs transactions state/router parameter/merge; main.rs construction; account.rs/category.rs fixture field (4.3); docs.rs paths/tag and README contract (4.4).

### 4.1 Feature router/DTOs — new HTTP transaction.rs

```rust
pub(crate) fn routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/v1/transactions", get(list).post(create))
        .route("/v1/transactions/{transactionId}",
            get(detail).patch(update).delete(delete))
}
```

Create/PATCH/query deny unknown fields. Amount/date enter as strings, convert to application types; response money strings and UTC RFC3339 dates. Nullable PATCH custom deserializer distinguishes missing/null/value; Option alone is insufficient. Reject null for nonnullable fields. Response exposes ID, draft fields, opening marker and created/updated times; no owner/deleted_at. Feature-specific list envelope adds pagination without changing shared DataEnvelope.

**Draft gap:** complete DTO fields/serde/ToSchema, nullable deserializer, ValidateInput implementations, conversions and handler bodies. Each handler extracts AuthenticatedProfile and derives owner from it; caller cannot submit ownership.

### 4.2 Handler/error behavior — same file

POST validates Idempotency-Key and returns 201 DataEnvelope for new/replayed creation. detail/PATCH return 200 DataEnvelope; DELETE returns 204 empty response. Middleware supplies fresh request IDs. No handler performs an unlocked PATCH merge. Utoipa annotations cover five paths, bearer security, fields/query/key, examples and relevant statuses.

| Error | HTTP / code |
| --- | --- |
| InvalidInput | 400 validation_error using existing field errors |
| InvalidCategory | 400 category_unavailable; hidden/missing/incompatible indistinguishable |
| NotFound | 404 not_found |
| AccountInactive / AccountClosed | 409 account_inactive / account_closed |
| SelfPersonRequired | 409 self_person_required |
| CurrencyInactive | 409 currency_inactive, including absent selected pair |
| OpeningImmutable | 409 opening_balance_immutable |
| IdempotencyConflict | 409 idempotency_conflict |
| ConcurrentChange | 409 concurrent_change |
| Storage | existing ApiError::internal (500) |

Also document/test 401 bearer and 403 profile gate, 400 extraction/query/body/header failures. Preserve existing auth error envelope conventions; do not invent new auth behavior. **Draft gap:** complete exhaustive map_error and path/key/query parsing bodies.

### 4.3 Wiring and fixtures — existing four HTTP files

```diff
// lib.rs
+mod transaction;
+use spendsense_app::transaction::Transactions;
// AppState
+    transactions: Option<Arc<Transactions>>,
// router_with_auth argument and state
+    transactions: Arc<Transactions>,
+        transactions: Some(transactions),
// protected router, before require_auth middleware
+        .merge(transaction::routes())
// router(readiness) and nontransaction test AppState literals
+        transactions: None,
```

```diff
// main.rs: before moving database into Readiness
+    let transactions = Arc::new(spendsense_app::transaction::Transactions::new(database.clone()));
// append argument in router_with_auth call
+        transactions,
```

```diff
// account.rs and category.rs: existing test AppState literals only
+            transactions: None,
```

Update both lib.rs router_with_auth test calls and every AppState literal. Add UnusedTransactions test store analogous to UnusedAccounts; use a real fake in feature tests. **Draft gap:** supply exact stub and call-site diffs; check whether the seventh service parameter triggers Clippy too_many_arguments and propose a scoped allowance if needed, without incidental state refactoring.

### 4.4 OpenAPI/README — exact two files

```diff
// docs.rs paths list
+ crate::transaction::list, crate::transaction::create,
+ crate::transaction::detail, crate::transaction::update, crate::transaction::delete
// tags
+ (name = "Transactions", description = "Caller-owned income, expenses and adjustments")
```

README adds five route statuses, positive string amount example, category/direction table, required key/replay policy, explicit-null PATCH example, encoded RFC3339 list query/paging metadata, lifecycle/opening conflicts, negative balance example and DELETE 204. Do not document transfers as shipped or commit generated spec JSON. **Draft gap:** exact README insertion and complete operation annotations/examples.

- [x] Finish and implement DTO/handler/error/serde proposals and all wiring/fixture changes.
- [x] Five operations reject missing/invalid bearer and incomplete profile.
- [x] Money stays strings; unknown fields, null semantics, invalid dates and keys are tested.
- [x] OpenAPI references resolve and reflect actual statuses/header/pagination/204 behavior.

## Stage 5 — Reconciliation, isolation and race verification

**Outcome:** meaningful tests against the real persistence boundary. Depends on stages 1–4.

**Code map / previews:** new tests/transactions.rs named database cases (5.1); existing tests/accounts.rs and tests/categories.rs regressions (5.2); HTTP transaction.rs routed tests and lib.rs auth/spec assertions (5.3); README test instructions and plan results (5.4).

### 5.1 New PostgreSQL tests/transactions.rs

Use existing owner provisioning, Accounts and seeded currencies/categories with isolated SQLx databases. Keep fixture helpers local; no unrelated infrastructure refactor. Reconcile BigDecimal values (never f64):

```text
opening +100 -> income +50 = 150 -> expense 200 = -50
-> decrease adjustment 10 = -60 -> PATCH direction increase = -40
-> PATCH expense amount 20 = 140 -> DELETE income = 90
-> repeat DELETE = 90
```

Required named tests and assertions:

- `crud_reconciles`: above sequence plus income→expense→adjustment type changes; old/new account-currency movement; invalid PATCH leaves row and both balances unchanged.
- `owner_isolation`: two-user get/list/create-reference/PATCH/move/DELETE failures; owned destination cannot authorize foreign source.
- `filters_and_pages`: combined five filters, range edges, tied timestamps, asc/desc, adjacent offsets, empty/exact limit/limit+1, foreign filters empty, opening entries visible, tombstones absent, historical inactive metadata retained.
- `idempotent_create`: simultaneous same-key/same-content one movement; different-content conflict; per-user scope; failure then successful same-key retry; equivalent scales/time offsets; replay after edit/delete original snapshot with no new financial effect.
- `precision_and_shape`: required category/direction, amount grammar/range/currency precision, trailing zeros and nullable PATCH transitions.
- `write_races`: close/deactivate vs create; inactive old pair vs edit/delete; opposing moves; simultaneous same-row moves/rediscovery. Use deterministic channels/held SQL transactions, not sleeps.
- `schema_guards`: invalid direct-SQL shapes, immutable opening, unfilled receipt commit, referenced category mutation; migrate an existing BE-08 opening dataset without reset/data loss.

**Draft gap:** write concrete Rust fixtures/bodies once final store/DTO signatures and trigger bodies are specified. The list above is not permission for unspecified implementation edits.

### 5.2 Exact existing database test changes

`tests/accounts.rs`: add mixed-ledger projection/lifecycle test; secondary nonprimary position at zero cannot become inactive and subsequently nonzero due to a competing historical edit/delete. Assert serialization outcomes and preserve existing BE-08 tests.

`tests/categories.rs`: reference category, try actual type change before/after transaction tombstone -> Referenced; same-type/name/status edits allowed. Hold category SHARE lock while editing/deactivating category; verify compatible final state. Exercise direct-SQL trigger separately from adapter lock/check sequence.

### 5.3 HTTP tests — transaction.rs and lib.rs

Feature fake verifies authenticated owner, parsed command, envelope/status/headers, error mapping and null/omission behavior. Keep balance correctness tests against PostgreSQL, not a fake.

lib.rs bearer route table adds all five methods, plus completed-profile guard coverage. Spec expectations change:

```diff
- assert_eq!(spec["paths"].as_object().unwrap().len(), 12);
+ assert_eq!(spec["paths"].as_object().unwrap().len(), 14);
- assert_eq!(operation_count, 15);
+ assert_eq!(operation_count, 20);
```

Add explicit five path/method/security/status assertions, required POST key, amount string schema, nullable/enums, pagination and DELETE no-content; do not only adjust counts. **Draft gap:** focused test code for these assertions and named fake cases.

### 5.4 Verification commands and record

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

Use existing Makefile/local PostgreSQL setup; real database tests require PostgreSQL. Record actual commands/results in plan and README instructions, including live Auth0/deployment limits. Inspect EXPLAIN ANALYZE with representative multi-year rows for owner/date and account/date/combined filters; tiny fixtures need not choose an index. No new benchmark system or dependency proposed.

- [x] Complete concrete test code proposals and implement every named scenario.
- [x] Deterministic races prove lock waits, post-wait snapshots and rollback behavior.
- [x] Existing account/category tests pass unchanged in meaning.
- [x] HTTP validation/auth/profile/schema coverage passes.
- [x] Formatting/Clippy/workspace tests pass with actual recorded database results.
- [x] Record query plan observations and offset-pagination limitations.

## Stage 6 — Product contract and verified knowledge

**Outcome:** docs match tested behavior; no speculative completion claims. Depends on stage 5.

**Code map / previews:** product requirements BE-09 resolution note; new transaction domain and five endpoint pages; existing ledger/account/category/architecture/status/API coverage revisions; knowledge INDEX six links; plan/index accurate status. Step 6.1 maps every exact documentation edit.

### 6.1 Documentation edits

New knowledge pages follow:

```markdown
# Exact route or descriptive topic

Last verified: YYYY-MM-DD

Verified behavior, failure cases and practical limits.

Sources: final source/test/migration links.
```

| Exact knowledge path | Content proposal |
| --- | --- |
| `domains/transactions/rules.md` | Type/sign/category rules, lifecycle/edit/null policies, opening immutability, locks, key canonicalization/retention/snapshot replay and concurrency limits |
| `data/tables/financial-transaction.md` | Replace adjustment-only description; category FK, nullable direction constraints, update guard, receipts, precision and preserved opening index |
| `domains/categories/rules.md` | Replace future-BE09 paragraph with verified locked compatibility/reference guard including tombstones; counts remain deferred |
| `domains/accounts/rules.md` | Mixed-ledger balance source and ordinary-write lifecycle, retaining inactive-account configuration exception |
| `architecture/components/rust-workspace.md` | Three new feature modules, service wiring, tenth migration; correct touched stale runtime paragraphs |
| `architecture/components/backend-workstream-status.md` | Verified BE-09 coverage/transaction ownership; BE-10/11 and deployed frontend checks remain pending |
| `api/documentation-coverage.md` | Five new documented operations and actual tests; retain category/reference-data gaps |
| `api/endpoints/get__v1__transactions.md` | Filters/defaults/ranges, ownership, deterministic order/paging and concurrent-offset limitation |
| `api/endpoints/post__v1__transactions.md` | Fields/201, key and original snapshot replay, validation/lifecycle/profile errors |
| `api/endpoints/get__v1__transactions__param-transactionid.md` | Complete response, opening marker, historical reads and hidden/deleted 404 |
| `api/endpoints/patch__v1__transactions__param-transactionid.md` | Omission/null/merge, moves/type changes, resulting-state validation, atomic effects/no-op timestamps |
| `api/endpoints/delete__v1__transactions__param-transactionid.md` | Tombstone/204/repeat-delete, ownership/opening/lifecycle conflicts and balance exclusion |
| `INDEX.md` | Link transaction domain under Domains and five method pages under API |

In product requirements, add a BE-09 resolution note with the agreed three rules and finalized API defaults; clarify instant date filtering does not select BE-11 reporting timezone. Plan and plans INDEX record accurate status, verification and small deviations.

- [x] Fill exact new/revised pages with tested behavior and actual verification dates.
- [x] Every page cites current code/tests and states unverified deployed checks.
- [x] Index reaches every new page; relative links resolve.
- [x] README/OpenAPI/product/knowledge use the same field names and rules.
- [x] Mark implementation complete only after every required implementation and check passes.

## Draft exit and final review

Before Ready for review:

- [x] Review recommended category/move/pagination/replay defaults alongside the agreed rules.
- [x] Complete trigger bodies and prove category post-lock visibility.
- [x] Complete all missing Rust methods/types/DTOs/deserializer/store code and focused wiring/test/doc diffs. Each authorized edit must have concrete code, not only an algorithm.
- [x] Resolve seventh router parameter lint without unrelated refactoring.
- [x] Recheck code state and align all proposals with the single inventory.

Implementation acceptance:

- [x] Five routes enforce owner/profile boundaries and all mutation/reconciliation scenarios pass.
- [x] Combined filters and both deterministic sorts/page boundaries pass.
- [x] Retries produce one movement and original snapshot replay, including concurrent attempts.
- [x] Historical category and opening audit protections pass.
- [x] Migration preserves existing data; no database reset needed.
- [x] Workspace checks and knowledge refresh complete; report/frontend/deployment limits remain explicit.

Risks/tradeoffs: indefinite receipts grow storage; offset pages shift during concurrent mutations; PATCH uses last committed edit rather than a version precondition; ordered parent locks serialize same-account writes. After income/expense exist, rolling back only the binary to the adjustment-only balance query is unsafe. Prefer a forward correction; do not drop historical rows/schema as a rollback shortcut.

Implementation must stay within documented paths/behavior. Record only small behavior-preserving deviations in listed code areas; material changes require replanning and agreement. This Draft is not yet an implementation authorization.

## Implementation notes

Planning inspected code and knowledge only; no runtime checks were run.

### Deviations

| Date | Stage and step | Planned code | Actual code | Reason | Verification |
| --- | --- | --- | --- | --- | --- |
| 2026-11-12 | 1 / BE08 regression fixture | Directly delete opening in fixture | Temporarily disable/enable BE09 guard inside fixture transaction to simulate legacy tombstone | Preserve old tombstone balance/index coverage under new opening immutability | Seven account database tests pass |
| 2026-11-12 | 2–5 / Rust and schemas | Proposed imports/formatting and enum attributes | Required imports, rustfmt, derived Default and Utoipa schema_with enum builders | Compiler/Clippy-required equivalents; unchanged domain behavior | HTTP library/binary Clippy and all-target app/PostgreSQL Clippy pass; HTTP test build pending fixtures |


## Implementation revision — 2026-11-12

The user requested implementation after receiving the recommended defaults. Adopt the full defaults above. The following concrete source proposals close the Draft code gaps and are the implementation boundary; earlier Draft-gap text is historical and superseded by this appendix. One narrow Clippy too_many_arguments allowance keeps router wiring compatible without restructuring unrelated services. Existing stage maps and the exact inventory remain applicable. Tests use held database transactions and observed lock waits. Rust imports/formatting and compiler-driven equivalent syntax may be adjusted as recorded small deviations. Documentation content is specified by stage 6 and the contract above; README additions use that exact contract.

New application types own their command strings and decimal values. Ports use async Result methods so persistence returns domain errors. PostgreSQL helpers borrow a SQLx transaction until commit, ensuring validation locks survive every write. HTTP serde Input distinguishes absent fields from explicit null and delegates final state validation to the locked application merge. Database receipts retain a row snapshot, while current request middleware supplies fresh headers.

### Concrete proposal: crates/spendsense-postgres/migrations/20261112000002_transactions.sql

```sql
INSERT INTO transaction_type(code) VALUES ('income'), ('expense');
ALTER TABLE financial_transaction
    DROP CONSTRAINT financial_transaction_type_check,
    ALTER COLUMN adjustment_direction DROP NOT NULL,
    ADD COLUMN category_id BIGINT REFERENCES category(id),
    ADD CONSTRAINT transaction_direction_shape CHECK (
        (type='adjustment' AND adjustment_direction IS NOT NULL)
        OR (type IN ('income','expense') AND adjustment_direction IS NULL)),
    ADD CONSTRAINT transaction_category_shape CHECK (
        (type IN ('income','expense') AND category_id IS NOT NULL)
        OR (type='adjustment' AND category_id IS NULL)),
    ADD CONSTRAINT transaction_opening_shape CHECK (NOT is_opening_balance OR type='adjustment');
CREATE INDEX financial_transaction_live_date_idx ON financial_transaction(transaction_date DESC,id DESC) WHERE deleted_at IS NULL;
CREATE INDEX financial_transaction_live_account_date_idx ON financial_transaction(account_id,transaction_date DESC,id DESC) WHERE deleted_at IS NULL;
CREATE INDEX financial_transaction_live_currency_date_idx ON financial_transaction(currency_id,transaction_date DESC,id DESC) WHERE deleted_at IS NULL;
CREATE INDEX financial_transaction_live_type_date_idx ON financial_transaction(type,transaction_date DESC,id DESC) WHERE deleted_at IS NULL;
CREATE INDEX financial_transaction_category_idx ON financial_transaction(category_id);

CREATE TABLE transaction_create_receipt (
    user_id BIGINT NOT NULL REFERENCES app_user(id),
    key VARCHAR(128) NOT NULL CHECK (key ~ '^[A-Za-z0-9_.:-]+$'),
    request JSONB NOT NULL,
    transaction_id BIGINT REFERENCES financial_transaction(id),
    snapshot JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY(user_id,key),
    CHECK ((transaction_id IS NULL) = (snapshot IS NULL))
);
CREATE FUNCTION guard_completed_receipt() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS (SELECT 1 FROM transaction_create_receipt
        WHERE user_id=NEW.user_id AND key=NEW.key AND (transaction_id IS NULL OR snapshot IS NULL)) THEN
        RAISE EXCEPTION 'Incomplete transaction receipt' USING ERRCODE='23514', CONSTRAINT='receipt_incomplete';
    END IF;
    RETURN NULL;
END $$;
CREATE CONSTRAINT TRIGGER transaction_receipt_complete
    AFTER INSERT OR UPDATE ON transaction_create_receipt DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION guard_completed_receipt();

DROP TRIGGER financial_transaction_insert_guard ON financial_transaction;
DROP FUNCTION guard_transaction_insert();
CREATE FUNCTION guard_transaction_write() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    parent BIGINT; old_parent BIGINT; owner BIGINT; state TEXT;
    pair_state TEXT; places SMALLINT; category_kind TEXT; category_state TEXT;
    retained_category BOOLEAN := false;
BEGIN
    IF TG_OP='UPDATE' THEN
        IF OLD.is_opening_balance OR OLD.is_opening_balance IS DISTINCT FROM NEW.is_opening_balance THEN
            RAISE EXCEPTION 'Opening entries are immutable' USING ERRCODE='23514',CONSTRAINT='transaction_opening_immutable';
        END IF;
        IF OLD.deleted_at IS NOT NULL THEN
            RAISE EXCEPTION 'Deleted entries are immutable' USING ERRCODE='23514',CONSTRAINT='transaction_deleted';
        END IF;
        old_parent := OLD.account_id;
        retained_category := OLD.category_id IS NOT DISTINCT FROM NEW.category_id AND OLD.type=NEW.type;
    END IF;
    FOR parent IN SELECT DISTINCT v FROM unnest(ARRAY[old_parent,NEW.account_id]) AS x(v)
        WHERE v IS NOT NULL ORDER BY v LOOP
        SELECT status INTO state FROM account WHERE id=parent AND deleted_at IS NULL FOR UPDATE;
        IF state IS NULL OR state='closed' OR (state<>'active' AND NOT (TG_OP='INSERT' AND NEW.is_opening_balance)) THEN
            RAISE EXCEPTION 'Account is not writable' USING ERRCODE='23514',CONSTRAINT='transaction_account_state';
        END IF;
    END LOOP;
    IF TG_OP='UPDATE' THEN
        PERFORM 1 FROM account_currency WHERE account_id=OLD.account_id AND currency_id=OLD.currency_id
            AND status='active' AND deleted_at IS NULL;
        IF NOT FOUND THEN
            RAISE EXCEPTION 'Old position is inactive' USING ERRCODE='23514',CONSTRAINT='transaction_currency_state';
        END IF;
    END IF;
    SELECT ac.status,c.decimal_places INTO pair_state,places
        FROM account_currency ac JOIN currency c ON c.id=ac.currency_id
        WHERE ac.account_id=NEW.account_id AND ac.currency_id=NEW.currency_id AND ac.deleted_at IS NULL
        FOR SHARE OF c;
    IF pair_state IS DISTINCT FROM 'active' THEN
        RAISE EXCEPTION 'Position is inactive' USING ERRCODE='23514',CONSTRAINT='transaction_currency_state';
    END IF;
    IF NEW.amount<>trunc(NEW.amount,places) THEN
        RAISE EXCEPTION 'Currency precision exceeded' USING ERRCODE='23514',CONSTRAINT='transaction_precision';
    END IF;
    IF NEW.category_id IS NOT NULL THEN
        SELECT p.user_id INTO owner FROM account a JOIN person p ON p.id=a.person_id WHERE a.id=NEW.account_id;
        SELECT type,status INTO category_kind,category_state FROM category
            WHERE id=NEW.category_id AND deleted_at IS NULL AND (is_system OR user_id=owner) FOR SHARE;
        IF category_kind IS DISTINCT FROM NEW.type OR (NOT retained_category AND category_state IS DISTINCT FROM 'active') THEN
            RAISE EXCEPTION 'Category is unavailable' USING ERRCODE='23514',CONSTRAINT='transaction_category_unavailable';
        END IF;
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER financial_transaction_write_guard BEFORE INSERT OR UPDATE ON financial_transaction
    FOR EACH ROW EXECUTE FUNCTION guard_transaction_write();

-- VOLATILE PL/pgSQL queries take fresh READ COMMITTED snapshots. The adapter also
-- explicitly locks first, then checks in a separate statement after any lock wait.
CREATE FUNCTION guard_category_transaction_type() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.type IS DISTINCT FROM OLD.type AND EXISTS (
        SELECT 1 FROM financial_transaction WHERE category_id=OLD.id) THEN
        RAISE EXCEPTION 'Historically referenced category cannot change type'
            USING ERRCODE='23514',CONSTRAINT='category_type_referenced';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER category_transaction_type_guard BEFORE UPDATE OF type ON category
    FOR EACH ROW EXECUTE FUNCTION guard_category_transaction_type();

```

### Concrete proposal: crates/spendsense-app/src/transaction.rs

```rust
use async_trait::async_trait;
use bigdecimal::{BigDecimal, Zero};
use chrono::{DateTime, Utc};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransactionType { Income, Expense, Adjustment }
impl TransactionType {
    pub fn as_str(self) -> &'static str { match self { Self::Income=>"income", Self::Expense=>"expense", Self::Adjustment=>"adjustment" } }
    pub fn parse(s: &str) -> Result<Self, TransactionError> { match s { "income"=>Ok(Self::Income), "expense"=>Ok(Self::Expense), "adjustment"=>Ok(Self::Adjustment), _=>Err(TransactionError::InvalidInput) } }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdjustmentDirection { Increase, Decrease }
impl AdjustmentDirection {
    pub fn as_str(self) -> &'static str { match self { Self::Increase=>"increase", Self::Decrease=>"decrease" } }
    pub fn parse(s: &str) -> Result<Self, TransactionError> { match s { "increase"=>Ok(Self::Increase), "decrease"=>Ok(Self::Decrease), _=>Err(TransactionError::InvalidInput) } }
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum NullablePatch<T> { #[default] Keep, Set(Option<T>) }
impl<T> NullablePatch<T> {
    fn apply(self, value: &mut Option<T>) { if let Self::Set(v)=self { *value=v; } }
    pub fn is_keep(&self) -> bool { matches!(self, Self::Keep) }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransactionDraft {
    pub account_id: i64, pub currency_id: i64, pub kind: TransactionType,
    pub category_id: Option<i64>, pub adjustment_direction: Option<AdjustmentDirection>,
    pub amount: BigDecimal, pub transaction_date: DateTime<Utc>,
    pub description: String, pub notes: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transaction {
    pub id: i64, pub fields: TransactionDraft, pub is_opening_balance: bool,
    pub created_at: DateTime<Utc>, pub updated_at: DateTime<Utc>,
}
#[derive(Clone, Debug, Default)]
pub struct TransactionPatch {
    pub account_id: Option<i64>, pub currency_id: Option<i64>, pub kind: Option<TransactionType>,
    pub category_id: NullablePatch<i64>, pub adjustment_direction: NullablePatch<AdjustmentDirection>,
    pub amount: Option<BigDecimal>, pub transaction_date: Option<DateTime<Utc>>,
    pub description: Option<String>, pub notes: NullablePatch<String>,
}
impl TransactionPatch {
    pub fn validate(&self) -> Result<(), TransactionError> {
        if self.account_id.is_none() && self.currency_id.is_none() && self.kind.is_none()
            && self.category_id.is_keep() && self.adjustment_direction.is_keep() && self.amount.is_none()
            && self.transaction_date.is_none() && self.description.is_none() && self.notes.is_keep() {
            return Err(TransactionError::InvalidInput);
        }
        if self.account_id.is_some_and(|i|i<=0) || self.currency_id.is_some_and(|i|i<=0)
            || matches!(self.category_id,NullablePatch::Set(Some(i)) if i<=0) {
            return Err(TransactionError::InvalidInput);
        }
        if let Some(a)=&self.amount { validate_amount(a,4)?; }
        if let Some(s)=&self.description { crate::account::normalize_text(s,300).map_err(|_|TransactionError::InvalidInput)?; }
        if let NullablePatch::Set(Some(s))=&self.notes { validate_notes(s)?; }
        Ok(())
    }
    pub fn apply_to(self, mut current: TransactionDraft) -> Result<TransactionDraft, TransactionError> {
        self.validate()?;
        if let Some(v)=self.account_id { current.account_id=v; }
        if let Some(v)=self.currency_id { current.currency_id=v; }
        if let Some(v)=self.kind { current.kind=v; }
        if let Some(v)=self.amount { current.amount=v; }
        if let Some(v)=self.transaction_date { current.transaction_date=v; }
        if let Some(v)=self.description { current.description=v; }
        self.category_id.apply(&mut current.category_id);
        self.adjustment_direction.apply(&mut current.adjustment_direction);
        self.notes.apply(&mut current.notes);
        normalize_draft(current)
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub enum DateSort { #[default] Desc, Asc }
#[derive(Clone, Debug)]
pub struct TransactionFilter {
    pub account_id: Option<i64>, pub currency_id: Option<i64>, pub category_id: Option<i64>,
    pub kind: Option<TransactionType>, pub from: Option<DateTime<Utc>>, pub to: Option<DateTime<Utc>>,
    pub limit: i64, pub offset: i64, pub sort: DateSort,
}
impl Default for TransactionFilter {
    fn default()->Self { Self { account_id:None,currency_id:None,category_id:None,kind:None,from:None,to:None,limit:50,offset:0,sort:DateSort::Desc } }
}
impl TransactionFilter {
    pub fn validate(&self)->Result<(),TransactionError> {
        if [self.account_id,self.currency_id,self.category_id].into_iter().flatten().any(|id|id<=0)
            || !(1..=100).contains(&self.limit) || self.offset<0
            || matches!((self.from,self.to),(Some(a),Some(b)) if a>=b) {
            return Err(TransactionError::InvalidInput);
        }
        Ok(())
    }
}
#[derive(Clone, Debug)]
pub struct TransactionPage { pub items:Vec<Transaction>,pub limit:i64,pub offset:i64,pub has_more:bool }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransactionError {
    Storage, NotFound, InvalidInput, AccountInactive, AccountClosed, SelfPersonRequired,
    CurrencyInactive, InvalidCategory, OpeningImmutable, IdempotencyConflict, ConcurrentChange,
}
#[async_trait]
pub trait TransactionStore: Send+Sync {
    async fn list(&self,owner:i64,filter:TransactionFilter)->Result<TransactionPage,TransactionError>;
    async fn get(&self,owner:i64,id:i64)->Result<Option<Transaction>,TransactionError>;
    async fn create(&self,owner:i64,key:&str,draft:TransactionDraft)->Result<Transaction,TransactionError>;
    async fn update(&self,owner:i64,id:i64,patch:TransactionPatch)->Result<Transaction,TransactionError>;
    async fn delete(&self,owner:i64,id:i64)->Result<(),TransactionError>;
}
pub fn validate_key(key:&str)->Result<(),TransactionError> {
    if key.is_empty() || key.len()>128 || !key.bytes().all(|b|b.is_ascii_alphanumeric() || b"-_.:".contains(&b)) { return Err(TransactionError::InvalidInput); }
    Ok(())
}
pub fn validate_amount(v:&BigDecimal,places:i16)->Result<(),TransactionError> {
    if v<=&BigDecimal::zero() { return Err(TransactionError::InvalidInput); }
    crate::account::validate_money(v,places).map_err(|_|TransactionError::InvalidInput)
}
fn validate_notes(s:&str)->Result<(),TransactionError> {
    if s.chars().count()>4000 || s.contains('\0') { Err(TransactionError::InvalidInput) } else { Ok(()) }
}
pub fn normalize_draft(mut v:TransactionDraft)->Result<TransactionDraft,TransactionError> {
    if v.account_id<=0 || v.currency_id<=0 || v.category_id.is_some_and(|id|id<=0) { return Err(TransactionError::InvalidInput); }
    validate_amount(&v.amount,4)?;
    match v.kind {
        TransactionType::Adjustment if v.category_id.is_none() && v.adjustment_direction.is_some()=>{},
        TransactionType::Income|TransactionType::Expense if v.category_id.is_some() && v.adjustment_direction.is_none()=>{},
        _=>return Err(TransactionError::InvalidInput),
    }
    v.description=crate::account::normalize_text(&v.description,300).map_err(|_|TransactionError::InvalidInput)?;
    if let Some(s)=&v.notes { validate_notes(s)?; }
    Ok(v)
}
pub struct Transactions { store:Arc<dyn TransactionStore> }
impl Transactions {
    pub fn new(store:Arc<dyn TransactionStore>)->Self { Self { store } }
    pub async fn list(&self,owner:i64,f:TransactionFilter)->Result<TransactionPage,TransactionError> { f.validate()?; self.store.list(owner,f).await }
    pub async fn get(&self,owner:i64,id:i64)->Result<Transaction,TransactionError> { valid_id(id)?; self.store.get(owner,id).await?.ok_or(TransactionError::NotFound) }
    pub async fn create(&self,owner:i64,key:&str,v:TransactionDraft)->Result<Transaction,TransactionError> { validate_key(key)?; self.store.create(owner,key,normalize_draft(v)?).await }
    pub async fn update(&self,owner:i64,id:i64,p:TransactionPatch)->Result<Transaction,TransactionError> { valid_id(id)?; p.validate()?; self.store.update(owner,id,p).await }
    pub async fn delete(&self,owner:i64,id:i64)->Result<(),TransactionError> { valid_id(id)?; self.store.delete(owner,id).await }
}
fn valid_id(id:i64)->Result<(),TransactionError> { if id>0 {Ok(())}else{Err(TransactionError::InvalidInput)} }

#[cfg(test)]
mod tests {
    use super::*;
    fn draft()->TransactionDraft { TransactionDraft { account_id:1,currency_id:1,kind:TransactionType::Expense,category_id:Some(1),adjustment_direction:None,amount:BigDecimal::from(2),transaction_date:DateTime::parse_from_rfc3339("2026-11-12T10:00:00-06:00").unwrap().to_utc(),description:" Lunch ".into(),notes:None } }
    #[test]
    fn shapes_and_patch_merge() {
        let d=draft(); assert_eq!(normalize_draft(d.clone()).unwrap().description,"Lunch");
        assert!(TransactionPatch::default().validate().is_err());
        assert!(TransactionPatch {kind:Some(TransactionType::Adjustment),..Default::default()}.apply_to(d.clone()).is_err());
        let a=TransactionPatch {kind:Some(TransactionType::Adjustment),category_id:NullablePatch::Set(None),adjustment_direction:NullablePatch::Set(Some(AdjustmentDirection::Decrease)),..Default::default()}.apply_to(d.clone()).unwrap();
        assert_eq!(a.category_id,None);
        for kind in [TransactionType::Income,TransactionType::Expense,TransactionType::Adjustment] {
            for category in [None,Some(1)] { for direction in [None,Some(AdjustmentDirection::Increase),Some(AdjustmentDirection::Decrease)] {
                let mut v=d.clone();v.kind=kind;v.category_id=category;v.adjustment_direction=direction;
                assert_eq!(normalize_draft(v).is_ok(), if kind==TransactionType::Adjustment {category.is_none()&&direction.is_some()} else {category.is_some()&&direction.is_none()});
            } }
        }
        assert_eq!(TransactionType::parse("transfer_in"),Err(TransactionError::InvalidInput));
    }
    #[test]
    fn boundaries() {
        use crate::account::parse_money;
        for raw in ["0","-1","1000000000000000","1.00001","1e2","+2"] { assert!(parse_money(raw).ok().is_none_or(|v|validate_amount(&v,4).is_err())); }
        assert!(validate_amount(&parse_money("1.2300").unwrap(),2).is_ok());
        assert!(validate_amount(&parse_money("1.234").unwrap(),2).is_err());
        for k in ["","has space","é","x\n"] { assert!(validate_key(k).is_err()); }
        assert!(validate_key(&"a".repeat(128)).is_ok());assert!(validate_key(&"a".repeat(129)).is_err());
        assert!(TransactionFilter {limit:101,..Default::default()}.validate().is_err());
        assert!(TransactionFilter {offset:-1,..Default::default()}.validate().is_err());
        let mut d=draft();d.description="é".repeat(300); assert!(normalize_draft(d.clone()).is_ok());d.description.push('x');assert!(normalize_draft(d).is_err());
        let mut d=draft();d.notes=Some("line\nline".into());assert!(normalize_draft(d.clone()).is_ok());d.notes=Some("\0".into());assert!(normalize_draft(d).is_err());
    }
}

```

### Concrete proposal: crates/spendsense-postgres/src/transaction.rs

```rust
use crate::Postgres;
use async_trait::async_trait;
use bigdecimal::BigDecimal;
use chrono::{DateTime,Utc};
use spendsense_app::transaction::*;
use sqlx::{Postgres as Pg,Transaction as Tx};

type Row=(i64,i64,i64,String,Option<i64>,Option<String>,BigDecimal,DateTime<Utc>,String,Option<String>,bool,DateTime<Utc>,DateTime<Utc>);
const FIELDS:&str="ft.id,ft.account_id,ft.currency_id,ft.type,ft.category_id,ft.adjustment_direction,ft.amount,ft.transaction_date,ft.description,ft.notes,ft.is_opening_balance,ft.created_at,ft.updated_at";
const OWNED:&str="FROM financial_transaction ft JOIN account a ON a.id=ft.account_id JOIN person p ON p.id=a.person_id WHERE p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL";
fn decode(r:Row)->Result<Transaction,TransactionError> {
    Ok(Transaction {id:r.0,fields:TransactionDraft {account_id:r.1,currency_id:r.2,kind:TransactionType::parse(&r.3).map_err(|_|TransactionError::Storage)?,category_id:r.4,adjustment_direction:r.5.as_deref().map(AdjustmentDirection::parse).transpose().map_err(|_|TransactionError::Storage)?,amount:r.6,transaction_date:r.7,description:r.8,notes:r.9},is_opening_balance:r.10,created_at:r.11,updated_at:r.12})
}
fn storage(e:sqlx::Error)->TransactionError {
    match e.as_database_error().and_then(|e|e.constraint()) {
        Some("transaction_opening_immutable")=>TransactionError::OpeningImmutable,
        Some("transaction_currency_state")=>TransactionError::CurrencyInactive,
        Some("transaction_category_unavailable")=>TransactionError::InvalidCategory,
        Some("transaction_precision"|"transaction_category_shape"|"transaction_direction_shape")=>TransactionError::InvalidInput,
        Some("transaction_account_state")=>TransactionError::AccountInactive,
        _=>TransactionError::Storage,
    }
}
async fn lock_accounts(tx:&mut Tx<'_,Pg>,owner:i64,ids:&[i64])->Result<(),TransactionError> {
    let mut ids=ids.to_vec();ids.sort_unstable();ids.dedup();
    for id in ids {
        let state:Option<String>=sqlx::query_scalar("SELECT a.status FROM account a JOIN person p ON p.id=a.person_id WHERE a.id=$2 AND p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL FOR UPDATE OF a")
            .bind(owner).bind(id).fetch_optional(&mut **tx).await.map_err(storage)?;
        match state.as_deref() {None=>return Err(TransactionError::NotFound),Some("closed")=>return Err(TransactionError::AccountClosed),Some("active")=>{},_=>return Err(TransactionError::AccountInactive)}
        let active:Option<i64>=sqlx::query_scalar("SELECT p.id FROM person p JOIN account a ON a.person_id=p.id WHERE a.id=$1 AND p.is_self AND p.status='active' AND p.deleted_at IS NULL FOR SHARE OF p")
            .bind(id).fetch_optional(&mut **tx).await.map_err(storage)?;
        active.ok_or(TransactionError::SelfPersonRequired)?;
    }
    Ok(())
}
async fn position(tx:&mut Tx<'_,Pg>,v:&TransactionDraft)->Result<(),TransactionError> {
    let places:Option<i16>=sqlx::query_scalar("SELECT c.decimal_places FROM account_currency ac JOIN currency c ON c.id=ac.currency_id WHERE ac.account_id=$1 AND ac.currency_id=$2 AND ac.status='active' AND ac.deleted_at IS NULL FOR SHARE OF c")
        .bind(v.account_id).bind(v.currency_id).fetch_optional(&mut **tx).await.map_err(storage)?;
    validate_amount(&v.amount,places.ok_or(TransactionError::CurrencyInactive)?)
}
async fn category(tx:&mut Tx<'_,Pg>,owner:i64,v:&TransactionDraft,old:Option<&TransactionDraft>)->Result<(),TransactionError> {
    if let Some(id)=v.category_id {
        let row:Option<(String,String)>=sqlx::query_as("SELECT type,status FROM category WHERE id=$1 AND deleted_at IS NULL AND (is_system OR user_id=$2) FOR SHARE")
            .bind(id).bind(owner).fetch_optional(&mut **tx).await.map_err(storage)?;
        let (kind,state)=row.ok_or(TransactionError::InvalidCategory)?;
        let retained=old.is_some_and(|o|o.category_id==v.category_id && o.kind==v.kind);
        if kind!=v.kind.as_str() || (!retained&&state!="active") {return Err(TransactionError::InvalidCategory);}
    }
    Ok(())
}
// All nullable inputs are explicit JSON null; normalized money/time compare semantically.
const REQUEST:&str="jsonb_build_object('account_id',$3::bigint,'currency_id',$4::bigint,'type',$5::text,'category_id',$6::bigint,'adjustment_direction',$7::text,'amount',$8::text,'transaction_date',$9::text,'description',$10::text,'notes',$11::text)";
async fn reserve(tx:&mut Tx<'_,Pg>,owner:i64,key:&str,v:&TransactionDraft)->Result<Option<Transaction>,TransactionError> {
    let amount=v.amount.normalized().to_plain_string();let date=v.transaction_date.to_rfc3339();
    let inserted=sqlx::query(&format!("INSERT INTO transaction_create_receipt(user_id,key,request) VALUES($1,$2,{REQUEST}) ON CONFLICT(user_id,key) DO NOTHING"))
        .bind(owner).bind(key).bind(v.account_id).bind(v.currency_id).bind(v.kind.as_str()).bind(v.category_id).bind(v.adjustment_direction.map(AdjustmentDirection::as_str)).bind(&amount).bind(&date).bind(&v.description).bind(&v.notes)
        .execute(&mut **tx).await.map_err(storage)?.rows_affected();
    if inserted==1 {return Ok(None);}
    let same:bool=sqlx::query_scalar(&format!("SELECT request={REQUEST} FROM transaction_create_receipt WHERE user_id=$1 AND key=$2"))
        .bind(owner).bind(key).bind(v.account_id).bind(v.currency_id).bind(v.kind.as_str()).bind(v.category_id).bind(v.adjustment_direction.map(AdjustmentDirection::as_str)).bind(amount).bind(date).bind(&v.description).bind(&v.notes)
        .fetch_one(&mut **tx).await.map_err(storage)?;
    if !same {return Err(TransactionError::IdempotencyConflict);}
    let r:Row=sqlx::query_as(&format!("SELECT {FIELDS} FROM transaction_create_receipt r CROSS JOIN LATERAL jsonb_populate_record(NULL::financial_transaction,r.snapshot) ft WHERE r.user_id=$1 AND r.key=$2"))
        .bind(owner).bind(key).fetch_one(&mut **tx).await.map_err(storage)?;
    Ok(Some(decode(r)?))
}
#[async_trait]
impl TransactionStore for Postgres {
    async fn list(&self,owner:i64,f:TransactionFilter)->Result<TransactionPage,TransactionError> {
        f.validate()?;
        let sort=match f.sort {DateSort::Desc=>"DESC",DateSort::Asc=>"ASC"};
        let rows:Vec<Row>=sqlx::query_as(&format!("SELECT {FIELDS} {OWNED} AND ft.deleted_at IS NULL
            AND ($2::bigint IS NULL OR ft.account_id=$2) AND ($3::bigint IS NULL OR ft.currency_id=$3)
            AND ($4::bigint IS NULL OR ft.category_id=$4) AND ($5::text IS NULL OR ft.type=$5)
            AND ($6::timestamptz IS NULL OR ft.transaction_date >= $6) AND ($7::timestamptz IS NULL OR ft.transaction_date < $7)
            ORDER BY ft.transaction_date {sort},ft.id {sort} LIMIT $8 OFFSET $9"))
            .bind(owner).bind(f.account_id).bind(f.currency_id).bind(f.category_id).bind(f.kind.map(TransactionType::as_str)).bind(f.from).bind(f.to).bind(f.limit+1).bind(f.offset)
            .fetch_all(&self.pool).await.map_err(storage)?;
        let mut items:Vec<_>=rows.into_iter().map(decode).collect::<Result<_,_>>()?;
        let has_more=items.len()>f.limit as usize;items.truncate(f.limit as usize);
        Ok(TransactionPage {items,limit:f.limit,offset:f.offset,has_more})
    }
    async fn get(&self,owner:i64,id:i64)->Result<Option<Transaction>,TransactionError> {
        let r:Option<Row>=sqlx::query_as(&format!("SELECT {FIELDS} {OWNED} AND ft.id=$2 AND ft.deleted_at IS NULL"))
            .bind(owner).bind(id).fetch_optional(&self.pool).await.map_err(storage)?;
        r.map(decode).transpose()
    }
    async fn create(&self,owner:i64,key:&str,v:TransactionDraft)->Result<Transaction,TransactionError> {
        validate_key(key)?;let v=normalize_draft(v)?;
        let mut tx=self.pool.begin().await.map_err(storage)?;
        if let Some(replay)=reserve(&mut tx,owner,key,&v).await? { tx.commit().await.map_err(storage)?;return Ok(replay); }
        lock_accounts(&mut tx,owner,&[v.account_id]).await?;
        position(&mut tx,&v).await?;category(&mut tx,owner,&v,None).await?;
        let r:Row=sqlx::query_as(&format!("INSERT INTO financial_transaction AS ft(account_id,currency_id,type,category_id,adjustment_direction,amount,transaction_date,description,notes) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9) RETURNING {FIELDS}"))
            .bind(v.account_id).bind(v.currency_id).bind(v.kind.as_str()).bind(v.category_id).bind(v.adjustment_direction.map(AdjustmentDirection::as_str)).bind(&v.amount).bind(v.transaction_date).bind(&v.description).bind(&v.notes)
            .fetch_one(&mut *tx).await.map_err(storage)?;
        sqlx::query("UPDATE transaction_create_receipt r SET transaction_id=ft.id,snapshot=to_jsonb(ft) FROM financial_transaction ft WHERE r.user_id=$1 AND r.key=$2 AND ft.id=$3")
            .bind(owner).bind(key).bind(r.0).execute(&mut *tx).await.map_err(storage)?;
        let result=decode(r)?;tx.commit().await.map_err(storage)?;Ok(result)
    }
    async fn update(&self,owner:i64,id:i64,p:TransactionPatch)->Result<Transaction,TransactionError> {
        p.validate()?;
        for _ in 0..3 {
            let mut tx=self.pool.begin().await.map_err(storage)?;
            let discovered:Option<i64>=sqlx::query_scalar(&format!("SELECT ft.account_id {OWNED} AND ft.id=$2 AND ft.deleted_at IS NULL"))
                .bind(owner).bind(id).fetch_optional(&mut *tx).await.map_err(storage)?;
            let source=discovered.ok_or(TransactionError::NotFound)?;
            lock_accounts(&mut tx,owner,&[source,p.account_id.unwrap_or(source)]).await?;
            let r:Option<Row>=sqlx::query_as(&format!("SELECT {FIELDS} {OWNED} AND ft.id=$2 AND ft.deleted_at IS NULL FOR UPDATE OF ft"))
                .bind(owner).bind(id).fetch_optional(&mut *tx).await.map_err(storage)?;
            let current=decode(r.ok_or(TransactionError::NotFound)?)?;
            if current.fields.account_id!=source {tx.rollback().await.map_err(storage)?;continue;}
            if current.is_opening_balance {return Err(TransactionError::OpeningImmutable);}
            let next=p.clone().apply_to(current.fields.clone())?;
            position(&mut tx,&current.fields).await?;position(&mut tx,&next).await?;
            category(&mut tx,owner,&next,Some(&current.fields)).await?;
            if next==current.fields {tx.commit().await.map_err(storage)?;return Ok(current);}
            let r:Row=sqlx::query_as(&format!("UPDATE financial_transaction ft SET account_id=$2,currency_id=$3,type=$4,category_id=$5,adjustment_direction=$6,amount=$7,transaction_date=$8,description=$9,notes=$10,updated_at=now() WHERE ft.id=$1 RETURNING {FIELDS}"))
                .bind(id).bind(next.account_id).bind(next.currency_id).bind(next.kind.as_str()).bind(next.category_id).bind(next.adjustment_direction.map(AdjustmentDirection::as_str)).bind(next.amount).bind(next.transaction_date).bind(next.description).bind(next.notes)
                .fetch_one(&mut *tx).await.map_err(storage)?;
            let result=decode(r)?;tx.commit().await.map_err(storage)?;return Ok(result);
        }
        Err(TransactionError::ConcurrentChange)
    }
    async fn delete(&self,owner:i64,id:i64)->Result<(),TransactionError> {
        for _ in 0..3 {
            let mut tx=self.pool.begin().await.map_err(storage)?;
            let discovery:Option<(i64,bool)>=sqlx::query_as(&format!("SELECT ft.account_id,ft.deleted_at IS NOT NULL {OWNED} AND ft.id=$2"))
                .bind(owner).bind(id).fetch_optional(&mut *tx).await.map_err(storage)?;
            let (source,deleted)=discovery.ok_or(TransactionError::NotFound)?;
            if deleted {tx.commit().await.map_err(storage)?;return Ok(());}
            // Lock parents even if no longer active, then recheck tombstone before lifecycle.
            let found:Option<i64>=sqlx::query_scalar("SELECT a.id FROM account a JOIN person p ON p.id=a.person_id WHERE a.id=$2 AND p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL FOR UPDATE OF a")
                .bind(owner).bind(source).fetch_optional(&mut *tx).await.map_err(storage)?;
            found.ok_or(TransactionError::NotFound)?;
            let r:Option<(i64,bool)>=sqlx::query_as(&format!("SELECT ft.account_id,ft.deleted_at IS NOT NULL {OWNED} AND ft.id=$2 FOR UPDATE OF ft"))
                .bind(owner).bind(id).fetch_optional(&mut *tx).await.map_err(storage)?;
            let (actual,deleted)=r.ok_or(TransactionError::NotFound)?;
            if actual!=source {tx.rollback().await.map_err(storage)?;continue;}
            if deleted {tx.commit().await.map_err(storage)?;return Ok(());}
            lock_accounts(&mut tx,owner,&[source]).await?;
            let row:Row=sqlx::query_as(&format!("SELECT {FIELDS} FROM financial_transaction ft WHERE ft.id=$1"))
                .bind(id).fetch_one(&mut *tx).await.map_err(storage)?;
            let current=decode(row)?;
            if current.is_opening_balance {return Err(TransactionError::OpeningImmutable);}
            position(&mut tx,&current.fields).await?;
            sqlx::query("UPDATE financial_transaction SET deleted_at=now(),updated_at=now() WHERE id=$1")
                .bind(id).execute(&mut *tx).await.map_err(storage)?;
            tx.commit().await.map_err(storage)?;return Ok(());
        }
        Err(TransactionError::ConcurrentChange)
    }
}

```

### Concrete proposal: crates/spendsense-http/src/transaction.rs

```rust
use crate::{AppState,auth::AuthenticatedProfile,error::{ApiError,DataEnvelope,FieldError,RequestId},validation::{ValidateInput,ValidatedJson}};
use axum::{Extension,Json,Router,extract::{Path,Query,State,rejection::QueryRejection},http::{HeaderMap,StatusCode},routing::get};
use chrono::{DateTime,Utc};
use serde::{Deserialize,Deserializer,Serialize};
use spendsense_app::{account::parse_money,transaction::*};
use std::sync::Arc;

pub(crate) fn routes()->Router<Arc<AppState>> {
    Router::new().route("/v1/transactions",get(list).post(create))
        .route("/v1/transactions/{transactionId}",get(detail).patch(update).delete(delete))
}
#[derive(Clone,Deserialize,utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct CreateTransaction {
    account_id:i64,currency_id:i64,
    #[serde(rename="type")]
    #[schema(value_type=String,enum_values("income","expense","adjustment"))]
    kind:String,
    category_id:Option<i64>,
    #[schema(value_type=Option<String>,enum_values("increase","decrease"))]
    adjustment_direction:Option<String>,
    #[schema(example="123.45")]
    amount:String,
    #[schema(example="2026-11-12T10:00:00-06:00")]
    transaction_date:String,
    description:String,notes:Option<String>,
}
fn date(s:&str)->Result<DateTime<Utc>,TransactionError> {
    DateTime::parse_from_rfc3339(s).map(|d|d.to_utc()).map_err(|_|TransactionError::InvalidInput)
}
impl CreateTransaction {
    fn draft(&self)->Result<TransactionDraft,TransactionError> {
        normalize_draft(TransactionDraft {account_id:self.account_id,currency_id:self.currency_id,kind:TransactionType::parse(&self.kind)?,category_id:self.category_id,adjustment_direction:self.adjustment_direction.as_deref().map(AdjustmentDirection::parse).transpose()?,amount:parse_money(&self.amount).map_err(|_|TransactionError::InvalidInput)?,transaction_date:date(&self.transaction_date)?,description:self.description.clone(),notes:self.notes.clone()})
    }
}
fn fields()->Vec<FieldError> {vec![FieldError {field:"input".into(),message:"Invalid transaction fields, amount, date, category or direction".into()}]}
impl ValidateInput for CreateTransaction {
    fn validate(&self)->Vec<FieldError> {if self.draft().is_ok(){vec![]}else{fields()}}
}
// Deserialization runs only for present keys: explicit null is accepted only if T is Option.
#[derive(Clone,Debug)]
enum Input<T> {Missing,Value(T)}
impl<T> Default for Input<T> {fn default()->Self {Self::Missing}}
impl<'de,T:Deserialize<'de>> Deserialize<'de> for Input<T> {
    fn deserialize<D:Deserializer<'de>>(d:D)->Result<Self,D::Error> {T::deserialize(d).map(Self::Value)}
}
impl<T> Input<T> {
    fn optional(self)->Option<T> {match self {Self::Missing=>None,Self::Value(v)=>Some(v)}}
}
impl<T> Input<Option<T>> {
    fn nullable(self)->NullablePatch<T> {match self {Self::Missing=>NullablePatch::Keep,Self::Value(v)=>NullablePatch::Set(v)}}
}
#[derive(Clone,Deserialize,utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct PatchTransaction {
    #[serde(default)] #[schema(value_type=Option<i64>)] account_id:Input<i64>,
    #[serde(default)] #[schema(value_type=Option<i64>)] currency_id:Input<i64>,
    #[serde(default,rename="type")] #[schema(value_type=Option<String>,enum_values("income","expense","adjustment"))] kind:Input<String>,
    #[serde(default)] #[schema(value_type=Option<i64>)] category_id:Input<Option<i64>>,
    #[serde(default)] #[schema(value_type=Option<String>,enum_values("increase","decrease"))] adjustment_direction:Input<Option<String>>,
    #[serde(default)] #[schema(value_type=Option<String>)] amount:Input<String>,
    #[serde(default)] #[schema(value_type=Option<String>)] transaction_date:Input<String>,
    #[serde(default)] #[schema(value_type=Option<String>)] description:Input<String>,
    #[serde(default)] #[schema(value_type=Option<String>)] notes:Input<Option<String>>,
}
impl PatchTransaction {
    fn patch(self)->Result<TransactionPatch,TransactionError> {
        let direction=match self.adjustment_direction.nullable() {
            NullablePatch::Keep=>NullablePatch::Keep,
            NullablePatch::Set(v)=>NullablePatch::Set(v.as_deref().map(AdjustmentDirection::parse).transpose()?),
        };
        let p=TransactionPatch {account_id:self.account_id.optional(),currency_id:self.currency_id.optional(),kind:self.kind.optional().as_deref().map(TransactionType::parse).transpose()?,category_id:self.category_id.nullable(),adjustment_direction:direction,amount:self.amount.optional().as_deref().map(parse_money).transpose().map_err(|_|TransactionError::InvalidInput)?,transaction_date:self.transaction_date.optional().as_deref().map(date).transpose()?,description:self.description.optional(),notes:self.notes.nullable()};
        p.validate()?;Ok(p)
    }
}
impl ValidateInput for PatchTransaction {
    fn validate(&self)->Vec<FieldError> {if self.clone().patch().is_ok(){vec![]}else{fields()}}
}
#[derive(Deserialize,utoipa::IntoParams)]
#[serde(deny_unknown_fields)]
pub(crate) struct ListQuery {
    account_id:Option<i64>,currency_id:Option<i64>,category_id:Option<i64>,
    #[serde(rename="type")] #[param(rename="type",enum_values("income","expense","adjustment"))] kind:Option<String>,
    from:Option<String>,to:Option<String>,
    #[param(minimum=1,maximum=100,example=50)] limit:Option<i64>,
    #[param(minimum=0,example=0)] offset:Option<i64>,
    #[param(enum_values("date_desc","date_asc"))] sort:Option<String>,
}
impl ListQuery {
    fn filter(self)->Result<TransactionFilter,TransactionError> {
        let f=TransactionFilter {account_id:self.account_id,currency_id:self.currency_id,category_id:self.category_id,kind:self.kind.as_deref().map(TransactionType::parse).transpose()?,from:self.from.as_deref().map(date).transpose()?,to:self.to.as_deref().map(date).transpose()?,limit:self.limit.unwrap_or(50),offset:self.offset.unwrap_or(0),sort:match self.sort.as_deref().unwrap_or("date_desc") {"date_desc"=>DateSort::Desc,"date_asc"=>DateSort::Asc,_=>return Err(TransactionError::InvalidInput)}};
        f.validate()?;Ok(f)
    }
}
#[derive(Serialize,utoipa::ToSchema)]
pub(crate) struct TransactionResponse {
    id:i64,account_id:i64,currency_id:i64,
    #[serde(rename="type")] #[schema(enum_values("income","expense","adjustment"))] kind:String,
    #[schema(required=true)] category_id:Option<i64>,
    #[schema(required=true)] adjustment_direction:Option<String>,
    #[schema(example="123.45")] amount:String,
    transaction_date:String,description:String,
    #[schema(required=true)] notes:Option<String>,
    is_opening_balance:bool,created_at:String,updated_at:String,
}
impl From<Transaction> for TransactionResponse {
    fn from(t:Transaction)->Self {let v=t.fields;Self {id:t.id,account_id:v.account_id,currency_id:v.currency_id,kind:v.kind.as_str().into(),category_id:v.category_id,adjustment_direction:v.adjustment_direction.map(|d|d.as_str().into()),amount:v.amount.normalized().to_plain_string(),transaction_date:v.transaction_date.to_rfc3339(),description:v.description,notes:v.notes,is_opening_balance:t.is_opening_balance,created_at:t.created_at.to_rfc3339(),updated_at:t.updated_at.to_rfc3339()}}
}
#[derive(Serialize,utoipa::ToSchema)]
pub(crate) struct Pagination {limit:i64,offset:i64,has_more:bool}
#[derive(Serialize,utoipa::ToSchema)]
pub(crate) struct TransactionListEnvelope {data:Vec<TransactionResponse>,pagination:Pagination}
fn service(state:&AppState)->&Transactions {state.transactions.as_ref().expect("transaction router has a service")}
fn invalid(id:RequestId)->ApiError {ApiError::validation(id,fields())}
fn path_id(raw:&str,id:RequestId)->Result<i64,ApiError> {raw.parse::<i64>().ok().filter(|i|*i>0).ok_or_else(||invalid(id))}
fn key(headers:&HeaderMap,id:RequestId)->Result<&str,ApiError> {
    if headers.get_all("idempotency-key").iter().count()!=1 {return Err(invalid(id));}
    let key=headers.get("idempotency-key").and_then(|h|h.to_str().ok()).ok_or_else(||invalid(id.clone()))?;
    validate_key(key).map_err(|_|invalid(id))?;Ok(key)
}
fn map_error(e:TransactionError,id:RequestId)->ApiError {
    let (status,code,message)=match e {
        TransactionError::InvalidInput=>return invalid(id),
        TransactionError::Storage=>return ApiError::internal(id),
        TransactionError::NotFound=>(StatusCode::NOT_FOUND,"not_found","Transaction or account not found"),
        TransactionError::InvalidCategory=>(StatusCode::BAD_REQUEST,"category_unavailable","Category is unavailable or incompatible"),
        TransactionError::AccountInactive=>(StatusCode::CONFLICT,"account_inactive","Account is inactive"),
        TransactionError::AccountClosed=>(StatusCode::CONFLICT,"account_closed","Account is closed"),
        TransactionError::SelfPersonRequired=>(StatusCode::CONFLICT,"self_person_required","An active self Person is required"),
        TransactionError::CurrencyInactive=>(StatusCode::CONFLICT,"currency_inactive","Account currency is not active"),
        TransactionError::OpeningImmutable=>(StatusCode::CONFLICT,"opening_balance_immutable","Opening entries are read-only"),
        TransactionError::IdempotencyConflict=>(StatusCode::CONFLICT,"idempotency_conflict","Key was already used for different content"),
        TransactionError::ConcurrentChange=>(StatusCode::CONFLICT,"concurrent_change","Transaction moved concurrently; retry the request"),
    };ApiError::new(status,code,message,id)
}

#[utoipa::path(get,path="/v1/transactions",tag="Transactions",security(("bearer_auth"=[])),params(ListQuery),responses((status=200,description="Filtered history; default limit 50, newest first. from inclusive, to exclusive. Offset pages may shift during writes.",body=TransactionListEnvelope),(status=400,description="Invalid input or unavailable category",body=crate::error::ErrorEnvelope),(status=401,description="Bearer access token required",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=500,description="Internal error",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn list(State(state):State<Arc<AppState>>,Extension(id):Extension<RequestId>,Extension(profile):Extension<AuthenticatedProfile>,query:Result<Query<ListQuery>,QueryRejection>)->Result<Json<TransactionListEnvelope>,ApiError> {
 let Query(q)=query.map_err(|_|invalid(id.clone()))?;let f=q.filter().map_err(|e|map_error(e,id.clone()))?;
 let page=service(&state).list(profile.user.id,f).await.map_err(|e|map_error(e,id))?;
 Ok(Json(TransactionListEnvelope {data:page.items.into_iter().map(Into::into).collect(),pagination:Pagination {limit:page.limit,offset:page.offset,has_more:page.has_more}}))
}

#[utoipa::path(post,path="/v1/transactions",tag="Transactions",security(("bearer_auth"=[])),params(("Idempotency-Key"=String,Header,description="Required 1-128 ASCII letters/digits or -_.:; reuse for retries of the same create")),request_body=CreateTransaction,responses((status=201,description="Created or original creation snapshot replayed. Keys retained indefinitely per user; normalized amounts and UTC instants compare equally.",body=DataEnvelope<TransactionResponse>),(status=400,description="Invalid input or unavailable category",body=crate::error::ErrorEnvelope),(status=401,description="Bearer access token required",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=500,description="Internal error",body=crate::error::ErrorEnvelope),(status=404,description="Missing or foreign resource",body=crate::error::ErrorEnvelope),(status=409,description="Lifecycle, opening, idempotency or concurrent-change conflict",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn create(State(state):State<Arc<AppState>>,Extension(id):Extension<RequestId>,Extension(profile):Extension<AuthenticatedProfile>,headers:HeaderMap,ValidatedJson(body):ValidatedJson<CreateTransaction>)->Result<(StatusCode,Json<DataEnvelope<TransactionResponse>>),ApiError> {
 let k=key(&headers,id.clone())?;let v=body.draft().map_err(|e|map_error(e,id.clone()))?;
 let t=service(&state).create(profile.user.id,k,v).await.map_err(|e|map_error(e,id))?;
 Ok((StatusCode::CREATED,Json(DataEnvelope {data:t.into()})))
}

#[utoipa::path(get,path="/v1/transactions/{transactionId}",tag="Transactions",security(("bearer_auth"=[])),params(("transactionId"=i64,Path,description="Positive transaction ID")),responses((status=200,description="Transaction",body=DataEnvelope<TransactionResponse>),(status=400,description="Invalid input or unavailable category",body=crate::error::ErrorEnvelope),(status=401,description="Bearer access token required",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=500,description="Internal error",body=crate::error::ErrorEnvelope),(status=404,description="Missing or foreign resource",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn detail(State(state):State<Arc<AppState>>,Extension(id):Extension<RequestId>,Extension(profile):Extension<AuthenticatedProfile>,Path(raw):Path<String>)->Result<Json<DataEnvelope<TransactionResponse>>,ApiError> {
 let t=service(&state).get(profile.user.id,path_id(&raw,id.clone())?).await.map_err(|e|map_error(e,id))?;
 Ok(Json(DataEnvelope {data:t.into()}))
}

#[utoipa::path(patch,path="/v1/transactions/{transactionId}",tag="Transactions",security(("bearer_auth"=[])),params(("transactionId"=i64,Path,description="Positive transaction ID")),request_body=PatchTransaction,responses((status=200,description="Transaction",body=DataEnvelope<TransactionResponse>),(status=400,description="Invalid input or unavailable category",body=crate::error::ErrorEnvelope),(status=401,description="Bearer access token required",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=500,description="Internal error",body=crate::error::ErrorEnvelope),(status=404,description="Missing or foreign resource",body=crate::error::ErrorEnvelope),(status=409,description="Lifecycle, opening, idempotency or concurrent-change conflict",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn update(State(state):State<Arc<AppState>>,Extension(id):Extension<RequestId>,Extension(profile):Extension<AuthenticatedProfile>,Path(raw):Path<String>,ValidatedJson(body):ValidatedJson<PatchTransaction>)->Result<Json<DataEnvelope<TransactionResponse>>,ApiError> {
 let p=body.patch().map_err(|e|map_error(e,id.clone()))?;
 let t=service(&state).update(profile.user.id,path_id(&raw,id.clone())?,p).await.map_err(|e|map_error(e,id))?;
 Ok(Json(DataEnvelope {data:t.into()}))
}

#[utoipa::path(delete,path="/v1/transactions/{transactionId}",tag="Transactions",security(("bearer_auth"=[])),params(("transactionId"=i64,Path,description="Positive transaction ID")),responses((status=204,description="Soft deleted; repeated owned deletion succeeds with no content"),(status=400,description="Invalid input or unavailable category",body=crate::error::ErrorEnvelope),(status=401,description="Bearer access token required",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=500,description="Internal error",body=crate::error::ErrorEnvelope),(status=404,description="Missing or foreign resource",body=crate::error::ErrorEnvelope),(status=409,description="Lifecycle, opening, idempotency or concurrent-change conflict",body=crate::error::ErrorEnvelope)))]
pub(crate) async fn delete(State(state):State<Arc<AppState>>,Extension(id):Extension<RequestId>,Extension(profile):Extension<AuthenticatedProfile>,Path(raw):Path<String>)->Result<StatusCode,ApiError> {
 service(&state).delete(profile.user.id,path_id(&raw,id.clone())?).await.map_err(|e|map_error(e,id))?;
 Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use axum::{body::Body,http::Request};
    use http_body_util::BodyExt;
    use spendsense_app::{DatabaseHealth,HealthError,Readiness,identity::{Identity,User}};
    use tower::ServiceExt;
    struct Ready;
    #[async_trait] impl DatabaseHealth for Ready {async fn check(&self)->Result<(),HealthError>{Ok(())}}
    struct Store;
    fn row()->Transaction {let d=CreateTransaction {account_id:1,currency_id:1,kind:"income".into(),category_id:Some(1),adjustment_direction:None,amount:"10.00".into(),transaction_date:"2026-11-12T16:00:00Z".into(),description:"Income".into(),notes:None}.draft().unwrap();Transaction {id:7,fields:d,is_opening_balance:false,created_at:Utc::now(),updated_at:Utc::now()}}
    fn failure(id:i64)->Result<(),TransactionError> {match id {404=>Err(TransactionError::NotFound),409=>Err(TransactionError::OpeningImmutable),_=>Ok(())}}
    #[async_trait] impl TransactionStore for Store {
        async fn list(&self,u:i64,f:TransactionFilter)->Result<TransactionPage,TransactionError>{assert_eq!(u,42);Ok(TransactionPage {items:vec![row()],limit:f.limit,offset:f.offset,has_more:false})}
        async fn get(&self,u:i64,id:i64)->Result<Option<Transaction>,TransactionError>{assert_eq!(u,42);failure(id)?;Ok(Some(row()))}
        async fn create(&self,u:i64,k:&str,d:TransactionDraft)->Result<Transaction,TransactionError>{assert_eq!(u,42);assert_eq!(k,"test-key");let mut t=row();t.fields=d;Ok(t)}
        async fn update(&self,u:i64,id:i64,p:TransactionPatch)->Result<Transaction,TransactionError>{assert_eq!(u,42);failure(id)?;let mut t=row();t.fields=p.apply_to(t.fields)?;Ok(t)}
        async fn delete(&self,u:i64,id:i64)->Result<(),TransactionError>{assert_eq!(u,42);failure(id)}
    }
    fn app()->Router {
        let state=Arc::new(AppState {readiness:Arc::new(Readiness::new(Arc::new(Ready))),profiles:None,oidc:None,categories:None,reference_data:None,accounts:None,transactions:Some(Arc::new(Transactions::new(Arc::new(Store))))});
        let profile=AuthenticatedProfile {identity:Identity {issuer:"https://test.example/".into(),subject:"alice".into()},user:User {id:42,email:"alice@example.com".into(),username:Some("alice".into()),first_name:Some("Alice".into()),last_name:Some("Test".into())}};
        crate::build_router(state,routes().layer(Extension(profile)))
    }
    async fn request(method:&str,uri:&str,body:&str,with_key:bool)->(StatusCode,serde_json::Value) {
        let mut req=Request::builder().method(method).uri(uri).header("content-type","application/json");if with_key {req=req.header("Idempotency-Key","test-key");}
        let res=app().oneshot(req.body(Body::from(body.to_owned())).unwrap()).await.unwrap();let status=res.status();assert!(res.headers().contains_key("x-request-id"));
        let bytes=res.into_body().collect().await.unwrap().to_bytes();let json=if bytes.is_empty(){serde_json::Value::Null}else{serde_json::from_slice(&bytes).unwrap()};(status,json)
    }
    const CREATE:&str=r#"{"account_id":1,"currency_id":1,"type":"income","category_id":1,"amount":"10.00","transaction_date":"2026-11-12T10:00:00-06:00","description":" Income "}"#;
    #[tokio::test]
    async fn routed_contract() {
        let (s,j)=request("POST","/v1/transactions",CREATE,true).await;assert_eq!(s,201);assert_eq!(j["data"]["amount"],"10");assert_eq!(j["data"]["description"],"Income");assert_eq!(j["data"]["transaction_date"],"2026-11-12T16:00:00+00:00");
        assert_eq!(request("POST","/v1/transactions",CREATE,false).await.0,400);
        let (s,j)=request("GET","/v1/transactions?limit=2&sort=date_asc&account_id=1&currency_id=1&type=income&category_id=1&from=2026-11-12T00%3A00%3A00Z&to=2026-11-13T00%3A00%3A00Z","",false).await;assert_eq!(s,200);assert_eq!(j["pagination"]["limit"],2);assert_eq!(j["pagination"]["has_more"],false);
        for q in ["limit=0","limit=101","offset=-1","sort=amount","from=2026-11-12","from=2026-11-13T00:00:00Z&to=2026-11-12T00:00:00Z","unknown=x","account_id=-1"] {assert_eq!(request("GET",&format!("/v1/transactions?{q}"),"",false).await.0,400,"{q}");}
        assert_eq!(request("GET","/v1/transactions/7","",false).await.0,200);
        assert_eq!(request("GET","/v1/transactions/404","",false).await.1["error"]["code"],"not_found");
        assert_eq!(request("DELETE","/v1/transactions/7","",false).await,(StatusCode::NO_CONTENT,serde_json::Value::Null));
        assert_eq!(request("DELETE","/v1/transactions/409","",false).await.1["error"]["code"],"opening_balance_immutable");
    }
    #[tokio::test]
    async fn patch_null_and_input_validation() {
        let valid=r#"{"type":"adjustment","category_id":null,"adjustment_direction":"decrease","notes":null}"#;
        let (s,j)=request("PATCH","/v1/transactions/7",valid,false).await;assert_eq!(s,200);assert!(j["data"]["category_id"].is_null());assert_eq!(j["data"]["adjustment_direction"],"decrease");
        for b in ["{}",r#"{"amount":null}"#,r#"{"amount":10}"#,r#"{"amount":"-1"}"#,r#"{"type":"adjustment"}"#,r#"{"description":null}"#,r#"{"is_opening_balance":true}"#,r#"{"account_id":0}"#] {assert_eq!(request("PATCH","/v1/transactions/7",b,false).await.0,400,"{b}");}
        for b in [CREATE.replace("\"10.00\"","10.00"),CREATE.replace("\"income\"","\"transfer_in\""),CREATE.replace("10:00:00-06:00","10:00:00"),CREATE.replace("\"category_id\":1,","")] {assert_eq!(request("POST","/v1/transactions",&b,true).await.0,400,"{b}");}
        for key in ["","space key","é"] {assert!(validate_key(key).is_err());}
    }
    #[test]
    fn all_error_mappings() {
        use axum::response::IntoResponse;
        for (e,status) in [(TransactionError::Storage,500),(TransactionError::InvalidInput,400),(TransactionError::InvalidCategory,400),(TransactionError::NotFound,404),(TransactionError::AccountInactive,409),(TransactionError::AccountClosed,409),(TransactionError::SelfPersonRequired,409),(TransactionError::CurrencyInactive,409),(TransactionError::OpeningImmutable,409),(TransactionError::IdempotencyConflict,409),(TransactionError::ConcurrentChange,409)] {assert_eq!(map_error(e,RequestId("test".into())).into_response().status().as_u16(),status);}
    }
}

```

### Concrete proposal: crates/spendsense-postgres/tests/transactions.rs

```rust
use spendsense_app::{account::{Accounts,AccountStore,AccountChange,AccountStatus,CurrencySetup},category::{Categories,CategoryType,CategoryError},identity::{Identity,IdentityStore,CompleteFields},transaction::*};
use spendsense_postgres::Postgres;
use sqlx::PgPool;
use std::sync::Arc;
use bigdecimal::BigDecimal;
use chrono::{DateTime,Utc};

async fn owner(db:&Postgres,name:&str)->i64 {
 let i=Identity {issuer:"https://transactions.test/".into(),subject:name.into()};
 let u=db.provision(&i,&format!("{name}@example.com")).await.unwrap();
 db.complete(&i,&CompleteFields {username:name.into(),first_name:name.into(),last_name:"Test".into()}).await.unwrap();u.id
}
async fn account(db:&Arc<Postgres>,owner:i64,name:&str)->i64 {
 Accounts::new(db.clone()).create(owner,name,None,1,&[CurrencySetup {currency_id:1,is_primary:true,opening_balance:BigDecimal::from(100),opening_balance_at:None},CurrencySetup::zero(2,false)]).await.unwrap().id
}
async fn fixture(pool:PgPool)->(Arc<Postgres>,i64,i64,i64,i64) {
 let db=Arc::new(Postgres::from_pool(pool));db.migrate().await.unwrap();
 let alice=owner(&db,"alice").await;let bob=owner(&db,"bob").await;
 let a=account(&db,alice,"Wallet").await;let b=account(&db,bob,"Wallet").await;(db,alice,bob,a,b)
}
fn draft(a:i64,kind:TransactionType,n:i64)->TransactionDraft {
 TransactionDraft {account_id:a,currency_id:1,kind,category_id:match kind {TransactionType::Income=>Some(1),TransactionType::Expense=>Some(5),_=>None},adjustment_direction:if kind==TransactionType::Adjustment {Some(AdjustmentDirection::Decrease)}else{None},amount:BigDecimal::from(n),transaction_date:DateTime::parse_from_rfc3339("2026-11-12T10:00:00-06:00").unwrap().to_utc(),description:" Test ".into(),notes:None}
}
async fn balance(db:&Arc<Postgres>,u:i64,a:i64,c:i64,n:i64) {
 let result=Accounts::new(db.clone()).get(u,a).await.unwrap();assert_eq!(result.currencies.iter().find(|p|p.currency_id==c).unwrap().balance,BigDecimal::from(n));
}
#[sqlx::test(migrations=false)]
async fn crud_reconciles(pool:PgPool) {
 let (db,u,_,a,_)=fixture(pool.clone()).await;let svc=Transactions::new(db.clone());
 let i=svc.create(u,"income",draft(a,TransactionType::Income,50)).await.unwrap();balance(&db,u,a,1,150).await;
 let e=svc.create(u,"expense",draft(a,TransactionType::Expense,200)).await.unwrap();balance(&db,u,a,1,-50).await;
 let d=svc.create(u,"adjust",draft(a,TransactionType::Adjustment,10)).await.unwrap();balance(&db,u,a,1,-60).await;
 svc.update(u,d.id,TransactionPatch {adjustment_direction:NullablePatch::Set(Some(AdjustmentDirection::Increase)),..Default::default()}).await.unwrap();balance(&db,u,a,1,-40).await;
 svc.update(u,e.id,TransactionPatch {amount:Some(BigDecimal::from(20)),..Default::default()}).await.unwrap();balance(&db,u,a,1,140).await;
 svc.delete(u,i.id).await.unwrap();svc.delete(u,i.id).await.unwrap();balance(&db,u,a,1,90).await;
 assert_eq!(svc.get(u,i.id).await,Err(TransactionError::NotFound));
 let other=account(&db,u,"Savings").await;
 svc.update(u,e.id,TransactionPatch {account_id:Some(other),currency_id:Some(2),..Default::default()}).await.unwrap();balance(&db,u,a,1,110).await;balance(&db,u,other,2,-20).await;
 let before=svc.get(u,e.id).await.unwrap();
 assert_eq!(svc.update(u,e.id,TransactionPatch {kind:Some(TransactionType::Adjustment),..Default::default()}).await,Err(TransactionError::InvalidInput));
 assert_eq!(svc.get(u,e.id).await.unwrap(),before);
 svc.update(u,e.id,TransactionPatch {kind:Some(TransactionType::Income),category_id:NullablePatch::Set(Some(1)),..Default::default()}).await.unwrap();balance(&db,u,other,2,20).await;
 svc.update(u,e.id,TransactionPatch {kind:Some(TransactionType::Adjustment),category_id:NullablePatch::Set(None),adjustment_direction:NullablePatch::Set(Some(AdjustmentDirection::Decrease)),..Default::default()}).await.unwrap();balance(&db,u,other,2,-20).await;
 let no_op=svc.get(u,e.id).await.unwrap();assert_eq!(svc.update(u,e.id,TransactionPatch {amount:Some(BigDecimal::from(20)),..Default::default()}).await.unwrap().updated_at,no_op.updated_at);
 let opening:i64=sqlx::query_scalar("SELECT id FROM financial_transaction WHERE account_id=$1 AND is_opening_balance").bind(a).fetch_one(&pool).await.unwrap();
 assert!(svc.get(u,opening).await.unwrap().is_opening_balance);
 assert_eq!(svc.delete(u,opening).await,Err(TransactionError::OpeningImmutable));
 assert_eq!(svc.update(u,opening,TransactionPatch {description:Some("Changed".into()),..Default::default()}).await,Err(TransactionError::OpeningImmutable));
}
#[sqlx::test(migrations=false)]
async fn owner_isolation_and_lifecycle(pool:PgPool) {
 let (db,u,bob,a,b)=fixture(pool.clone()).await;let svc=Transactions::new(db.clone());let t=svc.create(u,"one",draft(a,TransactionType::Income,10)).await.unwrap();
 assert_eq!(svc.get(bob,t.id).await,Err(TransactionError::NotFound));assert_eq!(svc.delete(bob,t.id).await,Err(TransactionError::NotFound));
 assert_eq!(svc.update(bob,t.id,TransactionPatch {account_id:Some(b),..Default::default()}).await,Err(TransactionError::NotFound));
 assert_eq!(svc.update(u,t.id,TransactionPatch {account_id:Some(b),..Default::default()}).await,Err(TransactionError::NotFound));
 assert_eq!(svc.create(u,"foreign",draft(b,TransactionType::Income,10)).await,Err(TransactionError::NotFound));
 assert!(svc.list(bob,TransactionFilter {account_id:Some(a),..Default::default()}).await.unwrap().items.is_empty());
 let own=Categories::new(db.clone()).create(bob,"Private",CategoryType::Income).await.unwrap();
 let mut hidden=draft(a,TransactionType::Income,2);hidden.category_id=Some(own.id);assert_eq!(svc.create(u,"hidden",hidden).await,Err(TransactionError::InvalidCategory));
 db.change(u,a,AccountChange::SetStatus(AccountStatus::Inactive)).await.unwrap();
 assert_eq!(svc.create(u,"inactive",draft(a,TransactionType::Income,1)).await,Err(TransactionError::AccountInactive));assert!(svc.get(u,t.id).await.is_ok());
 db.change(u,a,AccountChange::SetStatus(AccountStatus::Active)).await.unwrap();
 svc.delete(u,t.id).await.unwrap();db.change(u,a,AccountChange::SetStatus(AccountStatus::Closed)).await.unwrap();
 assert_eq!(svc.delete(u,t.id).await,Ok(()));
 assert_eq!(svc.create(u,"closed",draft(a,TransactionType::Expense,1)).await,Err(TransactionError::AccountClosed));
 // Validated successful retries still work after lifecycle changes.
 assert_eq!(svc.create(u,"one",draft(a,TransactionType::Income,10)).await.unwrap(),t);
}
#[sqlx::test(migrations=false)]
async fn idempotent_create(pool:PgPool) {
 let (db,u,bob,a,b)=fixture(pool.clone()).await;let svc=Transactions::new(db.clone());
 let v=draft(a,TransactionType::Income,10);
 let (x,y)=tokio::join!(svc.create(u,"same",v.clone()),svc.create(u,"same",v.clone()));let original=x.unwrap();assert_eq!(original,y.unwrap());balance(&db,u,a,1,110).await;
 assert_eq!(svc.create(u,"same",draft(a,TransactionType::Income,11)).await,Err(TransactionError::IdempotencyConflict));
 let mut equivalent=v.clone();equivalent.amount="10.0000".parse().unwrap();equivalent.transaction_date=DateTime::parse_from_rfc3339("2026-11-12T16:00:00Z").unwrap().to_utc();assert_eq!(svc.create(u,"same",equivalent).await.unwrap(),original);
 svc.update(u,original.id,TransactionPatch {amount:Some(BigDecimal::from(22)),..Default::default()}).await.unwrap();assert_eq!(svc.create(u,"same",v.clone()).await.unwrap(),original);
 svc.delete(u,original.id).await.unwrap();assert_eq!(svc.create(u,"same",v).await.unwrap(),original);balance(&db,u,a,1,100).await;
 svc.create(bob,"same",draft(b,TransactionType::Income,10)).await.unwrap();
 let mut bad=draft(a,TransactionType::Expense,1);bad.category_id=Some(1);assert_eq!(svc.create(u,"retry",bad).await,Err(TransactionError::InvalidCategory));
 svc.create(u,"retry",draft(a,TransactionType::Expense,1)).await.unwrap();
 let count:i64=sqlx::query_scalar("SELECT count(*) FROM financial_transaction WHERE account_id=$1 AND NOT is_opening_balance").bind(a).fetch_one(&pool).await.unwrap();assert_eq!(count,2);
 let mut tx=pool.begin().await.unwrap();sqlx::query("INSERT INTO transaction_create_receipt(user_id,key,request) VALUES($1,'unfinished','{}')").bind(u).execute(&mut *tx).await.unwrap();assert!(tx.commit().await.is_err());
}
#[sqlx::test(migrations=false)]
async fn filters_and_pages(pool:PgPool) {
 let (db,u,_,a,b)=fixture(pool.clone()).await;let svc=Transactions::new(db.clone());
 let mut ids=Vec::new();for n in 1..=4 {ids.push(svc.create(u,&format!("i{n}"),draft(a,TransactionType::Income,n)).await.unwrap().id);}
 let filter=TransactionFilter {account_id:Some(a),currency_id:Some(1),category_id:Some(1),kind:Some(TransactionType::Income),from:Some(date("2026-11-12T16:00:00Z")),to:Some(date("2026-11-12T16:00:01Z")),limit:2,sort:DateSort::Asc,..Default::default()};
 let first=svc.list(u,filter.clone()).await.unwrap();assert!(first.has_more);assert_eq!(first.items.iter().map(|x|x.id).collect::<Vec<_>>(),ids[..2]);
 let last=svc.list(u,TransactionFilter {offset:2,..filter.clone()}).await.unwrap();assert!(!last.has_more);assert_eq!(last.items.iter().map(|x|x.id).collect::<Vec<_>>(),ids[2..]);
 let desc=svc.list(u,TransactionFilter {sort:DateSort::Desc,limit:4,..filter.clone()}).await.unwrap();assert_eq!(desc.items.iter().map(|x|x.id).collect::<Vec<_>>(),ids.iter().copied().rev().collect::<Vec<_>>());
 svc.delete(u,ids[0]).await.unwrap();assert_eq!(svc.list(u,TransactionFilter {limit:100,..filter.clone()}).await.unwrap().items.len(),3);
 assert!(svc.list(u,TransactionFilter {account_id:Some(b),..filter.clone()}).await.unwrap().items.is_empty());
 assert!(svc.list(u,TransactionFilter {to:filter.from,from:None,..filter}).await.unwrap().items.is_empty());
}
fn date(s:&str)->DateTime<Utc> {DateTime::parse_from_rfc3339(s).unwrap().to_utc()}
#[sqlx::test(migrations=false)]
async fn precision_and_schema_guards(pool:PgPool) {
 let (db,u,_,a,_)=fixture(pool.clone()).await;let svc=Transactions::new(db.clone());
 let mut v=draft(a,TransactionType::Income,1);v.amount="1.001".parse().unwrap();assert_eq!(svc.create(u,"precision",v).await,Err(TransactionError::InvalidInput));
 let mut v=draft(a,TransactionType::Income,1);v.amount="1.2300".parse().unwrap();svc.create(u,"trailing",v).await.unwrap();
 for (kind,dir,cat) in [("income",Some("increase"),Some(1_i64)),("expense",None,None),("adjustment",None,None),("adjustment",Some("increase"),Some(1))] {
  assert!(sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,adjustment_direction,category_id,amount,description) VALUES($1,1,$2,$3,$4,1,'invalid')").bind(a).bind(kind).bind(dir).bind(cat).execute(&pool).await.is_err());
 }
 assert!(sqlx::query("UPDATE financial_transaction SET description='edited' WHERE account_id=$1 AND is_opening_balance").bind(a).execute(&pool).await.is_err());
}
#[sqlx::test(migrations=false)]
async fn write_races(pool:PgPool) {
 let (db,u,_,a,_)=fixture(pool.clone()).await;
 // Wait for an actual database lock wait, not a timing delay.
 let mut blocker=pool.begin().await.unwrap();sqlx::query("SELECT id FROM account WHERE id=$1 FOR UPDATE").bind(a).execute(&mut *blocker).await.unwrap();
 let worker_db=db.clone();let task=tokio::spawn(async move {Transactions::new(worker_db).create(u,"raced",draft(a,TransactionType::Income,1)).await});
 wait_for_lock(&pool).await;
 sqlx::query("UPDATE account SET status='closed' WHERE id=$1").bind(a).execute(&mut *blocker).await.unwrap();blocker.commit().await.unwrap();
 assert_eq!(task.await.unwrap(),Err(TransactionError::AccountClosed));balance(&db,u,a,1,100).await;
 let receipt:i64=sqlx::query_scalar("SELECT count(*) FROM transaction_create_receipt WHERE key='raced'").fetch_one(&pool).await.unwrap();assert_eq!(receipt,0);
 // Two opposing moves must use the same parent lock order.
 let left=account(&db,u,"Left").await;let right=account(&db,u,"Right").await;let svc=Arc::new(Transactions::new(db.clone()));
 let x=svc.create(u,"x",draft(left,TransactionType::Income,1)).await.unwrap();let y=svc.create(u,"y",draft(right,TransactionType::Income,2)).await.unwrap();
 let (a,b)=tokio::join!(svc.update(u,x.id,TransactionPatch {account_id:Some(right),..Default::default()}),svc.update(u,y.id,TransactionPatch {account_id:Some(left),..Default::default()}));assert!(a.is_ok()&&b.is_ok());balance(&db,u,left,1,102).await;balance(&db,u,right,1,101).await;
}
async fn wait_for_lock(pool:&PgPool) {
 let start=std::time::Instant::now();
 loop {let waiting:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND pid<>pg_backend_pid())").fetch_one(pool).await.unwrap();if waiting {break;}assert!(start.elapsed().as_secs()<10,"worker did not wait for database lock");tokio::task::yield_now().await;}
}

```

### Concrete proposal: crates/spendsense-postgres/tests/accounts.rs (append)

```rust

#[sqlx::test(migrations=false)]
async fn transaction_history_cannot_change_inactive_position_balance(pool:PgPool) {
    use spendsense_app::{account::{CurrencySetup,CurrencyChange},transaction::*};
    let db=Arc::new(Postgres::from_pool(pool.clone()));db.migrate().await.unwrap();
    let u=owner(&db,"history",true).await;
    let a=Accounts::new(db.clone()).create(u,"Wallet",None,1,&[CurrencySetup::zero(1,true),CurrencySetup::zero(2,false)]).await.unwrap();
    let svc=Transactions::new(db.clone());
    let v=|kind|TransactionDraft {account_id:a.id,currency_id:2,kind,category_id:Some(if kind==TransactionType::Income {1}else{5}),adjustment_direction:None,amount:10.into(),transaction_date:chrono::Utc::now(),description:"History".into(),notes:None};
    let i=svc.create(u,"i",v(TransactionType::Income)).await.unwrap();svc.create(u,"e",v(TransactionType::Expense)).await.unwrap();
    db.change(u,a.id,AccountChange::Currency(CurrencyChange::Deactivate(2))).await.unwrap();
    assert_eq!(svc.delete(u,i.id).await,Err(TransactionError::CurrencyInactive));
    assert_eq!(svc.update(u,i.id,TransactionPatch {amount:Some(20.into()),..Default::default()}).await,Err(TransactionError::CurrencyInactive));
    db.change(u,a.id,AccountChange::Currency(CurrencyChange::Reactivate(2))).await.unwrap();svc.delete(u,i.id).await.unwrap();
    assert_eq!(db.change(u,a.id,AccountChange::Currency(CurrencyChange::Deactivate(2))).await,Err(AccountError::NonzeroBalance));
}

```

### Concrete proposal: crates/spendsense-postgres/tests/categories.rs (append)

```rust

#[sqlx::test(migrations=false)]
async fn historically_used_category_type_is_protected(pool:PgPool) {
    use spendsense_app::{account::{Accounts,CurrencySetup},identity::CompleteFields,transaction::*};
    let db=Arc::new(Postgres::from_pool(pool.clone()));db.migrate().await.unwrap();
    let identity=Identity {issuer:"https://category-history.test/".into(),subject:"history".into()};
    let u=db.provision(&identity,"history@example.com").await.unwrap().id;
    db.complete(&identity,&CompleteFields {username:"history".into(),first_name:"History".into(),last_name:"Test".into()}).await.unwrap();
    let a=Accounts::new(db.clone()).create(u,"Wallet",None,1,&[CurrencySetup::zero(1,true)]).await.unwrap();
    let categories=Categories::new(db.clone());let category=categories.create(u,"Personal",CategoryType::Expense).await.unwrap();
    let svc=Transactions::new(db.clone());
    let t=svc.create(u,"expense",TransactionDraft {account_id:a.id,currency_id:1,kind:TransactionType::Expense,category_id:Some(category.id),adjustment_direction:None,amount:10.into(),transaction_date:chrono::Utc::now(),description:"Expense".into(),notes:None}).await.unwrap();
    for deleted in [false,true] {
        if deleted {svc.delete(u,t.id).await.unwrap();}
        assert_eq!(categories.update(u,category.id,None,Some(CategoryType::Income)).await,Err(CategoryError::Referenced));
        assert!(categories.update(u,category.id,Some("Renamed"),Some(CategoryType::Expense)).await.is_ok());
        assert!(sqlx::query("UPDATE category SET type='income' WHERE id=$1").bind(category.id).execute(&pool).await.is_err());
    }
    categories.set_active(u,category.id,false).await.unwrap();
    // Recreate another row using a new category and exercise a raw SQL type-edit wait.
    let c=categories.create(u,"Raced",CategoryType::Income).await.unwrap();
    let mut writer=pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM category WHERE id=$1 FOR SHARE").bind(c.id).execute(&mut *writer).await.unwrap();
    let worker_pool=pool.clone();let id=c.id;
    let task=tokio::spawn(async move {sqlx::query("UPDATE category SET type='expense' WHERE id=$1").bind(id).execute(&worker_pool).await});
    let start=std::time::Instant::now();
    loop {
        let waiting:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND pid<>pg_backend_pid())").fetch_one(&pool).await.unwrap();
        if waiting {break;}assert!(start.elapsed().as_secs()<10);tokio::task::yield_now().await;
    }
    sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,category_id,amount,description) VALUES($1,1,'income',$2,1,'Concurrent')").bind(a.id).bind(c.id).execute(&mut *writer).await.unwrap();writer.commit().await.unwrap();
    let error=task.await.unwrap().unwrap_err();assert_eq!(error.as_database_error().unwrap().constraint(),Some("category_type_referenced"));
}

```

### Concrete existing-file edits

The following script describes exact focused replacements for the inventoried existing files; execute once after installing new source files.

```python
from pathlib import Path
p=Path('crates/spendsense-app/src/lib.rs');p.write_text(p.read_text()+'\npub mod transaction;\n')
p=Path('crates/spendsense-postgres/src/lib.rs');p.write_text('mod transaction;\n'+p.read_text())
p=Path('crates/spendsense-postgres/src/account.rs');s=p.read_text().replace("CASE WHEN ft.adjustment_direction='increase' THEN ft.amount ELSE -ft.amount END","CASE WHEN ft.type='income' THEN ft.amount WHEN ft.type='expense' THEN -ft.amount WHEN ft.type='adjustment' AND ft.adjustment_direction='increase' THEN ft.amount WHEN ft.type='adjustment' AND ft.adjustment_direction='decrease' THEN -ft.amount END");p.write_text(s)
p=Path('crates/spendsense-app/src/category.rs');p.write_text(p.read_text().replace('    Incompatible,','    Incompatible,\n    Referenced,'))
p=Path('crates/spendsense-postgres/src/category.rs');s=p.read_text().replace('    } else {\n        CategoryError::Storage','    } else if error.as_database_error().is_some_and(|e| e.constraint()==Some("category_type_referenced")) {\n        CategoryError::Referenced\n    } else {\n        CategoryError::Storage',1)
old='''        let current = self
            .visible(owner, id)
            .await?
            .ok_or(CategoryError::NotFound)?;'''
new='''        let mut tx=self.pool.begin().await.map_err(map_error)?;
        let row:Option<Row>=sqlx::query_as("SELECT id,user_id,name,type,status,is_system FROM category WHERE id=$1 AND deleted_at IS NULL AND (is_system OR user_id=$2) FOR UPDATE")
            .bind(id).bind(owner).fetch_optional(&mut *tx).await.map_err(map_error)?;
        let current=decode(row.ok_or(CategoryError::NotFound)?)?;'''
assert old in s;s=s.replace(old,new)
s=s.replace('        let row: Option<Row> = sqlx::query_as(\n            "UPDATE category', '''        if kind.is_some_and(|kind|kind!=current.kind.as_str()) {
            let referenced:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM financial_transaction WHERE category_id=$1)")
                .bind(id).fetch_one(&mut *tx).await.map_err(map_error)?;
            if referenced {return Err(CategoryError::Referenced);}
        }
        let row: Option<Row> = sqlx::query_as(
            "UPDATE category''')
s=s.replace('.fetch_optional(&self.pool).await.map_err(map_error)?;\n        decode(row.ok_or(CategoryError::NotFound)?)','.fetch_optional(&mut *tx).await.map_err(map_error)?;\n        let result=decode(row.ok_or(CategoryError::NotFound)?)?;\n        tx.commit().await.map_err(map_error)?;\n        Ok(result)')
p.write_text(s)
p=Path('crates/spendsense-http/src/category.rs');s=p.read_text().replace('        CategoryError::Storage =>', '''        CategoryError::Referenced => (StatusCode::CONFLICT,"category_type_referenced","A historically used category cannot change type"),
        CategoryError::Storage =>''');p.write_text(s)
p=Path('crates/spendsense-http/src/lib.rs');s=p.read_text();s='mod transaction;\nuse spendsense_app::transaction::Transactions;\n'+s
s=s.replace('    accounts: Option<Arc<Accounts>>,','    accounts: Option<Arc<Accounts>>,\n    transactions: Option<Arc<Transactions>>,')
s=s.replace('pub fn router_with_auth(','#[allow(clippy::too_many_arguments)]\npub fn router_with_auth(')
s=s.replace('    accounts: Arc<Accounts>,','    accounts: Arc<Accounts>,\n    transactions: Arc<Transactions>,')
s=s.replace('        accounts: Some(accounts),','        accounts: Some(accounts),\n        transactions: Some(transactions),')
s=s.replace('accounts: None,','accounts: None,\n                transactions: None,')
s=s.replace('        .merge(account::routes())','        .merge(account::routes())\n        .merge(transaction::routes())')
s=s.replace('            Arc::new(Accounts::new(Arc::new(UnusedAccounts))),','            Arc::new(Accounts::new(Arc::new(UnusedAccounts))),\n            Arc::new(Transactions::new(Arc::new(UnusedTransactions))),')
s=s.replace('    struct UnusedAccounts;','''    struct UnusedTransactions;
    #[async_trait]
    impl spendsense_app::transaction::TransactionStore for UnusedTransactions {
        async fn list(&self,_:i64,_:spendsense_app::transaction::TransactionFilter)->Result<spendsense_app::transaction::TransactionPage,spendsense_app::transaction::TransactionError> {unreachable!()}
        async fn get(&self,_:i64,_:i64)->Result<Option<spendsense_app::transaction::Transaction>,spendsense_app::transaction::TransactionError> {unreachable!()}
        async fn create(&self,_:i64,_:&str,_:spendsense_app::transaction::TransactionDraft)->Result<spendsense_app::transaction::Transaction,spendsense_app::transaction::TransactionError> {unreachable!()}
        async fn update(&self,_:i64,_:i64,_:spendsense_app::transaction::TransactionPatch)->Result<spendsense_app::transaction::Transaction,spendsense_app::transaction::TransactionError> {unreachable!()}
        async fn delete(&self,_:i64,_:i64)->Result<(),spendsense_app::transaction::TransactionError> {unreachable!()}
    }
    struct UnusedAccounts;''')
s=s.replace('            ("GET", "/v1/categories"),','''            ("GET", "/v1/transactions"),
            ("POST", "/v1/transactions"),
            ("GET", "/v1/transactions/1"),
            ("PATCH", "/v1/transactions/1"),
            ("DELETE", "/v1/transactions/1"),
            ("GET", "/v1/categories"),''')
s=s.replace('spec["paths"].as_object().unwrap().len(), 12','spec["paths"].as_object().unwrap().len(), 14').replace('operation_count, 15','operation_count, 20')
p.write_text(s)
for path in ['crates/spendsense-http/src/account.rs','crates/spendsense-http/src/category.rs']:
 p=Path(path);p.write_text(p.read_text().replace('            profiles: None,','            profiles: None,\n            transactions: None,'))
p=Path('crates/spendsense-http/src/main.rs');s=p.read_text().replace('    let readiness = Arc::new(Readiness::new(database));','    let transactions=Arc::new(spendsense_app::transaction::Transactions::new(database.clone()));\n    let readiness = Arc::new(Readiness::new(database));').replace('        accounts,','        accounts,\n        transactions,');p.write_text(s)
p=Path('crates/spendsense-http/src/docs.rs');s=p.read_text().replace('paths(crate::live,','paths(crate::transaction::list,crate::transaction::create,crate::transaction::detail,crate::transaction::update,crate::transaction::delete,crate::live,').replace('        (name = "Health",','        (name = "Transactions", description = "Caller-owned income, expenses and adjustments"),\n        (name = "Health",').replace('Category, reference-data and account resources','Category, reference-data, account and transaction resources');p.write_text(s)

```

### Documentation/contract test completion

Stage 4 README will document the agreed route/status table and literal create/PATCH/query examples. Stage 5 extends lib.rs OpenAPI assertions to all five transaction operations (GET list 200/400/401/403/500, POST 201/400/401/403/404/409/500, GET detail 200/400/401/403/404/500, PATCH 200/400/401/403/404/409/500, DELETE 204/400/401/403/404/409/500), bearer security, required key and empty DELETE response. Stage 6 exact page content follows its content table and links the implemented code/tests; no unverified production claims.

### Verification progress

2026-11-12: Stage 1 migration and signed projection installed. Existing real PostgreSQL regressions passed (six accounts, one category). Initial sandboxed database connection was denied; rerun with approved local database access passed. Stage 2 application unit/doc tests passed (10 unit tests). Remaining stage-specific and full workspace verification pending.

| 2026-11-12 | 1 / existing account regression fixture | Raw SQL deletion of an opening entry | Transaction-scoped trigger disable/enable only to simulate a pre-BE09 tombstone | Preserve legacy balance/index assertions while new openings are immutable | All six existing account tests passed; dedicated BE09 raw mutation rejection test follows |
| 2026-11-12 | 2–4 | Proposed Rust source formatting/imports | Compiler-required imports and rustfmt-equivalent formatting | Behavior-preserving syntax only | Stage and workspace checks recorded below |

### Verification update / pending narrow amendment

Stages 1–3 verified: 10 application unit tests; six original account regressions and category regression; six initial BE09 database tests. Expanded database suite passed nine transaction cases, seven account cases, two category cases, identity and reference tests. Category trigger observes a newly committed reference after waiting, verified by direct-SQL race. Pre-BE09 migration preserves opening ID/amount/date/balance. Query-plan sample over 20,000 rows: indexed combined queries approximately 0.83–1.10 ms locally; synthetic fixture is not a production benchmark. HTTP library compilation passed; routed/spec tests are pending two omitted AppState test fixture fields in profile.rs/reference_data.rs. Requested agreement to add those plus transaction paths to existing auth.rs profile-gate test. No changes to those three files made while approval is pending. Remaining independent docs and tests progressed.

Small compiler-required equivalents: Utoipa does not accept enum_values attributes on fields; schema_with helper builders encode identical type/direction/sort enums. PATCH required-value schema excludes null while nullable patch fields retain it. Input Default uses derive as required by Clippy. Test imports include AccountChange. These stay inside the specified code areas and preserve the contract.

### Historical handoff state (superseded by final verification)

Implementation is complete inside the current inventory. Pending requested agreement: add `transactions: None` only to AppState test fixtures in `crates/spendsense-http/src/profile.rs` and `crates/spendsense-http/src/reference_data.rs`, plus transaction paths to the existing completed-profile predicate test in `crates/spendsense-http/src/auth.rs`. Then run HTTP tests, fix any failures inside agreed areas, run full workspace Clippy/tests, finalize knowledge verification statements and checklist/status. These three files are untouched.

Passed: `cargo fmt --all -- --check`; `cargo clippy --workspace --lib --bins --locked -- -D warnings`; `cargo clippy -p spendsense-app -p spendsense-postgres --all-targets --locked -- -D warnings`; application unit tests (10); PostgreSQL account (7), category (2), identity (1), reference (1), expanded transaction tests (9). Database runs use approved localhost access; initial sandbox network denial was resolved. HTTP lib compiles; all-target/workspace test compilation awaits the two fixture additions. Query sample output captured from isolated 20,000-row test: approximately 1.097 ms owner/combined filter, 0.830 ms account/combined filter with bitmap index scans. Knowledge link check and git diff --check pass. No live Auth0/deployment check.

## Integration revision — 2026-11-13

The user's instruction “Integrate into main” authorizes the three prerequisite test-only additions requested in the prior turn and final verification before merging. The inventory above now includes profile.rs/reference_data.rs fixture updates and auth.rs profile-gate test paths. This supersedes the pending-amendment handoff state. No application contract change.

```diff
// profile.rs and reference_data.rs: existing test AppState literals
 accounts: None,
+transactions: None,
// auth.rs: existing profile-gate path test
+"/v1/transactions",
+"/v1/transactions/1",
```

Verification: run HTTP unit tests, full workspace tests against PostgreSQL, formatting and all-target Clippy; resolve failures within the approved scope, refresh final knowledge and status, commit on codex/be-09-transactions, then fast-forward clean local main. No push requested.

## Final verification — 2026-11-13

The integration request resolved the three fixture/test-only inventory additions. Implemented exactly: profile.rs/reference_data.rs receive transactions: None in test state; auth.rs profile gate checks transaction collection/detail paths. No public behavior change.

Passed on the final application code:

- `cargo fmt --all -- --check`.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`.
- `DATABASE_URL=<local isolated PostgreSQL test database> cargo test --workspace --locked`: 39 unit tests (10 application, 29 HTTP), 20 PostgreSQL tests (7 account, 2 category, 1 identity, 1 reference, 9 transaction), all doc tests.
- Knowledge source links/index reachability and `git diff --check`.

All six stages and implementation acceptance criteria are complete. Knowledge pages now cite verified final code, including historical category guards, original-snapshot idempotency, exact signed balances and soft-delete effects. Source proposals in the appendix use pre-rustfmt syntax; compiler-required equivalent schema builders/derive/imports and fixture legacy setup are recorded in Deviations. Final code/test links are authoritative for these small differences. Query measurements remain synthetic local samples, not production guarantees. Live Auth0/frontend/deployment and BE-10/11 are not claimed.

The user requested integration into local main. Existing main-checkout changes to two knowledge documents must be preserved as uncommitted local changes outside the BE-09 commit. No remote push requested.
