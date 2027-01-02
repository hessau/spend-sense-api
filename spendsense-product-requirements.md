# SpendSense MVP Product Requirements Document

**Status:** Draft  
**Product:** SpendSense  
**Document type:** Product Requirements Document (PRD)  
**Initial release:** MVP  

This document defines the first usable release. Deferred features and their open questions are tracked in [SpendSense Future Features](spendsense-future-features.md).

## 1. Product overview

SpendSense is a personal and household finance-tracking system. In the MVP, an authenticated user manages their own financial accounts, multiple currencies, and transactions in one place. Managing additional people is deferred.

The product should help users understand:

- How much money they have and owe.
- Where their money comes from.
- Where their money goes.
- How balances change over time.
- How spending is distributed by category, account, and currency.

## 2. Product goals

The initial version of SpendSense should allow a user to:

1. Register and authenticate securely using an OpenID Connect (OIDC) identity provider.
2. Complete a local profile that creates their linked self `Person`.
3. Create transactional and savings accounts associated with that profile.
4. Enable one or more currencies for each account.
5. Record income, expenses, transfers, and balance adjustments.
6. See account balances and transaction history.
7. Understand basic income and spending patterns.

## 3. Product assumptions

- Auth0 is the MVP OIDC identity provider and manages credentials, hosted login, password recovery, and optional email verification. The integration should use standard OIDC endpoints so the provider can change later.
- `app_user.id` remains the application's stable user identifier when identity providers change.
- SpendSense never stores user passwords.
- A `Person` is a financial profile, not necessarily another authenticated user.
- Profile completion creates exactly one linked self `Person` with separate first and last names. Creating and managing additional people is deferred.
- Every MVP account belongs to the authenticated user's self `Person`; the server assigns that ownership.
- An account may support multiple currencies.
- One active currency must be designated as the account's primary currency.
- Transactions are the source of truth for balances.
- The MVP is based on manual data entry and does not include bank integrations.
- Collaborative household access is outside the MVP scope.
- MVP accounts use asset-balance behavior. Credit, investment, and loan account behavior is deferred.

## 4. MVP scope

### 4.1 Authentication

- Sign up.
- Log in.
- Log out.
- Recover a forgotten password.
- Verify an email address if enabled by the identity provider.
- Create or update the local `app_user` record after successful authentication.
- Reuse the identity-provider email so users do not re-enter it during onboarding; collect first and last names from the user.
- Protect all finance-related routes and APIs.

### 4.2 Self financial profile

- Create one linked self `Person` when the authenticated user completes their local profile.
- Use that self `Person` as the owner of all MVP accounts.
- Do not expose people management screens or APIs in the MVP.

### 4.3 Accounts

- Create an account.
- View all accounts.
- View account details.
- Edit an account.
- Deactivate or close an account.
- Associate the account with the authenticated user's self `Person` on the server.
- Select an account type.
- Enable one or more currencies.
- Select one primary currency.
- Record an opening balance for each enabled currency.
- Support transactional and savings accounts with the same MVP balance rules.

### 4.4 Transactions

- View transactions.
- Create income and expense transactions.
- Edit a transaction.
- Delete or archive a transaction.
- Filter transactions by date, type, account, currency, and category.
- Transfer money between accounts.
- Record balance adjustments without directly overwriting a balance.

### 4.5 Categories

- Provide default income and expense categories.
- Create user-specific categories.
- Edit user-specific categories.
- Deactivate categories.
- Prevent incompatible categories from being assigned to transactions.

### 4.6 Dashboard and reporting

- Display balances grouped by currency.
- Display income and expenses for a selected period.
- Display recent transactions.
- Display spending grouped by category.
- Filter financial summaries by date, account, and currency.

## 5. Out of scope for the MVP

- Bank and credit-card integrations.
- Automatic transaction synchronization.
- Shared access between authenticated users.
- Budgets and spending alerts.
- Recurring transactions.
- Receipt attachments.
- Automatic foreign-exchange rates.
- Investment market-price tracking.
- Automatic interest calculations.
- Loan amortization schedules.
- Credit statements and reconciliation.
- Tax reporting.
- Credit, investment, and loan accounts and their specialized fields.
- CSV import and export.
- Advanced transaction search and monthly reports beyond the MVP dashboard.
- Creating, listing, editing, deactivating, or reactivating additional people; people management screens and person filters.

## 6. Roles and authorization

### 6.1 Authenticated user

The authenticated user can manage only records that belong to them directly or indirectly.

Ownership chain:

```text
User -> Person -> Account -> Transaction
```

### 6.2 Authorization rules

- A user must not access another user's self `Person`.
- A user must not access accounts belonging to another user's self `Person`.
- A user must not access transactions from another user's accounts.
- Ownership must be validated by the backend, not trusted from client-provided IDs.
- The client must not be allowed to choose or modify `userId` directly.
- System categories may be read by every authenticated user but not edited by regular users.
- User-created categories may be managed only by their owner.

## 7. Navigation structure

The MVP should expose the following primary navigation:

- Dashboard
- Transactions
- Accounts
- Categories
- Profile or settings
- Log out

## 8. Functional requirements by screen

### 8.1 Sign-up screen

Auth0 Universal Login should provide this screen for the MVP. Its appearance may be branded; a SpendSense-hosted credential form can be reconsidered later.

#### Fields

- Email.
- Password.
- Password confirmation, if required by the selected identity provider flow.
- Display name, optional.

#### Behavior

- Validate the email format.
- Apply the configured identity provider password policy.
- Prevent duplicate identities for the same issuer and subject.
- Request email verification if enabled.
- Request the OIDC `openid profile email` scopes. Obtain the required SpendSense email from matching OIDC UserInfo. If a valid email is missing, report a provider-profile error and do not create a local account.
- Create one pending `app_user` and one `user_identity` on the first valid protected request. Reject a duplicate email; never use an email match alone to link identities.
- Require the user to supply a unique username, first name, and last name through authenticated `POST /v1/me/profile`. Completing these fields creates one linked self `Person` with separate required first and last names.
- Do not use the provider `name` or email as a first-person name.
- The frontend may navigate to profile completion after `needs_profile` or JSON `403 profile_required`. The API does not redirect or choose a URL.
- Display understandable authentication errors.

