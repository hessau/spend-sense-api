# POST /v1/accounts

Last verified: 2026-11-09

Accepts {"name":"Wallet","alias":null,"account_type_id":2}; obtain the actual type ID from reference data. Returns 201 with the created active metadata-only account. Server resolves active self Person; missing/inactive/deleted self returns 409 self_person_required. Invalid/retired/non-MVP type returns 400 account_type_unavailable. Validation returns 400 validation_error; malformed JSON/unknown fields return 400 invalid_json. Ownership/status/currency/balance fields are rejected. Creation is atomic.

Requires bearer authentication and a completed local profile (401 unauthorized / 403 profile_required). Success is wrapped in data. Errors use error.code/message/request_id and optional fields; request_id matches x-request-id. Storage failures return 500 internal_error without database details.

Metadata includes id, name, nullable alias (always present), account_type_id, account_type_name, category and status. Ownership IDs, timestamps, currencies and balances are omitted. Currency filters/setup, opening adjustments and ledger balances await BE-08/09.

Sources: [application](../../../../crates/spendsense-app/src/account.rs), [HTTP and routed tests](../../../../crates/spendsense-http/src/account.rs), [adapter](../../../../crates/spendsense-postgres/src/account.rs), [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs), [protected router/bearer/OpenAPI tests](../../../../crates/spendsense-http/src/lib.rs), [profile gate](../../../../crates/spendsense-http/src/auth.rs). Shared rules: [accounts](../../domains/accounts/rules.md). Verification results and limits: [plan](../../../plans/be-07-account-management.md).
