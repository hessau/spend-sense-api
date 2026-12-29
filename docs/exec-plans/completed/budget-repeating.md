# Budget slice 3: repeating items

**Status:** Done; changed on December 29, 2026 after the owner's audit
**Updated:** December 29, 2026

## Purpose

The user plans rent, salary or a yearly bonus once, and each new month already has it. Today every month starts empty.

It builds on [slice 2](budget-payments.md).

## Scope

**Included**

- A template for what repeats: every month, twice a month or every year.
- Starting a month adds the items of every template that falls in it. The forecast before a month starts lists and counts them.
- Editing or removing one of those items, for this month only or from now on.
- A page with all templates, to add, edit or stop them.

**Not included:** every week or two weeks, an end date, recording transactions by themselves, and turning an existing item into a template. Moving unpaid items to the next month is slice 4.

## Rules this slice uses

- A template has a name, category, type, currency, amount and its days. An item remembers the template it came from.
- Twice a month is one template with two days, and adds two items. Every year has a month and a day, and adds an item only in that month.
- An added item is included and has no payments. Excluding an item therefore skips one month.
- Day 31 is the last day of a shorter month, and day 31 again in a longer one. February 29 is February 28 in most years.
- An edit is for this month only, or from now on. From now on, the template gets only what that edit changed, so an amount that was different for one month is not copied by accident. With twice a month, the other item of the month stays as it is.
- Another date from now on moves the template's day. With two days, it moves the one nearest to where the item was, and both must stay different.
- Whether an item is included is always for this month only.
- Removing an item from now on also stops its template. Stopping a template on its page keeps the items already planned.
- A change on the page of templates counts from the next month that is started. A new template can also add its items to the current month.
- A month that was never started has no items, and does not affect the templates.
- A template may keep a category that has become inactive, as an edit may.
- Viewing still saves nothing: items are added only when the user starts the month.

## Steps

Each step is its own PR, under 800 changed lines, built on the one before.

1. **API, rules:** the rhythms and their dates, in `spendsense-domain`. Protected.
2. **API, migration:** a table of templates, and the template on `budget_item`. Protected.
3. **API, storage:** save templates, add their items when a month starts, and edit from now on.
4. **API, routes:** the routes below, with OpenAPI and knowledge pages.
5. **Frontend:** the rhythm in the form that adds an item, the choice when editing and removing, the page of templates, and the items that starting a month will add.

| Route | Change |
| --- | --- |
| `GET /v1/budget-templates` | The user's templates |
| `POST /v1/budget-templates` | Add one, and with `add_to_month` also its items in the current month |
| `PATCH /v1/budget-templates/{templateId}` | Replace its fields, from the next month that is started |
| `DELETE /v1/budget-templates/{templateId}` | Stop it. Stopping it again succeeds |
| `PATCH` and `DELETE /v1/budget-items/{itemId}` | New optional `from_now_on`, false by default |
| `GET /v1/budgets/{month}` | Each item gains `repeats`: its template and rhythm, or null. A forecast lists what starting will add in `repeating_items`, and counts it |
| `POST /v1/budgets` | Also adds the items of the templates |

## How we know it works

| Situation | Expected result |
| --- | --- |
| Rent of 40 on day 5, every month; February starts | February has rent of 40 on February 5, unpaid |
| The forecast for February before it starts | It counts the rent and saves nothing |
| Day 31, every month | February 28, then March 31 |
| Salary on days 15 and 31 | Two items a month: February 15 and 28, March 15 and 31 |
| A bonus every December 15 | Only December has it |
| Rent is raised to 45 for this month only | The next month has 40 |
| Rent is raised to 45 from now on | This month and the next have 45 |
| Its name changes from now on, while this month's amount was different | The next month has the new name and the usual amount |
| Rent was excluded or paid in January | February's item is included and unpaid |
| Rent is removed for this month only | The next month has it |
| Rent is removed from now on, or its template stopped | The next month does not have it |
| February was never started; March starts | March has the items of the templates |
| Starting is sent twice with one key | The items are added once |
| Another user's template | Not found, and never added |

Run `./scripts/verify` at each step, and `./scripts/verify-full` at the end.

## Progress

- [x] Step 1 (December 29, 2026)
- [x] Step 2 (December 29, 2026)
- [x] Step 3 (December 29, 2026)
- [x] Step 4 (December 29, 2026)
- [x] Step 5 (December 29, 2026): built and merged in the frontend project

## Surprises & Discoveries

- An item can keep the template's ID as the only mark that it repeats. What it repeats on is then in one place.
- The first version, a mark on the item, had no place to see or stop something yearly outside its month.

## Decision Log

The owner asked for this plan to be written and built without waiting, and audited it on December 29, 2026.

| Date | Decision | Why | Replaces |
| --- | --- | --- | --- |
| 2026-12-29 | What repeats is a template, with the choice "this month only" or "from now on" | The owner chose it: a different amount in one month must not carry on | The mark on the item |
| 2026-12-29 | Every month, twice a month or every year | The owner is paid twice a month, and some things happen once a year. Every two weeks would give three paydays in some months | Only monthly repetition |
| 2026-12-29 | From now on, the template gets only what the edit changed | Copying the whole item would also carry on what was meant for one month | - |
| 2026-12-29 | December 29, D4: an existing item cannot become a template | It can be added on the page of templates, and comes with the next month | The mark in the edit form |
| 2026-12-28 | An added item is always included and unpaid | Excluding an item then means skipping it once | - |
| 2026-12-28 | The forecast counts repeating items | Otherwise projected money left would drop as soon as the month starts | Slice 1's forecast without items |

## Outcomes & Retrospective

Built as planned. An independent review found that the page did not say that removing a repeating item ends it; it does now. Browser tests passed at both sizes with a stand-in sign-in. Not tried with a real sign-in or real data.
