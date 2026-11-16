# Credit card billing storage

Last verified: 2026-11-15

## Implemented foundation

The [20261115000000 migration](../../../../crates/spendsense-postgres/migrations/20261115000000_credit_card_foundation.sql) adds `credit_card_settings`, keyed by `account_id`, and `account_create_receipt`, keyed by `(user_id,key)`. Settings store optional `NUMERIC(19,4)` credit limit, closing day, due-day offset, IANA timezone, version, and audit timestamps. Limits must be positive when configured and respect the card currency precision; there is no constraint comparing debt with the limit.

Deferred configuration guards on account/settings/currency require settings exactly for credit accounts and one active card currency. BEFORE guards prevent card currency replacement, conversion into/out of credit through account type changes, changes to the calendar, removal of settings, closed settings writes, and unsupported card movements. Account-type category changes cannot change credit semantics on referenced types. Limit-only changes increment version and updated time; effective no-ops preserve them.

Account receipts store normalized-request and original-result JSONB plus the created account FK. A deferred completion trigger rejects unfinished receipts. The adapter reserves/finalizes receipts atomically, compares normalized decimal/date/name/settings intent and replays original typed tuple snapshots before live-state checks. Failed creation rolls back; concurrent identical keys commit one card. HTTP create now accepts settings and the conditional create key, and account responses include nullable settings. Settings/credit-preview ports and HTTP routes are connected.

## Implemented installment storage

The [installment migration](../../../../crates/spendsense-postgres/migrations/20261115000001_installment_statements.sql) adds installment_plan (unique purchase FK) and installment rows (unique plan/sequence). Deferred checks require exactly 1..count, exact principal conservation, actual currency precision, earliest minor-unit remainder distribution and monthly dates from the original first-date anchor. Plans/schedules are immutable. Planned source financial/category/date/deletion changes are rejected, while descriptions/notes may change. Direct plan insertion requires an active card.

transaction_create_receipt gains response_metadata JSONB default empty-object, storing original plan identity, operation credit impact and warning codes. Optional normalized plan intent participates only when supplied, preserving ordinary legacy request equality. Replay restores saved metadata rather than live state. Creation commits one expense, plan, entire schedule and original receipt together; failures roll back all of them. An indexed plan JSON projection is included in existing transaction/detail/history/dashboard SQL without extra per-row database round trips.

SQL card-period helpers enforce earliest tracked expense dates. Explicit timestamp-without-timezone conversion keeps date-only month math independent of connection timezone; cross-layer tests cover UTC, Mexico City, Kiritimati's date-line boundary, leap years and clamped closing days. Future card purchase instants are rejected.

## Implemented statement storage

The installment migration also creates credit_card_statement and credit_card_statement_item. A partial unique index allows one draft per card/currency; guarded periods advance without gaps and retain their calendar/timezone snapshots. Draft sources are computed by card_statement_sources; items persist only when closed. Deferred checks reject committed draft items and incomplete closed membership. Source uniqueness prevents double billing. Regular expenses use their local transaction date; installments use scheduled date and exclude direct billing of their full purchase.

Closing locks the parent account then statement, checks reviewed version and local-day eligibility, snapshots items, closes the period and creates the immediate next draft atomically. Already-closed retries are idempotent. Source-changing writes invalidate affected draft versions. Billed purchases retain immutable financial fields and closed labels remain snapshots. card_has_obligations prevents closure with unbilled/future portions or unpaid closed bills, using actual allocation totals after the payment migration.

## Implemented payment storage

The [payment migration](../../../../crates/spendsense-postgres/migrations/20261115000002_statement_payments.sql) creates statement_payment_allocation and card_operation_receipt. Allocations link one closed statement to an incoming transfer, with one immutable pair and exact positive amount. Guards lock transfer, sorted parents, then statement and enforce live owner/currency/lifecycle eligibility and both aggregate ceilings. Allocated transfers and their movements reject updates/deletion. Combined payment creates its new transfer under existing sorted parent locks, then allocates and commits once; no competing transaction can see that new transfer before commit. Existing-transfer allocation follows the transfer-first order used by ordinary edit/delete.

Operation receipts are keyed by user, operation and retry key, contain normalized intent and original primitive response snapshots, and cannot commit incomplete. Identical retries replay original financial output independently of later state; changed intent conflicts. Statement reads derive allocated totals and remaining/payment status without changing frozen item snapshots. Bounded lists expose saved allocations and positive unallocated transfer remainders.

## Not implemented

Summary and due-month forecast projections use repeatable-read read-only transactions, aggregate items/allocations independently, and expose bounded windows without deriving totals from list pages. Twenty checked frontend examples cover complete serialized contracts. Plan billing status and statement links derive from closed items independently of payment status. External frontend/deployment checks remain outstanding; refunds/imports/calendar changes remain deferred.

## Evidence

Final backend verification: make test passes 126 tests (21 app, 40 HTTP, 65 PostgreSQL). Six reporting tests cover exact aggregates, delayed first bills, null/credit/lifecycle, due months and monthly-period guard validation. Upgrade tests preserve pre-feature populated transfers, tombstones, movements and original receipt snapshots across all three card migrations and repeat application. No application database was migrated/reset.

Seven [payment integration tests](../../../../crates/spendsense-postgres/tests/statement_payments.rs), eight statement tests and five transfer/reporting tests pass; all 38 HTTP tests pass. Payment tests cover receipt/transfer/allocation rollback, settlement, original snapshots, concurrency, direct-SQL protections, discovery and lifecycle/precision limits.

Eight [statement integration tests](../../../../crates/spendsense-postgres/tests/statements.rs) pass, including both deterministic purchase/close transaction orders, local midnight, mixed membership, concurrent retries, version conflicts, closed-source protection and atomic successor failure. The 37 HTTP tests and workspace warnings-denied Clippy pass with the statement operations connected.

Full workspace passed 96 tests (20 app, 36 HTTP, 40 DB) before focused guard/calendar additions. The latest eight [installment tests](../../../../crates/spendsense-postgres/tests/installments.rs) pass, proving rollback, metadata retry, principal/report reconciliation, ownership/pagination, SQL guard/lifecycle rules, exact thirds and date-only calendar equivalence. [Domain rules](../../domains/credit-cards/rules.md) and the plan record current limitations.
