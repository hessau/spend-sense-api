# GET /v1/transactions

Installment extension verified 2026-11-15: each result additionally includes nullable installment_plan identity/first date/count, null operation-specific credit_impact and empty warnings. Plan identity is projected in the existing SQL statement; schedules do not add history expense rows. Full original purchase amount remains visible. Sources: [adapter](../../../../crates/spendsense-postgres/src/transaction.rs), [tests](../../../../crates/spendsense-postgres/tests/installments.rs).

Last verified: 2026-11-13

Requires bearer authentication and completed profile.

List caller-owned live history, including read-only opening adjustments and linked transfer movements. Type filters accept transfer_in/transfer_out; responses include nullable transfer_id. Optional account_id/currency_id/category_id/type/from/to combine with AND; UTC from inclusive/to exclusive, offsets required. limit 1–100/default50, offset>=0/default0, sort=date_desc default or date_asc with id tie-breaker. Response 200 data array plus pagination.limit/offset/has_more. Foreign filters return empty data; pages can shift during concurrent writes. Invalid query400, bearer401, profile403, storage500.

See [shared transaction rules](../../domains/transactions/rules.md). Routed/OpenAPI tests and real PostgreSQL behavior verified; full workspace checks passed on 2026-11-13. No live Auth0/frontend deployment was tested.

Sources: [application](../../../../crates/spendsense-app/src/transaction.rs), [PostgreSQL](../../../../crates/spendsense-postgres/src/transaction.rs), [HTTP](../../../../crates/spendsense-http/src/transaction.rs), [database tests](../../../../crates/spendsense-postgres/tests/transactions.rs).
