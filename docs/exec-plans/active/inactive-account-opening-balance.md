# An inactive account takes no opening balance

**Status:** Building (unattended run: the owner has not agreed to the intent yet)
**Updated:** December 31, 2026

## Purpose

Deactivating an account promises "New transactions will stop; history remains available". `POST /v1/transactions` keeps that promise with `409 account_inactive`, but `POST /v1/accounts/{id}/currencies` did not: a new currency with an opening balance of 500 created an adjustment transaction on the inactive account, and the dashboard counted it. The test run of December 30, 2026 found it (wrong result 1). Requirement 10.5 says a nonzero opening balance is an adjustment transaction, and 10.6 that new transactions require an active pair.

## Scope

Included: refusing a currency added with a nonzero opening balance while the account is inactive, with the code the transaction route already uses.

Not included: the other currency changes on an inactive account (add with zero, reactivate, make primary, deactivate), which stay allowed as configuration; and the frontend, which shows the API's refusal.

## Steps

1. `AccountError::Inactive`, returned by the adapter where it already refuses a card's added currency.
2. `409 account_inactive` in the HTTP mapping and the route's documentation.
3. A database test and the knowledge page.

## How we know it works

`./scripts/verify-full` passes. The new test adds 500 and -0.01 to an inactive account and gets `Inactive` with no currency and no transaction added; a zero balance is accepted; after reactivation 500 is accepted.

## Progress

- [x] Steps 1 to 3 (December 31, 2026)

## Surprises & Discoveries

- The knowledge page said "Configuration works on inactive accounts", so adding a currency there was deliberate. Only the money that came with it was not.

## Decision Log

| Date | Decision | Why | Replaces |
| --- | --- | --- | --- |
| 2026-12-31 | Refuse only a nonzero opening balance, not every added currency | Keeps "configuration works on inactive accounts"; only the transaction breaks the promise | |
| 2026-12-31 | Reuse `account_inactive` | The frontend already knows it from the transaction route | |

## Outcomes & Retrospective

Open until the owner has looked at it.
