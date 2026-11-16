# Credit cards, installments, and monthly payments

Status: **Backend implemented and verified; frontend/deployed integration pending.**  
Prepared: 2026-11-13. Current-code references checked on that date.

The requested backend implementation was subsequently authorized and completed on 2026-11-15. This guide retains the original financial rationale and frontend planning requirements. Final wire fields are defined by generated /openapi.json, [20 checked examples](../fixtures/credit-card-contracts.json) and [README routes/runbook](../../README.md#credit-cards-and-monthly-payments); these supersede earlier candidate wording. [Implementation/acceptance evidence](../../.agents/plans/credit-card-installments.md) records verification. No frontend or deployment was implemented in this repository.

## Contents

1. [Agreed behavior and scope](#1-agreed-behavior-and-scope)
2. [Current backend](#2-current-backend)
3. [Terms and financial behavior](#3-terms-and-financial-behavior)
4. [Worked example](#4-worked-example)
5. [Proposed entity relationships](#5-proposed-entity-relationships)
6. [Proposed database structure](#6-proposed-database-structure)
7. [Billing, schedules, and statement lifecycle](#7-billing-schedules-and-statement-lifecycle)
8. [Payments and allocations](#8-payments-and-allocations)
9. [Edits, refunds, and account lifecycle](#9-edits-refunds-and-account-lifecycle)
10. [Proposed API contract](#10-proposed-api-contract)
11. [Frontend planning guide](#11-frontend-planning-guide)
12. [Backend responsibilities and compatibility](#12-backend-responsibilities-and-compatibility)
13. [Acceptance scenarios](#13-acceptance-scenarios)
14. [Delivery sequence](#14-delivery-sequence)
15. [Decisions required before implementation](#15-decisions-required-before-implementation)
16. [Repository references](#16-repository-references)

## 1. Agreed behavior and scope

### Confirmed in the discussion

- Credit cards should support regular purchases and installment purchases together.
- A purchase is counted as an expense for its **full amount on the purchase date**.
- A $12,000 purchase in 12 installments creates $12,000 of spending, with a scheduled $1,000 portion in each installment month.
- The user wants to see the next payment's breakdown: regular purchases billed in that period **plus installments**, including installments from purchases made in previous months.
- Paying a card from another owned account is a transfer, not a second expense.
- Track a configured credit limit and show an over-limit warning with a “Record anyway” action. Exceeding the limit alone must not prevent recording a real purchase. This warning policy is agreed; the API/storage details below remain proposed.
- This is still design work. The earlier ERD and statement tables have not been accepted as the final design.

### Recommended initial scope; not yet agreed

Monthly, fixed-count, interest-free installments; manually recorded purchases and payments; statement history; partial payment tracking; exact amounts in the account currency; explicit bill due dates. Start with zero-balance card onboarding so opening debt is not mistaken for an upcoming bill. Existing balance/plan onboarding needs a separate design.

For initial implementation, support one active currency on a credit card. The model retains account/currency keys so a later release can support separate currency statements. Existing non-card accounts keep their multi-currency behavior. This restriction needs approval; a shared multi-currency credit limit is not designed here.

### Outside the proposed initial scope

- Bank connectivity, statement imports, pending authorizations, and bank reconciliation automation.
- Interest-bearing financing, interest accrual, minimum-payment calculation, late fees, or automatic debits.
- Strict credit-limit enforcement and shared limits across multiple currencies. Informational limit tracking and purchase warnings are included.
- Early payoff or conversion of an already billed regular purchase into installments.
- Refund allocation, chargebacks, and cancellation of partially billed plans. Their treatment must be designed before those operations are enabled.
- Reminders or notifications; these can be added independently once statement and due-date behavior exists.

The displayed amount is the tracked **statement amount remaining**, not a bank-certified minimum payment or a guarantee of avoiding interest. The interface should use concrete labels such as “Statement payment” and “Estimated upcoming payment.”

## 2. Current backend

This section records the original 2026-11-13 baseline. The backend now includes the extension; use README/OpenAPI and the checked fixtures for current state.

The following are current implementation facts, not proposed features:

| Area | Current behavior | Required extension |
| --- | --- | --- |
| Account types | Seeds and validation support `transactional` and `savings` | Add card classification and configuration |
| Account currencies | Balances are computed separately for each account/currency | Preserve those boundaries for plans, statements, payments |
| Ledger | Income, expense, adjustment, transfer-in, transfer-out | Reuse it; schedules must not duplicate ledger entries |
| Balances | Sum all live ledger rows, including future-dated rows; no current-date cutoff | Do not create future expenses as installment placeholders |
| Transaction create | Requires an idempotency key; amount is a decimal string | Atomically create purchase, plan, schedule, receipt |
| Transaction mutation | Ordinary expenses can be patched or soft-deleted | Add restrictions for planned or billed purchases |
| Transfers | One transfer owns two atomic ledger movements | Reuse for payments; add statement allocation behavior |
| Transfer mutation | Can patch/delete through transfer routes | Protect allocated payments from inconsistent edits |
| Dashboard | Income/expense totals, category spending, current balances, recent transactions | Add a distinct card payment view without changing spending recognition |
| HTTP | Snake case, `data`/`error` envelopes, Bearer authentication, completed profile, request IDs | Follow these conventions for new contracts |

There is currently no card settings, installment schedule, statement, or statement payment allocation model. Existing DTOs reject unknown request fields: frontend must not send the proposed fields before backend support ships.

## 3. Terms and financial behavior

| Term | Meaning |
| --- | --- |
| Financial transaction | One ledger entry that changes an account/currency balance |
| Purchase | An `expense` ledger entry for the full price |
| Transfer | A movement between two owned accounts, represented by linked `transfer_out` and `transfer_in` entries |
| Installment plan | Financing schedule linked to exactly one purchase; does not itself move money |
| Installment | One scheduled principal portion of that purchase |
| Statement | A bill for a defined account/currency billing period |
| Statement item | A regular purchase, scheduled installment, or supported credit/charge included in that bill |
| Payment allocation | The portion of a payment transfer assigned to a statement |
| Future commitments | Scheduled installments not yet included in a closed statement; not necessarily unpaid debt after prepayments |

### Separate amounts; never use one as a substitute for another

1. **Spending:** full expenses grouped by purchase date. Installments and payments add no second expense.
2. **Signed ledger balance:** expenses decrease it; incoming payment transfers increase it. Debt is negative.
3. **Outstanding debt:** `max(-ledger_balance, 0)`. A positive ledger balance is a card credit, not negative debt.
4. **Statement total:** sum of billed regular expenses and installment portions. Credits/refunds are deferred in the initial release.
5. **Remaining statement payment:** `max(statement_total - active_payment_allocations, 0)` for the initial model.
6. **Estimated upcoming payment:** regular purchases and installments eligible for the open billing period. It is not a closed bill and can change.

Items 3–6 are derived backend fields rather than independently editable database balances. In the initial scope there are no refund/credit allocations beyond explicitly supported statement items; their future rules must not be inferred from the formula.

Total outstanding debt may exceed the next statement payment because it includes future installment principal. Conversely, after an unallocated prepayment, a statement may show an unpaid allocation amount even though total debt has decreased. That inconsistency is resolved by allocation, not by recording another expense or transfer.

### Credit limit and warning policy — agreed behavior

The credit limit is informational. It must never become a database balance constraint or a rejection solely because debt exceeds the configured limit. Recording an actual purchase is necessary to keep the ledger accurate. Other validation, ownership, and lifecycle rules still apply.

For a configured limit, calculate in the card currency:

- `available_credit = max(credit_limit + ledger_balance, 0)`.
- `over_limit_amount = max(-ledger_balance - credit_limit, 0)`.
- For a new expense, `projected_balance = ledger_balance - full_purchase_amount`.
- Apply the same formulas to the projected balance for projected available credit and over-limit amount.

A positive card balance represents a credit and increases this informational available amount. This is an app estimate from recorded history, not a bank authorization balance. No pending authorizations or bank-specific credit-release delays are modeled. With no configured limit, available credit and over-limit fields are null and no limit warning is generated. An exact-limit purchase is allowed without an over-limit warning; available credit becomes zero.

For regular and installment purchases alike, use the **full purchase amount**, not the next installment. For a $20,000 limit and a zero starting balance, a $12,000 purchase leaves $8,000 available. A later $1,000 incoming payment increases it to $9,000, whether or not that payment is allocated to a statement. Merely billing or allocating an installment releases no credit.

Before submit, show this message when the proposed purchase leaves the card over limit:

> This purchase would put your card $500.00 MXN over its configured credit limit. Record it anyway?

Actions: **Go back** (keep the draft; persist nothing) and **Record anyway** (submit the same purchase normally). If the card is already over limit, the amount shown is the **total projected excess after this purchase**, not just the increase. Format amount/currency from the server result. This confirmation applies only to the current reviewed draft; changing account, amount, type, or limit requires refreshing the preview.

The backend returns authoritative credit-impact data and nonblocking warning codes. A preview does not reserve credit. Concurrent writes may change the result; creation still succeeds if otherwise valid and returns the latest warning/impact calculated with its committed operation. The UI shows that updated result after save rather than asking the user to create the purchase again. Idempotent replay never records it twice. No over-limit override flag or special permission is required at the API boundary.

Limit-only changes refresh the card summary and any active purchase preview. Existing over-limit debt stays visible. Permitted debt-increasing expense edits should use the same impact/warning UI; edits forbidden by installment/statement rules remain forbidden. Outgoing transfers, adjustments, payment deletion, or other allowed changes can also change available credit: refresh the summary and show the resulting over-limit state, without introducing a strict limit block. A limit reduction itself requires no purchase confirmation; show its resulting credit state in the settings preview/result.

## 4. Worked example

Assumptions for this example: MXN; closing day 20; due date 20 calendar days after closing; billing timezone `America/Mexico_City`; first installment billed in the current period. These are examples, not accepted product defaults.

Billing period: October 21 through November 20, 2026. Machine representation uses `[2026-10-21, 2026-11-21)` in the billing timezone. Closing date is November 20; payment due is December 10.

| Purchase or scheduled charge | Full expense recorded in this period | Amount included in the December 10 payment |
| --- | ---: | ---: |
| Product bought November 13, 12 installments | $12,000 | $1,000 — installment 1/12 |
| Groceries, regular purchase | $2,000 | $2,000 |
| Restaurant, regular purchase | $500 | $500 |
| Older purchase, installment 4/6 | $0 — full expense was recorded earlier | $300 |
| **Total** | **$14,500** | **$3,800** |

The $300 is not a new expense in November. Outstanding debt cannot be calculated from this table alone without the older plan's remaining principal, prior payments, and other ledger history.

A $2,000 payment allocated to this closed statement leaves $1,800 due. Paying the remaining $1,800 settles this statement; future installments still appear in later statements. The $12,000 plan's second $1,000 installment belongs to the next billing period even if the current statement was fully paid.

## 5. Proposed entity relationships

Only relevant columns and relationships are shown. All six tables below the existing ledger/transfer foundation are proposed. Ownership continues through account → Person → user; no client-supplied owner ID is needed.

```mermaid
erDiagram
    ACCOUNT_TYPE ||--o{ ACCOUNT : classifies
    ACCOUNT ||--|{ ACCOUNT_CURRENCY : supports
    ACCOUNT ||--o| CREDIT_CARD_SETTINGS : configures
    ACCOUNT_CURRENCY ||--o{ FINANCIAL_TRANSACTION : records
    ACCOUNT_CURRENCY ||--o{ CREDIT_CARD_STATEMENT : bills
    FINANCIAL_TRANSACTION ||--o| INSTALLMENT_PLAN : finances
    INSTALLMENT_PLAN ||--|{ INSTALLMENT : schedules
    CREDIT_CARD_STATEMENT ||--o{ CREDIT_CARD_STATEMENT_ITEM : contains
    FINANCIAL_TRANSACTION o|--o| CREDIT_CARD_STATEMENT_ITEM : direct_charge
    INSTALLMENT o|--o| CREDIT_CARD_STATEMENT_ITEM : scheduled_portion
    TRANSFER ||--o{ STATEMENT_PAYMENT_ALLOCATION : funds
    CREDIT_CARD_STATEMENT ||--o{ STATEMENT_PAYMENT_ALLOCATION : receives

    ACCOUNT_TYPE {
        bigint id PK
        string name "existing"
        string category
    }
    ACCOUNT {
        bigint id PK
        bigint account_type_id FK
        bigint person_id FK
        string status "existing"
    }
    ACCOUNT_CURRENCY {
        bigint account_id PK,FK
        bigint currency_id PK,FK
        string status "existing"
    }
    FINANCIAL_TRANSACTION {
        bigint id PK
        bigint account_id FK
        bigint currency_id FK
        string type "existing"
        decimal amount
        timestamp transaction_date
    }
    TRANSFER {
        bigint id PK
        bigint destination_account_id FK
        bigint destination_currency_id FK
        decimal destination_amount "existing"
    }
    CREDIT_CARD_SETTINGS {
        bigint account_id PK,FK
        decimal credit_limit "nullable; informational"
        int closing_day
        int due_days_after_close
        string billing_timezone
        bigint version
    }
    INSTALLMENT_PLAN {
        bigint id PK
        bigint purchase_transaction_id FK,UK
        int installment_count
        date first_billing_date
    }
    INSTALLMENT {
        bigint id PK
        bigint installment_plan_id FK
        int installment_number
        decimal principal_amount
        date scheduled_billing_date
    }
    CREDIT_CARD_STATEMENT {
        bigint id PK
        bigint account_id FK
        bigint currency_id FK
        date period_start
        date period_end_exclusive
        date closing_date
        date due_date
        string billing_timezone
        string status
        bigint version
        timestamp closed_at
    }
    CREDIT_CARD_STATEMENT_ITEM {
        bigint id PK
        bigint statement_id FK
        bigint transaction_id FK,UK "nullable"
        bigint installment_id FK,UK "nullable"
        decimal billed_amount
        string description_snapshot
    }
    STATEMENT_PAYMENT_ALLOCATION {
        bigint id PK
        bigint statement_id FK
        bigint transfer_id FK
        decimal amount
        timestamp created_at
    }
```

### Do we need statements at all?

A forecast-only version could calculate eligible regular purchases plus installments without persisting bills. It would need fewer tables, but would not preserve closed bill contents or track partial payments against a particular bill. This document proposes the full statement model for those capabilities. Full statements and payment tracking were selected for this implementation.

## 6. Proposed database structure

All money uses the existing exact decimal discipline (`NUMERIC(19,4)` for individual amounts, currency precision validation); aggregate sums must not be forced into an undersized individual-amount range. Date-only billing fields use database `DATE`; ledger instants retain `TIMESTAMPTZ`. Include audit timestamps and history-preserving policies in the final migration design.

### 6.1 Existing tables

- `account_type` / `account_category`: recommended new category code `credit` and type name `Credit Card`. Code names require review; frontend must discover IDs from reference data rather than hardcode them.
- `account`: remains the owned account. Its type cannot be changed into or out of a configured card through unrestricted metadata PATCH.
- `account_currency`: remains the authoritative account/currency pair. Statements reference the composite key.
- `financial_transaction`: keeps the original purchase and payment movements. An ordinary card expense must enter exactly one billing path: direct statement item or installment plan.
- `transfer`: keeps actual money movement. Allocations reference the transfer, with validation against its destination card/currency and destination amount.

### 6.2 `credit_card_settings`

| Field | Implemented initial rule |
| --- | --- |
| `account_id` | Primary key and FK; exactly one settings row per configured card |
| `credit_limit` | Nullable positive exact decimal in the card’s single active currency; null means not configured, not unlimited or zero |
| `closing_day` | Integer 1–31; clamp to the last day of short months |
| `due_days_after_close` | Positive calendar-day offset; 1–90 days |
| `billing_timezone` | Valid IANA timezone identifier; never infer from browser timezone |
| `version` | Optimistic concurrency token for settings changes |

This replaces the earlier ERD's generic `payment_due_rule` with the accepted calendar-day-offset rule. Fixed due-day/bank-calendar variants require later design. Old statements retain their dates/timezone. Changing billing-calendar settings with an open period or unbilled schedule is initially blocked pending an explicit effective-date/rescheduling design. Credit-limit-only updates are allowed under normal account lifecycle/version rules; lowering a limit below existing debt shows an over-limit state without changing debt or rejecting the update.

### 6.3 `installment_plan`

| Field | Meaning / proposed rule |
| --- | --- |
| `id` | Generated identifier |
| `purchase_transaction_id` | Unique FK to a live card expense; purchase is the source of account, currency, category, and original amount |
| `installment_count` | 2–120 monthly interest-free portions |
| `first_billing_date` | Date assigned to first eligible billing period, not the actual payment due date |
| `status` | Derived API values `active`, `fully_billed` from closed items; no editable status column and no payment meaning |

Avoid an independent editable purchase-total column; it could diverge from the ledger. For initial scope, financial fields of a purchase with a plan are immutable. A completed billing schedule does not mean the card has been paid.

### 6.4 `installment`

| Field | Meaning / proposed rule |
| --- | --- |
| `id` | Generated identifier |
| `installment_plan_id` | FK to plan |
| `installment_number` | 1 through plan count; unique together with plan ID |
| `principal_amount` | Positive exact scheduled portion |
| `scheduled_billing_date` | Calendar date that assigns it to a statement period |

Do not store an independent `paid` boolean: payments initially settle statements, not individual installment rows. Expose billing status from statement association, distinguishing `scheduled`, `in_draft`, and `billed` as needed.

### 6.5 `credit_card_statement`

| Field | Meaning / proposed rule |
| --- | --- |
| `id` | Stable identifier |
| `account_id`, `currency_id` | Composite FK to account currency |
| `period_start`, `period_end_exclusive` | Local date interval; start < end |
| `closing_date`, `due_date` | Explicit dates retained for history |
| `billing_timezone` | Snapshot used to interpret the period |
| `status` | `draft` or `closed` |
| `version` | Changes when draft contents change; checked when closing |
| `closed_at` | UTC timestamp; present only when closed |

One statement per account/currency/period; prevent overlapping periods. Snapshot the effective schedule rules or their version as well as materialized dates for audit. Payment status is derived separately: `unpaid`, `partially_paid`, `paid`. Overdue is a derived flag for closed statements with remaining payment after the local due date.

### 6.6 `credit_card_statement_item`

| Field | Meaning / proposed rule |
| --- | --- |
| `id`, `statement_id` | Identifier and parent statement |
| `transaction_id` | Nullable unique FK for a directly billed purchase; future credits need explicitly designed source semantics |
| `installment_id` | Nullable unique FK for a scheduled installment |
| `billed_amount` | Signed exact amount, frozen on closure |
| `description_snapshot` | Label retained for the bill even when source metadata changes |

Exactly one of `transaction_id` / `installment_id` is present. An installment item reaches its purchase through installment → plan → transaction. Store enough display snapshots to retain installment number/count and source context on closed bills; their final columns are a migration-design detail.

Regular expenses bill their full amount. Installment items bill only their scheduled amount. Only expenses without a plan can be directly billed. Enforce source eligibility, ownership, currency, period, and uniqueness atomically; foreign keys alone do not enforce these rules. The signed amount prepares for credits but does not constitute a refund design.

### 6.7 `statement_payment_allocation`

| Field | Meaning / proposed rule |
| --- | --- |
| `id` | Generated identifier |
| `statement_id` | FK to a closed statement |
| `transfer_id` | FK to an owned, live incoming transfer to that card/currency |
| `amount` | Positive amount in destination/card currency |
| `created_at` | Audit timestamp |

Use one active allocation per transfer/statement pair. Sum of allocations cannot exceed the transfer destination amount or the statement's remaining amount. Concurrent allocations must serialize. Reallocation/correction history and reversal behavior require an explicit design before allowing deletion of allocations.

### 6.8 Indexes and consistency

Plan lookup by purchase, installment lookup by plan/sequence and scheduled date, statements by account/currency/due date/status, items by parent and unique source, allocations by transfer and statement. Reuse parent-account lock ordering for writes. Count/amount reconciliation, no duplicate billing, allocation limits, and valid lifecycle transitions require transaction-level checks and appropriate database guards. Select final indexes and triggers during implementation planning.

## 7. Billing, schedules, and statement lifecycle

### Schedule generation

1. Validate an owned active card, active currency, expense category, positive full purchase amount, count, and first billing date.
2. Generate the schedule on the server and return a preview before submission.
3. Divide in currency minor units, never browser floating point. Candidate rule: distribute remainder units to earliest installments. For $100.00 / 3, return $33.34, $33.33, $33.33.
4. Reject a count that produces zero-value installments. Exact precision and count limits apply.
5. Generate subsequent monthly dates from the original anchor day, clamping short months without permanent date drift: January 31 → February 28 → March 31, not March 28.
6. Require the first billing date to belong to an open eligible period and not precede the purchase's local date. A preview may suggest it; the backend is authoritative.
7. Commit expense, plan, all installments, and idempotency receipt atomically. Failed creation leaves none of them behind.

The preview is advisory. If settings change before submit, reject a stale settings version and require another preview. Creation responses return the actual persisted schedule. No recurring job is needed to create monthly expense transactions.

### Statement membership

- Interpret purchase instants in the card's billing timezone for eligibility; the current dashboard's UTC expense reporting remains unchanged.
- Use start-inclusive/end-exclusive periods. A purchase on closing day is included until the next local midnight; one at that midnight belongs to the next period.
- A regular purchase enters the period containing its local purchase date.
- An installment enters the period containing its scheduled billing date; its original purchase date may be months earlier.
- Do not include the plan's full original purchase as an additional direct charge.
- Exclude soft-deleted and already billed sources. Future-dated manual card purchases are recommended to be rejected initially; existing balance queries include them immediately, so silently treating them as pending is incorrect.
- Transactions record user-entered purchase dates, not bank posting dates. Bank reconciliation is outside scope.

### Draft → closed

Draft contents can change as eligible purchases are recorded. The backend refreshes their projection under a consistent snapshot. Closing is an explicit idempotent backend operation after the period ends; it reconciles eligible sources, checks the reviewed version, and freezes contents and dates atomically.

An authorized frontend action may request closing; a scheduler can invoke the same operation later. Browsing a statement must not silently close it. If generation falls behind, show a pending close state and materialize missing periods in order; do not roll old charges into a later bill without explanation.

Closed statements are not reopened by ordinary edits. Late-entered purchases dated into a closed period should initially return a conflict requiring correction/reconciliation, rather than quietly disappear from billing. Corrections to closed periods are a design decision before general rollout.

### Due and overdue

Candidate due rule: closing date plus configured calendar days, with no holiday/business-day adjustment. A remaining payment becomes overdue at the start of the day after the due date in the statement timezone. Backend returns this flag and its calculation time; frontend does not derive it from device-local dates.

Show **earliest unpaid closed statement** as the next actual payment obligation. Show open-period estimates separately. If multiple closed bills remain unpaid, show all of them and an overdue total; never imply that the current estimate replaces older debt.

## 8. Payments and allocations

### Recommended frontend flow

1. Open a closed statement and select “Record payment.”
2. Choose a source account and enter amount/date. Destination card and statement currency are fixed.
3. Submit a single backend operation that creates the transfer and allocation atomically.
4. On success, refresh source/card balances, statement remaining payment, payment history, and card summary.

Creating a transfer and then allocating it in separate frontend requests creates a failure window. Offer a combined operation for the common flow and a separate operation to allocate an existing eligible transfer.

### Proposed initial payment rules

- Source and destination accounts follow existing transfer ownership/lifecycle rules; both must be writable.
- Initially expose same-currency payments in the card UI. Existing cross-currency transfers remain available elsewhere; allocation may use the destination amount only after explicit support is agreed.
- Accept partial payments. Allow a transfer to fund multiple statements through multiple allocations.
- Never allocate more than the remaining statement amount. Excess transfer money remains unallocated and still reduces ledger debt.
- Payments before statement closure remain unallocated, visible as “Unallocated payments.” Once the bill closes, the user can allocate the eligible transfer; the app must surface this action.
- An unallocated payment is not automatically a card credit balance: other debt may remain.
- Block editing/deleting an allocated transfer initially. Reversals and reallocation need a dedicated correction flow; never leave allocations attached to deleted or changed money movements.
- Allocation alone must not create or update ledger entries.
- A paid statement does not cancel future installments. Paying off the plan early is a different feature.

Manual allocation is the accepted initial-release behavior. Automatic oldest-due-first allocation would simplify prepayments but needs explicit rules and separate approval.

## 9. Edits, refunds, and account lifecycle

| Action | Recommended initial behavior | Frontend consequence |
| --- | --- | --- |
| Edit unbilled regular purchase | Allow if resulting date/fields remain eligible for an open period; refresh draft | Invalidate preview/statement caches |
| Delete unbilled regular purchase | Existing soft-delete plus draft removal atomically | Show updated estimate |
| Change amount/date/account/currency/type of planned purchase | Reject initially, even before first bill | Disable financial edits with a reason |
| Edit purchase description/notes | Can be allowed; closed item snapshots stay fixed | New source label may differ from historical bill label |
| Edit category of planned/billed expense | Decision needed; affects historical spending classification | Do not promise category edits until agreed |
| Delete billed or planned purchase | Reject ordinary deletion | Explain that a correction flow is required |
| Convert existing purchase to installments | Not initially supported | Offer installments at purchase creation only |
| Cancel or refund partially billed plan | Not initially supported; dedicated design required | Do not simulate by deleting purchase or entering income |
| Change card billing settings | Block calendar changes with open period/unbilled schedule until effective-date rules exist; limit-only updates remain allowed | Show calendar conflict or refresh credit state after limit change |
| Change configured card account type | Reject ordinary metadata change | Remove unrestricted type selector |
| Deactivate card | History remains readable; prevent new purchases/payments under current lifecycle rules; statement reads/closing preserve obligations | Explain reactivation is needed to record payment |
| Close card or deactivate currency | Add checks for debt, unbilled plans, unpaid statements, and unresolved allocations/credits | Show blocking reasons; keep history readable |

Existing account closure has no balance precondition, so the card-specific closure rule is a new behavior, not something already enforced. Prevent balances netting to zero from hiding remaining schedules or unpaid bills. Account deactivation never erases or stops billing schedules; it controls mutation availability.

Refunds, late corrections, existing debt onboarding, and reversals are material gaps for a general-purpose release. They can be excluded from a controlled initial release only if the product explicitly accepts the limitation and the UI prevents unsupported operations. They must not be silently handled as ordinary income, adjustments, or deletions.

## 10. Proposed API contract

These routes are implemented. Generated OpenAPI and the checked fixture document define final schemas, nulls, limits, versions and errors. Examples use illustrative IDs; discover real reference IDs from the API.

### 10.1 Shared conventions

- Reuse Bearer authentication, completed-profile checks, account-derived ownership, `data`/`error` envelopes, and `x-request-id`.
- Money is a plain decimal **string** with currency context. Do not use floating-point arithmetic to compute bills on the client.
- Ledger timestamps are RFC3339 with an explicit offset on input and UTC on output. Billing dates are `YYYY-MM-DD`; do not parse them as browser-local UTC instants.
- Lists follow existing `limit`/`offset` style: default 50, maximum 100, stable ordering with ID tie-breaker. Offset pages may shift while drafts change.
- Omitted PATCH fields retain values; null behavior must be defined per field. Unknown input fields remain errors.
- Purchase/payment/allocation creates require an `Idempotency-Key`; reuse it for network retries of the same intent. New intents use new keys. Each operation needs a documented scope; combined card payment must use its own scope rather than collide with ordinary transfer creation.
- Idempotent retries return the original creation snapshot. Refetch detail/summary for current balances or payment status after a replay.
- Draft closing and settings changes submit an expected version. The backend returns conflicts for stale state; the UI refetches before retrying.
- Summary and statement responses expose action capabilities with allowed and blocked_reason; financial purchase restrictions also return explicit immutable-source conflicts.

### 10.2 Route inventory

| Method and route | Purpose | Success |
| --- | --- | --- |
| `GET /v1/account-types` | Existing route; add card option | 200 |
| `POST /v1/accounts` | Existing route; accept card settings with card creation atomically | 201 |
| `GET /v1/accounts/{accountId}/credit-card-settings` | Read settings and version | 200 |
| `PATCH /v1/accounts/{accountId}/credit-card-settings` | Change permitted settings using expected version | 200 |
| `POST /v1/accounts/{accountId}/credit-impact-preview` | Preview regular purchase or permitted expense edit against current credit limit, without persistence | 200 |
| `POST /v1/accounts/{accountId}/installment-preview` | Validate amount/count/dates and return exact schedule; no persistence | 200 |
| `POST /v1/transactions` | Existing route; optional `installment_plan` on a card expense | 201 |
| `GET /v1/installment-plans/{planId}` | Purchase, schedule, billing links; no inferred paid flag | 200 |
| `GET /v1/accounts/{accountId}/installment-plans` | Paginated plans; currency/status filters | 200 |
| `GET /v1/accounts/{accountId}/statements` | Paginated draft/closed statements; currency/status filters | 200 |
| `GET /v1/statements/{statementId}` | Bill metadata, totals, payment state, action capabilities | 200 |
| `GET /v1/statements/{statementId}/items` | Paginated breakdown; installment/purchase source links | 200 |
| `GET /v1/statements/{statementId}/payments` | Paginated allocations with transfer links | 200 |
| `POST /v1/statements/{statementId}/close` | Freeze eligible completed period using expected version | 200 |
| `POST /v1/statements/{statementId}/payments` | Atomically create same-currency transfer and allocation | 201 |
| `POST /v1/statements/{statementId}/payment-allocations` | Allocate part of an existing eligible transfer | 201 |
| `GET /v1/accounts/{accountId}/credit-card-summary` | Debt, actual obligations, estimates, unallocated payments | 200 |
| `GET /v1/accounts/{accountId}/installment-forecast` | Monthly scheduled commitments; currency and date window | 200 |

Statement, plan, summary and forecast routes are card-only; missing/foreign/non-card resources return 404. Forecast windows are 1–24 months; list queries use documented currency/status/limit/offset fields. No public DELETE/reversal endpoint exists for plans, statements or allocations.

`GET /v1/accounts/{accountId}/unallocated-card-payments` is implemented with bounded pagination and remaining destination-currency amounts, including prepayments and excess. The frontend can discover transfers to allocate without inferring them from a summary total.

### 10.3 Account creation example

Independent illustrative fixture; discover actual reference IDs. Request:

```json
{
  "account_type_id": 10,
  "credit_card_settings": {
    "billing_timezone": "America/Mexico_City",
    "closing_day": 20,
    "credit_limit": "20000",
    "due_days_after_close": 20
  },
  "currencies": [
    {
      "currency_id": 2,
      "is_primary": true
    }
  ],
  "name": "Travel"
}
```

Response (201):

```json
{
  "data": {
    "account_type_id": 10,
    "account_type_name": "Credit Card",
    "alias": null,
    "category": "credit",
    "credit_card_settings": {
      "billing_timezone": "America/Mexico_City",
      "closing_day": 20,
      "credit_limit": "20000",
      "due_days_after_close": 20,
      "version": 1
    },
    "currencies": [
      {
        "balance": "0.00",
        "code": "MXN",
        "currency_id": 2,
        "decimal_places": 2,
        "is_primary": true,
        "name": "Mexican Peso",
        "status": "active"
      }
    ],
    "id": 7,
    "name": "Travel",
    "status": "active"
  }
}
```

### 10.4 Purchase creation example

Independent illustrative fixture; discover actual reference IDs. Request:

```json
{
  "account_id": 7,
  "amount": "12000",
  "category_id": 1,
  "currency_id": 2,
  "description": "Product",
  "installment_plan": {
    "expected_settings_version": 1,
    "installment_count": 12
  },
  "transaction_date": "2026-11-15T12:00:00-06:00",
  "type": "expense"
}
```

Response (201):

```json
{
  "data": {
    "account_id": 7,
    "adjustment_direction": null,
    "amount": "12000",
    "category_id": 1,
    "created_at": "2026-11-15T12:00:00+00:00",
    "credit_impact": {
      "available_credit": "20000",
      "credit_limit": "20000",
      "current_balance": "0",
      "projected_available_credit": "8000",
      "projected_balance": "-12000",
      "projected_over_limit_amount": "0"
    },
    "currency_id": 2,
    "description": "Product",
    "id": 101,
    "installment_plan": {
      "first_billing_date": "2026-11-20",
      "id": 51,
      "installment_count": 12
    },
    "is_opening_balance": false,
    "notes": null,
    "transaction_date": "2026-11-15T18:00:00+00:00",
    "transfer_id": null,
    "type": "expense",
    "updated_at": "2026-11-15T12:00:00+00:00",
    "warnings": []
  }
}
```

### 10.5 Closed statement detail example

Independent illustrative fixture; discover actual reference IDs. Response (200):

```json
{
  "data": {
    "account_id": 7,
    "allocated_payments": "0",
    "billing_timezone": "America/Mexico_City",
    "calculated_at": "2026-11-15T12:00:00+00:00",
    "can_close": false,
    "capabilities": {
      "allocate_payment": {
        "allowed": true,
        "blocked_reason": null
      },
      "close": {
        "allowed": false,
        "blocked_reason": "statement_closed"
      },
      "record_payment": {
        "allowed": true,
        "blocked_reason": null
      }
    },
    "closed_at": "2026-11-15T12:00:00+00:00",
    "closing_date": "2025-02-20",
    "currency_code": "MXN",
    "currency_id": 2,
    "due_date": "2025-03-12",
    "id": 82,
    "is_overdue": true,
    "item_count": 1,
    "payment_status": "unpaid",
    "period_end_exclusive": "2025-02-21",
    "period_start": "2025-01-21",
    "remaining_payment": "3800",
    "statement_total": "3800",
    "status": "closed",
    "version": 3
  }
}
```

### 10.6 Statement item example

Independent illustrative fixture; discover actual reference IDs. Response (200):

```json
{
  "data": [
    {
      "billed_amount": "1000",
      "description": "Product",
      "id": 901,
      "installment_count": 12,
      "installment_id": 600,
      "installment_number": 1,
      "installment_plan_id": 51,
      "purchase_amount": "12000",
      "purchase_transaction_id": 101,
      "scheduled_billing_date": "2025-02-20",
      "statement_id": 82
    }
  ],
  "pagination": {
    "has_more": false,
    "limit": 1,
    "offset": 0
  },
  "statement_id": 82,
  "statement_version": 3
}
```

### 10.7 Combined payment example

Independent illustrative fixture; discover actual reference IDs. Request:

```json
{
  "amount": "2000",
  "source_account_id": 8,
  "transfer_date": "2025-02-10T12:00:00-06:00"
}
```

Response (201):

```json
{
  "data": {
    "allocated_payments": "2000",
    "allocation": {
      "amount": "2000",
      "created_at": "2026-11-15T12:00:00+00:00",
      "id": 601,
      "statement_id": 82,
      "transfer_id": 91
    },
    "credit_impact": {
      "available_credit": "16200",
      "credit_limit": "20000",
      "current_balance": "-3800",
      "projected_available_credit": "18200",
      "projected_balance": "-1800",
      "projected_over_limit_amount": "0"
    },
    "payment_status": "partially_paid",
    "remaining_payment": "1800",
    "statement_total": "3800"
  }
}
```

### 10.8 Summary and forecast requirements

Summary response should include nullable `credit_limit`, `available_credit`, `over_limit_amount`, nullable `is_over_limit` (null when no limit is configured), plus account/currency identity, `calculated_at`, signed ledger balance, outstanding debt, card credit balance, earliest unpaid closed statement reference, all overdue obligations or a link/count, open statement estimate with closing/due dates, and unallocated payment total/count.

Use null for “no next closed statement”; zero means an existing amount is zero. A missing feature or unavailable estimate must not be represented as zero. If there is no finalized bill, label the draft amount as estimated. Backend can return a close-pending indicator when a period ended but has not been finalized.

Forecast groups by **due month**, not purchase month or billing month; each group carries its exact due dates and statement-period references. It represents scheduled installment commitments only unless the API explicitly includes known regular purchases in a separate field. Future unknown purchases are never predicted. Include past purchases' remaining scheduled installments and avoid netting unallocated prepayments without an allocation rule.

### 10.9 Credit-impact and warning contract

`POST /v1/accounts/{accountId}/credit-impact-preview` accepts `currency_id`, positive expense `amount`, and optionally `transaction_id` for an otherwise permitted edit. On edit, compute the projected balance by replacing the old expense effect, not subtracting the entire new amount a second time. Initial scope limits this preview to the same account/currency; restrictions on moving planned/billed purchases remain unchanged. The installment preview should return the same credit-impact object so the financing UI need not make two preview calls. Preview reads perform no writes and need no idempotency key.

Example successful preview for a $20,000 limit, current balance -$19,500, and a new $1,000 expense:

```json
{
  "data": {
    "account_id": 7,
    "credit_impact": {
      "available_credit": "500",
      "credit_limit": "20000",
      "current_balance": "-19500",
      "projected_available_credit": "0",
      "projected_balance": "-20500",
      "projected_over_limit_amount": "500"
    },
    "currency_code": "MXN",
    "currency_id": 2,
    "warnings": [
      {
        "blocking": false,
        "code": "credit_limit_exceeded"
      }
    ]
  }
}
```

Use the normal `data` envelope around full responses. Transaction create/permitted expense-edit responses include nullable `credit_impact` and a `warnings` array alongside existing transaction fields. Non-card responses use null/empty values. The preview and save-result shapes should match; save-result impact describes this operation's resulting balance. For an absent limit, keep balance context but return null limit/available/excess values and an empty warnings array. Final OpenAPI must freeze these additive fields and legacy receipt defaults.

`credit_limit_exceeded` is a warning in a successful response, **not** a 400/409 error. No acknowledgement field is required to record a purchase. The frontend confirmation is a user experience requirement, not strict enforcement. The backend calculates projected/save-result impact under a consistent read/account lock; two concurrent purchases can both succeed and exceed the limit, with final debt accurately represented. Fresh summary reads determine the current state after other writes.

### 10.10 Error handling

Use the current error envelope and final OpenAPI codes:

| HTTP | Candidate code | Frontend response |
| --- | --- | --- |
| 400 | `validation_error` | Display field feedback, keep entered data |
| 401 / 403 | Existing auth/profile errors | Existing sign-in/profile handling |
| 404 | `not_found` | Resource unavailable; do not reveal foreign ownership |
| 409 | `idempotency_conflict` | Do not blindly retry changed content with old key |
| 409 | `settings_version_conflict`, `statement_version_conflict` | Refetch, re-preview, ask user to review changed result |
| 409 | `statement_not_ready`, `closed_period` | Explain bill is frozen; do not silently change transaction date |
| 409 | `installment_purchase_immutable`, `billed_purchase_immutable` | Disable/reject unsupported edit/delete |
| 409 | `payment_allocation_conflict` | Refetch remaining statement and transfer amounts |
| 409 | `payment_allocation_conflict` on allocated transfer mutation | Explain correction flow is required |
| 409 | Card lifecycle/settings conflict | Show blocking reasons and available recovery action |
| 500 | `internal_error` | Retain intent/key and offer retry; show request ID for support |

After a timeout, do not assume failure and submit a new key. Retry the same operation/key or retrieve its result. A rejected combined payment creates neither transfer nor allocation.

### 10.11 Final reporting, capabilities and release limits

Summary returns signed_balance, total_debt, card_credit, nullable credit_limit/available_credit/over_limit_amount/is_over_limit, unpaid/overdue totals and counts, next_payment (earliest unpaid closed bill, including overdue), separate open_statement estimate, regular/installment draft breakdown, unbilled principal, unallocated amount/count and closing_pending. No actual unpaid bill means null; draft remaining/payment status are null. All totals come from backend aggregates independent of list pages.

Forecast accepts optional card currency, strict from_month=YYYY-MM and months=1..24 (default 12/current local month). It includes zero months and exact period/closing/due dates, groups only unbilled principal by due month, preserves two periods that share a due month, excludes already billed portions even when unpaid, and does not net prepayments or predict purchases. has_more indicates later unbilled commitments.

Capabilities return allowed/blocked_reason for card and statement actions. Purchase edit/delete restrictions also have explicit immutable-source errors. Calendar fields are fixed initially; limit-only changes remain allowed. Explicit first-date overrides that collapse successive monthly portions into one billing period are invalid; choose the desired closing date. Manual close after the whole local day creates only the immediate next period; GET never advances periods. Lists default to 50/max 100, offset 0. Payment/allocation writes return 201 with original operation snapshots on retry, then clients refetch live state. One immutable allocation is permitted per bill/transfer pair.

The initial release supports one currency, zero-debt onboarding and interest-free monthly plans. Income/adjustments/outgoing card transfers, future purchase instants and closed/untracked purchase backdates are rejected. Refunds/reversals, opening debt imports, early-payoff rescheduling, interest/minimum payments, automatic closing/allocation and calendar changes remain deferred. UI warning cancellation/Record anyway, loading/error states, refresh behavior and deployed Auth0 integration are frontend/release checks, not demonstrated by backend tests.

## 11. Frontend planning guide

### 11.1 Screen and component inventory

| Surface | Required additions |
| --- | --- |
| Account create | Discover card type; show optional credit limit and billing settings; zero-opening limitation; timezone/date help |
| Account list/card tile | Distinguish debt from cash; show next actual payment and date, or estimated upcoming payment |
| Card detail | Configured limit, available credit, over-limit state, debt, credit balance, closed obligations, estimate, unallocated payments, schedule links |
| Purchase form | Nonblocking over-limit warning with Go back / Record anyway; installments toggle for card expenses only; count, first billing date, preview and total expense |
| Transaction history/detail | Full purchase amount; optional “12 installments” badge; plan link; restricted actions |
| Plan detail | Original amount, each scheduled portion, billed statement links; distinguish fully billed from paid |
| Statement list | Period, due date, draft/closed, unpaid/partial/paid, overdue flag |
| Statement detail | Regular purchases + installments; payment history; remaining amount; payment action |
| Payment form | Source account, amount/date, partial payment support, destination locked to statement |
| Allocate existing payment | Discover eligible incoming transfers and available amounts; select closed statement |
| Future commitments | Due-month groups with installment labels and exact due dates |
| Dashboard | Keep existing expense charts; add card obligations separately |

### 11.2 Purchase form behavior

Only show financing controls when the selected account is a configured card and transaction type is expense. Switching to another account/type clears incompatible draft inputs after preserving or warning about user work. Show “Full purchase: $12,000” next to the schedule so users do not think the expense is only $1,000.

Debounce preview requests; ignore stale responses when newer inputs have been entered. Disable create until the latest preview matches submitted inputs/settings version. The server still validates on submit. Keep an idempotency key stable during retries; changing the purchase intent after a definitive rejection can use a new key.

For regular and installment expenses, request credit impact before save when a limit is configured. Present the agreed warning and actions from section 3. Preview failure means the result is unavailable, not zero available credit; offer retry and preserve the draft. After “Record anyway,” use the ordinary create flow and its stable idempotency key. Other validation errors still apply. Refresh an outdated preview when inputs or limit change; do not reuse acknowledgement for a changed draft.

Never duplicate the server's schedule rounding or billing calendar as an authoritative browser calculation. The UI may format a server preview but must submit only approved input fields.

### 11.3 Payment labels and states

- “Outstanding debt” includes future financed principal.
- “Due December 10 — $1,800 remaining” refers to a closed statement.
- “Estimated next statement — $3,800” refers to the open period.
- “Installment 1 of 12 — $1,000” describes a billed portion, not a new purchase.
- “Unallocated payment” means money already moved but not assigned to a bill.
- “Fully billed” means all scheduled portions have entered closed bills. It does not mean paid off.

Show loading, empty, error, stale/conflict, and unavailable states separately. Empty history does not mean a zero balance if summary loading failed. Disable repeated submission while a request is active and recover safely after timeout. Preserve unsent form values on recoverable errors.

### 11.4 Cache invalidation and refresh

| Mutation | Refetch/invalidate |
| --- | --- |
| Card create/settings update | Account/reference-dependent view, settings, schedule/credit preview, summary; clear prior warning acknowledgement if draft credit inputs change |
| Purchase create/edit/delete | Transaction history/detail, account balances, spending dashboard, plan list, draft/summary, forecast |
| Statement close | Statement list/detail/items, summary, plan billing status, forecast |
| Payment create | Source/card balances, transfer/history, allocations, statement detail, summary, unallocated payments |
| Existing payment allocation | Statement/payment views, summary, unallocated payments; ledger amounts do not change |

Do not optimistically mark a bill paid before the backend accepts allocation. Refetch after idempotent replay because the original snapshot may be older than current state. Existing dashboard period filters should not accidentally filter lifetime debt or change the next actual payment.

### 11.5 Accessibility, formatting, and navigation

Use localized currency formatting while retaining exact decimal strings at API boundaries. Display currency code when ambiguity is possible. Treat date-only fields as dates in the card's billing timezone; show the timezone in settings and relevant date help. Use text alongside overdue/status colors. Validation errors must be associated with fields; preview updates and payment results should be accessible to assistive technology. Provide navigation from statement item to purchase/plan and from payment to the existing transfer detail.

## 12. Backend responsibilities and compatibility

This work touches all three crates, not only migrations:

| Layer | Expected responsibility |
| --- | --- |
| `spendsense-app` | Card settings, schedule math, statement eligibility, lifecycle rules, payment allocation use cases and storage ports |
| `spendsense-postgres` | New tables/constraints, atomic creates/closing/allocation, queries, locks, projections, history preservation |
| `spendsense-http` | DTOs, routes, validation/errors, authentication wiring, idempotency, OpenAPI schemas/examples |
| Existing account/transaction/transfer code | New restrictions and integration with the proposed aggregates |
| Tests and documentation | Calendar/rounding/race tests, response contracts, updated current-behavior knowledge after implementation |

Backend is authoritative for ownership, eligibility, schedule amounts, statement membership, payment availability, and capabilities. Frontend does not calculate business balances from paginated item lists.

### Compatibility and deployment

- Use new forward-only migrations; do not edit old migrations or reset existing data.
- Existing savings/transactional accounts and their request bodies retain behavior.
- Preserve ledger sign conventions and dashboard expense totals. Card payments remain excluded from expenses.
- New card capability must be gated until the backend can enforce plan/billing invariants. The exact rollout flag mechanism is not currently specified.
- Old frontend versions must not offer unrestricted type conversion or financial edits for new card purchases. Coordinate rollout or restrict server-side and handle conflicts.
- Reference-data IDs vary by database; adding the new category requires updating hardcoded category allowlists and documenting its machine code.
- Retain legacy idempotency receipts. Response decoding and replay must tolerate snapshots created before optional installment fields existed.
- Backfill no plans or statements for existing transactions by guessing. Existing-card conversion/opening debt requires an explicit reconciliation workflow.
- Record statement/plan/payment identifiers in operational logs without sensitive notes or tokens. Make generation retries observable and idempotent.
- Application/database code must preserve existing lock ordering and protect concurrent purchase edits, closing, and allocation. Database constraints and API checks should agree.

Backend migrations, financial behavior, races and serialized examples are verified by the 126-test suite and checked fixtures. Live frontend, bank and deployment behavior remains unverified.

## 13. Acceptance scenarios

These are joint acceptance scenarios. The [backend evidence table](../../.agents/plans/credit-card-installments.md#final-acceptance-evidence--2026-11-15) maps all 45 to current tests/code and identifies the frontend/manual checks that remain external.

| ID | Scenario | Expected outcome |
| --- | --- | --- |
| AC-01 | Create $12,000 / 12 purchase | One $12,000 expense, one plan, twelve $1,000 installments |
| AC-02 | View purchase-month spending | Full $12,000 counted once; no monthly duplicate expense |
| AC-03 | Regular purchases + current/older installments | Next bill sums all eligible items; full financed price not directly billed |
| AC-04 | $100 / 3 | Proposed schedule $33.34 + $33.33 + $33.33, exact total |
| AC-05 | Amount too small for count | Validation error; no zero installments or partial records |
| AC-06 | January 31 anchor | February clamps; March returns to 31; leap year covered |
| AC-07 | Closing-day boundary in card timezone | Before end-exclusive midnight included; at boundary goes to next period |
| AC-08 | Browser timezone differs | Bill contents/due status unchanged |
| AC-09 | First installment delayed to next open period | Debt and full expense now; no installment in earlier bill |
| AC-10 | Purchase/payment response lost, retry same key | One creation; original result replay; refresh current views |
| AC-11 | Same key, different count/date/amount | Conflict; no second plan or money movement |
| AC-12 | Partial $2,000 payment on $3,800 bill | Bank/card balances change once; remaining payment $1,800 |
| AC-13 | Allocate existing transfer | Statement remainder changes; ledger balance does not |
| AC-14 | Two simultaneous allocations | No over-allocation of transfer or statement |
| AC-15 | Payment exceeds combined-flow remainder | Rejected without transfer; ordinary excess transfer remains separately allocatable |
| AC-16 | Prepayment before closing | Debt decreases; unallocated payment visible; no phantom paid installment |
| AC-17 | Current statement paid, later installments remain | Current remaining payment zero; future commitments retained |
| AC-18 | Close same period twice | One closed bill, no duplicate items |
| AC-19 | Purchase mutation races with closing | Consistent membership or explicit conflict; never omitted/double billed |
| AC-20 | Change settings after preview | Stale version rejected; schedule re-reviewed |
| AC-21 | Edit/delete billed or planned purchase | Financial mutation blocked with actionable reason |
| AC-22 | Delete/edit allocated transfer | Blocked; no dangling allocation |
| AC-23 | Late purchase into closed period | Explicit conflict; never silently excluded |
| AC-24 | Closing day 31, February, due offset | Explicit dates correct with agreed clamping/calendar policy |
| AC-25 | Due date passed with remaining payment | Overdue flag true after local due date ends |
| AC-26 | Older bill unpaid plus new draft | Both visible; oldest obligation not replaced by estimate |
| AC-27 | Foreign account/plan/statement/transfer | Same missing-resource semantics; no ownership leakage |
| AC-28 | Inactive/closed card | History readable; writes follow lifecycle/capabilities; obligations preserved |
| AC-29 | Card closure with net zero but future schedule | Blocked despite zero ledger balance |
| AC-30 | Existing non-card and legacy receipt replay | Existing behavior preserved; optional new fields compatible |
| AC-31 | List pagination or summary load failure | Totals remain backend-derived; UI does not infer zero from missing pages/data |
| AC-32 | Refund/early payoff attempted | Unsupported action clearly blocked, not converted to income/deletion |
| AC-33 | $20,000 limit, $12,000 / 12 purchase from zero | $8,000 available; full $12,000 consumes credit immediately |
| AC-34 | New purchase leaves debt $500 over limit | Warning shows projected total excess $500; Record anyway succeeds once |
| AC-35 | Choose Go back at warning | No purchase, plan, ledger entry, or receipt created; form draft retained |
| AC-36 | Expense exactly reaches limit | Zero available credit; no exceeded-limit warning |
| AC-37 | No configured limit | Null availability/excess, no warning; normal purchase flow |
| AC-38 | Card already over limit, new expense | Warning shows total projected excess, not only the new expense |
| AC-39 | Limit lowered below debt | Settings update allowed; existing debt unchanged; over-limit summary refreshed |
| AC-40 | Two purchases race after previews | Both may save; accurate ledger and refreshed warning/summary; no strict rejection |
| AC-41 | Incoming payment vs statement allocation | Payment releases credit immediately; allocation alone does not release it again |
| AC-42 | Positive card balance | Available credit includes the positive balance under the documented formula |
| AC-43 | Warning acknowledgement followed by changed draft/limit | Refresh preview and warning; old acknowledgement not reused |
| AC-44 | Permitted expense edit | Preview replaces prior expense effect; no double subtraction |
| AC-45 | Save warning differs from preview or response retry | Show committed result; stable key prevents duplicate expense; fresh summary after replay |

## 14. Delivery sequence

This is a coordination sequence, not authorization to implement or a code-level staged plan.

1. **Contract review:** decide full statements vs forecast-only; settle release limitations and calendar/payment rules. Freeze route/schema examples in OpenAPI and agree mock fixtures.
2. **Card foundation:** add reference classification, settings including optional credit limit, available-credit projections, account integration, and lifecycle guards. Frontend builds card setup/detail behind the agreed rollout gate.
3. **Purchase financing:** atomic purchase/plan/schedule, preview, immutable financial fields, history summaries, and plan views. Verify full expense recognition, full-amount credit impact, and the nonblocking warning/Record anyway flow.
4. **Bills and forecast:** statement eligibility, draft/close operations, history/items, next-payment summary, due-month commitments. Frontend builds the combined breakdown.
5. **Payments:** combined transfer/allocation, discovery of existing payments, partial payment states, concurrency guards, and overdue presentation.
6. **Joint validation and rollout:** execute agreed acceptance scenarios, refresh current-behavior documentation, assess correction/onboarding gaps, then release to the agreed audience.

Frontend can begin layouts, user flows, formatting, loading/error states, and mocks using the agreed behavior. Final network integration depends on reviewed DTOs, limits, capabilities, and error codes. UI must not expose partially delivered behavior that can create debt without a reliable billing view.

## 15. Accepted initial decisions and deferred scope

The warning-only policy, full statements/payments, initial financing/currency/onboarding limits, local calendar rules and manual allocation were accepted. The implemented technical bounds and deferred correction/import/rollout scope are recorded below.

| Decision | Recommendation in this proposal | Why it matters |
| --- | --- | --- |
| Credit-limit policy — resolved | Informational tracking + warning with Record anyway; no strict rejection | Preserve accurate records of real purchases |
| Full statements or forecast only? | Full statements + items | Determines history, payment allocation, and scope |
| Card machine category | `credit`, type `Credit Card` | Reference data and UI branching |
| Supported initial financing | Monthly interest-free only | Schedule/payment complexity |
| Statement currencies | One active currency per card initially | Account setup, totals, FX scope |
| Due-date rule | Calendar-day offset after close | May not fit all target banks |
| Closing-date boundary | Entire closing day in card timezone | Purchase membership |
| First installment default/override | Current eligible period, explicit override to later open period | Accurate next payment |
| Rounding remainder | Earliest installments receive extra minor units | Exact previews and persisted schedules |
| Count and calendar limits | 2–120 portions; due offset 1–90 days; forecast 1–24 months; list max 100 | Validation, pagination, forecast bounds |
| Statement closing trigger | Explicit backend operation; optional scheduler later | Operational completeness and UI close action |
| Billing-calendar changes | Block if open period/unbilled schedule exists initially; limit-only edits remain allowed | Needs effective-date UX for broader use |
| Payment allocation | Manual to closed bills; expose unallocated transfers | Prepayments and partial payment UX |
| Overpayments | Ordinary transfer, excess unallocated | Avoid ambiguous automatic future settlement |
| Existing debt/plan onboarding | Zero-balance cards only initially | Avoid invented upcoming obligations |
| Refunds, late corrections, reversals | Dedicated follow-up design before enabling | Material limitation for general release |
| Category edits on billed/planned purchases | Blocked with other financial fields | Historical analytics vs bill snapshots |
| Account create safe retries | Required stable card-create key; original snapshot replay | Prevent duplicate configured cards |
| Rollout audience and gating | Controlled release until correction gaps are resolved | Determines practical release readiness |

## 16. Repository references

These links support the implemented backend. Additional authoritative card code is [core](../../crates/spendsense-app/src/credit_card.rs), [adapter](../../crates/spendsense-postgres/src/credit_card.rs), [HTTP](../../crates/spendsense-http/src/credit_card.rs) and [reporting tests](../../crates/spendsense-postgres/tests/credit_card_reporting.rs):

- [Account application model and category validation](../../crates/spendsense-app/src/account.rs).
- [Account persistence, type selection, and balance projection](../../crates/spendsense-postgres/src/account.rs).
- [Account HTTP DTOs and routes](../../crates/spendsense-http/src/account.rs).
- [Reference-data seeds](../../crates/spendsense-postgres/migrations/20260930000000_reference_data.sql).
- [Account-currency foundation](../../crates/spendsense-postgres/migrations/20261112000000_account_currency.sql).
- [Transaction application types and validation](../../crates/spendsense-app/src/transaction.rs).
- [Transaction HTTP contracts and idempotency handling](../../crates/spendsense-http/src/transaction.rs).
- [Transaction persistence and receipts](../../crates/spendsense-postgres/src/transaction.rs).
- [Transaction migration](../../crates/spendsense-postgres/migrations/20261112000002_transactions.sql).
- [Transfer application model](../../crates/spendsense-app/src/transfer.rs).
- [Transfer HTTP contracts](../../crates/spendsense-http/src/transfer.rs).
- [Transfer persistence](../../crates/spendsense-postgres/src/transfer.rs).
- [Transfer integrity migration](../../crates/spendsense-postgres/migrations/20261113000000_transfers.sql).
- [Dashboard HTTP response and grouping](../../crates/spendsense-http/src/dashboard.rs).
- [Dashboard balance/spending SQL](../../crates/spendsense-postgres/src/dashboard.rs).
- [Shared response/error envelopes](../../crates/spendsense-http/src/error.rs).
- [Existing transaction database tests](../../crates/spendsense-postgres/tests/transactions.rs).
- [Existing transfer/reporting database tests](../../crates/spendsense-postgres/tests/transfers_reporting.rs).
