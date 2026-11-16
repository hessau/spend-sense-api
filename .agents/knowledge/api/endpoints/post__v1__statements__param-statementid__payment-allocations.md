# POST /v1/statements/{statementId}/payment-allocations

Last verified: 2026-11-15

Required Idempotency-Key; JSON transfer_id and exact decimal-string amount. Assigns available incoming transfer funds to a closed bill without moving money. One immutable allocation per statement/transfer pair; another key cannot increase that pair. Returns 201 with the original allocation and settlement/credit snapshot. Payment and allocation retry keys have separate operation scopes.

Requires completed-profile bearer authentication. Missing/foreign resources return 404; invalid fields/header/query return 400; auth/profile failures return 401/403. Writes can return 409 idempotency_conflict, payment_allocation_conflict or card_lifecycle_conflict. Successful identical write retries return the original snapshot; refetch current statement state separately. Internal errors use generic 500 and the standard request-ID envelope.

Evidence: [handlers/routed tests](../../../../crates/spendsense-http/src/credit_card.rs), [adapter](../../../../crates/spendsense-postgres/src/credit_card.rs), [payment integration tests](../../../../crates/spendsense-postgres/tests/statement_payments.rs), [card rules](../../domains/credit-cards/rules.md). Seven payment tests and 40 HTTP tests pass; summary/forecast backend verification is complete; frontend/deployed verification remains external.
