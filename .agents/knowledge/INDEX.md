# Knowledge index

Use this file to find verified findings about the current codebase. The [structure guide](README.md) explains where new pages belong and how endpoint files are named.

As discovery questions are answered, list each new page below under its area with a short description and a direct link. If an area becomes too large to scan, add an `INDEX.md` in that area's folder and link to it here. Every topic page must be reachable from this index.

## API

- [GET /v1/budget-settings](api/endpoints/get__v1__budget-settings.md) — Budget time zone, or that setup is required.
- [POST /v1/budget-settings](api/endpoints/post__v1__budget-settings.md) — Setup, which also starts the current month.
- [POST /v1/budgets](api/endpoints/post__v1__budgets.md) — Start the current month with last month's roles and what repeats.
- [GET /v1/budgets/{month}](api/endpoints/get__v1__budgets__param-month.md) — The current month's figures, roles, card payments and items.
- [POST /v1/budget-purchase-preview](api/endpoints/post__v1__budget-purchase-preview.md) — What a purchase would do to each month.
- [GET /v1/budgets](api/endpoints/get__v1__budgets.md) — The earlier months that were started.
- [GET /v1/budgets/{month}/results](api/endpoints/get__v1__budgets__param-month__results.md) — How an earlier month turned out.
- [GET /v1/budget-outlook](api/endpoints/get__v1__budget-outlook.md) — The next six months.
- [PATCH /v1/budgets/{month}/accounts/{accountId}](api/endpoints/patch__v1__budgets__param-month__accounts__param-accountid.md) — Change an account's role for the month.
- [POST /v1/budgets/{month}/items](api/endpoints/post__v1__budgets__param-month__items.md) — Plan income or an expense.
- [PATCH /v1/budget-items/{itemId}](api/endpoints/patch__v1__budget-items__param-itemid.md) — Change, include or exclude a planned item.
- [DELETE /v1/budget-items/{itemId}](api/endpoints/delete__v1__budget-items__param-itemid.md) — Remove a planned item.
- [POST /v1/budgets/{month}/carry-overs](api/endpoints/post__v1__budgets__param-month__carry-overs.md) — Move unfinished items to the current month.
- [GET /v1/budget-templates](api/endpoints/get__v1__budget-templates.md) — What repeats.
- [POST /v1/budget-templates](api/endpoints/post__v1__budget-templates.md) — Add something that repeats.
- [PATCH /v1/budget-templates/{templateId}](api/endpoints/patch__v1__budget-templates__param-templateid.md) — Change it for the months to come.
- [DELETE /v1/budget-templates/{templateId}](api/endpoints/delete__v1__budget-templates__param-templateid.md) — Stop it.
- [POST /v1/budget-items/{itemId}/links](api/endpoints/post__v1__budget-items__param-itemid__links.md) — Link a transaction to a planned item.
- [GET /v1/budget-items/{itemId}/linkable-transactions](api/endpoints/get__v1__budget-items__param-itemid__linkable-transactions.md) — Transactions that fit an item.
- [DELETE /v1/budget-links/{linkId}](api/endpoints/delete__v1__budget-links__param-linkid.md) — Remove a link.
- [GET /v1/transactions/{transactionId}/budget-links](api/endpoints/get__v1__transactions__param-transactionid__budget-links.md) — A transaction's links.

- [GET /v1/timezones](api/endpoints/get__v1__timezones.md) — Shared Mexico/US billing catalog, exact new-card validation and historical replay compatibility.

- [POST payment preview](api/endpoints/post__v1__statements__param-statementid__payment-preview.md) — Read-only exact balance/allocation review without reservations or financial writes.

- [Shared card API contracts](api/credit-card-contracts.md) — Exact money, nulls, dates, capabilities, retry and fixture conventions.
- [GET card summary](api/endpoints/get__v1__accounts__param-accountid__credit-card-summary.md) — Actual obligations, separate estimates, credit and unallocated funds.
- [GET installment forecast](api/endpoints/get__v1__accounts__param-accountid__installment-forecast.md) — Bounded due-month commitments and exact billing references.

- [POST /v1/statements/{statementId}/payments](api/endpoints/post__v1__statements__param-statementid__payments.md) — Verified payment/allocation contract.
- [POST /v1/statements/{statementId}/payment-allocations](api/endpoints/post__v1__statements__param-statementid__payment-allocations.md) — Verified payment/allocation contract.
- [GET /v1/statements/{statementId}/payments](api/endpoints/get__v1__statements__param-statementid__payments.md) — Verified payment/allocation contract.
- [GET /v1/accounts/{accountId}/unallocated-card-payments](api/endpoints/get__v1__accounts__param-accountid__unallocated-card-payments.md) — Verified payment/allocation contract.

