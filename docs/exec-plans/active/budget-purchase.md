# Budget slice 6: purchase planning

**Status:** Built; waiting for the owner's audit and merge
**Updated:** December 28, 2026

## Purpose

Before buying something large, the user sees what it would do to each month: paid at once, later, or in monthly payments. Today they would have to add it to the plan and look at one month only.

It builds on [slice 5](budget-other-months.md) and is the last of the six slices.

## Scope

**Included**

- A preview from an amount, a currency, the month of the first payment and the number of monthly payments.
- Each month with and without the purchase, and the health of the worst one.

**Not included:** interest and fees, choosing a card and its bill dates, the card's credit limit (an account's credit preview already checks it), saving a purchase or a goal, and comparing two options side by side.

## Rules this slice uses

- The first payment is this month or one of the next 12. There can be 1 to 24 payments, one each month.
- The amount is divided as card installments are: equal parts in the currency's smallest unit, with what is left over added to the first ones.
- Each month's money left is that of this month's budget or of the outlook, minus all the payments up to and including that month.
- The preview starts this month and ends with the last payment, or after the six months of the outlook if that is later.
- Health uses today's reserve. The answer for the whole purchase is that of its worst month.
- The preview saves nothing. A purchase the user decides on is added as a planned item, or recorded when it happens.

## Steps

Each step is its own PR, under 800 changed lines, built on the one before.

1. **API, rules:** the effect of a purchase on each month. Protected.
2. **API, route:** the preview below.
3. **Frontend:** let the server boundary pass the route, then a page with the form and its answer.

| Route | Purpose |
| --- | --- |
| `POST /v1/budget-purchase-preview` | Each month with and without the purchase. Saves nothing, like the other previews |

## How we know it works

| Situation | Expected result |
| --- | --- |
| 3,000 left now and 1,000 more each month; 2,500 paid now | 500 now, then 1,500: covered |
| The same with 6,000 in 3 payments from next month | 3,000 now; 2,000, 1,000 and 0 in the next ones: covered |
| 3,200 paid now with 500 in reserve | -200 this month: needs reserve, although later months are covered |
| 100 in 3 payments | 33.34, 33.33 and 33.33 |
| 24 payments from next month | 25 months are shown |
| A currency without money or plans | Starts from 0 |
| The first payment last month or in 13 months, 0 or 25 payments, or more decimals than the currency has | Refused |

Run `./scripts/verify` at each step, and `./scripts/verify-full` at the end.

## Progress

- [x] Step 1 (December 28, 2026)
- [x] Step 2 (December 28, 2026)
- [x] Step 3 (December 28, 2026)

## Surprises & Discoveries

- Dividing an amount already had one rule, for card installments. The preview uses it, so both give the same parts.

## Decision Log

The owner asked for this plan to be written and built without waiting, so every decision here is open to audit. The numbers are those of the run's decision log.

| Date | Decision | Why | Replaces |
| --- | --- | --- | --- |
| 2026-12-28 | D6: nothing is saved | The user asks "can I?" before deciding. Afterwards a planned item does the rest. The alternative was a table of wishes or goals | - |
| 2026-12-28 | D17: an amount, a first month and a number of payments | They describe any way of paying. The alternative was to choose a card and calculate its bill dates | - |
| 2026-12-28 | D20: the answer is that of the worst month | One bad month is what the user must know before buying. The alternative was the state after the last payment | - |

## Outcomes & Retrospective

Built as planned. After an independent review, the answer also says when a month has a problem without the purchase, and when the figures are not complete (D24). Browser tests passed at both sizes with a stand-in sign-in. Not tried with a real sign-in or real data.
