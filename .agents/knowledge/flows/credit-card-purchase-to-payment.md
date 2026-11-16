# Credit card purchase to payment

Last verified: 2026-11-15

1. Discover the Credit Card reference type and currency/category IDs. Create an owned card with one zero-opening currency, settings and a stable create key. Account/settings/first draft/original-result receipt commit together.
2. Preview a regular expense's credit impact or an installment purchase's exact schedule and impact. Preview writes nothing. Review the returned settings version and optional nonblocking warning. Cancelling sends no purchase request; recording uses one stable purchase key.
3. Save one full-price expense and, when financed, its plan/schedule atomically. Saved response metadata freezes plan identity, operation credit impact and warnings for retries. Spending/history count that purchase once.
4. Read the draft's regular purchases plus eligible old/current installments. Refetch when item-page versions differ. At local period end, close using the reviewed version: parent account → statement locks, exact snapshot, close and immediate successor creation in one commit. Already-closed retry does not duplicate items.
5. Read summary for the earliest unpaid closed bill, other overdue totals and separate open estimate. Forecast groups unbilled portions by due month, without predicting purchases or treating prepayments as allocated.
6. Pay a closed bill using an owned active source in the same currency. Sorted account locks, new transfer/two movements, allocation and operation receipt commit once; late failure rolls all of them back. Payment increases card balance/releases credit. For an existing incoming transfer, lock transfer → sorted accounts → statement and allocate only available funds; no ledger rows change.
7. Refresh source/card balances, bill status/history, unallocated funds and summary after payment; allocation refreshes bill/unallocated views while balances stay unchanged. Retry the original key after timeout, then refetch live state. Unallocated excess remains discoverable. Allocated transfers and billed/planned financial fields stay immutable.

Sources: [rules](../domains/credit-cards/rules.md), [API conventions](../api/credit-card-contracts.md), [adapter](../../../crates/spendsense-postgres/src/credit_card.rs), [transfer writer](../../../crates/spendsense-postgres/src/transfer.rs), [statement tests](../../../crates/spendsense-postgres/tests/statements.rs), [payment tests](../../../crates/spendsense-postgres/tests/statement_payments.rs), [fixtures](../../../docs/fixtures/credit-card-contracts.json).

Backend verification is automated. Actual frontend warning/modal, display-timezone, loading/error, refresh and deployed Auth0 flows remain external integration checks; no frontend code is present here.
