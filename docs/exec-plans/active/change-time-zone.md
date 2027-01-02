# Change the saved time zone

**Status:** Draft (unattended run: nothing is built, and the owner has not agreed to the intent)
**Updated:** December 31, 2026

## Purpose

The time zone a person chooses at budget setup decides when each day and month starts. It can never be changed: a second setup answers `409 budget_already_set_up`, no other route writes `app_user.reporting_timezone`, and the app has no control for it. A person who chose the wrong zone, or who moved, has months that start at the wrong hour for good. The test run of December 30, 2026 recorded this as its only "blocks use" finding, and it is row 7 of the [budget backlog](../../backlog/budget.md).

The accepted decision D1 of the requirements asks for "an explicitly reviewed timezone change [that] regroups historical actuals under the new saved user timezone while preserving actual instants. Preview identifies affected finished months; the user explicitly reopens them before confirmation."

## What exists today

- `app_user.reporting_timezone`, written once in `start_month` with `StartMonth::Setup`.
- The zone is read, never copied: `today()` and `payments_by_item()` in `crates/spendsense-postgres/src/budget.rs` apply `AT TIME ZONE` when asked. A payment's day, and so whether it was late, comes from the zone at the time of reading.
- Transactions keep instants. Nothing about them changes with the zone.
- `budget_month` rows are keyed by month. Which month is "current" comes from today in the zone.
- Credit cards have their own `billing_timezone` and are not part of this.
- **Months cannot be finished or reopened yet.** That is "agreed for later" in the backlog. The decision's "affected finished months" therefore names something the API does not have.

## Scope

Included, as a first slice that does not need finished months:

1. `GET /v1/budget-settings/timezone-change?timezone=…`: a preview that changes nothing. It answers with today and the current month in the new zone, and the transactions linked to budget items whose day falls in another month under the new zone, by month.
2. `PUT /v1/budget-settings/timezone` with the zone and the preview's version: saves it. Refused with `409` when the preview is out of date.
3. The frontend: a "Change" action beside the zone in Settings that shows the preview and asks for confirmation.

Not included: finishing and reopening months, and so the "reopen before confirmation" step. When that feature is built, its plan adds the step to this preview.

## Open questions for the owner

These are business rules. Nothing is built until they are answered.

1. **The current month moves.** With the new zone it can already be the next month (or still the one before). Proposed: if the next month has not started in the budget, it is not started by the change; the person starts it as on any first day. If the zone moves today back into a month that is already past and the current one was started, the started month stays.
2. **Is a first slice without finished months acceptable**, given that D1 names them? The alternative is to wait for finishing and reopening months and build both together.
3. **Linked payments that change month.** A payment linked to a November item that is now dated 1 December stays linked (the link is to the item, not the month) and only its "late" flag can change. Proposed: show these in the preview and change nothing else.
4. **Cards.** Should the preview mention that card billing zones are separate and unchanged?
5. **How often.** No limit proposed.

## Steps

1. Domain: a function that, from the linked payments' instants and two zones, lists the ones whose day changes month. Pure, with unit tests on both sides of midnight and on a clock-change day.
2. App and adapter: the preview read, then the write in one transaction with a version check on `app_user.updated_at`.
3. HTTP: the two routes, their refusals and the OpenAPI text.
4. Frontend, in its own pull request after this one is merged: the Settings action. The saved zone is already read by every screen (web pull request "Count days and months in the saved time zone, and show it").

No migration is needed for this slice.

## How we know it works

`./scripts/verify-full` passes. A database test saves `America/Mexico_City`, records a linked payment at `2026-12-01T03:00:00Z`, previews `Asia/Tokyo` and sees that payment listed as moving from November to December, confirms, and reads the budget of both months again. A second confirmation with the old version is refused.

## Progress

- [ ] Owner answers the open questions
- [ ] Steps 1 to 4

## Surprises & Discoveries

- The zone is applied when reading and never stored with a month or a payment, so a change needs no data rewritten. "Regroups historical actuals" happens by itself; what needs care is the current month and what the person is shown first.
- Before this plan, the frontend did not use the saved zone at all outside the budget: reports used the device's midnight. That is fixed in the web repository and is independent of this plan.

## Decision Log

| Date | Decision | Why | Replaces |
| --- | --- | --- | --- |
| 2026-12-31 | Plan only, nothing built | The flow is a business rule that depends on a feature not built (finished months); an unattended run may build rules, but not guess a requirement that names missing parts | |

## Outcomes & Retrospective

Open.
