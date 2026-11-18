# Credit card purchase to payment

Last verified: 2026-11-16

1. Discover the Credit Card reference type and currency/category IDs. Create an owned card with one zero-opening currency, settings and a stable create key. Account/settings/first draft/original-result receipt commit together.
2. Preview a regular expense's credit impact or an installment purchase's exact schedule and impact. Preview writes nothing. Review the returned settings version and optional nonblocking warning. Cancelling sends no purchase request; recording uses one stable purchase key.
3. Save one full-price expense and, when financed, its plan/schedule atomically. Saved response metadata freezes plan identity, operation credit impact and warnings for retries. Spending/history count that purchase once.
4. Read the draft's regular purchases plus eligible old/current installments. Refetch when item-page versions differ. At local period end, close using the reviewed version: parent account → statement locks, exact snapshot, close and immediate successor creation in one commit. Already-closed retry does not duplicate items.
5. Read summary for the earliest unpaid closed bill, other overdue totals and separate open estimate. Forecast groups unbilled portions by due month, without predicting purchases or treating prepayments as allocated.
6. Preview a proposed same-currency payment through POST statements/{statementId}/payment-preview. Review the snapshot of source/card balances and allocation; it reserves nothing. Pay a closed bill using an owned active source in the same currency. Sorted account locks, new transfer/two movements, allocation and operation receipt commit once; late failure rolls all of them back. Payment increases card balance/releases credit. For an existing incoming transfer, lock transfer → sorted accounts → statement and allocate only available funds; no ledger rows change.
7. Refresh source/card balances, bill status/history, unallocated funds and summary after payment; allocation refreshes bill/unallocated views while balances stay unchanged. Retry the original key after timeout, then refetch live state. Unallocated excess remains discoverable. Allocated transfers and billed/planned financial fields stay immutable.

Sources: [rules](../domains/credit-cards/rules.md), [API conventions](../api/credit-card-contracts.md), [adapter](../../../crates/spendsense-postgres/src/credit_card.rs), [transfer writer](../../../crates/spendsense-postgres/src/transfer.rs), [statement tests](../../../crates/spendsense-postgres/tests/statements.rs), [payment tests](../../../crates/spendsense-postgres/tests/statement_payments.rs), [fixtures](../../../docs/fixtures/credit-card-contracts.json).

Backend tests and genuine-Auth0 local desktop/mobile journeys verify purchases, warning cancellation, lost-response recovery, closure, payments/allocation and independent financial reads. Frontend code lives in the sibling SpendSense repository. Local connected acceptance is complete; production deployment is a separate operational action.

The payment preview implementation and read-only/rejection/commit-consistency checks are in the existing HTTP/PostgreSQL card modules and statement_payments.rs. No storage schema or existing ledger mutation semantics changed. See the [preview contract](../api/endpoints/post__v1__statements__param-statementid__payment-preview.md).

## Authenticated local acceptance — 2026-11-16

Genuine Auth0 sessions against the isolated current API/frontend passed desktop/mobile card purchase, closure, partial/final payment and allocation journeys, independent financial reads and real owner isolation checks. Limit unknown-outcome/authentication recovery and connected accessibility/keyboard checks also passed. The disposable dataset was backed up/restored with matching table/sequence fingerprints and valid complete receipts. Temporary resources/credentials were cleaned up; production deployment was not performed. See the [current integration evidence](../../../../SpendSense/docs/validation/credit-card-frontend.md) for the exact scope.
