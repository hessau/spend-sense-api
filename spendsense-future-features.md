# SpendSense Future Features

**Status:** Backlog  
**Scope:** Work after the first usable release  

The [SpendSense MVP Product Requirements Document](spendsense-product-requirements.md) and its [ERD](entity-relationship-diagram.mmd) define the initial release. This document keeps deferred ideas visible without making them MVP acceptance criteria. Items here are candidates, not delivery commitments. Each needs a product decision, acceptance criteria, and any necessary ERD extension before implementation.

## Feature tracker

`Candidate` means the feature is recorded but has no committed release. Change a row to `Defined`, `Planned`, `In progress`, or `Done` as the work advances, and add an owner and release when it becomes planned.

| ID | Feature | Status | Owner | Release |
| --- | --- | --- | --- | --- |
| F-01 | Advanced transaction search | Candidate | — | — |
| F-02 | Monthly reports | Candidate | — | — |
| F-03 | CSV import and export | Candidate | — | — |
| F-04 | Transaction duplication | Candidate | — | — |
| F-05 | Consolidated currency reporting | Candidate | — | — |
| F-06 | Split transactions | Candidate | — | — |
| F-07 | Savings account details | Candidate | — | — |
| F-08 | Investment accounts | Candidate | — | — |
| F-09 | Credit accounts and statements | Backend implemented; frontend integration pending | 2026-11-15 | Full statements, payments and due-month forecast |
| F-10 | Loan accounts | Candidate | — | — |
| F-11 | Recurring transactions | Candidate | — | — |
| F-12 | Bank and credit-card integrations | Candidate | — | — |
| F-13 | Automatic exchange rates | Candidate | — | — |
| F-14 | Receipt attachments | Candidate | — | — |
| F-15 | Budgets and alerts | Candidate | — | — |
| F-16 | Automatic interest | Candidate | — | — |
| F-17 | Tax reporting | Candidate | — | — |
| F-18 | Shared household access | Candidate | — | — |
| F-19 | Additional identity providers or hosted login | Candidate | — | — |
| F-20 | Account institutions | Candidate | — | — |
| F-21 | People management (former BE-05 and FE-05) | Candidate | — | — |

## 1. Near-term improvements

| Feature | Intended value | Decisions before implementation |
| --- | --- | --- |
| Advanced transaction search | Find transactions by description or notes, minimum and maximum amount, and more filter combinations. | Define search matching, indexing, and pagination behavior. |
| Monthly income and expense reports | Show trends across months and categories beyond the MVP dashboard. | Define period boundaries, treatment of refunds and adjustments, and report navigation. |
| CSV import and export | Move existing financial history into and out of SpendSense. | Define file format, duplicate detection, validation, import rollback, and export scope. |
| Transaction duplication | Speed up repetitive manual entry. | Define which fields copy and how dates and transfers are handled. |
| Consolidated reporting | Show converted assets, debts, or net worth across currencies. | Define reporting currency, exchange-rate source and effective date, rounding, and how original and converted values appear. |
| Split transactions | Allocate one payment across multiple categories. | Define the split data model and reconciliation of split amounts with the parent amount. |

## 2. Specialized accounts

### 2.1 Savings account details

- Monthly withdrawal limit.
- Expected annual interest rate.
- Rules for what counts as a withdrawal and whether the limit is informational or enforced.
- Automatic interest calculation remains a separate future feature.

### 2.2 Investment accounts

- Maturity date and expected annual rate.
- Define how deposits, withdrawals, gains, losses, and valuation adjustments affect balances.
- Decide whether performance is based on entered values or market prices. Automatic market-price tracking is deferred.

### 2.3 Credit accounts, installments, and statements

Detailed product/frontend/backend requirements and the proposed ERD are maintained in [Credit cards, installments, and monthly payments](docs/proposals/credit-card-installments.md). That document supersedes the earlier candidate statement fields/statuses here. The backend implementation and checked wire examples are now available; frontend/deployed integration remains pending. See README for final routes and release limitations.

**Agreed behavior:** record the full purchase as an expense immediately. Installment schedules determine monthly billed portions. Show the upcoming payment as regular purchases plus installments from current and older purchases. Record card payments as transfers without creating another expense.

**Agreed credit-limit policy (2026-11-13):** track the configured limit and available credit. A financed purchase consumes credit for its full price immediately; actual incoming payments release credit. When a purchase would exceed the limit, show “This purchase would put your card $500.00 MXN over its configured credit limit. Record it anyway?” with **Go back** and **Record anyway** actions. Use the actual projected excess/currency. Exceeding the limit alone must not prevent recording the purchase, and cancelling the warning must persist nothing. No configured limit means no limit warning; an exact-limit purchase does not exceed the limit.

