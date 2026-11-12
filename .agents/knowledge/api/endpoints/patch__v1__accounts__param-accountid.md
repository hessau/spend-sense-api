# PATCH /v1/accounts/{accountId}

Last verified: 2026-11-09

Accepts name, alias and/or account_type_id. Example {"alias":null} clears alias. Omitted alias preserves it; blank clears it; omitted/null name/type preserve values. Empty effective PATCH returns 400 validation_error. Unknown fields/malformed JSON return 400 invalid_json. Actual type change requires a selectable type (400 account_type_unavailable); unchanged retired type is allowed. Positive ID required (400 validation_error); foreign/missing is 404 not_found; closed is 409 account_closed. Returns 200 metadata. Updates serialize and commit atomically; no-op preserves updated_at.

Requires bearer authentication and a completed local profile (401 unauthorized / 403 profile_required). Success is wrapped in data. Errors use error.code/message/request_id and optional fields; request_id matches x-request-id. Storage failures return 500 internal_error without database details.

Metadata includes id, name, nullable alias (always present), account_type_id, account_type_name, category and status. Ownership IDs, timestamps, currencies and balances are omitted. Currency filters/setup, opening adjustments and ledger balances await BE-08/09.

Sources: [application](../../../../crates/spendsense-app/src/account.rs), [HTTP and routed tests](../../../../crates/spendsense-http/src/account.rs), [adapter](../../../../crates/spendsense-postgres/src/account.rs), [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs), [protected router/bearer/OpenAPI tests](../../../../crates/spendsense-http/src/lib.rs), [profile gate](../../../../crates/spendsense-http/src/auth.rs). Shared rules: [accounts](../../domains/accounts/rules.md). Verification results and limits: [plan](../../../plans/be-07-account-management.md).
