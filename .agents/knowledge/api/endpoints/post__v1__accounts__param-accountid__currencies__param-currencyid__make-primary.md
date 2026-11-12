# POST /v1/accounts/{accountId}/currencies/{currencyId}/make-primary

Last verified: 2026-11-12

No request body required. Returns 200; atomically clears old primary and selects the active target. Repeated calls are no-ops. Inactive target returns 409 currency_inactive; closed parent returns 409 account_closed.

Requires bearer authentication and a completed local profile (401 unauthorized / 403 profile_required). Success uses data; errors include code, message and request_id matching x-request-id. Invalid/unknown input returns 400; storage errors return generic 500. Missing and foreign accounts/pairs share 404 where applicable.

Account projections include id, name, nullable alias, account type ID/name, category, status and currencies. Each position includes currency_id, code, name, decimal_places, status, is_primary and a decimal-string balance formatted to currency precision. Both active and inactive positions remain visible. Ownership IDs and audit timestamps are omitted.

Sources: [application](../../../../crates/spendsense-app/src/account.rs), [HTTP and routed tests](../../../../crates/spendsense-http/src/account.rs), [adapter](../../../../crates/spendsense-postgres/src/account.rs), [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs). Shared rules: [accounts](../../domains/accounts/rules.md). Verified by local automated tests; live Auth0 not exercised.
