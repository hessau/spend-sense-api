# POST /v1/statements/{statementId}/payment-preview

Last verified: 2026-11-16

Read-only authoritative snapshot of a proposed same-currency payment to an owned closed card bill. Requires a bearer-authenticated completed profile. Input is `{ source_account_id, amount, transfer_date }`; amount is a positive decimal string respecting the bill currency precision, date an RFC3339 instant with offset. Unknown input fields are rejected. No Idempotency-Key or expected_version is required.

The non-card source and card must be different, owned active accounts with active self-person and currency positions. The statement must be closed and amount no greater than its remaining payment. Negative source balances follow the existing transfer policy. Missing/foreign resources return 404; invalid input returns 400; lifecycle or allocation conflicts return 409; existing authentication/profile and generic storage envelopes apply.

The 200 data object contains source_account_id, destination_account_id, currency_id/code/decimal_places, exact decimal-string source_balance_after/destination_balance_after/allocation_amount/remaining_payment_after, statement_version and calculated_at.

One repeatable-read READ ONLY transaction reads current balances and remainder. It creates no movement, transfer, allocation, receipt or statement-version change and takes no write locks for browser review. It reserves no money; payment commits through the existing writer and revalidates eligibility, so a later payment can conflict or have different current balances.

Evidence: [HTTP input/DTO/handler and routed tests](../../../../crates/spendsense-http/src/credit_card.rs), [application types/trait](../../../../crates/spendsense-app/src/credit_card.rs), [PostgreSQL snapshot](../../../../crates/spendsense-postgres/src/credit_card.rs), [read-only/commit/rejection tests](../../../../crates/spendsense-postgres/tests/statement_payments.rs), [checked examples](../../../../docs/fixtures/credit-card-contracts.json). Local automated and authenticated frontend checks pass; production deployment was not performed.

Cash sources use the full account ledger sign rules, including positive openings/income/increase adjustments and negative expenses/decrease adjustments/outgoing transfers. Deleted entries are excluded. The funded mixed-history regression verifies source 10435.68 → 8435.68 after paying 2000 and checks the committed account balance independently; card-only sign arithmetic is used solely for the card destination.

## Authenticated local acceptance — 2026-11-16

Genuine Auth0 sessions against the isolated current API/frontend passed desktop/mobile card purchase, closure, partial/final payment and allocation journeys, independent financial reads and real owner isolation checks. Limit unknown-outcome/authentication recovery and connected accessibility/keyboard checks also passed. The disposable dataset was backed up/restored with matching table/sequence fingerprints and valid complete receipts. Temporary resources/credentials were cleaned up; production deployment was not performed. See the [current integration evidence](../../../../../SpendSense/docs/validation/credit-card-frontend.md) for the exact scope.
