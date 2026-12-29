# Budget slice 5: other months and budget health

**Status:** Building; changed on December 29, 2026 after the owner's audit
**Updated:** December 29, 2026

## Purpose

The user sees at a glance whether this month's money covers its plan, whether the next months will hold, and how earlier months turned out. Today only the current month exists.

It builds on [slice 4](budget-carryover.md).

## Scope

**Included**

- The health of a month, for each currency.
- An outlook of the next six months.
- The earlier months that were started: what was planned and what was paid or received.

**Not included:** planning items in a future month, changing an earlier month, balances and projections of the past, spending that was not planned, alerts and notifications, and a score or a percentage.

## Rules this slice uses

**Health**, for each currency:

| State | When |
| --- | --- |
| Covered | Projected money left is zero or more |
| Needs reserve | It is below zero, but adding the reserve makes it zero or more |
| Short | It is below zero even with the reserve |

**Outlook**

- Each month starts with the projected money left of the month before; the first one starts with this month's.
- It adds the income and takes off the expenses that repeat. Each template counts in the months it falls in: once, twice, or once a year. It also counts when this month's item is excluded.
- It takes off the card payments due that month: bills that exist, and installments that will be billed later. Payments not assigned to a bill are used up first.
- An installment that already is in a bill is not counted again.
- New card purchases, one-time items of the future and unfinished items not carried over are not in it. The page says so.
- The reserve stays as it is today. Nothing is saved.

**Earlier months**

- Any started month before the current one can be read. It cannot be changed here.
- For each item: what was planned, and what was paid or received. For each currency, the totals of the included items.
- A payment counts in the month of its own date. If the item was not in that month, it counts in the nearest one before it, or in the first.
- An item that was carried over counts in the month it left with the plan of that moment, and is marked. In the month it reached, only what the payments of the months before left counts as planned. So two months never count the same payment. A month does not list an item with nothing planned and nothing paid in it.

## Steps

Each step is its own PR, under 800 changed lines, built on the one before.

1. **API, rules:** health, the outlook and the results of an earlier month. Protected.
2. **API, outlook:** its route, and health in the month's figures.
3. **API, earlier months:** the two routes below.
4. **Frontend:** let the server boundary pass the new routes. Then health on the budget page, a page for the outlook, and one for earlier months.

| Route | Purpose |
| --- | --- |
| `GET /v1/budgets/{month}` | Each currency's figures gain `health` |
| `GET /v1/budget-outlook` | The next six months, for each currency |
| `GET /v1/budgets` | The earlier months that were started, newest first |
| `GET /v1/budgets/{month}/results` | One earlier month's plan and payments |

## How we know it works

| Situation | Expected result |
| --- | --- |
| Projected money left is 0; -500 with a reserve of 500; -501 with a reserve of 500 | Covered; needs reserve; short |
| 1,000 left this month, salary 10,000 and rent 8,000 repeat | 3,000, then 5,000, and so on |
| 900 bought in three installments, the first due this month | 300 is due in each of the next two months, and 0 after them |
| The open bill is due next month | It counts next month, once, with its installments |
| 200 paid to the card without a bill, 300 due next month | 100 is taken off next month |
| Repeating items before the current month starts | Counted once for each month |
| Salary twice a month; a bonus each December | Two each month; only in December |
| Rent of 8,000 with 5,000 paid, carried over and paid in February | January: 8,000 planned, 5,000 paid, carried over. February: 3,000 planned, 3,000 paid |
| The February payment is dated January 30 | January: 8,000 planned and paid. February does not list it |
| MXN and USD | Separate results |
| The current month, a month never started, or another user's | Not found as an earlier month |

Run `./scripts/verify` at each step, and `./scripts/verify-full` at the end.

## Progress

- [x] Step 1 (December 28, 2026)
- [x] Step 2 (December 28, 2026)
- [x] Step 3 (December 28, 2026)
- [x] Step 4 (December 28, 2026)

## Surprises & Discoveries

- While a finished bill waits to be closed, the next bill does not exist. Its installments can be due this month and are missing from this month's figures. The outlook counts them in the next month, so that they are not lost.

## Decision Log

The owner asked for this plan to be written and built without waiting, and audited it on December 29, 2026. The numbers are those of the run's decision log.

| Date | Decision | Why | Replaces |
| --- | --- | --- | --- |
| 2026-12-28 | D5: three states and no threshold | "Less than 10% left" would be an invented number. Zero and the reserve already have a meaning | - |
| 2026-12-28 | D15: an earlier month shows plan and payments, not balances | Those are facts that are saved. Old balances and projections would have to be rebuilt | - |
| 2026-12-29 | D23: the payment's date decides its month | The owner chose it, as in [slice 4](budget-carryover.md) | The time when the link was made |
| 2026-12-29 | December 29, D11: a month leaves out a carried item with nothing planned and nothing paid | The owner chose it in the audit: a row with two zeros says nothing | Listing it as paid |
| 2026-12-28 | D16: the future is an outlook, not a plan | Planning future months needs items, roles and versions for months that have not started | - |
| 2026-12-28 | D24: the outlook says when a bill is waiting to be closed or an account has no role | A review showed that its figures are then too high or too low without a hint. The alternative was to guess the missing bill | - |

## Outcomes & Retrospective

Built as planned. An independent review found that the outlook could be incomplete without saying so; two notices were added (D24). Browser tests passed at both sizes with a stand-in sign-in. Not tried with a real sign-in or real data.
