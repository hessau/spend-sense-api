# POST /v1/accounts/{accountId}/close

Last verified: 2026-11-09

No body fields are consumed. Permanently closes owned active/inactive account and returns 200 metadata. Already closed succeeds idempotently and preserves updated_at. Positive ID required (400 validation_error); missing/foreign returns 404 not_found. Row/ownership/type survive; no deleted_at write or balance precondition. Future edits/reactivation/deactivation fail with 409 account_closed.

Requires bearer authentication and a completed local profile (401 unauthorized / 403 profile_required). Success is wrapped in data. Errors use error.code/message/request_id and optional fields; request_id matches x-request-id. Storage failures return 500 internal_error without database details.

Metadata includes id, name, nullable alias (always present), account_type_id, account_type_name, category and status. Ownership IDs, timestamps, currencies and balances are omitted. Currency filters/setup, opening adjustments and ledger balances await BE-08/09.

Sources: [application](../../../../crates/spendsense-app/src/account.rs), [HTTP and routed tests](../../../../crates/spendsense-http/src/account.rs), [adapter](../../../../crates/spendsense-postgres/src/account.rs), [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs), [protected router/bearer/OpenAPI tests](../../../../crates/spendsense-http/src/lib.rs), [profile gate](../../../../crates/spendsense-http/src/auth.rs). Shared rules: [accounts](../../domains/accounts/rules.md). Verification results and limits: [plan](../../../plans/be-07-account-management.md).
