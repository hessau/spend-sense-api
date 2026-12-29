# POST /v1/transactions

Installment extension verified 2026-11-15: optional installment_plan contains installment_count 2–120, optional first_billing_date (YYYY-MM-DD) and expected_settings_version. Allowed only for owned active-card expenses. Full amount remains the expense; plan/schedule and receipt metadata commit atomically. Return nullable plan identity and credit_impact plus warnings; exceeded credit is a successful nonblocking warning. Original retries restore saved metadata after source/limit changes. Stale settings and untracked/future card dates conflict. Sources: [HTTP](../../../../crates/spendsense-http/src/transaction.rs), [adapter](../../../../crates/spendsense-postgres/src/transaction.rs), [tests](../../../../crates/spendsense-postgres/tests/installments.rs).

Budget items, verified 2026-12-28: optional `budget_item_id` links the whole transaction to that item, in any month. With it, `final_payment: true` marks the item as paid even if less than was left is paid; without an item it is refused. Both are saved or neither is. The item is part of the request, so the same key without it answers 409 `idempotency_conflict`. Refusals: 404 `not_found` for the item, 409 `budget_link_mismatch`. [Tests](../../../../crates/spendsense-postgres/tests/budget_links.rs).

Last verified: 2026-11-13

Requires bearer authentication and completed profile.

Create income/expense/adjustment under an active owned account/position. Required type/account_id/currency_id/positive decimal-string amount/offset transaction_date/description; income/expense category required, adjustment direction required and category absent. Optional notes. Server fields denied. Required Idempotency-Key per user/create; original snapshot retained indefinitely; retry201 with fresh request ID, conflicting content409, failed operation releases key. Responses201, validation/category400, bearer401, profile403, foreign/missing account404, lifecycle/key409, storage500.

See [shared transaction rules](../../domains/transactions/rules.md). Routed/OpenAPI tests and real PostgreSQL behavior verified; full workspace checks passed on 2026-11-13. No live Auth0/frontend deployment was tested.

Sources: [application](../../../../crates/spendsense-app/src/transaction.rs), [PostgreSQL](../../../../crates/spendsense-postgres/src/transaction.rs), [HTTP](../../../../crates/spendsense-http/src/transaction.rs), [database tests](../../../../crates/spendsense-postgres/tests/transactions.rs).
