# GET /v1/accounts/{accountId}/credit-card-settings

Last verified: 2026-11-15

Requires authenticated completed profile. Ownership follows account → Person → user. Invalid positive ID input returns 400; missing, foreign and non-card resources share 404. Inactive/closed history remains readable. Standard data/error envelopes and request IDs apply.

Returns nullable decimal-string credit_limit, closing_day, due_days_after_close, billing_timezone and version. No ledger/configuration write occurs. The card adapter is injected into the protected router from main; old constructors remain supported.

Sources: [HTTP](../../../../crates/spendsense-http/src/credit_card.rs), [PostgreSQL](../../../../crates/spendsense-postgres/src/credit_card.rs), [application port](../../../../crates/spendsense-app/src/credit_card.rs), [tests](../../../../crates/spendsense-postgres/tests/credit_cards.rs). Routed/OpenAPI and PostgreSQL ownership/history tests pass; no live frontend verification.
