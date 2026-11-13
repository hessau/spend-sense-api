# Knowledge index

Use this file to find verified findings about the current codebase. The [structure guide](README.md) explains where new pages belong and how endpoint files are named.

As discovery questions are answered, list each new page below under its area with a short description and a direct link. If an area becomes too large to scan, add an `INDEX.md` in that area's folder and link to it here. Every topic page must be reachable from this index.

## API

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

- [Transaction rules](domains/transactions/rules.md) — Exact ledger effects, locks, lifecycle, patches and durable create receipts.

- [Account rules](domains/accounts/rules.md) — Ownership, metadata, filtering and terminal closure.

- [Category rules](domains/categories/rules.md) — Ownership, names, lifecycle and compatibility.

## Flows

- [Sign-in and local profile onboarding](flows/sign-in-and-profile.md) — Auth0 browser login, first-request account provisioning, completion gate, and self Person creation.

## Data

- [Account storage](data/tables/account.md) — Schema, owner traversal, locks and preservation.

- [Category storage](data/tables/category.md) — Tables, seeds and constraints.

- [Shared reference tables](data/tables/reference-data.md) — Seeds, constraints, retirement, and access boundary.
- [Account-currency storage](data/tables/account-currency.md) — Composite pairs, locks and primary invariants.
- [Financial transaction foundation](data/tables/financial-transaction.md) — Opening audit entries and exact balances.

## Integrations

## Architecture

- [Rust workspace and crates](architecture/components/rust-workspace.md) — Workspace layout, crate responsibilities, and the role of the `crates/` directory.

- [Backend workstream status](architecture/components/backend-workstream-status.md) — Verified BE-01/02 and category management coverage, with remaining milestone gaps.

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
