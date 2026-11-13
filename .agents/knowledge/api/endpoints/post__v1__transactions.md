# POST /v1/transactions

Last verified: 2026-11-13

Requires bearer authentication and completed profile.

Create income/expense/adjustment under an active owned account/position. Required type/account_id/currency_id/positive decimal-string amount/offset transaction_date/description; income/expense category required, adjustment direction required and category absent. Optional notes. Server fields denied. Required Idempotency-Key per user/create; original snapshot retained indefinitely; retry201 with fresh request ID, conflicting content409, failed operation releases key. Responses201, validation/category400, bearer401, profile403, foreign/missing account404, lifecycle/key409, storage500.

See [shared transaction rules](../../domains/transactions/rules.md). Routed/OpenAPI tests and real PostgreSQL behavior verified; full workspace checks passed on 2026-11-13. No live Auth0/frontend deployment was tested.

Sources: [application](../../../../crates/spendsense-app/src/transaction.rs), [PostgreSQL](../../../../crates/spendsense-postgres/src/transaction.rs), [HTTP](../../../../crates/spendsense-http/src/transaction.rs), [database tests](../../../../crates/spendsense-postgres/tests/transactions.rs).