#### Acceptance criteria

- A visitor can register with valid credentials.
- A local user is created no more than once for the same issuer and subject.
- A valid provider email creates a pending local user on first protected use; a missing or duplicate email prevents creation. Email and username are individually case-insensitive unique; issuer and subject are unique together.
- The user supplies username, first name, and last name. Completion creates exactly one self `Person`; names are never filled from Auth0.
- A new identity is linked to an existing user only after the user proves control of that account or through a controlled migration; matching email alone must not link accounts.
- The local record stores the provider identity relationship but never stores the user's password or provider token.
- A registration failure does not create a partial finance profile.
- A successful registration starts the onboarding process.

### 8.2 Login screen

#### Fields and actions

- Email.
- Password.
- Log-in action.
- Forgot-password link.
- Optional social-login providers.

#### Acceptance criteria

- A valid user can log in.
- Invalid credentials produce a generic error that does not reveal whether an account exists.
- A successful login gives the web app an Auth0-issued JWT access token for the SpendSense API; protected API requests send it in the `Authorization: Bearer` header.
- An unauthenticated visitor cannot access protected screens or APIs.
- An authenticated user can log out and clear the web app's tokens.

### 8.3 New-user onboarding

The onboarding flow should help a new user create enough information to begin tracking finances.

#### Steps

1. Complete the pending user's profile, creating a linked self `Person`.
2. Create the first account for that `Person`.
3. Select the account's type and supported currencies.
4. Select the primary currency.
5. Record an opening balance for each currency.
6. Open the dashboard.

```mermaid
flowchart TD
    A["Sign up with identity provider"] --> B["Create pending user on first protected request"]
    B --> P["Complete profile and create self Person"]
    P --> D["Create first account"]
    D --> E["Select currencies"]
    E --> F["Record opening balances"]
    F --> G["Open dashboard"]
```

### 8.4 Dashboard

#### Information displayed

- Balances grouped by currency.
- Total income during the selected period.
- Total expenses during the selected period.
- Spending by category.
- Recent transactions.
- Account balance summary.

#### Controls

- Date-range selector.
- Account filter.
- Currency filter.

#### Business rules

- Transfers must not count as income or expenses.
- Balance adjustments must not count as income or expenses.
- Deleted transactions must not affect summaries.
- Results must include only the authenticated user's records.
- In the MVP, balances should be grouped by currency instead of automatically converted.

#### Acceptance criteria

- The user can see balances for every active account currency.
- The selected date range affects income, expense, and category summaries.
- Changing a filter updates all relevant dashboard components consistently.
- A transfer between the user's accounts does not change reported income or expenses.
- An adjustment changes the account balance without changing reported income or expenses.
- An empty state helps a user create their first account or transaction.

### 8.5 Transaction list

#### Information displayed

- Transaction date and time.
- Description.
- Transaction type.
- Account.
- Category, when applicable.
- Original amount and currency.

#### Filters

- Date range.
- Transaction type.
- Account.
- Currency.
- Category.

#### Actions

- Add transaction.
- Open transaction details.
- Edit transaction.
- Delete or archive transaction.

#### Business rules

- Users see only transactions associated with their accounts.
- Deleted transactions do not affect account balances.
- A transaction's currency must be enabled for its account.
- Account and currency filters must work together.
- Transfers should be visually distinguishable from income and expenses.

#### Acceptance criteria

- Transactions are shown in a deterministic order, newest first by default.
- Multiple filters can be combined.
- Opening a transaction shows its complete details.
- Editing or deleting a transaction updates the displayed balances and summaries.
- The list provides pagination or incremental loading for large histories.

### 8.6 Add or edit transaction

#### Supported transaction types

- Income.
- Expense.
- Transfer.
- Balance adjustment.

Internally, transfers should create `transfer_in` and `transfer_out` transaction movements.

#### Fields for income and expense

- Transaction type.
- Date and time.
- Account.
- Currency.
- Amount.
- Category.
- Description.
- Notes, optional.

Balance adjustments use the same date, account, currency, amount, and optional notes fields. They also require `adjustmentDirection` (`increase` or `decrease`) and a description explaining the correction.

#### Dynamic behavior

- Show only currencies enabled for the selected account.
- Default to the account's primary currency.
- Show income categories for an income transaction.
- Show expense categories for an expense transaction.
- Hide the category field for transfers.
- Show an increase/decrease choice for balance adjustments and require an explanation.
- Store amounts as positive values. The transaction type determines the effect of income, expenses, and transfers; `adjustmentDirection` determines the effect of adjustments.

#### Validation

- Transaction type is required.
- Account is required.
- Currency is required.
- Amount must be greater than zero.
- Date is required.
- Category is required for income and expenses.
- The category type must match the transaction type.
- The currency must be active for the account.
- `adjustmentDirection` is required for adjustments and must be `increase` or `decrease`; it must be absent for other transaction types.

#### Acceptance criteria

- Income increases the relevant account-currency balance.
- Expense decreases the relevant account-currency balance.
- An increase adjustment adds its amount to the balance; a decrease adjustment subtracts its amount. Both remain visible in transaction history.
- A transaction or adjustment may leave an MVP asset account with a negative balance.
- A transaction cannot use an unsupported currency.
- Editing a transaction recalculates its previous and new balance effects.
- Deleting a transaction reverses its effect.
- Monetary values respect the configured decimal places of the selected currency.

### 8.7 Transfer between accounts

Transfers must not be modeled as categorized expenses because moving money between owned accounts is not spending.

#### Fields

- Source account.
- Source currency.
- Source amount.
- Destination account.
- Destination currency.
- Destination amount.
- Exchange rate when currencies differ.
- Transfer date and time.
- Description, optional.
- Notes, optional.

#### Business rules

- The source and destination account-currency pairs must be different. Transfers between different currencies within the same account are allowed, following BE-10.
- The source currency must be enabled for the source account.
- The destination currency must be enabled for the destination account.
- A same-currency transfer normally uses a 1:1 exchange rate.
- A cross-currency transfer must contain enough information to determine both amounts.
- Saving a transfer creates two linked movements: `transfer_out` and `transfer_in`.
- Both movements must be created, edited, or deleted in one atomic operation.
- Transfers must not count as income or expenses.
- Transfer movements do not require an income or expense category.

