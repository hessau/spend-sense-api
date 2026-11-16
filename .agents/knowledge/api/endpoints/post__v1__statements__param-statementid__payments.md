# POST /v1/statements/{statementId}/payments

Last verified: 2026-11-15

Required Idempotency-Key; JSON source_account_id, exact decimal-string amount, explicit-offset transfer_date, optional description/notes. Creates a same-currency transfer to the statement's card and one allocation atomically. Amount cannot exceed the closed statement remainder. Returns 201 data containing allocation/transfer IDs, original statement totals/payment status and original credit impact. The transfer and allocation roll back together on failure.

Requires completed-profile bearer authentication. Missing/foreign resources return 404; invalid fields/header/query return 400; auth/profile failures return 401/403. Writes can return 409 idempotency_conflict, payment_allocation_conflict or card_lifecycle_conflict. Successful identical write retries return the original snapshot; refetch current statement state separately. Internal errors use generic 500 and the standard request-ID envelope.

Evidence: [handlers/routed tests](../../../../crates/spendsense-http/src/credit_card.rs), [adapter](../../../../crates/spendsense-postgres/src/credit_card.rs), [payment integration tests](../../../../crates/spendsense-postgres/tests/statement_payments.rs), [card rules](../../domains/credit-cards/rules.md). Seven payment tests and 40 HTTP tests pass; summary/forecast backend verification is complete; frontend/deployed verification remains external.
