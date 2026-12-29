# Budget slice 2: payments

**Status:** Done; agreed on December 28, 2026
**Updated:** December 29, 2026

## Purpose

The user can connect real income and expenses to the items they planned, and see each item as unpaid, partially paid or paid. Today a paid expense lowers the available money and still counts as unpaid, so it counts twice. This slice fixes that, and Budgets can then join the menu.

It builds on [slice 1](budget-this-month.md).

## Scope

**Included**

- From an item: record a new transaction for it, or link one that already exists.
- From a transaction: link it to one or more items, and see and remove its links.
- Several payments for one item, and one transaction shared between several items.
- Expenses bought with a credit card, also in installments.
- The status and the amount still unpaid of each item, and figures that use what is left instead of the full plan.
- Budgets in the menu.

**Not included:** linking card payments or other transfers, refunds, linking to items of past months (slice 4), and planned versus actual for past months.

**Has no slice yet:** the month's income received, money paid out, purchases made and unplanned activity, from sections 6 and 15 of the shared folder's `budget-feature-requirements.md`. They are not needed to stop the double counting.

## Rules this slice uses

A **link** says how much of one transaction belongs to one item. It never moves money.

**What can be linked**

- An income transaction to planned income, or an expense to a planned expense, in the same currency and of the same user. Not transfers or adjustments, which include opening balances.
- Only items of the current month. The transaction can have any date: January's rent may be paid on December 30.
- The categories may differ.
- Each link is above zero. A transaction's links never add up to more than its amount.
- An item can receive more than planned, so a higher real cost stays visible.
- A transaction and an item have at most one link between them.

**What an item shows**

| Linked amount | Status | Still unpaid |
| --- | --- | --- |
| Nothing | Unpaid | The planned amount |
| Less than planned | Partially paid | Planned minus linked |
| The planned amount or more | Paid | 0 |

For income, the page says "received" instead of "paid". If the final amount is lower than planned, the user lowers the plan; nothing marks an item as paid without a transaction.

**Figures:** income still expected and remaining commitments add up what is left of each included item. The formula for projected money left does not change.

**Bought with a credit card:** the link removes the amount from the item, because the card's bill already asks for it. The item shows it as bought on a card, apart from money already paid. A purchase in installments can be linked up to its full price. If the bill is due next month, this month's projected money left goes up.

**Later changes**

| Change | Result |
| --- | --- |
| Remove a link | The transaction stays; the item's status is calculated again |
| Delete a linked transaction | Its links stop counting |
| Change the amount of a transaction with one link for all of it | The link follows the new amount |
| Lower any other linked transaction below its links | Refused; remove a link first |
| Change the type or currency of a linked transaction or item | Refused; remove the links first |
| Lower or raise an item's planned amount | Allowed; the status is calculated again |
| Remove an item that has links | Its links stay and still use up the transaction. They can be removed from the transaction |

Removing a link works in any month, so an old transaction can always be corrected.

## Steps

Each step is its own PR, under 800 changed lines, built on the one before.

1. **API, rules:** status, amount left, what can be linked and what a later change does, in `spendsense-domain`. Protected, so it needs the owner's approval.
2. **API, storage:** a migration for the links (protected), adding and removing them, and reading them with the month.
3. **API, transactions:** record a transaction with its link in one save, and apply the table above when one changes or is deleted.
4. **API, routes:** the routes below, with OpenAPI and knowledge pages.
5. **Frontend:** planned in the frontend project when the API is ready. Record and link from an item, links on the transaction page, statuses, the browser test, and the menu entry last.

| Route | Purpose |
| --- | --- |
| `POST /v1/transactions` | New optional `budget_item_id`: links the whole transaction to that item. If either part fails, nothing is saved |
| `POST /v1/budget-items/{itemId}/links` | Link part or all of an existing transaction |
| `DELETE /v1/budget-links/{linkId}` | Remove a link. Removing it again succeeds |
| `GET /v1/budget-items/{itemId}/linkable-transactions` | Transactions that fit the item and still have an amount to link, newest first |
| `GET /v1/transactions/{transactionId}/budget-links` | A transaction's links, the amount not linked yet, and the items that it can still be linked to: this month's, and what last month left unfinished |
| `GET /v1/budgets/{month}` | Each item gains its status, amounts and links |

Creating uses an `Idempotency-Key`. Requests without `budget_item_id` work as before. In the month's figures, `income_expected` and `remaining_commitments` become what is left, `planned_expenses` stays the full plan, and a new `unpaid_expenses` is what is left of it.

**Requests at the same time:** transaction changes will take the user's budget lock before any account lock, as every budget change does. Otherwise two links could use the same money, or two requests could wait for each other forever.

## How we know it works

