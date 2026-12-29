# SpendSense API

Rust API for the [SpendSense MVP](spendsense-product-requirements.md). Includes OIDC/profile onboarding, owned accounts/currencies, transactions/transfers, reporting and the credit-card extension.

## Feature proposals

- [Credit cards, installments, and monthly payments](docs/proposals/credit-card-installments.md) — Implemented backend contract and frontend planning guide, with ERD, billing/payment rules and acceptance scenarios. Checked examples are in [credit-card-contracts.json](docs/fixtures/credit-card-contracts.json); frontend/deployed integration remains external.

## Credit cards and monthly payments

Create a Credit Card reference type account with exactly one zero-opening currency, credit_card_settings and Idempotency-Key. Discover actual reference IDs from the API. Settings contain optional positive credit_limit, closing_day (1–31), due_days_after_close (1–90), and an IANA billing_timezone. Limit-only edits use expected_version; calendar/currency/type identity remains fixed.

A $12,000 purchase in 12 installments creates one $12,000 expense and twelve $1,000 principal portions. A monthly bill combines regular purchases with current/older installment portions. Payments are transfers, and allocation to a closed bill does not move money again. Exceeding a configured limit succeeds with credit_limit_exceeded/blocking=false; frontend offers Go back / Record anyway using the actual projected excess. Cancellation sends no purchase save. Preview and committed impacts can differ under concurrency; display the saved result and refetch summary.

| Operation | Route |
| --- | --- |
| Read/update settings | GET/PATCH /v1/accounts/{accountId}/credit-card-settings |
| Preview expense credit | POST /v1/accounts/{accountId}/credit-impact-preview |
| Preview closing and due dates | POST /v1/billing-schedule-preview |
| Preview exact schedule | POST /v1/accounts/{accountId}/installment-preview |
| List/read plans | GET /v1/accounts/{accountId}/installment-plans; GET /v1/installment-plans/{planId} |
| List/read bill | GET /v1/accounts/{accountId}/statements; GET /v1/statements/{statementId} |
| Bill breakdown | GET /v1/statements/{statementId}/items |
| Close reviewed bill | POST /v1/statements/{statementId}/close |
| Pay/list allocations | POST/GET /v1/statements/{statementId}/payments |
| Allocate incoming transfer | POST /v1/statements/{statementId}/payment-allocations |
| Discover unused funds | GET /v1/accounts/{accountId}/unallocated-card-payments |
| Actual obligations/estimate | GET /v1/accounts/{accountId}/credit-card-summary |
| Due-month commitments | GET /v1/accounts/{accountId}/installment-forecast |

Use /openapi.json for complete schemas/errors and [20 checked examples](docs/fixtures/credit-card-contracts.json) for frontend mocks. Money is decimal strings; billing dates are local date-only values. Summary separates next_payment (earliest unpaid closed bill) from open_statement (estimate), total_debt and future principal. Forecast accepts from_month=YYYY-MM and months=1..24 (default 12), preserving each due date. Null limit/next bill is different from zero. Capabilities include blocked reasons.

Manual-close runbook: after the full local closing day, fetch the draft and review its item/version snapshot, then POST {"expected_version":N} to close. A stale version requires refetch/review; an already-closed retry is safe. Closing atomically creates only the immediate next draft. To catch up missed periods, explicitly review/close each ended draft. GET never closes or creates periods; there is no automatic scheduler in this version.

Payment/allocation writes require their own stable Idempotency-Key. A combined payment uses source_account_id, amount and transfer_date (offset required), optional description/notes, and cannot exceed bill remainder. Intentional excess uses an ordinary incoming transfer; assign it manually later. One immutable allocation is allowed per bill/transfer pair. Retry the original key after timeout and refetch current status afterward. Allocated transfers and planned/billed financial fields cannot be edited/deleted; descriptions/notes can change on purchases without rewriting bill snapshots.

Initial limits: one currency/card, zero-debt onboarding, monthly interest-free 2–120 installments. Refunds/reversals, existing-debt imports, early-payoff rescheduling, interest/minimum payments, calendar changes and automatic allocation/closing are deferred. No frontend source or deployment is included. Apply the full migration set through normal startup/deployment; no application database was migrated during implementation. Preserve historical bills and use forward fixes rather than deleting records to roll back.