#### Acceptance criteria

- A same-currency transfer reduces the source balance and increases the destination balance by the same amount.
- A cross-currency transfer applies the recorded source and destination amounts consistently.
- Failure to create either movement rolls back the entire transfer.
- Editing or deleting a transfer updates both linked movements.
- Reports exclude both transfer movements from income and expenses.

### 8.8 Accounts list

#### Information displayed

- Account name.
- Alias.
- Account type.
- Account category.
- Supported currencies.
- Balance per currency.
- Status.

#### Filters

- Account category.
- Currency.
- Active, inactive, or closed status.

#### Actions

- Add account.
- Edit account.
- View account details.
- View account transactions.
- Deactivate or close account.

#### Acceptance criteria

- The list shows only accounts associated with the authenticated user's self `Person`.
- Currency balances are not combined without an explicit conversion strategy.
- Filters can be combined.
- A closed account remains available for historical reporting.

### 8.9 Add or edit account

Transaction categories are not selected when creating an account. Categories describe transactions, while account types classify accounts.

#### General fields

- Account name.
- Alias, optional.
- Account type.
- Supported currencies.
- Primary currency.
- Opening balance for each supported currency.
- Account status.

#### MVP account types

Transactional and savings accounts use the same asset-balance behavior in the MVP. Specialized account fields and rules are tracked in [SpendSense Future Features](spendsense-future-features.md).

#### Business rules

- Account name is required.
- The backend assigns the authenticated user's self `Person`; the client cannot choose or change an owner.
- Account type is required.
- At least one active currency is required.
- Exactly one active currency must be primary.
- The primary currency must be included among the enabled currencies.
- Only transactional and savings account types may be selected.
- Removing a currency with historical transactions is prohibited; it should be marked inactive instead.
- An opening balance should create an auditable opening-balance adjustment transaction.

#### Acceptance criteria

- A valid account can be created with one or more currencies.
- The account is linked to the authenticated user's self `Person`; requests containing an owner identifier are rejected.
- The system rejects multiple primary currencies.
- Both supported account types use the same transaction and balance rules.
- Opening balances are visible in transaction history as adjustments.
- Deactivating a currency preserves its historical transactions.

### 8.10 Account details

#### Information displayed

- Account metadata.
- Account type and category.
- Account status.
- Supported currencies.
- Primary currency.
- Current balance for each currency.
- Recent transactions.

#### Actions

- Add transaction.
- Transfer money.
- Edit account.
- View all account transactions.
- Deactivate or close account.

### 8.11 Category management

#### Information displayed

- Category name.
- Income or expense type.
- System or user-created origin.
- Active status.
- Number of associated transactions.

#### Actions

- Add category.
- Edit a user-created category.
- Deactivate a user-created category.

#### Business rules

- A category is either `income` or `expense`.
- An expense category cannot be used by an income transaction and vice versa.
- Categories used by transactions should be deactivated instead of deleted.
- System categories are available to all users and cannot be modified by regular users.
- User-created categories are visible only to their owner.
- Duplicate active category names of the same type should be prevented for the same user.

## 9. Core financial rules

### 9.1 Balance calculation

Transactions should be the source of truth.

For asset accounts:

```text
Current balance = income + transfer-in + increase adjustments - expenses - transfer-out - decrease adjustments
```

- A user must not directly overwrite a current balance.
- A balance correction must create an adjustment transaction.
- Deleted transactions must be excluded from calculations.
- Balance calculations must operate independently for each account and currency.
- Transactional and savings account balances may be negative in the MVP; writes must not be rejected solely because the resulting balance is below zero.

### 9.2 Transaction amounts and direction

- Store transaction amounts as positive values.
- Income, expense, and transfer direction follows the transaction type. Adjustments use a separate required `adjustmentDirection` field.
- Supported internal types should include:
  - `income`
  - `expense`
  - `transfer_in`
  - `transfer_out`
  - `adjustment`
- Category type alone must not determine transaction direction.
- Adjustments do not contribute to income, expense, or spending-by-category totals.

### 9.3 Multi-currency behavior

- Store every transaction in its original currency.
- Require the transaction currency to be enabled for the selected account.
- Calculate an independent balance for every account-currency pair.
- Do not add values from different currencies without conversion.
- In the MVP, display totals grouped by currency.
- Cross-currency transfers must store both source and destination values.

### 9.4 Monetary precision

- Monetary amounts should use fixed-precision decimal types, not floating-point values.
- Transactions should support the database precision defined by the domain, currently `decimal(19,4)`.
- Input and display should respect `Currency.decimal_places`.
- Exchange rates should use sufficient precision, currently `decimal(20,10)`.
- Rounding rules must be consistent and documented before automatic conversion is implemented.

### 9.5 Deletion and historical integrity

- Financial records should normally use soft deletion.
- Deleted transactions no longer affect balances or reports.
- Accounts, currencies, and categories referenced by historical transactions should be deactivated rather than physically deleted. The self `Person` remains linked to the user and is not managed as a deletable MVP resource.
- Closing an account does not erase its history.
- The system should retain audit timestamps for creation, updates, and deletion.

## 10. MVP data model

The [MVP ERD](entity-relationship-diagram.mmd) represents the entities required for this release. It uses lookup tables for allowed types and statuses; the constraints below remain required even where a relationship alone cannot express them.

### 10.1 Transaction type

`Transaction` stores a type independent from the category and an adjustment direction when applicable:

```text
string type "income | expense | transfer_in | transfer_out | adjustment"
string adjustmentDirection "increase | decrease; required only for adjustment"
```

`categoryId` is nullable because transfers and some adjustments do not require a category. The ERD stores positive transaction amounts as `decimal(19,4)`; balance direction comes from type or `adjustmentDirection`.

### 10.2 Transfer entity

`Transfer` connects the two financial movements:

```text
Transfer {
    int id PK
    int userId FK
    decimal exchange_rate "decimal 20,10, nullable"
    timestamp transfer_date
    string description "varchar 300, nullable"
    text notes "nullable"
    timestamp created_at
    timestamp updated_at
    timestamp deleted_at
}
```

`Transaction` has a nullable `transferId` foreign key. Each active transfer must have exactly one `transfer_out` and one `transfer_in` transaction.

