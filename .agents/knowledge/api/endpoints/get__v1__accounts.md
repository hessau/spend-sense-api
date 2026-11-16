# GET /v1/accounts

Credit extension verified 2026-11-15: category also accepts credit. Account results include nullable credit_card_settings with exact optional limit, calendar/timezone and version, preserving existing currencies/balance fields. See [card rules](../../domains/credit-cards/rules.md); installment/statement/payment/reporting integration is implemented; frontend/deployed verification remains external. Sources: [HTTP](../../../../crates/spendsense-http/src/account.rs), [projection](../../../../crates/spendsense-postgres/src/account.rs).

Last verified: 2026-11-12

Returns owned non-deleted accounts ordered by lower(name), ID. Filters category, account_type_id, status and currency_id combine. currency_id matches active/non-deleted positions and leaves the complete currency array in each response. Default includes all account statuses. No pagination or side effects.

Requires bearer authentication and a completed local profile (401 unauthorized / 403 profile_required). Success uses data; errors include code, message and request_id matching x-request-id. Invalid/unknown input returns 400; storage errors return generic 500. Missing and foreign accounts/pairs share 404 where applicable.

Account projections include id, name, nullable alias, account type ID/name, category, status and currencies. Each position includes currency_id, code, name, decimal_places, status, is_primary and a decimal-string balance formatted to currency precision. Both active and inactive positions remain visible. Ownership IDs and audit timestamps are omitted.

Sources: [application](../../../../crates/spendsense-app/src/account.rs), [HTTP and routed tests](../../../../crates/spendsense-http/src/account.rs), [adapter](../../../../crates/spendsense-postgres/src/account.rs), [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs). Shared rules: [accounts](../../domains/accounts/rules.md). Verified by local automated tests; live Auth0 not exercised.
