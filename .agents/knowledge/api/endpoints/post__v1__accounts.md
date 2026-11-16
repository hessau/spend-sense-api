# POST /v1/accounts

Credit extension verified 2026-11-15: creation additionally accepts credit_card_settings (credit_limit decimal string or null, closing_day, due_days_after_close, billing_timezone). Credit cards require a valid Idempotency-Key, one zero-opening primary currency and settings; non-card requests retain their existing body shape. Settings are forbidden for non-card types. Keyed successful requests replay the original account/settings result after later mutations; changed normalized intent returns 409 idempotency_conflict. Account responses include nullable credit_card_settings. Financial billing/plan/payment/reporting flows are implemented; see [card rules](../../domains/credit-cards/rules.md). Sources: [HTTP](../../../../crates/spendsense-http/src/account.rs), [adapter](../../../../crates/spendsense-postgres/src/account.rs), [card DB tests](../../../../crates/spendsense-postgres/tests/credit_cards.rs).

Last verified: 2026-11-12

Requires name, account_type_id and nonempty currencies with distinct currency_id values and exactly one is_primary=true. Optional alias; each opening_balance defaults to decimal string 0, opening_balance_at accepts RFC3339 offset/default server UTC. Returns 201; account, positions and nonzero opening adjustments commit atomically. Rejects client ownership/status. Unavailable type/currency returns 400; missing active self Person returns 409 self_person_required.

Requires bearer authentication and a completed local profile (401 unauthorized / 403 profile_required). Success uses data; errors include code, message and request_id matching x-request-id. Invalid/unknown input returns 400; storage errors return generic 500. Missing and foreign accounts/pairs share 404 where applicable.

Account projections include id, name, nullable alias, account type ID/name, category, status and currencies. Each position includes currency_id, code, name, decimal_places, status, is_primary and a decimal-string balance formatted to currency precision. Both active and inactive positions remain visible. Ownership IDs and audit timestamps are omitted.

Sources: [application](../../../../crates/spendsense-app/src/account.rs), [HTTP and routed tests](../../../../crates/spendsense-http/src/account.rs), [adapter](../../../../crates/spendsense-postgres/src/account.rs), [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs). Shared rules: [accounts](../../domains/accounts/rules.md). Verified by local automated tests; live Auth0 not exercised.