The source and destination values are represented by the two linked transactions. Cross-currency transfers may also require explicitly persisted source and destination amounts if the chosen implementation cannot reliably reconstruct them.

### 10.3 User-specific categories

`Category` includes:

```text
int userId FK "nullable; null for system category"
boolean is_system "default false"
string status "active | inactive"
```

### 10.4 Person and account status

The self `Person` remains active throughout the MVP. The schema retains `Person`'s `active | inactive` status for future people management. `Account` has:

```text
string status "active | inactive | closed"
```

Business status is different from `deleted_at`. A closed account must remain available for financial history.

### 10.5 Opening balances

Create an `adjustment` transaction for each nonzero opening balance. A positive opening balance uses `increase`; a negative opening balance uses `decrease` with the absolute value stored as the positive transaction amount. This preserves an auditable history and avoids maintaining a mutable opening-balance field.

### 10.6 Constraints and indexes

Recommended database constraints include:

- Unique `app_user.email` and `app_user.username`; unique `user_identity(issuer, subject)`. An `app_user` may have multiple active identities during provider migration.
- Unique `Currency.code`.
- Unique `(AccountCurrency.accountId, AccountCurrency.currencyId)`.
- A transaction's `(accountId, currencyId)` must reference an existing account-currency pair; new transactions require that pair to be active.
- At most one active primary currency per account.
- Positive transaction amounts.
- `adjustmentDirection` must be `increase` or `decrease` exactly when the transaction type is `adjustment` and null otherwise.
- Income and expense transactions require a compatible category; transfer movements have no category.
- A transfer movement must reference a transfer; each active transfer must have one `transfer_out` and one `transfer_in` movement.
- A system category has no owner; a user category belongs to exactly one user.
- Valid enumerated statuses and types.
- Indexes on transaction account, currency, category, type, and date fields.
- Composite index supporting transaction queries by account and date.
- Composite index supporting authorization queries from person to user.

## 11. Non-functional requirements

### 11.1 Security

- Validate access tokens from configured OIDC issuers on protected APIs, including signature, issuer, audience, and expiration.
- Accept API access tokens from the `Authorization: Bearer` header; do not use ID tokens to authorize API requests.
- Enforce record ownership on every backend operation.
- Do not accept an ownership ID without verifying it.
- Do not store credentials or identity provider secrets in client code.
- Validate and sanitize all user inputs.
- Use secure transport for all network communication.
- Log security-relevant failures without logging tokens or unnecessary financial details.

### 11.2 Reliability and consistency

- Transfer movements must be saved atomically.
- Financial writes should use database transactions.
- Retried requests must not create duplicate financial transactions.
- Balance and report queries must use the same transaction inclusion rules.

### 11.3 Performance

- Transaction lists must support pagination.
- Common filters should be backed by appropriate indexes.
- Dashboard calculations should remain responsive for a user with several years of transactions.
- Expensive aggregates may be cached later, but cached values must be invalidated after financial changes.

### 11.4 Accessibility and usability

- Forms must have visible labels and accessible validation messages.
- All core actions must be keyboard accessible.
- Color must not be the only indicator of income, expense, status, or errors.
- Currency codes must appear wherever a monetary amount could be ambiguous.
- Destructive actions must require confirmation and explain their financial effect.

### 11.5 Observability

- Record application errors with a traceable request identifier.
- Monitor authentication failures, transaction-write failures, and transfer rollbacks.
- Track onboarding completion without capturing sensitive financial values in analytics.

## 12. Empty, loading, and error states

Every main screen should define:

- A loading state.
- An empty state with a clear next action.
- A recoverable error state with retry behavior.
- A not-found state.
- An unauthorized state.

Examples:

- No accounts: prompt the user to create their first account.
- No transactions: prompt the user to add income, an expense, or an opening balance.
- Missing self `Person` after profile completion: show a recoverable error; do not offer account creation until the profile is repaired.
- Failed transfer: explain that no balances were changed.

## 13. MVP success criteria

The MVP is functionally complete when:

- A new user can register, complete onboarding, and log in again.
- Profile completion creates exactly one self `Person`, and the user can manage multiple accounts assigned to it.
- An account can support multiple currencies with exactly one primary currency.
- A user can record income, expenses, transfers, and adjustments.
- Account-currency balances are calculated correctly from transaction history.
- Transfers do not inflate income or expenses.
- Adjustments do not inflate income or expenses, and negative asset balances are supported.
- Users cannot access each other's data.
- Account, currency, category, and date filters work correctly.
- Closing or deactivating records preserves historical reporting.
- The main flows work on desktop and mobile-sized screens.

## 14. Implementation work breakdown

This section separates the product requirements into backend and frontend deliverables. Shared contracts must be agreed before either side treats an integration as complete.

### 14.1 Backend workstream

The backend owns authentication validation, authorization, financial rules, persistence, atomic operations, and stable API contracts.

