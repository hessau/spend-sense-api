# PATCH /v1/accounts/{accountId}/credit-card-settings

Last verified: 2026-11-15

Requires authenticated completed profile and owned nonclosed card. Accepts positive expected_version and present credit_limit as a decimal string or null to clear. Omission, unknown/calendar fields and malformed input return 400. A set limit must be positive and respect currency precision. Lowering it below debt succeeds without changing debt.

Parent locking serializes updates; stale versions return 409 settings_version_conflict. Closed cards return 409 card_lifecycle_conflict. No-op preserves version/timestamps; actual changes increment version. Inactive configuration is allowed; foreign/missing/non-card resources return 404. Returns complete settings.

Sources: [HTTP/DTOs](../../../../crates/spendsense-http/src/credit_card.rs), [adapter](../../../../crates/spendsense-postgres/src/credit_card.rs), [guards](../../../../crates/spendsense-postgres/migrations/20261115000000_credit_card_foundation.sql), [tests](../../../../crates/spendsense-postgres/tests/credit_cards.rs). Routed validation/null/version tests and concurrent database updates pass.
