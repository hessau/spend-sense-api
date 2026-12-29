# PATCH /v1/transactions/{transactionId}

Installment extension verified 2026-11-15: planned purchases permit description/notes only; financial fields, category, date, account/currency and deletion remain immutable (409 installment_purchase_immutable). Allowed ordinary expense edits return target-card credit impact and nonblocking warnings using replacement arithmetic, not double subtraction. A successful update does not rewrite saved create receipts. Sources: [adapter](../../../../crates/spendsense-postgres/src/transaction.rs), [tests](../../../../crates/spendsense-postgres/tests/installments.rs).

Budget links, verified 2026-12-28: a single link for the whole transaction follows its new amount. 409 `budget_amount_below_links` when the amount would go below its links, and 409 `budget_has_links` when the type or currency would change. [Tests](../../../../crates/spendsense-postgres/tests/budget_links.rs).

Last verified: 2026-11-13

Requires bearer authentication and completed profile.

Partial absolute update. Omission keeps values; explicit null clears only category_id/adjustment_direction/notes. Empty patch and null required values invalid. Complete resulting record validated under locks; type/account/currency changes allowed among owned active positions. Retained inactive same-type category allowed; newly selected categories active/compatible. Old/new balance effects change atomically. Effective no-op preserves updated_at. Opening entry edits409. Response200; input400, bearer401, profile403, missing/foreign/deleted404, lifecycle/concurrent409, storage500.

See [shared transaction rules](../../domains/transactions/rules.md). Routed/OpenAPI tests and real PostgreSQL behavior verified; full workspace checks passed on 2026-11-13. No live Auth0/frontend deployment was tested.

Sources: [application](../../../../crates/spendsense-app/src/transaction.rs), [PostgreSQL](../../../../crates/spendsense-postgres/src/transaction.rs), [HTTP](../../../../crates/spendsense-http/src/transaction.rs), [database tests](../../../../crates/spendsense-postgres/tests/transactions.rs).