- [GET /v1/accounts/{accountId}/statements](api/endpoints/get__v1__accounts__param-accountid__statements.md) — Verified statement reads/closing contract.
- [GET /v1/statements/{statementId}](api/endpoints/get__v1__statements__param-statementid.md) — Verified statement reads/closing contract.
- [GET /v1/statements/{statementId}/items](api/endpoints/get__v1__statements__param-statementid__items.md) — Verified statement reads/closing contract.
- [POST /v1/statements/{statementId}/close](api/endpoints/post__v1__statements__param-statementid__close.md) — Verified statement reads/closing contract.

- [POST billing schedule preview](api/endpoints/post__v1__billing-schedule-preview.md) — Closing and due dates before a card exists.
- [POST installment preview](api/endpoints/post__v1__accounts__param-accountid__installment-preview.md) — Exact read-only schedule, due dates and credit impact.
- [GET installment plan](api/endpoints/get__v1__installment-plans__param-planid.md) — Owned full-price purchase and saved principal schedule.
- [GET card installment plans](api/endpoints/get__v1__accounts__param-accountid__installment-plans.md) — Bounded owner-scoped billing-status list.

- [GET card settings](api/endpoints/get__v1__accounts__param-accountid__credit-card-settings.md) — Owned settings/history read.
- [PATCH card settings](api/endpoints/patch__v1__accounts__param-accountid__credit-card-settings.md) — Optional exact limit and expected-version updates.
- [POST credit impact preview](api/endpoints/post__v1__accounts__param-accountid__credit-impact-preview.md) — Read-only credit and nonblocking warnings.

- [GET /v1/transactions](api/endpoints/get__v1__transactions.md) — BE-09 transaction contract.
- [POST /v1/transactions](api/endpoints/post__v1__transactions.md) — BE-09 transaction contract.
- [GET /v1/transactions/{transactionId}](api/endpoints/get__v1__transactions__param-transactionid.md) — BE-09 transaction contract.
- [PATCH /v1/transactions/{transactionId}](api/endpoints/patch__v1__transactions__param-transactionid.md) — BE-09 transaction contract.
- [DELETE /v1/transactions/{transactionId}](api/endpoints/delete__v1__transactions__param-transactionid.md) — BE-09 transaction contract.

- [GET /v1/accounts](api/endpoints/get__v1__accounts.md) — Account metadata, currencies, balances and lifecycle contract.
- [POST /v1/accounts](api/endpoints/post__v1__accounts.md) — Account metadata, currencies, balances and lifecycle contract.
- [GET /v1/accounts/{accountId}](api/endpoints/get__v1__accounts__param-accountid.md) — Account metadata, currencies, balances and lifecycle contract.
- [PATCH /v1/accounts/{accountId}](api/endpoints/patch__v1__accounts__param-accountid.md) — Account metadata, currencies, balances and lifecycle contract.
- [POST /v1/accounts/{accountId}/deactivate](api/endpoints/post__v1__accounts__param-accountid__deactivate.md) — Account metadata, currencies, balances and lifecycle contract.
- [POST /v1/accounts/{accountId}/reactivate](api/endpoints/post__v1__accounts__param-accountid__reactivate.md) — Account metadata, currencies, balances and lifecycle contract.
- [POST /v1/accounts/{accountId}/close](api/endpoints/post__v1__accounts__param-accountid__close.md) — Account metadata, currencies, balances and lifecycle contract.

- [GET /v1/currencies](api/endpoints/get__v1__currencies.md) — Authenticated shared currency options.
- [GET /v1/account-types](api/endpoints/get__v1__account-types.md) — Authenticated shared account-type options.
- [API response documentation coverage](api/documentation-coverage.md) — Generated schemas, operation coverage and maintenance limits.
- [GET /docs](api/endpoints/get__docs.md) — Public Scalar UI, assets and request testing.
- [GET /openapi.json](api/endpoints/get__openapi.json.md) — Generated specification and contract checks.
- [GET /v1/me/profile](api/endpoints/get__v1__me__profile.md) — Provision and retrieve the persisted local profile and its missing fields.
- [POST /v1/me/profile](api/endpoints/post__v1__me__profile.md) — Complete missing account fields and create the linked self Person.

