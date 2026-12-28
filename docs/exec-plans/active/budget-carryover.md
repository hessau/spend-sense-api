# Budget slice 4: carryover

**Status:** Built; waiting for the owner's audit and merge
**Updated:** December 28, 2026

## Purpose

What was left unpaid when a month ended is not forgotten. The user can move it to the new month, or record that it was paid after all. Today such an item disappears, and a late payment cannot be linked to it.

It builds on [slice 3](budget-repeating.md).

## Scope

**Included**

- The current month lists what the last started month left unfinished.
- Carry an unfinished item over to the current month.
- Link payments to items of earlier months.

**Not included:** carrying items over by themselves, dismissing one, dividing one between two months, and carrying over money that was not spent. What is left in the accounts is already in the new month's available money. Opening an earlier month is slice 5.

## Rules this slice uses

- An item is **unfinished** when it is included, not removed, and still has something to pay or receive.
- Only an unfinished item of an earlier month can be carried over, and only once the current month has started.
- Carrying over moves the same item. It keeps its ID, name, category, plan and payments, so only what is left counts in the new month.
- It is expected today, and the user can edit that afterwards.
- It stops repeating. The new month already got its own copy when it started.
- The earlier month keeps a record of the item as it was: its name, category, currency, date and planned amount. A link belongs to the month the item was in when it was made.
- Any item that is not removed can be linked to a transaction, in the current or an earlier month. Adding, editing and removing items still needs the current month.
- An unfinished item that is not carried over counts in no figure of the current month.

## Steps

Each step is its own PR, under 800 changed lines, built on the one before.

1. **API, rules:** what is unfinished and what can be carried over. Protected.
2. **API, late payments:** link to items of earlier months.
3. **API, migration:** the record that the earlier month keeps. Protected.
4. **API, carry over:** storage, the list and the route below.
5. **Frontend:** let the server boundary pass the new route. Then list unfinished items with Carry over, Record payment and Link transaction.

| Route | Change |
| --- | --- |
| `POST /v1/budget-items/{itemId}/carry-over` | New. Moves an unfinished item to the current month; needs `expected_version` |
| `GET /v1/budgets/{month}` | New `unfinished_items`: what the last started month left. Empty for a forecast |
| Links to items | Also accepted for items of earlier months |

Carrying over has no `Idempotency-Key`. It changes an item, so its version already stops a second request, as with an edit.

## How we know it works

| Situation | Expected result |
| --- | --- |
| Rent of 8,000 with 5,000 paid in January; February starts | February lists it as unfinished with 3,000 left; its figures do not count it |
| It is carried over | February has the same item with 3,000 left, expected today; January keeps 8,000 planned and 5,000 paid |
| It repeated | February has its own rent and the carried one; March gets one rent |
| It is paid late without carrying it over | The payment is linked, and it leaves the list |
| It was excluded, removed or fully paid | Not listed, and carrying it over is refused |
| An item of the current month | Carrying it over is refused |
| The same request sent twice, or two at once | The second is refused by the version |
| The current month has not started | Refused |
| Another user's item | Not found |

Run `./scripts/verify` at each step, and `./scripts/verify-full` at the end.

## Progress

- [x] Step 1 (December 28, 2026)
- [x] Step 2 (December 28, 2026)
- [x] Step 3 (December 28, 2026)
- [x] Step 4 (December 28, 2026)
- [x] Step 5 (December 28, 2026)

## Surprises & Discoveries

- A repeating item that is carried over would give the month after two copies, so carrying over takes the mark off.

## Decision Log

The owner asked for this plan to be written and built without waiting, so every decision here is open to audit.

| Date | Decision | Why | Replaces |
| --- | --- | --- | --- |
| 2026-12-28 | Carrying over is a choice for each item | Doing it for all would also bring money planned for food and never needed | - |
| 2026-12-28 | The item moves instead of being copied | Its payments stay with it, as slice 1 intended with permanent IDs | - |
| 2026-12-28 | A carried item is expected today | A question about the date would make a one-click action a form | - |
| 2026-12-28 | Links are accepted for items of any earlier month | It is the late entry that slice 2 left for this slice, and changes no plan | Slice 2's limit to the current month |
| 2026-12-28 | D23: the record keeps no linked amount; the time of a link says which month it belongs to | A review showed that a saved sum goes wrong when a link is removed later: the same payment could count in two months. The alternative was a month on each link | A saved sum |
| 2026-12-28 | The earlier month's record is a table of its own | An item is in one month at a time; a second month on the item could hold only one move | - |
| 2026-12-28 | Unfinished items cannot be dismissed | The list shows only the last started month, so it empties by itself | - |

## Outcomes & Retrospective

Built, with one change after an independent review: the month that is left keeps the item as it was, and no sum of its links (D23). Browser tests passed at both sizes with a stand-in sign-in. Not tried with a real sign-in or real data.