## Architecture

The workspace enforces the dependency direction through separate crates:

| Crate | Responsibility | Depends on |
| --- | --- | --- |
| `spendsense-app` | Application ports and use cases | No HTTP or database framework |
| `spendsense-postgres` | PostgreSQL adapter and migrations | `spendsense-app` |
| `spendsense-http` | HTTP adapter, configuration, composition root | Both |

Future finance rules belong in the application core, with persistence and identity provider access defined as ports there. HTTP DTOs and SQL models stay in their adapters. The current `DatabaseHealth` port and `Readiness` use case show the intended direction. Replacing PostgreSQL or the web framework requires changing adapters and composition, without importing their SDKs into core use cases. PostgreSQL is the initial implementation, not a domain assumption.

## Run locally

Requires Rust and PostgreSQL. For a local database, run `docker compose up -d postgres`. Copy `.env.example` to `.env` and load it in your shell (`set -a; source .env; set +a`), then run `cargo run -p spendsense-http`. The service fails startup if it cannot connect or migrate. Migrations create the local `app_user`, `user_identity`, and `person` tables. Migrations also create finance, card schedule, statement and payment tables.

| Variable | Purpose | Default |
| --- | --- | --- |
| `APP_ENV` | `local`, `test`, `staging`, or `production` | `local` |
| `HTTP_BIND` | Listen address | `127.0.0.1:3000` |
| `DATABASE_URL` | PostgreSQL connection URL | Required |
| `TEST_DATABASE_URL` | Separate PostgreSQL connection URL used by `make test` | `spendsense_test` on local PostgreSQL |
| `DATABASE_MAX_CONNECTIONS` | Pool limit | `10` |
| `DATABASE_CONNECT_TIMEOUT_SECS` | Connection wait limit | `5` |
| `OIDC_ISSUER` | Exact Auth0 issuer URL, including trailing slash | Required |
| `OIDC_AUDIENCE` | Auth0 custom API identifier | Required |
| `AUTH0_CLIENT_ID` | Public Auth0 SPA client ID for the local profile test page | Optional; local page sign-in disabled when empty |
| `RUST_LOG` | Tracing filter | `spendsense_http=info,spendsense_postgres=info,tower_http=info` |

For a container deployment, set `HTTP_BIND=0.0.0.0:3000` and supply the other values through the environment.

## Auth0 setup

1. In Auth0, create a custom API for SpendSense with an identifier matching `OIDC_AUDIENCE`. Use RS256 signing.
2. Set `OIDC_ISSUER` to the tenant issuer used to request tokens, such as `https://your-tenant.auth0.com/`. If using a custom domain, use it consistently for both login and API validation.
3. Configure the web client to request an **access token** for that audience through authorization code with PKCE and `openid profile email` scopes. The API uses that token for `/userinfo` email and subject verification.

The API fetches discovery metadata and signing keys at startup and refreshes keys when a new `kid` appears. New users provide a SpendSense username, first name, and last name when completing their local profile; no Auth0 Management API application is required.