**Backend scope:** optional exact decimal credit limit, authoritative credit-impact preview and nonblocking success warnings, schedule generation, immutable statement/item persistence, payment allocations, consistency/concurrency guards, and card-specific lifecycle rules. Strict limit enforcement is excluded. Lowering the limit below recorded debt is allowed and updates the over-limit state without changing debt.

**Frontend scope:** optional limit setting; debt/available-credit/over-limit display; regular and installment purchase previews and warning confirmation; statement breakdowns and payment history; partial payments; future monthly commitments. Warning confirmation applies to the reviewed draft, not later changed purchase inputs. Credit-impact and schedule calculations come from the backend.

**Accepted initial scope:** full statements/payment tracking; one currency; zero-debt onboarding; 2–120 monthly interest-free portions; whole local closing day; due offset 1–90 calendar days; manual closed-bill allocations with visible prepayments/excess. Calendar edits are deferred while limit edits remain available. Refunds/reversals, imports, early-payoff rescheduling, minimum payments, interest, bank reconciliation and shared multi-currency limits remain deferred. Frontend warning/modal, refresh and deployed integration checks remain pending.

### 2.4 Loan accounts

- Define `LoanAccountDetail` before exposing the `loan` account category.
- Separate principal, interest, fees, and payments.
- Define amortization schedules and the effect of early or partial repayment.

## 3. Automation and integrations

| Feature | Scope to define |
| --- | --- |
| Recurring transactions | Scheduling, review, edits, and duplicate prevention. |
| Bank and credit-card integrations | Provider choice, consent, synchronization, deduplication, and reconciliation. |
| Automatic foreign-exchange rates | Rate provider, effective date, source, caching, and historical corrections. |
| Receipt attachments | Storage, access control, size limits, retention, and deletion. |
| Budgets and spending alerts | Periods, category rules, thresholds, and notifications. |
| Automatic interest calculations | Rules by account type, posting frequency, and audit trail. |
| Tax reporting | Jurisdiction-specific requirements and export format. |

## 4. Collaboration and identity

- Shared household access between authenticated users is deferred. Decide whether it is a future product goal before changing the single-user ownership model.
- Social login providers are optional. Any new identity must be linked through proof of account control; matching email alone is insufficient.
- A SpendSense-hosted credential form may be reconsidered after the Auth0 Universal Login MVP.
- Institution information, such as a bank or brokerage attached to an account, needs a use case and ownership rules before being added.

## 5. People management

The MVP creates one linked self `Person` when the user completes their profile and assigns every account to it. A later release may let the authenticated user create and manage additional people whose finances they track. This is the former BE-05 and FE-05 scope; those IDs are reserved for traceability and are not MVP deliverables.

**Backend candidate:** Add authenticated create, list, retrieve, update, deactivate, and reactivate operations for people. Associate new people with the authenticated user on the server. Require `first_name` and `last_name`, with no Person `name` or `alias` field. Enforce ownership on people and their accounts, prevent new accounts from using an inactive person, and preserve accounts and transactions when a person is deactivated. Candidate endpoints are `GET /people`, `POST /people`, `GET /people/{personId}`, `PATCH /people/{personId}`, `POST /people/{personId}/deactivate`, and `POST /people/{personId}/reactivate`.

**Frontend candidate:** Add a People list and add/edit forms showing names, account counts, balances by currency, and status. Provide deactivate and reactivate flows, link each person to their accounts, and let users select an active person when creating an account. Add person filters to account lists, transaction lists, and the dashboard only when multiple people can exist.

**Decisions before implementation:** Define whether the self `Person` can be edited or deactivated, whether existing accounts can move between people, how inactive people appear in historical reports, and how profile names stay consistent with the self `Person`. Duplicate names should remain valid.

## 6. Decisions to revisit

1. Which later features solve a validated user need, and in what order?
2. Will historical exchange rates be entered manually or obtained from a provider?
3. Should split transactions be available, and how should they affect category reporting?
4. How should credit-card payments, refunds, and reimbursements appear in transaction history and reports?
5. If household collaboration is planned, which users may view or edit each person's accounts?
6. Which specialized account categories require new tables and which can reuse the MVP account model?

## 7. Tracking rule

When a feature is prioritized, give it a user problem, scope, financial rules, backend and frontend contract, acceptance criteria, owner, and delivery phase. Move it into the active PRD only when it becomes part of a committed release. Keep the MVP document focused on the first release.
