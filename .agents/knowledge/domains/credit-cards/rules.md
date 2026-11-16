# Credit card rules

Last verified: 2026-11-15

## Purchases and credit

Configured `credit` accounts start at zero debt, require a durable create key/settings, and have one immutable currency. The credit limit is optional, positive and informational. One full-price expense is recorded at purchase; monthly installment rows create no additional ledger expenses. Regular card expenses bill in full, while financed purchases bill through their scheduled portions only.

Interest-free plans support 2–120 portions, exact currency precision and earliest-portion remainder distribution. Original monthly date anchors clamp in short months and recover afterward. Every portion must belong to a successive billing period: explicit dates that collapse two portions into one bill are invalid. First date defaults to the eligible closing date and can be delayed. Settings versions protect reviewed schedules. Future card purchase instants, untracked/closed-period backdates, card income, adjustments and outgoing transfers are rejected.

Full principal consumes credit immediately. Available credit is max(limit + signed balance, 0), including positive card credit. Projected excess is max(-projected balance - limit, 0). No limit yields null availability/excess and no warning. Exact-limit purchases do not warn. Successful over-limit writes return credit_limit_exceeded with blocking=false, including accurate committed impact after concurrent purchases. Permitted expense-edit preview replaces the previous effect. Reducing/clearing the limit changes no debt; calendar changes are deferred.

## Bills and obligations

Closing days 1–31 clamp to month end and include the whole local day in the card's validated IANA timezone. Due dates are 1–90 calendar days after close. Initial tracking begins in the creation cycle. One persisted draft computes items; GET never creates/closes periods. Manual close after period end snapshots source amounts/labels, freezes dates, and creates only the immediate next draft atomically. Parent-account locks serialize source writes with closing; stale review versions conflict and already-closed retries are idempotent. Draft item IDs are null; closed IDs are saved, with stable source identity and a parent version on item pages.

Planned/billed financial fields, category, date, account/currency and deletion are immutable. Description/notes can change while closed labels remain snapshots. Plan active/fully_billed status derives from closed items, independently of settlement. Payment status is null for drafts; closed bills derive unpaid/partially_paid/paid from allocations. Overdue requires positive remainder after the local due date. Inactive card obligations remain readable and closable. Closure requires zero balance and no unbilled/future or unpaid obligations; a net-zero prepayment does not erase future portions.

## Payments and reporting

Combined same-currency payment creates a transfer, two movements, allocation and original-result receipt in one transaction. It rejects an amount above the closed bill remainder. Manual allocation of an existing incoming transfer moves no money, enforcing both transfer availability and bill remainder. Prepayments/excess remain visible and unallocated. Each bill/transfer pair has one immutable allocation; repeat the same key to retry, rather than adding to the pair with another key. Allocated transfers and movements cannot be edited/deleted. Existing allocation locks transfer → sorted parents → statement; closing never locks existing transfers.

Separate operation-scoped receipts preserve original payment/credit output after later payments, limit edits or closure. Clients refetch current views after replay. Summary reads exact debt, card credit, all unpaid/overdue obligations, the earliest actual unpaid bill, a separate open estimate/breakdown, unbilled principal, unallocated funds/count and action capabilities in one repeatable-read snapshot. Missing actual bill is null, not a fabricated zero bill. Forecast returns 1–24 due months (default 12), includes zero months and exact billing dates/period references, excludes closed portions and unknown future purchases, and does not net unallocated prepayments. Multiple billing periods can share one due month.

## Verification and limits

The backend suite passes 126 tests (21 app, 40 HTTP, 65 PostgreSQL) through make test on 2026-11-15. Coverage includes exact amounts, mixed bills, timezone boundaries, original-result replay, rollback, ownership, lifecycle, controlled closing/allocation races, concurrent independent over-limit purchases, and populated pre-feature upgrades preserving transfers/tombstones/receipts. Twenty frontend fixtures are checked against fresh serialized responses.

No frontend source, live Auth0 tenant, bank import/reconciliation or deployment was verified. Refunds/reversals, opening debt imports, early-payoff rescheduling, interest/minimum payments, automatic allocation/closing, calendar changes and shared/multiple card currencies remain deferred. The frontend must implement warning cancellation/Record anyway and view refresh/error states; this repository supplies their contract.

Sources: [core](../../../../crates/spendsense-app/src/credit_card.rs), [adapter](../../../../crates/spendsense-postgres/src/credit_card.rs), [HTTP/tests](../../../../crates/spendsense-http/src/credit_card.rs), [billing storage](../../data/tables/credit-card-billing.md), [reporting tests](../../../../crates/spendsense-postgres/tests/credit_card_reporting.rs), [frontend fixtures](../../../../docs/fixtures/credit-card-contracts.json), [implementation plan](../../../plans/credit-card-installments.md).
