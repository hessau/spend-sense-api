# GET /v1/statements/{statementId}/payments

Last verified: 2026-11-15

Lists allocations by descending ID. Query limit defaults to 50/max 100; offset defaults to zero. Returns data and pagination with has_more. Each allocation includes id, statement_id, transfer_id, decimal-string amount and created_at. Historical inactive/closed card reads remain available. Totals come from statement detail, independently of page size.

Requires completed-profile bearer authentication. Missing/foreign resources return 404; invalid fields/header/query return 400; auth/profile failures return 401/403. Writes can return 409 idempotency_conflict, payment_allocation_conflict or card_lifecycle_conflict. Successful identical write retries return the original snapshot; refetch current statement state separately. Internal errors use generic 500 and the standard request-ID envelope.

Evidence: [handlers/routed tests](../../../../crates/spendsense-http/src/credit_card.rs), [adapter](../../../../crates/spendsense-postgres/src/credit_card.rs), [payment integration tests](../../../../crates/spendsense-postgres/tests/statement_payments.rs), [card rules](../../domains/credit-cards/rules.md). Seven payment tests and 40 HTTP tests pass; summary/forecast backend verification is complete; frontend/deployed verification remains external.
