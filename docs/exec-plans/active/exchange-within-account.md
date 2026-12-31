# Exchange currencies inside one account

**Status:** Building (unattended run: the owner has not agreed to the intent yet)
**Updated:** December 31, 2026

## Purpose

A user with pesos and dollars in the same account can record changing one into the other. Today the API refuses every transfer whose two sides are the same account, although product requirement 8.7 says: "The source and destination account-currency pairs must be different. Transfers between different currencies within the same account are allowed, following BE-10." The transfer page promises it too. The test run of December 30, 2026 found it (wrong result 4).

## Scope

Included: the rule in `spendsense-app` (`TransferDraft::normalize`), the `transfer_shape` check in the database, the message that names the field, and tests.

Not included: any change to how the rate must reconcile, to card payments, or to the frontend, which already offers the choice.

## Steps

1. Compare pairs instead of accounts in `normalize`.
2. A new migration replaces the `transfer_shape` check with the same comparison.
3. Tests: the app rule, a database test that exchanges and deletes inside one account and checks both balances, and the HTTP message.

## How we know it works

`./scripts/verify-full` passes. In the database test, 20 of currency 1 become 1 of currency 2 inside one account, and deleting the transfer restores both balances.

## Progress

- [x] Steps 1 to 3 (December 31, 2026)

## Surprises & Discoveries

- The rule was written twice: in `normalize` and as a table check. Both had to change. The table check stays, as data integrity.
- Existing rows all satisfy the new check, because it is weaker than the old one.

## Decision Log

| Date | Decision | Why | Replaces |
| --- | --- | --- | --- |
| 2026-12-31 | Same account and same currency is still refused, naming `destination_currency_id` | Requirement 8.7: the pairs must differ | The rule that the accounts must differ |
| 2026-12-31 | A new migration, not an edit of the old one | Applied migrations must not change | |

## Outcomes & Retrospective

Open until the owner has looked at it.
