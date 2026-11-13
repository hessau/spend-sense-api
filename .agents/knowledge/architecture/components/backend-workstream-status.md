# Backend workstream status against the MVP requirements

Last verified: 2026-11-13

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

Verification: 42 unit/HTTP tests and 25 real PostgreSQL tests pass on PostgreSQL 16.4.
A 20,000-movement fixture measured dashboard 13 ms and list 1 ms with an indexed history query.
These local measurements are not deployment guarantees. Docker was unresponsive, so tests used
an isolated temporary PostgreSQL server at localhost:55432; no application data was reset.

Sources: [requirements](../../../../spendsense-product-requirements.md),
[rules](../../domains/transfers/rules.md),
[tests](../../../../crates/spendsense-postgres/tests/transfers_reporting.rs),
[HTTP contracts](../../../../README.md).