- [GET /v1/categories](api/endpoints/get__v1__categories.md) — List shared/personal categories with type/status filters.
- [POST /v1/categories](api/endpoints/post__v1__categories.md) — Create a caller-owned category.
- [PATCH /v1/categories/{categoryId}](api/endpoints/patch__v1__categories__param-categoryid.md) — Update the name or type of a personal category.
- [POST /v1/categories/{categoryId}/deactivate](api/endpoints/post__v1__categories__param-categoryid__deactivate.md) — Preserve a category while making it inactive.
- [POST /v1/categories/{categoryId}/reactivate](api/endpoints/post__v1__categories__param-categoryid__reactivate.md) — Restore availability subject to active-name uniqueness.

- [POST /v1/accounts/{accountId}/currencies](api/endpoints/post__v1__accounts__param-accountid__currencies.md) — Account currency setup/lifecycle and complete balance projection.
- [PATCH /v1/accounts/{accountId}/currencies/{currencyId}](api/endpoints/patch__v1__accounts__param-accountid__currencies__param-currencyid.md) — Account currency setup/lifecycle and complete balance projection.
- [POST /v1/accounts/{accountId}/currencies/{currencyId}/make-primary](api/endpoints/post__v1__accounts__param-accountid__currencies__param-currencyid__make-primary.md) — Account currency setup/lifecycle and complete balance projection.
- [POST /v1/accounts/{accountId}/currencies/{currencyId}/deactivate](api/endpoints/post__v1__accounts__param-accountid__currencies__param-currencyid__deactivate.md) — Account currency setup/lifecycle and complete balance projection.

## Domains

- [Credit card rules](domains/credit-cards/rules.md) — Verified offset/fixed-day calendars, purchase, statement, payment, credit and reporting behavior.

- [Transaction rules](domains/transactions/rules.md) — Exact ledger effects, locks, lifecycle, patches and durable create receipts.

- [Account rules](domains/accounts/rules.md) — Ownership, metadata, filtering and terminal closure.

- [Budget rules](domains/budgets/rules.md) — Setup, the current month, account roles, planned items, what repeats, links, figures and repeated requests.

- [Category rules](domains/categories/rules.md) — Ownership, names, lifecycle and compatibility.

## Flows

- [Card purchase to payment](flows/credit-card-purchase-to-payment.md) — Atomic purchases, reviewed close, payment/allocation and frontend refresh.

- [Sign-in and local profile onboarding](flows/sign-in-and-profile.md) — Auth0 browser login, first-request account provisioning, completion gate, and self Person creation.

## Data

- [Credit card billing storage](data/tables/credit-card-billing.md) — Verified due-rule settings/constraints, plans, immutable statement snapshots, allocations and legacy/new receipt compatibility.

- [Account storage](data/tables/account.md) — Schema, owner traversal, locks and preservation.

- [Budget storage](data/tables/budget.md) — Months, account roles, planned items, and what the application must check.
- [Category storage](data/tables/category.md) — Tables, seeds and constraints.

- [Shared reference tables](data/tables/reference-data.md) — Seeds, constraints, retirement, and access boundary.
- [Account-currency storage](data/tables/account-currency.md) — Composite pairs, locks and primary invariants.
- [Financial transaction foundation](data/tables/financial-transaction.md) — Opening audit entries and exact balances.

## Integrations

## Architecture

- [Rust workspace and crates](architecture/components/rust-workspace.md) — Workspace layout, crate responsibilities, and the role of the `crates/` directory.

- [Backend workstream status](architecture/components/backend-workstream-status.md) — Verified BE-01–BE-13 coverage, the historical BE-07 boundary, deferred BE-05, and release-validation limits.

## Operations

- [Environment configuration](operations/environment.md) — API startup variables, local test variables, and external setup requirements.

## Testing

- [GitHub Actions checks](testing/github-actions.md) — Purpose of `.github/workflows/backend.yml`, the checks it runs, and local equivalents.

## Transfers and reporting

- [POST /v1/transfers](api/endpoints/post__v1__transfers.md) — Contract and access rules.
- [GET /v1/transfers/{transferId}](api/endpoints/get__v1__transfers__param-transferid.md) — Contract and access rules.
- [PATCH /v1/transfers/{transferId}](api/endpoints/patch__v1__transfers__param-transferid.md) — Contract and access rules.
- [DELETE /v1/transfers/{transferId}](api/endpoints/delete__v1__transfers__param-transferid.md) — Contract and access rules.
- [GET /v1/dashboard/summary](api/endpoints/get__v1__dashboard__summary.md) — Contract and access rules.
- [Transfer and reporting rules](domains/transfers/rules.md) — Atomic movements, rates, receipts and UTC boundaries.
- [Transfer storage](data/tables/transfer.md) — Complete-pair constraints and receipts.
