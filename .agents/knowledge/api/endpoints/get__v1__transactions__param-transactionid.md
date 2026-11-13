# GET /v1/transactions/{transactionId}

Last verified: 2026-11-13

Requires bearer authentication and completed profile.

Get complete caller-owned live transaction. Response200 data includes original currency amount string, UTC date, type/category/direction, description/notes, opening marker and audit dates. Inactive/closed historical metadata remains readable. Invalid ID400, bearer401, profile403, missing/foreign/deleted404, storage500.

See [shared transaction rules](../../domains/transactions/rules.md). Routed/OpenAPI tests and real PostgreSQL behavior verified; full workspace checks passed on 2026-11-13. No live Auth0/frontend deployment was tested.

Sources: [application](../../../../crates/spendsense-app/src/transaction.rs), [PostgreSQL](../../../../crates/spendsense-postgres/src/transaction.rs), [HTTP](../../../../crates/spendsense-http/src/transaction.rs), [database tests](../../../../crates/spendsense-postgres/tests/transactions.rs).
