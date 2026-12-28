# DELETE /v1/transactions/{transactionId}

Installment extension verified 2026-11-15: planned expenses cannot be deleted; return 409 installment_purchase_immutable. This preserves source principal and its schedule. Existing non-planned soft-deletion/repeat behavior remains. Sources: [adapter](../../../../crates/spendsense-postgres/src/transaction.rs), [tests](../../../../crates/spendsense-postgres/tests/installments.rs).

Budget links, verified 2026-12-28: deleting a transaction also removes its links. [Tests](../../../../crates/spendsense-postgres/tests/budget_links.rs).

Last verified: 2026-11-13

Requires bearer authentication and completed profile.

Soft-delete live owned ordinary transaction, excluding it from history/balance sources. Requires active account/self Person and active position; opening rows409. Returns204 with empty body; repeated owned tombstone deletion204 even after lifecycle changes. Invalid ID400, bearer401, profile403, missing/foreign404, lifecycle/concurrent409, storage500. No reversal row or physical deletion.

See [shared transaction rules](../../domains/transactions/rules.md). Routed/OpenAPI tests and real PostgreSQL behavior verified; full workspace checks passed on 2026-11-13. No live Auth0/frontend deployment was tested.

Sources: [application](../../../../crates/spendsense-app/src/transaction.rs), [PostgreSQL](../../../../crates/spendsense-postgres/src/transaction.rs), [HTTP](../../../../crates/spendsense-http/src/transaction.rs), [database tests](../../../../crates/spendsense-postgres/tests/transactions.rs).