BE-05 (People management) is deferred to [SpendSense Future Features](spendsense-future-features.md#5-people-management); its ID is reserved so the remaining work-item IDs stay stable.

#### BE-01: Application foundation

- Create the backend application structure and environment configuration.
- Configure database connectivity and migrations.
- Define a consistent API response and error format.
- Add request validation.
- Add structured application logging and request identifiers.
- Add health and readiness endpoints.
- Configure automated unit and integration test execution.

**Done when:** the service can start in each environment, connect to the database, run migrations, expose health status, and return standardized validation and server errors.

#### BE-02: OIDC integration and local profiles

- Configure Auth0 as the MVP OIDC issuer and register SpendSense as an API audience so Auth0 issues JWT access tokens for this API.
- Validate each Bearer access token's signature, issuer, audience, and expiration using the configured issuer's discovery metadata and signing keys. Resolve the local user by issuer+subject, never by client-provided `userId` or email alone.
- On the first protected request for an unknown issuer+subject, obtain email through OIDC UserInfo using the access token and verify the returned subject matches the validated access token. Do not read or persist an Auth0 username.
- Atomically create a pending `app_user` and `user_identity` with that valid email. A missing email returns a provider-profile error; a duplicate email returns HTTP 409 without linking identities. For an existing identity, return the saved local profile without a UserInfo request.
- `GET /v1/me/profile` returns the persisted user, `needs_profile` or `complete`, and exactly the missing required fields. Authenticated `POST /v1/me/profile` fills only null username, first name, and last name and creates one linked self `Person` in the same transaction. Email cannot be edited in this request.
- The self `Person` is active and is not editable or deactivatable through people management in the MVP.
- Email and username are individually case-insensitive unique; issuer and subject are unique together. A duplicate username returns HTTP 409. Every other protected request checks completeness and returns JSON `403 profile_required` for a pending user without a redirect. The frontend chooses navigation.
- Reject inactive identities with HTTP 401 and never reactivate them through login.
- Do not persist passwords, provider tokens, `display_name`, `last_login_at`, or raw claims in the database. Do not copy the provider `name` claim into the first-person name.
- Provide authenticated profile GET and POST endpoints for reading and completing the persisted account. First and last names come from the user, not provider claims.
- Ensure authentication secrets remain server-side.

**Done when:** a valid issuer+subject maps consistently to one `app_user` and `user_identity`, and unauthenticated or invalid requests cannot access protected endpoints.

#### BE-03: Authorization and ownership enforcement

- Implement reusable authorization checks following `app_user -> Person -> Account -> Transaction`.
- Derive the active user from the token instead of accepting `userId` from the client.
- Apply ownership checks to reads, creates, updates, and deletes.
- Return a consistent not-found or forbidden response without exposing another user's financial data.
- Add tests that attempt cross-user access for every protected resource.

**Done when:** no protected resource can be accessed or mutated with an identifier owned by a different user.

#### BE-04: Reference data

- Implement currency retrieval.
- Seed supported currencies, including code and decimal places.
- Implement account-type retrieval.
- Seed only transactional and savings account types for the MVP.
- Decide whether administrators or deployments manage reference data.

**Read-only endpoints (completed authenticated users):**

- `GET /v1/currencies`
- `GET /v1/account-types`

The currency and account-type rows are shared reference data with no user owner, but both
routes require a valid access token, active local identity, and complete profile. The
API exposes no reference-data write route. Deployments maintain the rows with migrations;
the initial supported currency codes are MXN, USD, and EUR (two decimal places each),
and the only MVP account types are Transactional and Savings.

**Done when:** the frontend can retrieve stable currency and account-type options without embedding domain reference data in the client.

#### BE-06: Category management

- Seed system income and expense categories.
- List system categories and the user's categories together.
- Create, update, deactivate, and reactivate user categories.
- Prevent regular users from changing system categories.
- Enforce category type compatibility with transaction type.
- Define and enforce the agreed duplicate-name behavior.
- Preserve categories referenced by historical transactions.

**Suggested endpoints:**

- `GET /categories`
- `POST /categories`
- `PATCH /categories/{categoryId}`
- `POST /categories/{categoryId}/deactivate`
- `POST /categories/{categoryId}/reactivate`

**Done when:** income and expense categories are correctly isolated, validated, and available for transaction creation.

#### BE-07: Account management

- Create, list, retrieve, update, deactivate, reactivate, and close accounts.
- Resolve the authenticated user's active self `Person` on the server and assign it as the account owner. Reject client-supplied owner identifiers.
- Validate the selected account type.
- Allow only the MVP transactional and savings account types.
- Support filters by account category, currency, and status.
- Return account metadata together with enabled currencies and their balances.
- Preserve closed accounts for historical reporting.

**Suggested endpoints:**

- `GET /accounts`
- `POST /accounts`
- `GET /accounts/{accountId}`
- `PATCH /accounts/{accountId}`
- `POST /accounts/{accountId}/deactivate`
- `POST /accounts/{accountId}/reactivate`
- `POST /accounts/{accountId}/close`

**Done when:** accounts are persisted atomically and ownership, type, and status rules are enforced.

#### BE-08: Account currencies and opening balances

- Add one or more currencies during account creation.
- Require exactly one active primary currency.
- Change the primary currency safely.
- Add and reactivate account currencies.
- Deactivate currencies without deleting transaction history.
- Prevent deactivation when it would leave the account without an active currency.
- Prevent an inactive currency from being used by new transactions.
- Create an auditable increase or decrease adjustment for each nonzero opening balance, according to its sign.
- Calculate a separate balance for each account-currency combination.

**Suggested endpoints:**

- `POST /accounts/{accountId}/currencies`
- `PATCH /accounts/{accountId}/currencies/{currencyId}`
- `POST /accounts/{accountId}/currencies/{currencyId}/make-primary`
- `POST /accounts/{accountId}/currencies/{currencyId}/deactivate`

**Done when:** an account always has at least one active currency, exactly one active primary currency, and correct independent balances.

**Agreed BE-08 API and lifecycle policy:** Account creation requires distinct
`currencies` with exactly one `is_primary: true`. Openings are optional plain
decimal strings; `opening_balance_at` is an optional RFC3339 timestamp with an
offset, defaulting to server UTC. First-time additions may include an opening;
reactivation accepts only `status: active` and never repeats the opening.
Deactivate only a non-primary zero-balance position while another currency remains
active; switch primary explicitly first. Configuration is allowed on inactive
accounts, while closed accounts are read-only. Non-retired reference currencies
are required for addition/reactivation. Responses include active/inactive positions
and exact balances; `currency_id` filtering matches active positions. Existing
metadata-only accounts require an explicit clean-development-database transition;
BE-08 migrations fail rather than deleting data or guessing currencies.

The opening ledger foundation stores an `is_opening_balance` audit marker and
permits at most one opening adjustment per pair, including soft-deleted entries.
Public transaction/history APIs arrive in BE-09; transfer types arrive in BE-10.


#### BE-09: Income, expense, and adjustment transactions

- Create, list, retrieve, update, and soft-delete transactions.
- Support `income`, `expense`, and `adjustment` types.
- Store positive monetary amounts; require and persist `adjustmentDirection` for adjustments, and derive other balance effects from transaction type.
- Allow a transaction to produce a negative asset-account balance.
- Validate account ownership and status.
- Validate that the selected currency is active for the account.
- Validate that income and expense categories have a compatible type.
- Allow a nullable category only for types that do not require one.
- Recalculate financial results correctly after updates and deletion, including a changed adjustment direction.
- Support pagination, sorting, and the MVP's combined filters.
- Protect writes from accidental duplication through an agreed idempotency strategy.

**Suggested endpoints:**

- `GET /transactions`
- `POST /transactions`
- `GET /transactions/{transactionId}`
- `PATCH /transactions/{transactionId}`
- `DELETE /transactions/{transactionId}`

**Done when:** all transaction mutations produce the expected account-currency balance and deleted transactions no longer affect reports.

**BE-09 contract resolution (2026-11-12):** use `/v1/transactions` routes and snake_case JSON (`adjustment_direction` maps to the conceptual `adjustmentDirection`). Creates require a durable per-user `Idempotency-Key`; retries return the original creation snapshot and conflicting content returns 409. Ordinary financial writes require active accounts/self Person and active old/new currency positions. Opening entries are visible but read-only; correct them with a new adjustment. Adjustments are uncategorized; income/expense require compatible categories. Ordinary rows may change type/account/currency through atomic resulting-state validation. PATCH omission retains fields; explicit null clears only category/direction/notes. History uses combined instant filters (`from` inclusive, `to` exclusive, RFC3339 offsets), deterministic date/ID sorting, limit 1–100/default 50 and nonnegative offset/default 0. Offset pages may shift during concurrent mutations. Stored UTC instants do not resolve BE-11 reporting timezone. See README Transactions for the full wire/error/replay contract.


#### BE-10: Transfers

- Implement the `Transfer` entity and linked transaction movements.
- Validate source and destination accounts and currencies.
- Reject transfers between the same account and currency position where they have no meaningful effect.
- Create `transfer_out` and `transfer_in` movements atomically.
- Support same-currency and cross-currency transfers.
- Store the exchange rate and both monetary effects when currencies differ.
- Update or delete both movements atomically.
- Exclude transfer movements from income and expense reporting.
- Implement idempotency to prevent a retried request from duplicating a transfer.

**Suggested endpoints:**

- `POST /transfers`
- `GET /transfers/{transferId}`
- `PATCH /transfers/{transferId}`
- `DELETE /transfers/{transferId}`

**Done when:** a failed operation never leaves only one transfer movement and successful transfers affect both balances exactly once.

**BE-10 contract resolution (2026-11-13):** `/v1/transfers` POST and
`/v1/transfers/{transferId}` GET/PATCH/DELETE use snake_case JSON. Both positive
amounts and a positive decimal-string `exchange_rate` are required. Rate direction
is destination units per source unit; destination amount must reconcile using
half-up rounding to destination precision. Same-currency amounts are equal with
rate 1; the two sides must not be the same account and currency. Creates require durable per-user, transfer-scoped
`Idempotency-Key` receipts with original-snapshot replay. Both movements are atomic
and exposed in history with `transfer_id`; ordinary transaction mutations reject
them. PATCH merges fields, clearing only nullable description/notes with null.
See README Transfers for the complete contract.

#### BE-11: Dashboard and reporting queries

- Return balances grouped by account and currency.
- Return income and expenses for a date range.
- Return expenses grouped by category.
- Return recent transactions.
- Support account, currency, and date filters.
- Exclude soft-deleted transactions.
- Exclude transfers from income and expense totals.
- Exclude adjustments from income and expense totals while including them in balances.
- Apply a documented timezone to reporting boundaries.
- Avoid consolidated currency totals until a conversion policy is implemented.

**Suggested endpoint:**

- `GET /dashboard/summary`

**Done when:** dashboard totals reconcile with the underlying transaction list for the same filters.

**BE-11 contract resolution (2026-11-13):** `GET /v1/dashboard/summary` accepts
combined `account_id`, `currency_id`, `from`, `to`. UTC RFC3339 instant boundaries
are inclusive/exclusive respectively. Current active account/currency balances
use lifetime history; period totals, category spending and ten recent transactions
use date filters and preserve inactive/closed historical records. All components
share one repeatable-read snapshot. Money remains decimal strings grouped by
currency. See README Dashboard. Category responses now include caller-scoped live
`transaction_count`.

#### BE-12: Database constraints and performance

- Implement all required foreign keys and uniqueness constraints.
- Enforce positive transaction amounts.
- Enforce that `adjustmentDirection` is present only for adjustments and has an allowed value.
- Enforce valid status and type values.
- Enforce category-ownership, category-type, transfer-link, and account-currency-pair rules.
- Enforce one account-currency pair per account and currency.
- Enforce one active primary currency per account using the database strategy supported by the chosen database.
- Index transaction account, currency, category, type, and date fields.
- Add composite indexes for account/date queries and ownership traversal.
- Measure dashboard and transaction-list query performance with representative data.

#### BE-13: Backend test coverage

- Unit-test financial calculation and validation rules.
- Integration-test repositories and endpoints.
- Test authorization with at least two distinct users.
- Test transaction create, edit, and delete balance effects.
- Test increase and decrease adjustments, changes to their direction, negative resulting balances, and their exclusion from income and expense reports.
- Test transfer rollback and idempotency.
- Test decimal precision and currency decimal-place validation.
- Test filters, sorting, and pagination.
- Test soft-deletion and historical integrity.

### 14.2 Frontend workstream

The frontend owns the user experience, navigation, forms, client-side validation, accessible feedback, and integration with backend contracts. Client validation improves usability but never replaces backend validation.

FE-05 (People list and form) is deferred with BE-05; its ID is reserved so the remaining work-item IDs stay stable.

#### FE-01: Application foundation and design system

- Create the frontend application structure and environment configuration.
- Configure routing and protected layouts.
- Establish reusable typography, spacing, color, button, input, modal, table, badge, and card components.
- Implement responsive navigation for desktop and mobile.
- Create standard loading, empty, error, not-found, and unauthorized states.
- Configure API client behavior and standardized error handling.
- Configure frontend unit and component tests.

**Done when:** authenticated screens can use a consistent responsive shell and shared interface components.

#### FE-02: OIDC authentication experience

- Integrate Auth0 Universal Login for the MVP through the OIDC authorization-code flow with PKCE. Keep issuer, client, and API audience settings configurable.
- Add sign-up, log-in, log-out, and password-recovery entry points.
- Handle the authentication callback, request `openid profile email`, and acquire an access token for the SpendSense API.
- Send the access token in the `Authorization: Bearer` header on protected API requests; keep browser tokens in memory and never place them in URLs.
- Protect authenticated routes.
- Reacquire a valid access token after refresh or expiration and redirect safely if authentication is required.
- Load the local application profile after authentication.
- Load the persisted pending user from `GET /v1/me/profile` after first protected use. Display its email without editing it and collect missing username, first name, and last name through `POST /v1/me/profile`. Show email and username conflicts and provider-email errors.
- Navigate to profile completion after `needs_profile` or JSON `403 profile_required`; the API does not redirect. Never fill names from the Auth0 email or name claim.

**Done when:** users can complete the full authentication lifecycle and cannot open protected screens without a valid session.

#### FE-03: Onboarding flow

- Build a step-based onboarding experience.
- Use the self `Person` created at profile completion as the account owner; do not derive its names from Auth0 claims.
- Collect only missing required local profile fields.
- Collect first-account information.
- Allow multiple currency selection.
- Require one primary currency.
- Collect optional opening balances.
- Show progress and allow safe backward navigation.
- Redirect to the dashboard after successful completion.
- Recover gracefully if one of the onboarding resources already exists.

**Done when:** a new user can reach a useful dashboard without navigating through separate management screens.

#### FE-04: Dashboard

- Display account balances grouped by currency.
- Display period income and expenses.
- Display spending by category.
- Display recent transactions.
- Add date, account, and currency filters.
- Keep filters synchronized across dashboard components.
- Clearly label every monetary amount with its currency.
- Implement helpful empty and error states.
- Avoid presenting a combined multi-currency total as if it were directly comparable.

**Done when:** dashboard values respond consistently to filters and users can navigate from summaries to relevant transactions or accounts.

#### FE-06: Category management

- Build income and expense category views.
- Visually distinguish system and user categories.
- Build add and edit forms.
- Add deactivate and reactivate actions.
- Prevent editing controls from appearing for system categories.
- Use active compatible categories in transaction forms.

**Done when:** users can manage personal categories without confusing them with immutable system categories.

#### FE-07: Accounts list

- Display name, alias, type, currencies, balances, and status.
- Add account type, currency, and status filters.
- Support navigation to account details and filtered transactions.
- Add create-account action.
- Add empty, loading, and error states.
- Ensure balances in different currencies remain visibly separate.

**Done when:** users can find an account quickly and see its important financial state without opening it.

#### FE-08: Add and edit account form

- Collect name, alias, account type, currencies, primary currency, opening balances, and status where applicable.
- Load currencies and account types from the backend.
- Support multiple currency selection.
- Require exactly one primary currency.
- Offer only transactional and savings account types.
- Explain that opening balances create financial-history entries.
- Prevent category selection because transaction categories do not belong to accounts.
- Handle field-level backend validation errors.

**Done when:** the form creates and updates valid accounts while making currency and account-type rules understandable.

#### FE-09: Account details

- Display account metadata and status.
- Display account type.
- Display supported currencies and identify the primary currency.
- Display a separate balance for each currency.
- Display recent account transactions.
- Add actions for transaction creation, transfer, editing, closing, and viewing all transactions.
- Add confirmation and explanation for deactivate or close actions.

#### FE-10: Transaction list

- Build a paginated or incrementally loaded transaction table or list.
- Display date, description, type, account, category, amount, and currency.
- Visually distinguish income, expense, transfer, and adjustment entries without relying only on color.
- Implement date, type, account, currency, and category filters.
- Preserve filters when opening and returning from a transaction.
- Add edit and delete actions.
- Confirm deletion and explain that balances will change.

**Done when:** users can locate transactions reliably and understand each transaction's financial effect.

#### FE-11: Add and edit transaction form

- Let the user choose income, expense, transfer, or adjustment.
- Load accounts available to the authenticated user.
- Update currency options after account selection.
- Default to the account's primary currency.
- Update category options after transaction-type selection.
- Require compatible categories for income and expense.
- Hide category for transfer and adjustment when appropriate.
- Validate required fields and positive amounts.
- Format amounts using currency decimal places.
- Display field-level and form-level errors.
- Explain adjustment behavior and require an adequate description.
- Require an increase/decrease choice for adjustments and show whether the amount will be added or subtracted before saving.

**Done when:** the form prevents obvious invalid combinations and accurately reflects backend validation errors.

#### FE-12: Transfer form

- Build source and destination account selectors.
- Filter source and destination currencies based on each account.
- Prevent invalid same-account selections.
- Support same-currency and cross-currency transfers.
- Collect both source and destination amounts when currencies differ.
- Display or collect the exchange rate according to the agreed API contract.
- Preview the balance effect before confirmation.
- Prevent duplicate submissions while a transfer is being saved.
- Explain clearly when a failed transfer changed no balances.
- Display linked transfer details as one user-facing operation.

**Done when:** the user understands what leaves one account, what reaches the other, and which exchange rate is being applied.

#### FE-13: Accessibility and responsive behavior

- Ensure all forms have programmatic and visible labels.
- Ensure interactive controls are keyboard accessible.
- Manage focus after modal actions and validation failures.
- Use text or icons in addition to color for transaction direction and status.
- Test the main workflows at mobile and desktop widths.
- Ensure tables have a usable small-screen alternative.
- Announce asynchronous success and failure messages accessibly.

#### FE-14: Frontend test coverage

- Unit-test formatting, validation, and financial display helpers.
- Component-test forms and dynamic fields.
- Test protected-route behavior.
- Test empty, loading, error, and success states.
- Test account currency and primary-currency interactions.
- Test adjustment direction controls and negative balance display.
- Test MVP filter combinations and pagination behavior.
- Test prevention of duplicate transfer submissions.
- Add end-to-end tests for onboarding, account creation, transaction creation, and transfers.

### 14.3 Shared frontend and backend contracts

These items require agreement between both workstreams before implementation is considered complete.

| Contract | Agreement required |
| --- | --- |
| Authentication | Auth0 API audience, issuer, OIDC email claim, token expiration and reacquisition, and local profile completion trigger |
| Error responses | Error code, message, field errors, request identifier, and HTTP status usage |
| Dates and time | ISO 8601 representation, user timezone, storage timezone, and reporting boundaries |
| Money | Decimal serialization as strings, accepted precision, display rules, and rounding |
| Pagination | Cursor or page strategy, page size, sorting, and response metadata |
| Filtering | Query-parameter names, supported combinations, and default behavior |
| Soft deletion | Whether deleted resources return `404`, how restoration works, and historical visibility |
| Status values | Exact account, currency, and category status enums |
| Transaction types | Exact enum values, which types require categories, and the required increase or decrease adjustment direction |
| Transfers | Request model, exchange-rate direction, source and destination amounts, and idempotency key |
| Balances | Whether returned as account aggregates, account-currency resources, or both |
| Reference data | Whether currencies and account types are seeded and how inactive values are represented |

### 14.4 Recommended implementation order

Frontend and backend work can overlap after the shared contracts for a feature have been agreed.

| Sequence | Backend | Frontend | Dependency or outcome |
| --- | --- | --- | --- |
| 1 | BE-01 to BE-03 | FE-01 and FE-02 | Secure application foundation |
| 2 | BE-04; self `Person` in BE-02 | FE-03 | Reference data, self profile, and onboarding foundation |
| 3 | BE-06 | FE-06 | Category management available before transaction forms |
| 4 | BE-07 and BE-08 | FE-07 to FE-09 | Complete account and multi-currency workflow |
| 5 | BE-09 | FE-10 and FE-11 | Income, expense, and adjustment tracking |
| 6 | BE-10 | FE-12 | Atomic same-currency and cross-currency transfers |
| 7 | BE-11 | FE-04 | Dashboard backed by real transaction data |
| Continuous | BE-12 and BE-13 | FE-13 and FE-14 | Performance, accessibility, and quality |

### 14.5 Feature completion rule

A feature is not complete when only its frontend or backend portion is finished. A feature is complete when:

- The shared API contract is documented and implemented.
- Backend validation, authorization, and persistence are tested.
- The frontend supports loading, empty, success, validation, and failure states.
- Frontend and backend behavior has been integrated in a deployed test environment.
- Acceptance criteria from the relevant product screen have passed.
- Financial results reconcile before and after create, update, and delete operations.

### 14.6 Backend repository verification (2026-11-13)

BE-10 and BE-11 are implemented alongside the existing BE-01–04 and BE-06–09.
BE-12 constraints/indexes and BE-13 automated coverage now include transfers,
report reconciliation, category counts, ownership, concurrency, rollback, precision,
and representative query measurements. BE-05 remains explicitly deferred.
Backend tests do not establish the frontend/deployed feature-completion criteria
in section 14.5. Live Auth0 tenant configuration and deployed end-to-end validation
remain external release checks.

## 15. MVP delivery sequence

These are implementation increments within one MVP release. The release is complete only when all increments and the success criteria above are satisfied.

1. Secure foundation: OIDC authentication, local profile, ownership checks, reference data, and onboarding.
2. Core records: transactional and savings accounts owned by the self `Person`, account currencies, opening balances, and categories.
3. Money movement: income, expense, adjustment, and atomic same-currency and cross-currency transfers.
4. Understanding: transaction history with basic filters and a dashboard with balances, period income and expenses, and spending by category.
5. Release validation: reconciliation, authorization, accessibility, mobile usability, and end-to-end tests.

See [SpendSense Future Features](spendsense-future-features.md) for work after the MVP.

## 16. Open MVP decisions

Resolve these before implementing the affected behavior:

1. Resolved: profile completion collects first and last names and creates one linked self `Person` before account onboarding.
2. How should refunds and reimbursements be represented in the MVP?
3. Resolved (BE-08): reactivate on active/inactive, non-closed accounts when the reference currency is available; preserve history/balance and never create a second opening adjustment.
4. Resolved (BE-06): income seeds Salary, Freelance, Investments, Other income; expense seeds Housing, Food, Transportation, Utilities, Healthcare, Entertainment, Other expense.
5. Resolved (BE-06): prohibit duplicate active personal names case-insensitively after trimming, per user and type.
6. Resolved (BE-11, 2026-11-13): UTC reporting boundaries; APIs accept explicit RFC3339 offsets, inclusive `from` and exclusive `to`.
7. Resolved (BE-10, 2026-11-13; revised 2027-01-02): a user may exchange currencies within the same account. Only the same account with the same currency is rejected, because such a transfer moves nothing.

## 17. Data-model reference

The [ERD](entity-relationship-diagram.mmd) shows the MVP model. It contains transactional and savings accounts, their currencies, categories, transfers, and transactions. Specialized account details and statements are tracked in [SpendSense Future Features](spendsense-future-features.md) and are omitted from the MVP ERD.

## 18. Credit-card extension requirements reference

The implemented backend credit-card extension is documented in [Credit cards, installments, and monthly payments](docs/proposals/credit-card-installments.md) and tracked as F-09 in [Future Features](spendsense-future-features.md#23-credit-accounts-installments-and-statements). This reference records agreed extension requirements without promoting the entire draft card design into the committed MVP scope.

**Credit-limit decision (2026-11-13):** provide informational credit-limit and available-credit tracking with a nonblocking purchase warning. Both regular and installment purchases consume credit for their full purchase amount; actual payments release credit. If a purchase would exceed the configured limit, show its projected excess and offer **Go back** or **Record anyway**. Go back preserves only the unsaved form; Record anyway records the valid purchase normally. Do not reject solely for exceeding the limit. No configured limit means no warning; exactly reaching the limit is not exceeding it. Limits, projected effects, concurrency behavior, API examples, and acceptance scenarios are defined in the extension proposal.

This decision does not authorize implementation or settle the remaining statement, refund, onboarding, and billing-calendar design questions.

**Backend implementation status (2026-11-15):** card setup/limits, full-price installment purchases, immutable statements, partial payments/manual allocations, next-obligation summary and due-month forecast are implemented and covered by 126 backend tests. [Checked frontend examples](docs/fixtures/credit-card-contracts.json) and README/OpenAPI define final fields. This extension leaves the historical committed-MVP boundaries above intact. Frontend/deployed integration is pending; refunds/imports/calendar changes and other deferred card behaviors remain excluded.
