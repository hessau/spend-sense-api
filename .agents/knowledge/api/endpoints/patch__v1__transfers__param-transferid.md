# PATCH /v1/transfers/{transferId}

Last verified: 2026-11-13

Requires bearer authentication, active identity and complete profile. Ownership comes from the
caller. Unknown fields/owner IDs are rejected. Money uses decimal strings and timestamps use UTC.

Merge provided fields and atomically edit both movements. Returns 200 data transfer. Null clears only description/notes. Empty patch fails. Old/new positions must be active.

Input errors 400, missing bearer 401, pending profile 403, missing/foreign transfer 404,
lifecycle/idempotency conflicts 409, storage 500. Dashboard uses 400/401/403/500.
Standard envelopes and request IDs apply. Failed mutations change no balances.

See [shared rules](../../domains/transfers/rules.md) and [full contract](../../../../README.md#transfers).
Sources: [transfer HTTP](../../../../crates/spendsense-http/src/transfer.rs),
[dashboard HTTP](../../../../crates/spendsense-http/src/dashboard.rs),
[tests](../../../../crates/spendsense-postgres/tests/transfers_reporting.rs).
Live Auth0/deployed integration is unverified.
