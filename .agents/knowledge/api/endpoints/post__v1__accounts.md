# POST /v1/accounts

Last verified: 2026-11-12

Requires name, account_type_id and nonempty currencies with distinct currency_id values and exactly one is_primary=true. Optional alias; each opening_balance defaults to decimal string 0, opening_balance_at accepts RFC3339 offset/default server UTC. Returns 201; account, positions and nonzero opening adjustments commit atomically. Rejects client ownership/status. Unavailable type/currency returns 400; missing active self Person returns 409 self_person_required.

Requires bearer authentication and a completed local profile (401 unauthorized / 403 profile_required). Success uses data; errors include code, message and request_id matching x-request-id. Invalid/unknown input returns 400; storage errors return generic 500. Missing and foreign accounts/pairs share 404 where applicable.

Account projections include id, name, nullable alias, account type ID/name, category, status and currencies. Each position includes currency_id, code, name, decimal_places, status, is_primary and a decimal-string balance formatted to currency precision. Both active and inactive positions remain visible. Ownership IDs and audit timestamps are omitted.

Sources: [application](../../../../crates/spendsense-app/src/account.rs), [HTTP and routed tests](../../../../crates/spendsense-http/src/account.rs), [adapter](../../../../crates/spendsense-postgres/src/account.rs), [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs). Shared rules: [accounts](../../domains/accounts/rules.md). Verified by local automated tests; live Auth0 not exercised.
