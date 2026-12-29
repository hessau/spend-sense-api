# Budget: features for later

Features the owner wants, but not yet. Each one needs its own plan before it is built ([how to write a plan](../PLANS.md)). When its plan exists, link it here; when it is built, remove the row.

| # | Feature | What it adds | Why it waited | Builds on | Agreed | Plan |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | Unplanned spending in past months | A past month also shows spending that was not linked to any planned item, such as a coffee | A past month first shows the plan against what was paid | [Other months](../exec-plans/completed/budget-other-months.md), D15 | 2026-12-29 | - |
| 2 | Items in future months | Plan a one-time expense or income in a month that has not started, such as car insurance in May. The six-month outlook counts it | It needs items, account roles and versions for months that have not started | [Other months](../exec-plans/completed/budget-other-months.md), D16 | 2026-12-29 | - |
| 3 | Saved list of purchases | Keep the purchases being considered, to preview them again without typing them, perhaps with a savings goal. The payments of a saved one show as projected in the coming months, and "I bought it" records it, on the card or as an expense, with a date to choose | The preview is only a calculation. Saving needs a new table and page, and a rule so the plan and the real purchase are not counted twice | [Purchase planning](../exec-plans/completed/budget-purchase.md), D6 | 2026-12-29 | - |
| 4 | Make an existing item repeat | When editing an item that was added once, such as the gym, choose that it repeats, without typing it again | It can be added on the "Repeating items" page, and comes with the next month | [Repeating items](../exec-plans/completed/budget-repeating.md), December 29, D4 | 2026-12-29 | - |
| 5 | What happened this month | The current month also shows income received, money paid out, purchases made and spending that was not planned (sections 6 and 15 of the requirements) | It was not needed to stop counting money twice, and never had a slice | [Payments](../exec-plans/completed/budget-payments.md), "Has no slice yet" | 2026-12-29 | - |
| 6 | More rhythms for repeating items | Every week, every two to four weeks, and a fixed number of times or an end date | Monthly, twice a month and yearly cover rent, salary and subscriptions | [Repeating items](../exec-plans/completed/budget-repeating.md), "Not included" | 2026-12-29 | - |
| 7 | Change the time zone after setup | Choose another time zone later. Today a second setup is refused with `budget_already_set_up` | It needs a rule for the month that is open when the zone changes | [This month](../exec-plans/completed/budget-this-month.md), "Not included" | 2026-12-29 | - |
| 8 | Cancel an unfinished item | When a month ends, say that an unpaid expense will not happen, besides carrying it over or marking it paid | Unfinished items cannot be dismissed; excluding the item before the month ends has the same effect on the figures | [Carryover](../exec-plans/completed/budget-carryover.md), "Not included" | 2026-12-29 | - |
| 9 | Budget on the dashboard and on Accounts | A budget summary on the dashboard, and each account's role on the Accounts screen | The budget page came first. The dashboard is "Not included" in the frontend's budget page plan; nothing was decided for Accounts | Frontend project, `docs/exec-plans/active/budget-page.md` | 2026-12-29 | - |
| 10 | Finer budget health | The six statuses of section 18 of the requirements, with the flexible savings flags | Three states were built, because a threshold such as "less than 10% left" would be an invented number | [Other months](../exec-plans/completed/budget-other-months.md), D5 | 2026-12-29 | - |
| 11 | Compare credit capacity | A table that compares what each card can still take for a purchase | The purchase preview only warns when a card would go over its limit | [Purchase planning](../exec-plans/completed/budget-purchase.md) | 2026-12-29 | - |

## Decisions still open

From "Still open" in section 19 of the requirements. Neither was agreed, so neither is a feature yet.

- **Refunds:** the suggestion is to record a refund to a bank account as income until refunds are designed.
- **Success:** the suggestion is that after two months the owner has used the budget each month and the projection was close enough to rely on.

Also agreed for later in section 19, each to be agreed separately: finishing and reopening months, matching transfers to reserve plans, extra card repayments with the payoff month, and corrections to billed or paid card history.
