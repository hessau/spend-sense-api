# POST /v1/accounts/{accountId}/deactivate

Last verified: 2026-11-09

No body fields are consumed. Sets active/inactive account to inactive and returns 200 metadata. Already inactive is idempotent. Closed returns 409 account_closed. Positive ID required (400 validation_error); missing/foreign returns 404 not_found. Preserves row/history and no-op updated_at.

Requires bearer authentication and a completed local profile (401 unauthorized / 403 profile_required). Success is wrapped in data. Errors use error.code/message/request_id and optional fields; request_id matches x-request-id. Storage failures return 500 internal_error without database details.

Metadata includes id, name, nullable alias (always present), account_type_id, account_type_name, category and status. Ownership IDs, timestamps, currencies and balances are omitted. Currency filters/setup, opening adjustments and ledger balances await BE-08/09.

Sources: [application](../../../../crates/spendsense-app/src/account.rs), [HTTP and routed tests](../../../../crates/spendsense-http/src/account.rs), [adapter](../../../../crates/spendsense-postgres/src/account.rs), [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs), [protected router/bearer/OpenAPI tests](../../../../crates/spendsense-http/src/lib.rs), [profile gate](../../../../crates/spendsense-http/src/auth.rs). Shared rules: [accounts](../../domains/accounts/rules.md). Verification results and limits: [plan](../../../plans/be-07-account-management.md).