The API accepts only RS256 access tokens. An ID token or opaque token cannot authorize API requests. See [Auth0 access-token guidance](https://auth0.com/docs/secure/tokens/access-tokens/get-access-tokens) and the [OIDC discovery specification](https://openid.net/specs/openid-connect-discovery-1_0.html).

## HTTP contract

- `GET /v1/health/live` returns `200` when the process is serving requests.
- `GET /v1/health/ready` queries the database and returns `200` or `503`.
- Every protected API request validates the Bearer token and resolves issuer plus subject. First use provisions a local user and identity with the matching Auth0 UserInfo email. The user is pending until username, first name, and last name are provided. Add future protected routes to the guarded route group.
- `GET /v1/me/profile` requires `Authorization: Bearer <access-token>` and returns the saved user, `needs_profile` or `complete`, and `missing_fields`. First valid use creates the pending user. Existing profiles require no per-request Auth0 UserInfo call.
- `POST /v1/me/profile` accepts only missing fields, such as `{"username":"alice","first_name":"Alice","last_name":"Smith"}`. Email comes from Auth0 and cannot be submitted. Completion fills null fields and creates one linked self Person with separate first and last names; Person has no `name` or `alias` column. Retries preserve stored values. Email and username are individually case-insensitive unique.
- `GET /v1/currencies` returns active shared currencies (`id`, `name`, `code`, `decimal_places`) in code order. Initial choices are EUR, MXN, and USD, each with two decimal places.
- `GET /v1/account-types` returns active shared types (`id`, `name`, `category`) in category order. Initial choices are Savings and Transactional.
- Both reference-data routes require a Bearer access token, active local identity, and completed profile. They have no write endpoints or client-provided owner ID. Deployments change the choices through forward-only migrations; retired rows remain stored for history and are omitted from option lists.
- Missing or invalid Auth0 email prevents creation with `502 provider_profile_incomplete`. Duplicate email returns `409 email_conflict`; duplicate username returns `409 username_conflict`. Invalid or inactive identities return `401`. An incomplete user receives JSON `403 profile_required` at every other protected resource. The API does not redirect or set a completion URL; the frontend chooses navigation.
- Every response carries `x-request-id`; the server generates a new UUID for each request and includes it in structured request logs.
- Success: `{"data":{"status":"ok"}}`.
- Error: `{"error":{"code":"validation_error","message":"Request validation failed","request_id":"...","fields":[{"field":"name","message":"Must not be blank"}]}}`. `fields` is omitted when empty. Server errors use a generic message.

Future HTTP DTOs implement `ValidateInput` and use `ValidatedJson<T>` for field validation and consistent malformed JSON responses. Business validation remains in application use cases.

## API documentation

Open `/docs` on the running API to browse Scalar and try requests.
`/openapi.json` serves the generated OpenAPI 3.1 specification. Both routes
are public in every environment; profile requests still require an Auth0
access token. Use the host/port from `HTTP_BIND`, for example
http://127.0.0.1:3000/docs.

Scalar loads UI assets from a CDN, so the browser needs internet access.
Normal database and OIDC startup dependencies still apply. Enter your Bearer
access token using Scalar's authentication input. Obtain it through your
Auth0 client or the existing local profile test page.

Schemas come from HTTP types; endpoint annotations declare success and middleware
errors. New routes must update their annotation, `docs::ApiDoc` registration,
examples, security, and documentation contract test. Generation cannot infer
every business validation rule or middleware failure.

## Local profile test page

With `APP_ENV=local`, the API serves [the small test page](dev/profile-test.html) at `http://127.0.0.1:<HTTP_BIND port>/dev/profile-test`. Use the port currently set in `HTTP_BIND`. This route is absent in test, staging, and production environments. Restart the API after changing source code.

The local test page can sign up and sign in through Auth0 Universal Login using authorization code with PKCE. In Auth0, create a **Single Page Application** for this test page (do not use a Regular Web Application client in browser code). Set its Allowed Callback URL to the exact page URL using your `HTTP_BIND` port (for example, `http://127.0.0.1:3002/dev/profile-test`), and its Allowed Web Origin to the matching origin (for example, `http://127.0.0.1:3002`). If you change the port, update both Auth0 entries. Enable the `spend-sense-db` database connection for this SPA and allow signups on that connection. Put its public Client ID in `AUTH0_CLIENT_ID` in `.env`; the page reads the Client ID along with the Auth0 domain from `OIDC_ISSUER` and audience from `OIDC_AUDIENCE`. Never put a client secret in this variable or expose one to the browser.

After setting `AUTH0_CLIENT_ID`, restart the API and open the API-served page. Click **Create account** or **Sign in**. Auth0 hosts the credential form and returns to the page, which exchanges the authorization code with PKCE and keeps the user access token in memory. Then click **Load my profile**. The page calls `GET /v1/me/profile`; the pending account already exists and its id, email, and missing fields appear. Fill only those fields and submit `POST /v1/me/profile`, then reload to see the completed state. A conflict leaves the form available to correct a missing field. An ID token, opaque session cookie, or client-credentials token cannot test this user flow. Opening the HTML as a `file://` URL will not work because the page must be served by the API.

## Tests

Run `make test` to start the PostgreSQL Docker container, ensure a separate `spendsense_test` database exists, and run `cargo test --workspace --locked` against it. Local application data remains in `spendsense`. The target loads `.env` when present and uses `TEST_DATABASE_URL` for tests; set that variable to override the default. SQLx creates a disposable database for the integration test and removes it after a successful run. The PostgreSQL user needs permission to create databases. Run `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` for the other workspace checks.

## Accounts, currencies and opening balances (BE-07/08)

All account operations require a Bearer access token and a completed profile.
GET/POST `/v1/accounts`, GET/PATCH `/v1/accounts/{accountId}`, and POST
`/v1/accounts/{accountId}/deactivate`, `/reactivate`, `/close` manage metadata and lifecycle.
The server assigns the active self Person; ownership/status fields are rejected.
Closed accounts remain readable and are terminal/read-only.

Create requires at least one currency and exactly one primary:

```json
{
  "name": "Wallet",
  "alias": null,
  "account_type_id": 2,
  "currencies": [
    {"currency_id": 1, "is_primary": true, "opening_balance": "1500.00"},
    {"currency_id": 2, "opening_balance": "-25.00", "opening_balance_at": "2026-11-12T12:00:00Z"}
  ]
}
```

Obtain real IDs from `/v1/account-types` and `/v1/currencies`. Monetary values
are plain decimal strings, never floating-point JSON numbers. Openings default
to zero; timestamps accept RFC3339 with an offset and default to server UTC.
Amounts must fit NUMERIC(19,4) and the currency's decimal places; excess nonzero
digits are rejected rather than rounded. Nonzero openings create one positive
adjustment amount with increase/decrease direction. Zero creates no ledger entry.

Currency operations return the complete updated account:

- POST `/v1/accounts/{accountId}/currencies`: add `currency_id`, optional
  `opening_balance` and `opening_balance_at`; starts active/non-primary; returns 201.
- PATCH `/v1/accounts/{accountId}/currencies/{currencyId}`: only
  `{"status":"active"}`; reactivation retains history and never adds another opening.
- POST `/v1/accounts/{accountId}/currencies/{currencyId}/make-primary`: atomically
  make an already active currency primary.
- POST `/v1/accounts/{accountId}/currencies/{currencyId}/deactivate`: requires
  another active currency, a non-primary position, and zero balance.

Switch primary explicitly before deactivation. Repeated lifecycle/primary changes
are no-ops; duplicate additions return 409. Unavailable reference currencies cannot
be added or reactivated, but historical metadata remains readable. Configuration
is allowed on inactive accounts; closed-account changes return 409.

Responses include all active/inactive positions and independent decimal-string
balances from non-deleted ledger entries. List filters combine `category`,
`account_type_id`, `status` and `currency_id`; the last matches active positions
without trimming the response's currency array. Missing and foreign resources
share 404. PATCH account metadata still accepts only name, alias and type ID.

BE-08 migrations require **no existing accounts**. Startup fails with an explicit
message if metadata-only accounts exist; migrations never delete/backfill them.
For disposable development data, explicitly recreate an empty application database
and rerun startup migrations using your usual PostgreSQL administration workflow.
Do not reset a database containing data you need to keep. `make test` uses isolated
SQLx databases and does not reset application data.

Nonzero balances must remain active until adjustments or transfers bring them to zero.
Public transaction CRUD/history is available under `/v1/transactions`. See the
[account rules](.agents/knowledge/domains/accounts/rules.md) and generated `/docs`.

## Transactions (BE-09)

All transaction routes require an Auth0 access token and a completed profile. Ownership follows the caller's Person and account. Missing and foreign transaction IDs return the same `404 not_found` response.

| Method | Route | Success |
| --- | --- | --- |
| GET | `/v1/transactions` | 200: history and pagination |
| POST | `/v1/transactions` | 201: created transaction or original creation snapshot replay |
| GET | `/v1/transactions/{transactionId}` | 200: full transaction |
| PATCH | `/v1/transactions/{transactionId}` | 200: updated transaction |
| DELETE | `/v1/transactions/{transactionId}` | 204: empty body; repeated owned deletion also succeeds |

JSON uses snake_case. Amounts are positive plain decimal **strings**, never floats, below `1000000000000000`, with at most the currency's configured decimal places (trailing zeros allowed). Income adds to the account-currency balance; expense subtracts. Adjustments require `adjustment_direction` (`increase` or `decrease`), have no category, and change balances without representing income/expense. Income and expense require a visible compatible category and a null/omitted adjustment direction. Negative balances are allowed.

Example POST body (send `Authorization: Bearer …`, `Content-Type: application/json`, and `Idempotency-Key: income-2026-11-12-001`):

```json
{
  "account_id": 1,
  "currency_id": 1,
  "type": "income",
  "category_id": 1,
  "amount": "1250.00",
  "transaction_date": "2026-11-12T10:00:00-06:00",
  "description": "Salary",
  "notes": null
}
```

`Idempotency-Key` is required for POST: 1–128 ASCII letters, digits or `-_.:`. Keys are scoped to the caller and transaction creation, retained indefinitely. Retrying the same normalized content returns the original creation snapshot with status 201, even if that transaction was later edited/deleted. It never resurrects a row or reapplies a balance effect. Decimal scale, timezone offset and trimmed description normalize before comparison. Different content with the same key returns `409 idempotency_conflict`; failed creates roll back their key reservation. Request IDs are newly generated for every request/replay. Clients should retain one key per intended create and retry with that key after a network failure.

Writes require an active self Person, an active account and an active account-currency position. Closed accounts are read-only. Moving a transaction requires both old and new positions to be active and owned. History remains readable for inactive/closed accounts and inactive categories/currencies. Newly assigned categories must be active; an unchanged inactive historical category may be retained on edits. Historically referenced category types cannot change, including references from deleted transactions (`409 category_type_referenced`). Existing BE-08 configuration may still create opening entries on inactive, nonclosed accounts.

Opening adjustments are included in history with `is_opening_balance: true` and are read-only (`409 opening_balance_immutable`). Correct an opening with a new adjustment. A currency position must be reactivated before editing/deleting history that affects it. Account balance responses always sum live rows; deletion soft-deletes the source row without a compensating row.

PATCH uses absolute values. Omitted fields retain their values; null clears only `category_id`, `adjustment_direction` and `notes`. Null on required fields and empty patches are invalid. The complete resulting transaction must satisfy all rules. For example, changing income to a decrease adjustment requires:

```json
{"type":"adjustment","category_id":null,"adjustment_direction":"decrease"}
```

No-op updates preserve `updated_at`. Concurrent PATCH uses the last committed edit; there is no version/If-Match precondition. Unknown input fields (including ownership, opening and audit fields) are rejected. Description is trimmed, 1–300 Unicode scalar values with no controls; optional notes allow newlines, reject NUL, and are limited to 4,000 scalar values. Transaction dates require RFC3339 offsets and are returned/stored as UTC instants. Reporting boundaries use UTC; clients send explicit RFC3339 offsets.

List filters are optional and combine with AND: `account_id`, `currency_id`, `category_id`, `type`, `from` (inclusive instant), `to` (exclusive instant). Date-only values and `from >= to` are invalid. All IDs are positive. Example:

```text
GET /v1/transactions?account_id=1&currency_id=1&type=expense&category_id=5&from=2026-11-01T00%3A00%3A00Z&to=2026-12-01T00%3A00%3A00Z&limit=50&offset=0&sort=date_desc
```

`limit` defaults to 50 (1–100); `offset` defaults to 0 (nonnegative i64). `sort` is `date_desc` (default) or `date_asc`; ties use transaction ID in the same direction. Foreign account/category filters return empty results. Deleted rows never appear. The list returns `{"data":[...],"pagination":{"limit":50,"offset":0,"has_more":true}}`; no total count. Offset pages can shift during concurrent inserts/edits/deletions; clients should refresh after mutations.

Validation/extraction errors return 400; missing/foreign resources 404; lifecycle, opening, category-history, idempotency and bounded concurrent-move conflicts 409. The existing 401/403 profile guard and 500 envelope apply. Generated details and schemas are available at `/docs` and `/openapi.json`. Transfers and dashboard reporting are available as documented below. Reports exclude deleted rows, transfers and adjustments from income/expense totals.

Verify with the existing PostgreSQL test setup (`make test`), `cargo fmt --all -- --check`, and `cargo clippy --workspace --all-targets --locked -- -D warnings`. The transaction suite covers exact reconciliation, two-owner isolation, filters/pagination, original-snapshot retries, lifecycle/category races, pre-BE09 migration preservation, and query plans over 20,000 synthetic rows. Test databases are isolated; live Auth0/frontend deployment is not established by these checks.


## Transfers

All four operations require a completed authenticated profile:

| Method | Route | Result |
| --- | --- | --- |
| POST | `/v1/transfers` | 201 transfer or original create snapshot replay |
| GET | `/v1/transfers/{transferId}` | 200 transfer |
| PATCH | `/v1/transfers/{transferId}` | 200 updated transfer |
| DELETE | `/v1/transfers/{transferId}` | 204; repeated owned deletion succeeds |

Create requires exactly one `Idempotency-Key` header, with the same syntax as ordinary
transactions. Keys are durable and scoped to the user and operation (`transfers` has
its own namespace). Normalized amounts, rates and UTC instants compare semantically.
Identical retries return the original create snapshot even after editing/deletion;
changed content returns 409 `idempotency_conflict`. Failed operations retain no receipt.

```json
{
  "source_account_id": 1,
  "source_currency_id": 1,
  "source_amount": "100.00",
  "destination_account_id": 2,
  "destination_currency_id": 2,
  "destination_amount": "5.00",
  "exchange_rate": "0.05",
  "transfer_date": "2026-11-13T10:00:00-06:00",
  "description": "Move to savings",
  "notes": null
}
```

Both amounts and the exchange rate are required decimal strings. Rates mean destination
units per source unit, with up to ten decimal places and a value greater than zero and
less than 10^10. The destination amount must equal source amount times rate, rounded
half up to the destination currency's decimal places. Same-currency transfers require
equal amounts and a rate of 1. Both accounts must be different, owned and active, with
active currency positions and an active self Person; negative resulting balances are
allowed. Monetary amounts obey the same positive/precision rules as transactions.

PATCH merges provided fields into the current transfer and validates the complete
result. Omission retains fields; explicit null clears only description and notes.
An empty patch, unknown fields and null required fields return 400. Descriptions are
optional trimmed text, 1–300 characters when supplied; notes allow at most 4,000.
Dates require an RFC3339 offset. Results use `data`, containing the request fields plus
`id`, `source_transaction_id`, `destination_transaction_id`, `created_at`, `updated_at`.
Decimal values are strings and timestamps are UTC.

Each operation commits both `transfer_out`/`transfer_in` movements atomically. History
includes each movement's nullable `transfer_id`, allowing the client to open the combined
operation. History type filters accept both movement types. Ordinary transaction create
cannot create movements; ordinary PATCH/DELETE rejects them with 409 `transfer_immutable`.
Edit or delete through the transfer endpoint. All old and new positions must be writable
for transfer edits/deletion. Missing/foreign resources return 404, invalid input/rates 400,
lifecycle conflicts 409, and storage failure 500. Financial request failures emit a
structured warning without amounts, tokens or notes. A failed transfer changes no balances.

## Budgets

All budget routes require a completed authenticated profile and work on the current month in the user's saved time zone, unless the table says otherwise.

| Method | Route | Result |
| --- | --- | --- |
| GET | `/v1/budget-settings` | 200 time zone and current month, or `setup_required` |
| POST | `/v1/budget-settings` | 201 saves the time zone and account roles, and starts the current month |
| POST | `/v1/budgets` | 201 starts the current month with last month's roles and what repeats |
| GET | `/v1/budgets/{month}` | 200 figures by currency, account roles, card payments due and items; a forecast with `saved: false` before the month starts |
| GET | `/v1/budgets` | 200 the earlier months that were started |
| GET | `/v1/budgets/{month}/results` | 200 what an earlier month planned, and what was paid or received |
| POST | `/v1/budget-purchase-preview` | 200 each month with and without a purchase; saves nothing |
| GET | `/v1/budget-outlook` | 200 the next six months by currency, from repeating items and known card payments |
| PATCH | `/v1/budgets/{month}/accounts/{accountId}` | 200 changes an account's role; needs `expected_version` |
| POST | `/v1/budgets/{month}/items` | 201 adds planned income or an expense |
| POST | `/v1/budgets/{month}/carry-overs` | 200 moves unfinished items of earlier months to the current one, all or none; needs the version of each |
| PATCH | `/v1/budget-items/{itemId}` | 200 changes, includes or excludes an item, for its month or `from_now_on`; needs `expected_version` |
| DELETE | `/v1/budget-items/{itemId}` | 204 removes an item, for its month or `from_now_on`; needs `expected_version` in the query |
| GET | `/v1/budget-templates` | 200 what repeats every month, twice a month or every year |
| POST | `/v1/budget-templates` | 201 adds something that repeats |
| PATCH | `/v1/budget-templates/{templateId}` | 200 changes it for the months to come; needs `expected_version` |
| DELETE | `/v1/budget-templates/{templateId}` | 204 stops it; needs `expected_version` in the query |
| POST | `/v1/budget-items/{itemId}/links` | 201 links part or all of a transaction to an item |
| GET | `/v1/budget-items/{itemId}/linkable-transactions` | 200 transactions that fit the item and still have an amount to link |
| DELETE | `/v1/budget-links/{linkId}` | 204 removes a link, in any month |
| GET | `/v1/transactions/{transactionId}/budget-links` | 200 a transaction's links and the amount not linked |

`POST /v1/transactions` also takes `budget_item_id`, which links the new transaction to that item in the same save, and `final_payment`, which says that nothing more will be paid for it.

The POST routes require one `Idempotency-Key`, with the same syntax as transactions. Months are written `YYYY-MM` and roles are `available`, `reserve` or `excluded`. Errors and exact fields are in `/docs` and the [endpoint pages](.agents/knowledge/INDEX.md).

## Dashboard

`GET /v1/dashboard/summary` requires a completed authenticated profile. Optional
`account_id`, `currency_id`, `from`, and `to` combine with AND. Positive IDs are required;
foreign IDs produce empty results. Dates require RFC3339 offsets, `from` is inclusive,
`to` exclusive, and `from < to`. Omitted dates mean all recorded history; calendar-day
selectors should send their selected UTC boundaries. Unknown query parameters return 400.

The 200 `data` object contains:

- `timezone`: `UTC`.
- `account_balances`: current lifetime balances for active account/currency positions,
  with `account_id`, `currency_id`, `currency_code`, `balance`.
- `balances_by_currency`: sums of those positions by currency, with `currency_id`,
  `currency_code`, `balance`. Different currencies are never combined.
- `period_totals`: `currency_id`, `currency_code`, `income`, `expenses` for the period.
- `spending_by_category`: `category_id`, `category_name`, `currency_id`, `amount`.
- `recent_transactions`: at most ten matching transactions, newest date/ID first,
  with the same fields as transaction history.

Account/currency filters apply to every component. Date filters apply to period totals,
category spending and recent transactions; current balances always use lifetime history.
Period data includes historical inactive/closed accounts and inactive currencies/categories.
Soft-deleted movements are excluded everywhere. Transfers and adjustments affect balances
but never income, expense or category spending. Currencies with matching non-income/expense
movements can appear with zero income/expense totals. An empty dataset returns empty arrays.
All monetary values are decimal strings. One repeatable-read snapshot keeps all components
consistent during concurrent writes. The route uses standard 400/401/403/500 envelopes.

Category responses also expose `transaction_count`: the caller's live associated transactions,
including historical closed/inactive accounts, excluding deleted records. Shared-category
counts never include other users' transactions. Account details can load recent history via
`GET /v1/transactions?account_id=...&limit=10`.

The forward migration `20261113000000_transfers.sql` adds transfer ownership, pair foreign
keys, exact amounts/rates, immutable links, one movement per direction, deferred complete-pair
validation and durable receipts. Existing transaction indexes cover dashboard/history filters;
`transfer(user_id,id)` supports transfer ownership traversal. No existing finance data is reset.

Verification on 2026-11-13: PostgreSQL 16.4 integration tests cover CRUD/reconciliation,
two-user isolation, concurrent retries, rollback on second-movement failures, precision,
historical filters, category counts and database constraints. A local 20,000-movement fixture
measured dashboard 13 ms and list 1 ms, with an indexed history query; these figures are
observations, not deployment latency guarantees. Live Auth0 and frontend/deployed integration
remain unverified.
