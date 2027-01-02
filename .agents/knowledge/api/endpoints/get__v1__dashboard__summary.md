# GET /v1/dashboard/summary

Last verified: 2026-11-13

Requires bearer authentication, active identity and complete profile. Ownership comes from the
caller. Unknown fields/owner IDs are rejected. Money uses decimal strings and timestamps use UTC.

Return 200 data timezone=UTC, account_balances, balances_by_currency, period_totals, spending_by_category and recent_transactions. Optional account_id/currency_id/from/to combine with AND. Balances use lifetime history; other components use the period and include closed/inactive history. `account_balances` lists every account with an active position, including closed and deactivated ones, each carrying `active`. `balances_by_currency` sums only the active ones, so it stays the money that can still be spent. Recent rows are limited to ten. Empty results are arrays.

Input errors 400, missing bearer 401, pending profile 403, missing/foreign transfer 404,
lifecycle/idempotency conflicts 409, storage 500. Dashboard uses 400/401/403/500.
Standard envelopes and request IDs apply. Failed mutations change no balances.

See [shared rules](../../domains/transfers/rules.md) and [full contract](../../../../README.md#transfers).
Sources: [transfer HTTP](../../../../crates/spendsense-http/src/transfer.rs),
[dashboard HTTP](../../../../crates/spendsense-http/src/dashboard.rs),
[tests](../../../../crates/spendsense-postgres/tests/transfers_reporting.rs).
Live Auth0/deployed integration is unverified.
