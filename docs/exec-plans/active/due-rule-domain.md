# One home for the payment due-date rule

**Status:** Building
**Updated:** December 26, 2026

## Purpose

The rule that decides when a card payment is due (for example, "1 to 90 days after closing") is written three times: in Rust, in SQL and in the frontend. Protecting one copy does not help while another can change the behavior. After this work the rule lives only in `spendsense-domain`.

It is also the first rule to move there, so it shows how the others can follow.

## Scope

Included: `DueRule`, `BillingPeriod` and the date helpers they use, their SQL copies, and the preview the frontend needs.

Not included: any change to the rule itself, or moving other rules.

## Steps

Each step is its own PR.

1. Create `spendsense-domain` and move the Rust code and its tests, unchanged.
2. Add an endpoint that previews the closing and due dates for a closing day and a due rule. The card setup form needs it before it can stop calculating.
3. Frontend: use the preview and delete the calculations in `apps/web/lib/credit-cards/dates.ts`. This happens in the frontend project.
4. Calculate the installment forecast in Rust. Today its SQL calls `card_period_close` and `card_payment_due`.
5. Create and check statements in Rust, inside the same transaction and with the account row locked, so two requests cannot get past the check together.
6. Last, in a new migration, drop the SQL functions, the checks in the triggers and the range check. Ask the owner before this one: it removes a safety net.

## How we know it works

- Step 1: the same 68 fast tests pass, and so do the database tests, which compare Rust with SQL.
- Steps 4 and 5: tests written first against the SQL version give the same results with the Rust version.
- At the end, changing 90 to 91 in `billing.rs` changes the behavior everywhere, and no other file contains the rule.

## Progress

- [x] Step 1 (December 24, 2026)
- [x] Step 2 (December 26, 2026): `POST /v1/billing-schedule-preview`
- [x] Step 3 (December 26, 2026): done in the frontend project
- [x] Step 4 (December 26, 2026)
- [x] Step 5 (December 26, 2026): Rust creates every statement; the database still checks its dates until step 6
- [ ] Step 6

## Surprises & Discoveries

- The SQL copy is used in more places than the forecast: a trigger checks every new statement, and `card_initialize_statement` creates the first one.
- An existing database test, `due_rules_match_sql_preserve_replays_and_reject_calendar_edits`, already compares Rust with SQL. It guards against the copies drifting until step 6.
- The frontend also has the 1 to 90 limit in the form itself (`billing-date-fields.tsx`), and `dates.ts` has an unused function that repeats it. Step 3 must remove both.
- A database trigger creates each card's first statement, so step 5 must also move that to Rust. The trigger runs as soon as the settings are saved, so step 5 needs a migration to remove it.

## Decision Log

| Date | Decision | Why | Replaces |
| --- | --- | --- | --- |
| 2026-12-24 | The domain has its own small error, `InvalidBilling`, and the app turns it into `CardError` | `CardError` also covers storage and versions, which the domain must not know about | - |
| 2026-12-26 | The preview takes a closing date, not a closing day, and returns three cycles | The form asks for a date and shows three cycles | - |
| 2026-12-26 | The database refuses a card without a statement | The old trigger guaranteed this, and nothing would repair such a card later | - |
| 2026-12-26 | `open_first_statement` is public in `spendsense-postgres` | Database tests need cards with an old creation date, which the app never makes. They now run the same code as the app | - |
| 2026-12-24 | `spendsense-app` re-exports the moved types | The adapters keep their imports, so this step stays a pure move | - |

## Outcomes & Retrospective

To be filled in when done.
