# Budget slice 3: repeating items

**Status:** Built; waiting for the owner's audit and merge
**Updated:** December 28, 2026

## Purpose

The user plans rent or salary once, and each new month already has it. Today every month starts empty.

It builds on [slice 2](budget-payments.md).

## Scope

**Included**

- A "repeats every month" mark on any planned item, set when adding or editing it.
- Starting a month copies the repeating items of the last month that was started.
- The forecast before a month starts already counts them, and lists them.

**Not included:** weekly, yearly or other rhythms, an end date, recording transactions by themselves, and a separate page of templates. Moving unpaid items to the next month is slice 4.

## Rules this slice uses

- The mark belongs to the item. A change made this month is what the next month gets, and earlier months stay as they were.
- The copy is a new item with its own ID. It keeps the name, category, currency, amount and day, and it repeats too.
- The copy is included and has no payments, also when the original was excluded or already paid. Excluding an item therefore skips one month.
- An item planned for day 31 falls on the last day of a shorter month, and on day 31 again in a longer one.
- Only choosing another date changes the day that repeats.
- Removed items do not repeat. If a month was never started, the next one copies from the last month that was.
- A copy may keep a category that has become inactive, as an edit may.
- Viewing still saves nothing: items are copied only when the user starts the month.

## Steps

Each step is its own PR, under 800 changed lines, built on the one before.

1. **API, rules:** the day that repeats, in `spendsense-domain`. Protected.
2. **API, migration:** one new column on `budget_item`. Protected.
3. **API, storage and routes:** save the mark, copy items when a month starts, and show them in the forecast.
4. **Frontend:** the mark in the item form and list, and the repeating items on the Start this month page.

| Route | Change |
| --- | --- |
| `POST /v1/budgets/{month}/items` | New optional `repeats`, false by default |
| `PATCH /v1/budget-items/{itemId}` | New optional `repeats` |
| `GET /v1/budgets/{month}` | Each item gains `repeats`. A forecast lists what starting will add in `repeating_items`, and counts it |
| `POST /v1/budgets` | Also copies the repeating items |

## How we know it works

| Situation | Expected result |
| --- | --- |
| Rent of 40 on January 5 repeats; February starts | February has rent of 40 on February 5, unpaid |
| The forecast for February before it starts | It counts the rent and saves nothing |
| An item on January 31 repeats | February 28, then March 31 |
| That item's amount is edited in February | March still gets day 31, with the new amount |
| Its date is moved to February 10 | March gets March 10 |
| Rent was excluded or paid in January | February's copy is included and unpaid |
| Rent was removed, or its mark taken off | February does not get it |
| February was never started; March starts | March copies from January |
| Starting is sent twice with one key | One copy |
| Another user's repeating items | Never copied |

Run `./scripts/verify` at each step, and `./scripts/verify-full` at the end.

## Progress

- [x] Step 1 (December 28, 2026)
- [x] Step 2 (December 28, 2026)
- [x] Step 3 (December 28, 2026)
- [x] Step 4 (December 28, 2026)

## Surprises & Discoveries

- Only the day must be stored to return from February 28 to March 31, so one column holds both the mark and the day.

## Decision Log

The owner asked for this plan to be written and built without waiting, so every decision here is open to audit.

| Date | Decision | Why | Replaces |
| --- | --- | --- | --- |
| 2026-12-28 | The mark is on the item, with no table of templates | It needs one column and no new page, version or "this month or all months" question | - |
| 2026-12-28 | A copy is always included and unpaid | Excluding an item then means skipping it once. Someone who wants to stop it takes off the mark | - |
| 2026-12-28 | Copy from the last month that was started, not only the one right before | A skipped month would otherwise end every repeating item. Account roles still copy only from the month right before | - |
| 2026-12-28 | Only monthly repetition | It is the rhythm of the budget itself. Others can be planned by hand | - |
| 2026-12-28 | The forecast counts repeating items | Otherwise projected money left would drop as soon as the month starts | Slice 1's forecast without items |

## Outcomes & Retrospective

Built as planned. An independent review found that the page did not say that removing a repeating item ends it; it does now. Browser tests passed at both sizes with a stand-in sign-in. Not tried with a real sign-in or real data.
