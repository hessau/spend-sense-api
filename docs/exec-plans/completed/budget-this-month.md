# Budget slice 1: this month's plan

**Status:** Done; agreed on December 26, 2026
**Updated:** December 29, 2026

## Purpose

The user can plan the current month and see how much money should be left at the end of it. This is the first of six budget slices, and the base the others build on.

## Scope

**Included**

- First use: choose a time zone and a role for each account that is not a credit card.
- **Start this month** when the current month has no budget. It copies last month's roles and asks about new accounts.
- Add, edit, include or exclude, and remove one-time income and expenses.
- Card payments due, read from existing card data.
- Four figures per currency: available now, income still expected, remaining commitments, projected money left. Reserve money is shown separately.

**Not included:** linking payments (slice 2), recurring items (3), carryover (4), other months and budget health (5), purchase planning (6), starting in an earlier month, and changing the time zone after setup.

## Rules this slice uses

- Plans never move money. Transactions alone decide balances.
- Each currency is separate. Nothing is converted or added across currencies.
- The month and today's date come from the saved time zone, one of those in `GET /v1/timezones`. Cards keep their own billing time zone.
- Account roles:

| Role | Effect |
| --- | --- |
| Available | Its balance counts as available now |
| Reserve | Shown separately, never added to the projection |
| Excluded | Not counted |

- Roles belong to a month; changing one affects only the current month. An account without a role is not counted, and the page says so.
- Projected money left = available now + income still expected - remaining commitments. Excluded items count in none of these.
- Remaining commitments = included expenses + card payments due.
- Viewing never saves anything.

**Card payments due**, for each card with a bill due this month or overdue:

1. The unpaid part of closed bills.
2. The estimated total of the open bill, if it is due this month or overdue. It already contains its installments, so the installment forecast is not added again.
3. Minus card payments not yet assigned to a bill, never going below zero. That money has already left the bank.

## Steps

Each step is its own PR, under 800 changed lines.

1. **API, rules:** month, roles, projection and card payments due in `spendsense-domain`, with tests and no database.
2. **API, storage:** a migration for the time zone, budget months, account roles and items. Integrity checks only. Protected, so it needs the owner's approval.
3. **API, setup and month:** the first five routes below, with OpenAPI and knowledge pages.
4. **API, items:** the remaining routes, for adding, changing and removing items.
5. **Frontend:** `features/budgets` with setup, Start this month, the four figures and the item list. Planned in the frontend project. It has its own address, but no menu entry until slice 2.

| Route | Purpose |
| --- | --- |
| `GET /v1/budget-settings` | The time zone, or that setup is needed |
| `POST /v1/budget-settings` | Set up and start the current month |
| `GET /v1/budgets/{month}` | Figures, items, roles and card payments. If the month is not saved, a forecast marked as not saved |
| `POST /v1/budgets` | Start the current month |
| `PATCH /v1/budgets/{month}/accounts/{accountId}` | Change a role |
| `POST /v1/budgets/{month}/items` | Add an item |
| `PATCH` and `DELETE /v1/budget-items/{itemId}` | Change or remove an item |

Creating uses an `Idempotency-Key`, as transactions do. Changing or removing requires the item's or month's version. Existing routes do not change.

Items keep one permanent ID, so a later slice can carry them to another month without copying them.

## How we know it works

| Situation | Expected result |
| --- | --- |
| Available 20,000, income 10,000, expenses 8,000 | Projected money left is 22,000 |
| An unplanned 5,000 expense is recorded | Available and projected both drop by 5,000 |
| A 1,000 reserve account | Shown separately; the projection does not change |
| An expense is excluded | The projection rises by its amount; balances do not change |
| A 3,000 purchase in three installments, the first in an open bill due this month | 1,000 is due, counted once |
| A closed bill of 500, with 200 paid and assigned | 300 is due |
| A closed bill of 500, with 500 paid but not assigned | 0 is due |
| 23:30 on January 31 in Mexico City, already February in UTC | The month is still January |
| MXN and USD accounts | Two separate sets of figures |
| Another user's month, item or account | Not found |
| The same create request sent twice | One item |
| Two edits from the same version | The second is refused |

Run `./scripts/verify` at each step, and `./scripts/verify-full` at the end.

## Progress

- [x] Step 1 (December 26, 2026)
- [x] Step 2 (December 26, 2026): the tables only; steps 3 and 4 add the code that uses them
- [x] Step 3 (December 27, 2026), in four PRs to stay under 800 lines each: starting a month, changing roles and reading a month, the setup, start and role routes, and the month route
- [x] Step 4 (December 27, 2026), in two PRs: the rules and storage for items, and the routes
- [x] Step 5 (December 29, 2026): built and merged in the frontend project

## Surprises & Discoveries

- The open bill's estimate and the installment forecast both include the same installment. Adding them would count it twice.
- Card payments can exist without being assigned to a bill, and the card summary reports them separately.
- A bill stays open until the user closes it, even after its due date, so an open bill can be overdue. It still counts.
- While a bill waits to be closed, the next bill does not exist yet. Its purchases are missing from what is due. Step 3 should tell the user, using the summary's `closing_pending`.
- The domain has no time zone data. Step 3 turns the current instant into a local date before calling the rules, so the time zone case is tested there.
- The card summary and the dashboard already computed unassigned payments and balances. Their queries became shared functions, so there is one copy of each.
- The database does not check who owns an account or category, whether an account is a card, or decimals. Doing so would need triggers. Steps 3 and 4 must check these; the [list](../../../.agents/knowledge/data/tables/budget.md) is in the knowledge pages.

## Decision Log

| Date | Decision | Why | Replaces |
| --- | --- | --- | --- |
| 2026-12-27 | An item can use any currency the API supports | Money can be expected in a currency before the user has an account for it | - |
| 2026-12-27 | Removing an item twice succeeds | The first answer can get lost, and transactions work the same way | - |
| 2026-12-27 | The month routes work only for the current month | Balances are today's, so a projection for another month would be wrong. Other months come with slice 5 | - |
| 2026-12-27 | Closed, inactive and deleted accounts are left out of the month | The dashboard counts the same accounts, so both show the same money | - |
| 2026-12-26 | Build budgets in six slices, this one first | The full plan delivered little until near its end | Finishing the whole backend plan before coding |
| 2026-12-26 | Require version checks on new budget routes only | The frontend does not send them yet, so its edits would fail | Requiring them on all edits (A16) |
| 2026-12-26 | Every planned item needs a category of its own kind | The same rule as transactions, which items will be linked to in slice 2 | - |
| 2026-12-26 | One table keeps the answers to all budget create requests | The existing receipt tables each belong to one kind of record and need a trigger | - |
| 2026-12-26 | Budgets joins the menu with slice 2 | Until payments can be linked, a paid expense lowers available money and still shows as unpaid, so it counts twice | - |
| 2026-12-26 | Payments not assigned to a bill lower what is due on that card | The money has already left the bank; without this it counts twice | - |
| 2026-12-26 | A month with no budget shows a forecast and a Start this month button | Viewing must not save anything | - |

## Outcomes & Retrospective

Built as planned: setup with a time zone and account roles, **Start this month**, one-time items, card payments due and the four figures per currency. The API part took seven PRs to stay under 800 lines each. The page is in the frontend project (`docs/exec-plans/active/budget-page.md` there). Not delivered, as the scope says: starting in an earlier month, and changing the time zone after setup, which is row 7 of the [backlog](../../backlog/budget.md). The database tests pass. Not tried with a real sign-in or real data.
