# Backend workstream status against the MVP requirements

Last verified: 2026-11-15

Backend repository features BE-01–04 and BE-06–13 are implemented. BE-05 additional people
management remains explicitly deferred. Live Auth0 tenant setup and frontend/deployed end-to-end
acceptance remain external release checks; automated backend tests do not establish those criteria.

| Workstream | Evidence |
| --- | --- |
| BE-01/02 | Configuration, migrations, health, request IDs, envelopes, OIDC verification, identity provisioning, pending profiles and atomic self Person creation. |
| BE-03/04 | Owner-scoped records with two-user isolation; authenticated shared currency/account-type options managed by migrations. |
| BE-06 | Categories, active-name uniqueness, lifecycle, historical type protection and caller-scoped transaction counts. |
| BE-07/08 | Self-owned accounts, lifecycle, multi-currency setup, exactly one active primary, opening adjustments and ledger balances. |
| BE-09 | Ordinary CRUD/history, direction/category rules, combined filters, deterministic pagination and durable receipts. |
| BE-10 | Atomic transfer CRUD, exact amounts/rates, linked movements, owner isolation and original-snapshot replay. |
| BE-11 | Snapshot-consistent dashboard balances, period totals, category spending and recent history, UTC filters and separate currency sums. |
| BE-12/13 | Constraints/indexes, automated validation/ownership/reconciliation/concurrency/rollback/idempotency/history tests and representative performance measurements. |

Historical 2026-11-13 verification: 42 unit/HTTP tests and 25 real PostgreSQL tests passed on PostgreSQL 16.4.
A 20,000-movement fixture measured dashboard 13 ms and list 1 ms with an indexed history query.
These local measurements are not deployment guarantees. Docker was unresponsive, so tests used
an isolated temporary PostgreSQL server at localhost:55432; no application data was reset.

Sources: [requirements](../../../../spendsense-product-requirements.md),
[rules](../../domains/transfers/rules.md),
[tests](../../../../crates/spendsense-postgres/tests/transfers_reporting.rs),
[HTTP contracts](../../../../README.md).

## Credit-card extension — 2026-11-15

Backend card setup, informational limits, exact installment purchases, immutable statements, manual payment allocation, summary and due-month forecast are implemented. make test passes 126 tests (21 app, 40 HTTP, 65 PostgreSQL), with warnings-denied workspace Clippy, formatting and whitespace checks. Populated pre-feature upgrade and controlled financial races are covered. Twenty checked frontend examples accompany generated OpenAPI. See [card rules](../../domains/credit-cards/rules.md), [API contracts](../../api/credit-card-contracts.md) and [plan](../../../plans/credit-card-installments.md). Refunds/imports/calendar changes/interest/minimum payments remain deferred. Frontend/deployed Auth0 and bank reconciliation were not verified. This extension does not silently promote other deferred features into MVP scope.

## Requirements audit on 2026-11-12 (before BE-08 integration)

Historical findings below describe the BE-07 baseline; the current BE-08 status and verification are recorded above.

The checkout was clean at `f8400c5` (`Implement BE-07 account metadata and lifecycle`) before this knowledge update. Inspection of the [account HTTP DTOs and filters](../../../../crates/spendsense-http/src/account.rs), [application model](../../../../crates/spendsense-app/src/account.rs), [adapter](../../../../crates/spendsense-postgres/src/account.rs), and [migrations](../../../../crates/spendsense-postgres/migrations/) confirms that BE-07 does not yet implement currency filtering or enabled-currency/balance projections. Creation currently accepts metadata without currencies. This is an explicit boundary in the [BE-07 plan](../../../plans/be-07-account-management.md), not completion of the full multi-currency requirements. BE-08 must extend atomic creation and handle existing metadata-only accounts; ledger-derived balances depend on transaction storage.

BE-06 has a [compatibility resolver](../../../../crates/spendsense-app/src/category.rs), but no transaction-write path invokes it yet. Historical category preservation cannot yet be verified against transaction foreign keys because no transaction table exists. Category deactivation is implemented without a public delete route.

Fresh verification: `make test` passed **32 unit tests and 6 PostgreSQL integration tests**, including the three [account tests](../../../../crates/spendsense-postgres/tests/accounts.rs) for ownership/lifecycle, active self Person creation and concurrent mutations. No live Auth0 tenant or deployed frontend/backend integration was tested. Earlier verification entries above are historical.