| Situation | Expected result |
| --- | --- |
| Available 20,000, rent planned at 8,000, paid in full from an available account and linked | Available 12,000; rent paid; projected stays at 12,000 |
| The same payment without a link | Projected is 4,000, as today |
| Rent paid with 5,000, then 3,000 | Partially paid with 3,000 left, then paid |
| Rent planned at 8,000 and 8,500 is paid | Paid, 0 left; projected drops by 500 |
| Water planned at 500, 450 is paid as the final payment | Paid, 0 left, 500 planned and 450 paid; projected goes up by 50 |
| That payment is unlinked | Unpaid, 500 left |
| Planned income of 10,000 arrives in an available account and is linked | Income expected drops to 0; projected does not change |
| A 1,000 expense linked as 600 and 400 to two items | Both count; linking 1 more is refused |
| Two requests link the same 1,000 at the same time | One succeeds |
| 900 planned, bought on a card in three installments, the first due this month | The item has 0 left; 300 is due on the card; counted once |
| A linked 500 expense is corrected to 450 | The link is 450, and 50 is still unpaid if 500 was planned |
| A linked transaction is deleted | The item is unpaid again |
| Recording a payment is sent twice with one key | One transaction and one link |
| Recording fails because the item was removed | No transaction is saved |
| MXN transaction with a USD item, or another user's item or transaction | Refused |

Run `./scripts/verify` at each step, and `./scripts/verify-full` at the end.

## Progress

- [x] Agree on the plan (December 28, 2026)
- [x] Step 1 (December 28, 2026)
- [x] Step 2 (December 28, 2026), in three PRs to stay under 800 lines: the table, then adding and removing links, then the lists
- [x] Step 3 (December 28, 2026)
- [x] Step 4 (December 28, 2026)
- [x] Step 5 (December 29, 2026): built and merged in the frontend project
- [x] Final payment in the API (December 29, 2026), added after the audit

## Surprises & Discoveries

- Until slice 4, an item left unpaid when the month ends can no longer be linked, because slice 1 opens only the current month. Late entries for that month will wait for slice 4.
- Balances count every transaction whatever its date, so a link does too. Otherwise a payment dated outside the month would count twice.

## Decision Log

The entries marked **Proposed** were agreed when the owner asked for the plan to be built.

| Date | Decision | Why | Replaces |
| --- | --- | --- | --- |
| 2026-12-28 | Recording a transaction without an item does not take the budget lock | It has no link to protect. Changes and deletions always take it | The plan's "transaction changes will take the budget lock", for new transactions only |
| 2026-12-28 | Deleting a transaction removes its links | Every read can then trust that a link that is not removed counts | - |
| 2026-12-29 | What can be linked is decided only by `LinkSource::fits`, in Rust. The adapter reads transactions in groups, newest first, until a page is full | The owner chose one copy of the rule in the audit. It is slower only when it must go far back to find enough that fit | Repeating the rule in SQL, so that the database could make the pages |
| 2026-12-29 | A transaction's links come with the items it can still be linked to | The page used its own copy of the rule for that list | A filter in the page |
| 2026-12-29 | December 29, D16: `final_payment` without `budget_item_id` is refused | It means nothing without a planned item, and a silent answer would hide a mistake. The alternative was to ignore it | - |
| 2026-12-29 | December 29, D7: the user can mark a payment as the final one. The mark is on the link | The owner wants the planned and the real amount side by side, and the rest back in the money left. On the link, it goes away when that payment is unlinked | Lowering the plan to what was paid, which loses the planned amount |
| 2026-12-28 | Adding or removing a link leaves the item's version alone | The user's plan did not change, so an open edit form stays valid. The alternative, raising the version, would refuse that edit | - |
| 2026-12-28 | Removed links keep their row | Removing a link twice can then succeed, as with items | - |
| 2026-12-28 | **Proposed:** a link for a whole transaction follows its new amount | Fixing a typing mistake is the usual case, and would otherwise take three steps | - |
| 2026-12-28 | **Proposed:** links have no version check | They are only added or removed, so there is no older edit to overwrite | For links only, the agreed rule that new budget routes require version checks |
| 2026-12-28 | **Proposed:** link only to items of the current month | The same limit as slice 1. Opening past months belongs with the month change in slice 4 | - |
| 2026-12-28 | **Proposed:** leave the month's totals of actual activity out | They are new figures, not needed to stop the double counting | - |
| 2026-12-28 | Expenses bought on a card are part of this slice | Otherwise the item and the card's bill both count. The owner accepted the rule earlier, as D6 | - |

## Outcomes & Retrospective

Built as planned, and a payment can also be marked as the final one, added after the owner's audit. A transaction can be linked to a planned item when it is recorded or afterwards, from either side, and the item shows unpaid, partially paid or paid. The frontend part is in that project (`docs/exec-plans/active/budget-payments.md` there). Not delivered: the month's income received, money paid out, purchases made and unplanned activity, which never had a slice and are row 5 of the [backlog](../../backlog/budget.md). The database tests pass. Not tried with a real sign-in or real data.
