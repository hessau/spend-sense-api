# GET /v1/accounts

Last verified: 2026-11-09

Returns data as an array of caller-owned, non-deleted accounts, including inactive/closed by default. Optional category=transactional|savings, positive account_type_id and status=active|inactive|closed filters combine. Ordered by lower(name), id; unpaginated. Unknown/repeated/malformed filters return 400 validation_error. Currency_id is unsupported. No side effects. Example query: /v1/accounts?category=savings&status=active.

Requires bearer authentication and a completed local profile (401 unauthorized / 403 profile_required). Success is wrapped in data. Errors use error.code/message/request_id and optional fields; request_id matches x-request-id. Storage failures return 500 internal_error without database details.

Metadata includes id, name, nullable alias (always present), account_type_id, account_type_name, category and status. Ownership IDs, timestamps, currencies and balances are omitted. Currency filters/setup, opening adjustments and ledger balances await BE-08/09.

Sources: [application](../../../../crates/spendsense-app/src/account.rs), [HTTP and routed tests](../../../../crates/spendsense-http/src/account.rs), [adapter](../../../../crates/spendsense-postgres/src/account.rs), [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs), [protected router/bearer/OpenAPI tests](../../../../crates/spendsense-http/src/lib.rs), [profile gate](../../../../crates/spendsense-http/src/auth.rs). Shared rules: [accounts](../../domains/accounts/rules.md). Verification results and limits: [plan](../../../plans/be-07-account-management.md).
