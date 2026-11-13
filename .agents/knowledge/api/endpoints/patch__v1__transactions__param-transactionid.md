# PATCH /v1/transactions/{transactionId}

Last verified: 2026-11-13

Requires bearer authentication and completed profile.

Partial absolute update. Omission keeps values; explicit null clears only category_id/adjustment_direction/notes. Empty patch and null required values invalid. Complete resulting record validated under locks; type/account/currency changes allowed among owned active positions. Retained inactive same-type category allowed; newly selected categories active/compatible. Old/new balance effects change atomically. Effective no-op preserves updated_at. Opening entry edits409. Response200; input400, bearer401, profile403, missing/foreign/deleted404, lifecycle/concurrent409, storage500.

See [shared transaction rules](../../domains/transactions/rules.md). Routed/OpenAPI tests and real PostgreSQL behavior verified; full workspace checks passed on 2026-11-13. No live Auth0/frontend deployment was tested.

Sources: [application](../../../../crates/spendsense-app/src/transaction.rs), [PostgreSQL](../../../../crates/spendsense-postgres/src/transaction.rs), [HTTP](../../../../crates/spendsense-http/src/transaction.rs), [database tests](../../../../crates/spendsense-postgres/tests/transactions.rs).
