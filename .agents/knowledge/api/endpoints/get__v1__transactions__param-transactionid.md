# GET /v1/transactions/{transactionId}

Installment extension verified 2026-11-15: detail includes nullable plan identity/count/first date, null operation-specific credit_impact and empty warnings, preserving the full expense amount. Saved schedule detail is available through GET /v1/installment-plans/{planId}. Sources: [adapter](../../../../crates/spendsense-postgres/src/transaction.rs), [tests](../../../../crates/spendsense-postgres/tests/installments.rs).

Last verified: 2026-11-13

Requires bearer authentication and completed profile.

Get complete caller-owned live transaction. Response200 data includes original currency amount string, UTC date, type/category/direction, description/notes, opening marker and audit dates. Inactive/closed historical metadata remains readable. Invalid ID400, bearer401, profile403, missing/foreign/deleted404, storage500.

See [shared transaction rules](../../domains/transactions/rules.md). Routed/OpenAPI tests and real PostgreSQL behavior verified; full workspace checks passed on 2026-11-13. No live Auth0/frontend deployment was tested.

Sources: [application](../../../../crates/spendsense-app/src/transaction.rs), [PostgreSQL](../../../../crates/spendsense-postgres/src/transaction.rs), [HTTP](../../../../crates/spendsense-http/src/transaction.rs), [database tests](../../../../crates/spendsense-postgres/tests/transactions.rs).
