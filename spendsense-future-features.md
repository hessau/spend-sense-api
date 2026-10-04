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
| F-09 | Credit accounts and statements | Candidate | — | — |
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

### 2.3 Credit accounts and statements

Credit account behavior must be defined before the account type is offered. The user-facing balance should represent the amount owed, but charges, fees, interest, payments, credits, and refunds need an explicit transaction-direction mapping. A payment must link the source asset account to the credit account without inflating income or expenses.

**Credit configuration:** annual interest rate, statement cut day, and payment due day.

**Statement fields:** statement date, payment due date, currency, total balance, minimum payment, previous balance, payments received, new charges, interest charged, fees charged, and status.

**Proposed statuses:** `pending`, `paid_minimum`, `paid_full`, and `overdue`.

**Backend work:** create, retrieve, update, and soft-delete statements; validate the credit account and enabled currency; enforce status transitions and unique statement periods; define how payments, fees, and interest relate to transactions.

**Frontend work:** show statement history, details, status, minimum payment, and due date; support manual entry if chosen; distinguish statement values from the live account balance.

**Open questions:** Are statements entered manually or calculated? How do partial payments change status? Can one account have separate statements per currency? How are late fees and interest recorded? What does statement reconciliation require?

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
