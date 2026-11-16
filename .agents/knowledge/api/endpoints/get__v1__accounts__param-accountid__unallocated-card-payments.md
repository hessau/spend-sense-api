# GET /v1/accounts/{accountId}/unallocated-card-payments

Last verified: 2026-11-15

Lists incoming transfers with positive remaining unallocated funds, including prepayments and excess. Query limit defaults to 50/max 100; offset defaults to zero. Returns data and pagination, newest transfer IDs first. Each row includes transfer/source/currency identity, destination_amount, allocated_amount, unallocated_amount and transfer_date. Amounts use destination currency and exact strings. Incoming funds already affect the card ledger and credit before allocation.

Requires completed-profile bearer authentication. Missing/foreign resources return 404; invalid fields/header/query return 400; auth/profile failures return 401/403. Writes can return 409 idempotency_conflict, payment_allocation_conflict or card_lifecycle_conflict. Successful identical write retries return the original snapshot; refetch current statement state separately. Internal errors use generic 500 and the standard request-ID envelope.

Evidence: [handlers/routed tests](../../../../crates/spendsense-http/src/credit_card.rs), [adapter](../../../../crates/spendsense-postgres/src/credit_card.rs), [payment integration tests](../../../../crates/spendsense-postgres/tests/statement_payments.rs), [card rules](../../domains/credit-cards/rules.md). Seven payment tests and 38 HTTP tests pass; summary/forecast backend verification is complete; frontend/deployed verification remains external.
