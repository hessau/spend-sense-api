# SpendSense Product Requirements Document

**Status:** Draft  
**Product:** SpendSense  
**Document type:** Product Requirements Document (PRD)  
**Initial release:** MVP  

## 1. Product overview

SpendSense is a personal and household finance-tracking system. It allows an authenticated user to manage people, financial accounts, multiple currencies, and transactions in one place.

The product should help users understand:

- How much money they have and owe.
- Where their money comes from.
- Where their money goes.
- Which person owns each account.
- How balances change over time.
- How spending is distributed by category, account, person, and currency.

## 2. Product goals

The initial version of SpendSense should allow a user to:

1. Register and authenticate securely using Auth0.
2. Create and manage people whose finances they track.
3. Create accounts associated with those people.
4. Enable one or more currencies for each account.
5. Record income, expenses, transfers, and balance adjustments.
6. See account balances and transaction history.
7. Understand basic income and spending patterns.

## 3. Product assumptions

- Auth0 manages credentials, authentication, password recovery, and optional email verification.
- SpendSense never stores user passwords.
- One authenticated user may manage multiple people.
- A `Person` is a financial profile, not necessarily another authenticated user.
- Every account belongs to one person.
- An account may support multiple currencies.
- One active currency must be designated as the account's primary currency.
- Transactions are the source of truth for balances.
- The MVP is based on manual data entry and does not include bank integrations.
- Collaborative household access is outside the MVP scope.

## 4. MVP scope

### 4.1 Authentication

- Sign up.
- Log in.
- Log out.
- Recover a forgotten password.
- Verify an email address if enabled in Auth0.
- Create or update the local `app_user` record after successful authentication.
- Protect all finance-related routes and APIs.

### 4.2 People

- Create a person.
- View the user's people.
- Edit a person.
- Deactivate a person.
- View the accounts associated with a person.

### 4.3 Accounts

- Create an account.
- View all accounts.
- View account details.
- Edit an account.
- Deactivate or close an account.
- Assign the account to a person.
- Select an account type.
- Enable one or more currencies.
- Select one primary currency.
- Record an opening balance for each enabled currency.
- Capture fields that depend on the selected account type.

### 4.4 Transactions

- View transactions.
- Create income and expense transactions.
- Edit a transaction.
- Delete or archive a transaction.
- Filter and search transactions.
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
- Filter financial summaries by date, person, account, and currency.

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
- Advanced credit-statement reconciliation.
- Tax reporting.

## 6. Roles and authorization

### 6.1 Authenticated user

The authenticated user can manage only records that belong to them directly or indirectly.

Ownership chain:

```text
User -> Person -> Account -> Transaction
```

### 6.2 Authorization rules

- A user must not access another user's people.
- A user must not access accounts belonging to another user's people.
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
- People
- Categories
- Profile or settings
- Log out

## 8. Functional requirements by screen

### 8.1 Sign-up screen

Auth0 Universal Login should provide this screen unless a product requirement later justifies a custom authentication interface.

#### Fields

- Email.
- Password.
- Password confirmation, if required by the selected Auth0 flow.
- Display name, optional.

#### Behavior

- Validate the email format.
- Apply the configured Auth0 password policy.
- Prevent duplicate provider identities where applicable.
- Request email verification if enabled.
- Create one `app_user` and one `user_identity` after the first successful authentication.
- Redirect a new user to onboarding.
- Display understandable authentication errors.

#### Acceptance criteria

- A visitor can register with valid credentials.
- A local user is created no more than once for the same provider and subject.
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
- A successful login sets the HttpOnly provider access-token cookie and redirects the user to the dashboard.
- An unauthenticated visitor cannot access protected screens or APIs.
- An authenticated user can log out and clear the access-token cookie.

### 8.3 New-user onboarding

The onboarding flow should help a new user create enough information to begin tracking finances.

#### Steps

1. Create a default person such as `Me`, or ask for the person's name.
2. Create the first account.
3. Select the account's type and supported currencies.
4. Select the primary currency.
5. Record an opening balance for each currency.
6. Open the dashboard.

```mermaid
flowchart TD
    A["Sign up with Auth0"] --> B["Create local user"]
    B --> C["Create default person"]
    C --> D["Create first account"]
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
- Optional assets, debts, and net-worth totals when a reporting-currency strategy is implemented.

#### Controls

- Date-range selector.
- Person filter.
- Account filter.
- Currency filter.
- Reporting-currency selector when consolidated conversion is supported.

#### Business rules

- Transfers must not count as income or expenses.
- Deleted transactions must not affect summaries.
- Results must include only the authenticated user's records.
- In the MVP, balances should be grouped by currency instead of automatically converted.
- If converted totals are introduced, the interface must distinguish original values from converted values and identify the applied exchange rate.

#### Acceptance criteria

- The user can see balances for every active account currency.
- The selected date range affects income, expense, and category summaries.
- Changing a filter updates all relevant dashboard components consistently.
- A transfer between the user's accounts does not change reported income or expenses.
- An empty state helps a user create their first account or transaction.

### 8.5 Transaction list

#### Information displayed

- Transaction date and time.
- Description.
- Transaction type.
- Account.
- Account owner.
- Category, when applicable.
- Original amount and currency.
- Converted amount, when applicable.

#### Filters

- Date range.
- Transaction type.
- Account.
- Person.
- Currency.
- Category.
- Minimum amount.
- Maximum amount.
- Text search over description and notes.

#### Actions

- Add transaction.
- Open transaction details.
- Edit transaction.
- Delete or archive transaction.
- Duplicate transaction.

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
- Exchange rate, if conversion is explicitly needed.

#### Dynamic behavior

- Show only currencies enabled for the selected account.
- Default to the account's primary currency.
- Show income categories for an income transaction.
- Show expense categories for an expense transaction.
- Hide the category field for transfers.
- Require an explanation or description for a balance adjustment.
- Store amounts as positive values; the transaction type determines their effect.

#### Validation

- Transaction type is required.
- Account is required.
- Currency is required.
- Amount must be greater than zero.
- Date is required.
- Category is required for income and expenses.
- The category type must match the transaction type.
- The currency must be active for the account.

#### Acceptance criteria

- Income increases the relevant account-currency balance.
- Expense decreases the relevant account-currency balance.
- Balance adjustment changes the balance and remains visible in the transaction history.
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

- The source and destination accounts must be different.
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

### 8.8 People list

#### Information displayed

- Name.
- Alias.
- Number of active accounts.
- Balances grouped by currency.
- Status.

#### Actions

- Add person.
- Edit person.
- View associated accounts.
- Deactivate person.

#### Business rules

- Each person belongs to exactly one authenticated user.
- A person with active accounts should be deactivated instead of permanently deleted.
- The application may create a default `Me` person during onboarding.

#### Acceptance criteria

- A user sees only their people.
- Selecting a person displays only that person's accounts.
- Deactivation does not delete historical accounts or transactions.
- A deactivated person cannot be selected for a new account unless reactivated.

### 8.9 Add or edit person

#### Fields

- Name.
- Alias, optional.

#### Validation and acceptance criteria

- Name is required.
- Alias is optional.
- The backend automatically associates the person with the authenticated user.
- The client cannot assign the person to a different user.
- Duplicate names are permitted because different family members may have the same name.

### 8.10 Accounts list

#### Information displayed

- Account name.
- Alias.
- Owner.
- Account type.
- Account category.
- Supported currencies.
- Balance per currency.
- Status.

#### Filters

- Person.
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

- The list shows only accounts associated with the authenticated user's people.
- Currency balances are not combined without an explicit conversion strategy.
- Filters can be combined.
- A closed account remains available for historical reporting.

### 8.11 Add or edit account

Transaction categories are not selected when creating an account. Categories describe transactions, while account types classify accounts.

#### General fields

- Account name.
- Alias, optional.
- Owner or person.
- Account type.
- Supported currencies.
- Primary currency.
- Opening balance for each supported currency.
- Account status.

#### Type-specific fields

| Account category | Additional fields |
| --- | --- |
| Transactional | No additional MVP fields |
| Savings | Monthly withdrawal limit; expected annual rate |
| Investment | Maturity date; expected annual rate |
| Credit | Annual interest rate; statement cut day; payment due day |
| Loan | Requires a future `LoanAccountDetail` definition; exclude from MVP unless modeled |

#### Business rules

- Account name is required.
- Owner is required and must belong to the authenticated user.
- Account type is required.
- At least one active currency is required.
- Exactly one active currency must be primary.
- The primary currency must be included among the enabled currencies.
- Type-specific fields appear only for compatible account types.
- Removing a currency with historical transactions is prohibited; it should be marked inactive instead.
- Changing an account type must not leave incompatible detail records.
- An opening balance should create an auditable opening-balance adjustment transaction.

#### Acceptance criteria

- A valid account can be created with one or more currencies.
- The system rejects an owner who does not belong to the user.
- The system rejects multiple primary currencies.
- The system creates the correct type-specific detail record.
- Opening balances are visible in transaction history as adjustments.
- Deactivating a currency preserves its historical transactions.

### 8.12 Account details

#### Information displayed

- Account metadata.
- Owner.
- Account type and category.
- Account status.
- Supported currencies.
- Primary currency.
- Current balance for each currency.
- Recent transactions.
- Type-specific information.
- Credit statements when applicable.

#### Actions

- Add transaction.
- Transfer money.
- Edit account.
- View all account transactions.
- Add a credit statement when supported.
- Deactivate or close account.

### 8.13 Category management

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
Current balance = opening adjustments + income + transfer-in - expenses - transfer-out + other adjustments
```

For credit accounts, the user-facing balance represents the amount owed:

```text
Amount owed = charges + fees + interest - payments - credits
```

- A user must not directly overwrite a current balance.
- A balance correction must create an adjustment transaction.
- Deleted transactions must be excluded from calculations.
- Balance calculations must operate independently for each account and currency.

### 9.2 Transaction amounts and direction

- Store transaction amounts as positive values.
- Store the direction separately in the transaction type.
- Supported internal types should include:
  - `income`
  - `expense`
  - `transfer_in`
  - `transfer_out`
  - `adjustment`
- Category type alone must not determine transaction direction.

### 9.3 Multi-currency behavior

- Store every transaction in its original currency.
- Require the transaction currency to be enabled for the selected account.
- Calculate an independent balance for every account-currency pair.
- Do not add values from different currencies without conversion.
- In the MVP, display totals grouped by currency.
- Cross-currency transfers must store both source and destination values.
- If consolidated reporting is added, the system must record or retrieve the conversion rate, its effective date, and its source.

### 9.4 Monetary precision

- Monetary amounts should use fixed-precision decimal types, not floating-point values.
- Transactions should support the database precision defined by the domain, currently `decimal(19,4)`.
- Input and display should respect `Currency.decimal_places`.
- Exchange rates should use sufficient precision, currently `decimal(20,10)`.
- Rounding rules must be consistent and documented before automatic conversion is implemented.

### 9.5 Deletion and historical integrity

- Financial records should normally use soft deletion.
- Deleted transactions no longer affect balances or reports.
- People, accounts, currencies, and categories referenced by historical transactions should be deactivated rather than physically deleted.
- Closing an account does not erase its history.
- The system should retain audit timestamps for creation, updates, and deletion.

## 10. Credit account and statement requirements

Credit statement functionality may be delivered after the core MVP.

### 10.1 Credit account configuration

- Annual interest rate.
- Statement cut day.
- Payment due day.

### 10.2 Account statement information

- Statement date.
- Payment due date.
- Currency.
- Total balance.
- Minimum payment.
- Previous balance.
- Payments received.
- New charges.
- Interest charged.
- Fees charged.
- Status.

### 10.3 Statement statuses

- `pending`
- `paid_minimum`
- `paid_full`
- `overdue`

### 10.4 Statement rules requiring further definition

- Whether values are entered manually or calculated from transactions.
- How payments are linked to a statement.
- How partial payments change status.
- Whether one account may produce separate statements for each currency.
- How late fees and interest are recorded as transactions.

## 11. Required data-model changes

The existing ERD requires several changes to fully support the requirements.

### 11.1 Transaction type

Add a transaction type independent from the category:

```text
string type "income | expense | transfer_in | transfer_out | adjustment"
```

Make `categoryId` nullable because transfers and some adjustments do not require a category.

### 11.2 Transfer entity

Add a transfer entity that connects the two financial movements:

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

Add a nullable `transferId` foreign key to `Transaction`.

The source and destination values are represented by the two linked transactions. Cross-currency transfers may also require explicitly persisted source and destination amounts if the chosen implementation cannot reliably reconstruct them.

### 11.3 User-specific categories

Add to `Category`:

```text
int userId FK "nullable; null for system category"
boolean is_system "default false"
string status "active | inactive"
```

### 11.4 Account status

Add to `Account`:

```text
string status "active | inactive | closed"
```

Business status is different from `deleted_at`. A closed account must remain available for financial history.

### 11.5 Loan account mismatch

`AccountType.category` currently permits `loan`, but no `LoanAccountDetail` exists. One of the following must happen before supporting loans:

1. Add and define `LoanAccountDetail`.
2. Remove `loan` from the allowed account categories for the MVP.

The recommended MVP decision is to exclude loans until repayment schedules and principal-versus-interest behavior are defined.

### 11.6 Opening balances

The recommended implementation is to create an `adjustment` transaction for each nonzero opening balance. This preserves an auditable history and avoids maintaining a mutable opening-balance field.

### 11.7 Constraints and indexes

Recommended database constraints include:

- Unique `app_user.email` and `app_user.username`; unique `user_identity(provider, subject)`; at most one active identity per `app_user`.
- Unique `Currency.code`.
- Unique `(AccountCurrency.accountId, AccountCurrency.currencyId)`.
- At most one active primary currency per account.
- Unique one-to-one detail record per account and applicable account-detail table.
- Positive transaction amounts.
- Valid enumerated statuses and types.
- Indexes on transaction account, currency, category, type, and date fields.
- Composite index supporting transaction queries by account and date.
- Composite index supporting authorization queries from person to user.

## 12. Non-functional requirements

### 12.1 Security

- Validate Auth0 access tokens on protected APIs.
- Enforce record ownership on every backend operation.
- Do not accept an ownership ID without verifying it.
- Do not store credentials or sensitive Auth0 secrets in client code.
- Validate and sanitize all user inputs.
- Use secure transport for all network communication.
- Log security-relevant failures without logging tokens or unnecessary financial details.

### 12.2 Reliability and consistency

- Transfer movements must be saved atomically.
- Financial writes should use database transactions.
- Retried requests must not create duplicate financial transactions.
- Balance and report queries must use the same transaction inclusion rules.
- Failed writes must not leave partial type-specific account records.

### 12.3 Performance

- Transaction lists must support pagination.
- Common filters should be backed by appropriate indexes.
- Dashboard calculations should remain responsive for a user with several years of transactions.
- Expensive aggregates may be cached later, but cached values must be invalidated after financial changes.

### 12.4 Accessibility and usability

- Forms must have visible labels and accessible validation messages.
- All core actions must be keyboard accessible.
- Color must not be the only indicator of income, expense, status, or errors.
- Currency codes must appear wherever a monetary amount could be ambiguous.
- Destructive actions must require confirmation and explain their financial effect.

### 12.5 Observability

- Record application errors with a traceable request identifier.
- Monitor authentication failures, transaction-write failures, and transfer rollbacks.
- Track onboarding completion without capturing sensitive financial values in analytics.

## 13. Empty, loading, and error states

Every main screen should define:

- A loading state.
- An empty state with a clear next action.
- A recoverable error state with retry behavior.
- A not-found state.
- An unauthorized state.

Examples:

- No accounts: prompt the user to create their first account.
- No transactions: prompt the user to add income, an expense, or an opening balance.
- No people: prompt the user to create a person or restart onboarding.
- Failed transfer: explain that no balances were changed.

## 14. MVP success criteria

The MVP is functionally complete when:

- A new user can register, complete onboarding, and log in again.
- A user can manage at least one person and multiple accounts.
- An account can support multiple currencies with exactly one primary currency.
- A user can record income, expenses, transfers, and adjustments.
- Account-currency balances are calculated correctly from transaction history.
- Transfers do not inflate income or expenses.
- Users cannot access each other's data.
- Account, person, currency, category, and date filters work correctly.
- Closing or deactivating records preserves historical reporting.
- The main flows work on desktop and mobile-sized screens.

## 15. Implementation work breakdown

This section separates the product requirements into backend and frontend deliverables. Shared contracts must be agreed before either side treats an integration as complete.

### 15.1 Backend workstream

The backend owns authentication validation, authorization, financial rules, persistence, atomic operations, and stable API contracts.

#### BE-01: Application foundation

- Create the backend application structure and environment configuration.
- Configure database connectivity and migrations.
- Define a consistent API response and error format.
- Add request validation.
- Add structured application logging and request identifiers.
- Add health and readiness endpoints.
- Configure automated unit and integration test execution.

**Done when:** the service can start in each environment, connect to the database, run migrations, expose health status, and return standardized validation and server errors.

#### BE-02: Auth0 integration and user synchronization

- The backend exchanges the authorization code, validates the provider JWT, and stores it only in an HttpOnly cookie.
- On the first callback for provider+subject, create one `app_user` and one `user_identity` in one transaction.
- Require email and an explicit username; reject duplicate email, username=email, and username collisions with HTTP 400.
- Reject inactive identities with HTTP 401 and never reactivate them through login.
- Do not store passwords, provider tokens, `display_name`, `last_login_at`, or raw claims.
- Provide an endpoint for the authenticated user's application profile.
- Ensure authentication secrets remain server-side.

**Done when:** a valid provider identity maps consistently to one `app_user` and `user_identity`, and unauthenticated or invalid requests cannot access protected endpoints.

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
- Seed supported account types.
- Decide whether administrators or deployments manage reference data.
- Exclude loan types from the MVP unless `LoanAccountDetail` is implemented.

**Suggested endpoints:**

- `GET /currencies`
- `GET /account-types`

**Done when:** the frontend can retrieve stable currency and account-type options without embedding domain reference data in the client.

#### BE-05: People management

- Create, list, retrieve, update, and deactivate people.
- Automatically associate a new person with the authenticated user.
- Support creation of the default `Me` person during onboarding.
- Prevent new accounts from using an inactive person.
- Preserve associated accounts and transactions when a person is deactivated.

**Suggested endpoints:**

- `GET /people`
- `POST /people`
- `GET /people/{personId}`
- `PATCH /people/{personId}`
- `POST /people/{personId}/deactivate`
- `POST /people/{personId}/reactivate`

**Done when:** the authenticated user can manage only their people and deactivation preserves financial history.

#### BE-06: Category management

- Seed system income and expense categories.
- List system categories and the user's categories together.
- Create, update, deactivate, and reactivate user categories.
- Prevent regular users from changing system categories.
- Enforce category type compatibility with transaction type.
- Define and enforce case-insensitive duplicate-name behavior.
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
- Validate that the selected person belongs to the authenticated user.
- Validate the selected account type.
- Create type-specific account detail records.
- Prevent incompatible detail records when the account type changes.
- Support filters by person, account category, currency, and status.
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

**Done when:** accounts and compatible detail records are persisted atomically and ownership, type, and status rules are enforced.

#### BE-08: Account currencies and opening balances

- Add one or more currencies during account creation.
- Require exactly one active primary currency.
- Change the primary currency safely.
- Add and reactivate account currencies.
- Deactivate currencies without deleting transaction history.
- Prevent deactivation when it would leave the account without an active currency.
- Prevent an inactive currency from being used by new transactions.
- Create an auditable adjustment transaction for each nonzero opening balance.
- Calculate a separate balance for each account-currency combination.

**Suggested endpoints:**

- `POST /accounts/{accountId}/currencies`
- `PATCH /accounts/{accountId}/currencies/{currencyId}`
- `POST /accounts/{accountId}/currencies/{currencyId}/make-primary`
- `POST /accounts/{accountId}/currencies/{currencyId}/deactivate`

**Done when:** an account always has at least one active currency, exactly one active primary currency, and correct independent balances.

#### BE-09: Income, expense, and adjustment transactions

- Create, list, retrieve, update, and soft-delete transactions.
- Support `income`, `expense`, and `adjustment` types.
- Store positive monetary amounts and derive balance direction from transaction type.
- Validate account ownership and status.
- Validate that the selected currency is active for the account.
- Validate that income and expense categories have a compatible type.
- Allow a nullable category only for types that do not require one.
- Recalculate financial results correctly after updates and deletion.
- Support pagination, sorting, text search, and combined filters.
- Protect writes from accidental duplication through an agreed idempotency strategy.

**Suggested endpoints:**

- `GET /transactions`
- `POST /transactions`
- `GET /transactions/{transactionId}`
- `PATCH /transactions/{transactionId}`
- `DELETE /transactions/{transactionId}`

**Done when:** all transaction mutations produce the expected account-currency balance and deleted transactions no longer affect reports.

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

#### BE-11: Dashboard and reporting queries

- Return balances grouped by account and currency.
- Return income and expenses for a date range.
- Return expenses grouped by category.
- Return recent transactions.
- Support person, account, currency, and date filters.
- Exclude soft-deleted transactions.
- Exclude transfers from income and expense totals.
- Apply a documented timezone to reporting boundaries.
- Avoid consolidated currency totals until a conversion policy is implemented.

**Suggested endpoint:**

- `GET /dashboard/summary`

**Done when:** dashboard totals reconcile with the underlying transaction list for the same filters.

#### BE-12: Credit account statements

This work is planned after the core MVP unless explicitly prioritized.

- Create, retrieve, update, and soft-delete statements.
- Validate that the account is a credit account.
- Validate that the statement currency is enabled for the account.
- Implement statement statuses and transitions.
- Define how payments, fees, and interest relate to transactions.
- Prevent inconsistent duplicate statement periods.

#### BE-13: Database constraints and performance

- Implement all required foreign keys and uniqueness constraints.
- Enforce positive transaction amounts.
- Enforce valid status and type values.
- Enforce one detail record per applicable account.
- Enforce one account-currency pair per account and currency.
- Enforce one active primary currency per account using the database strategy supported by the chosen database.
- Index transaction account, currency, category, type, and date fields.
- Add composite indexes for account/date queries and ownership traversal.
- Measure dashboard and transaction-list query performance with representative data.

#### BE-14: Backend test coverage

- Unit-test financial calculation and validation rules.
- Integration-test repositories and endpoints.
- Test authorization with at least two distinct users.
- Test transaction create, edit, and delete balance effects.
- Test transfer rollback and idempotency.
- Test decimal precision and currency decimal-place validation.
- Test filters, sorting, and pagination.
- Test soft-deletion and historical integrity.

### 15.2 Frontend workstream

The frontend owns the user experience, navigation, forms, client-side validation, accessible feedback, and integration with backend contracts. Client validation improves usability but never replaces backend validation.

#### FE-01: Application foundation and design system

- Create the frontend application structure and environment configuration.
- Configure routing and protected layouts.
- Establish reusable typography, spacing, color, button, input, modal, table, badge, and card components.
- Implement responsive navigation for desktop and mobile.
- Create standard loading, empty, error, not-found, and unauthorized states.
- Configure API client behavior and standardized error handling.
- Configure frontend unit and component tests.

**Done when:** authenticated screens can use a consistent responsive shell and shared interface components.

#### FE-02: Auth0 authentication experience

- Integrate Auth0 Universal Login.
- Add sign-up, log-in, log-out, and password-recovery entry points.
- Handle authentication callback and token acquisition.
- Protect authenticated routes.
- Restore a valid session after refresh.
- Handle expired sessions and redirect safely.
- Load the local application profile after authentication.

**Done when:** users can complete the full authentication lifecycle and cannot open protected screens without a valid session.

#### FE-03: Onboarding flow

- Build a step-based onboarding experience.
- Create or confirm the initial person.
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
- Add date, person, account, and currency filters.
- Keep filters synchronized across dashboard components.
- Clearly label every monetary amount with its currency.
- Implement helpful empty and error states.
- Avoid presenting a combined multi-currency total as if it were directly comparable.

**Done when:** dashboard values respond consistently to filters and users can navigate from summaries to relevant transactions or accounts.

#### FE-05: People list and form

- Build the people list.
- Display alias, account count, balances by currency, and status.
- Build add and edit forms.
- Add deactivate and reactivate confirmation flows.
- Link each person to their account list.
- Prevent inactive people from appearing as selectable owners for new accounts.
- Handle duplicate-name acceptance without misleading warnings.

**Done when:** users can manage people and understand how each person relates to their accounts.

#### FE-06: Category management

- Build income and expense category views.
- Visually distinguish system and user categories.
- Build add and edit forms.
- Add deactivate and reactivate actions.
- Prevent editing controls from appearing for system categories.
- Use active compatible categories in transaction forms.

**Done when:** users can manage personal categories without confusing them with immutable system categories.

#### FE-07: Accounts list

- Display name, alias, owner, type, currencies, balances, and status.
- Add person, category, currency, and status filters.
- Support navigation to account details and filtered transactions.
- Add create-account action.
- Add empty, loading, and error states.
- Ensure balances in different currencies remain visibly separate.

**Done when:** users can find an account quickly and see its important financial state without opening it.

#### FE-08: Add and edit account form

- Collect name, alias, owner, account type, currencies, primary currency, opening balances, and status where applicable.
- Load people, currencies, and account types from the backend.
- Support multiple currency selection.
- Require exactly one primary currency.
- Render compatible type-specific fields dynamically.
- Explain that opening balances create financial-history entries.
- Prevent category selection because transaction categories do not belong to accounts.
- Warn before account-type changes that may affect type-specific information.
- Handle field-level backend validation errors.

**Done when:** the form creates and updates valid accounts while making currency and account-type rules understandable.

#### FE-09: Account details

- Display account metadata and status.
- Display owner and account type.
- Display supported currencies and identify the primary currency.
- Display a separate balance for each currency.
- Display type-specific details.
- Display recent account transactions.
- Add actions for transaction creation, transfer, editing, closing, and viewing all transactions.
- Add confirmation and explanation for deactivate or close actions.

#### FE-10: Transaction list

- Build a paginated or incrementally loaded transaction table or list.
- Display date, description, type, account, owner, category, amount, and currency.
- Visually distinguish income, expense, transfer, and adjustment entries without relying only on color.
- Implement date, type, account, person, currency, category, and amount filters.
- Implement description and notes search.
- Preserve filters when opening and returning from a transaction.
- Add edit, delete, and duplicate actions.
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

#### FE-13: Credit account statements

This work is planned after the core MVP unless explicitly prioritized.

- Display statement history and status.
- Build statement details.
- Build manual statement creation and editing if required.
- Display minimum payment and due date clearly.
- Distinguish statement data from the account's live transaction balance.

#### FE-14: Accessibility and responsive behavior

- Ensure all forms have programmatic and visible labels.
- Ensure interactive controls are keyboard accessible.
- Manage focus after modal actions and validation failures.
- Use text or icons in addition to color for transaction direction and status.
- Test the main workflows at mobile and desktop widths.
- Ensure tables have a usable small-screen alternative.
- Announce asynchronous success and failure messages accessibly.

#### FE-15: Frontend test coverage

- Unit-test formatting, validation, and financial display helpers.
- Component-test forms and dynamic fields.
- Test protected-route behavior.
- Test empty, loading, error, and success states.
- Test account currency and primary-currency interactions.
- Test filter combinations and pagination behavior.
- Test prevention of duplicate transfer submissions.
- Add end-to-end tests for onboarding, account creation, transaction creation, and transfers.

### 15.3 Shared frontend and backend contracts

These items require agreement between both workstreams before implementation is considered complete.

| Contract | Agreement required |
| --- | --- |
| Authentication | Token audience, issuer, claims, expiration behavior, and local-user synchronization trigger |
| Error responses | Error code, message, field errors, request identifier, and HTTP status usage |
| Dates and time | ISO 8601 representation, user timezone, storage timezone, and reporting boundaries |
| Money | Decimal serialization as strings, accepted precision, display rules, and rounding |
| Pagination | Cursor or page strategy, page size, sorting, and response metadata |
| Filtering | Query-parameter names, supported combinations, and default behavior |
| Soft deletion | Whether deleted resources return `404`, how restoration works, and historical visibility |
| Status values | Exact account, currency, category, and statement status enums |
| Transaction types | Exact enum values and which types require categories |
| Transfers | Request model, exchange-rate direction, source and destination amounts, and idempotency key |
| Balances | Whether returned as account aggregates, account-currency resources, or both |
| Reference data | Whether currencies and account types are seeded and how inactive values are represented |

### 15.4 Recommended implementation order

Frontend and backend work can overlap after the shared contracts for a feature have been agreed.

| Sequence | Backend | Frontend | Dependency or outcome |
| --- | --- | --- | --- |
| 1 | BE-01 to BE-03 | FE-01 and FE-02 | Secure application foundation |
| 2 | BE-04 and BE-05 | FE-03 and FE-05 | Reference data, first person, and onboarding foundation |
| 3 | BE-06 | FE-06 | Category management available before transaction forms |
| 4 | BE-07 and BE-08 | FE-07 to FE-09 | Complete account and multi-currency workflow |
| 5 | BE-09 | FE-10 and FE-11 | Income, expense, and adjustment tracking |
| 6 | BE-11 | FE-04 | Dashboard backed by real transaction data |
| 7 | BE-10 | FE-12 | Atomic same-currency and cross-currency transfers |
| 8 | BE-12 | FE-13 | Credit statements after core MVP |
| Continuous | BE-13 and BE-14 | FE-14 and FE-15 | Performance, accessibility, and quality |

### 15.5 Feature completion rule

A feature is not complete when only its frontend or backend portion is finished. A feature is complete when:

- The shared API contract is documented and implemented.
- Backend validation, authorization, and persistence are tested.
- The frontend supports loading, empty, success, validation, and failure states.
- Frontend and backend behavior has been integrated in a deployed test environment.
- Acceptance criteria from the relevant product screen have passed.
- Financial results reconcile before and after create, update, and delete operations.

## 16. Recommended delivery phases

### Phase 1: Core tracking

- Auth0 authentication.
- Local user synchronization.
- Onboarding.
- People management.
- Account management.
- Multiple currencies per account.
- System and user-specific categories.
- Income, expense, and adjustment transactions.
- Balances grouped by currency.
- Basic dashboard.

### Phase 2: Transfers and reporting

- Same-currency transfers.
- Cross-currency transfers.
- Advanced filters and search.
- Spending by category.
- Monthly income and expense reports.
- CSV import and export.

### Phase 3: Specialized accounts

- Credit statements.
- Statement reconciliation.
- Savings limits and interest-related information.
- Investment maturity and performance.
- Loan account details and payment schedules.

### Phase 4: Automation

- Recurring transactions.
- Bank integrations.
- Automatic exchange rates.
- Receipt attachments.
- Budgets.
- Alerts and notifications.

## 17. Open product decisions

The following decisions should be resolved before their corresponding functionality is implemented:

1. Will users be allowed to register through social identity providers?
2. Should onboarding automatically create `Me`, or ask for the first person's name?
3. Can accounts have negative asset balances?
4. Will credit balances be stored using the same signs as asset accounts or normalized through transaction type?
5. Can a transaction be split across multiple categories?
6. How should refunds and reimbursements be modeled?
7. How should credit-card payments link the source asset account to the credit account?
8. Should accounts support institutions such as banks or brokerages?
9. When should an inactive currency be allowed to become active again?
10. Which default system categories should be created?
11. Should duplicate user category names be prohibited case-insensitively?
12. Will historical exchange rates be entered manually or obtained from a provider?
13. Which timezone determines transaction dates and reporting periods?
14. Should users be able to import transactions from CSV in Phase 1 or Phase 2?
15. Is household collaboration a future goal? If so, ownership and permissions should be revisited before the schema becomes difficult to change.

## 18. Original ERD baseline

```mermaid
erDiagram
    AppUser {
        int id PK
        string email UK "varchar 255"
        string username UK "varchar 30"
        timestamp created_at
        timestamp updated_at
        timestamp deleted_at
    }

    UserIdentity {
        int id PK
        int user_id FK
        string provider "varchar 50"
        string subject "varchar 255"
        boolean is_active "default true"
        timestamp created_at
        timestamp updated_at
    }

    Category {
        int id PK
        string name "varchar 100"
        string type "income | expense"
        timestamp created_at
        timestamp updated_at
        timestamp deleted_at
    }

    Currency {
        int id PK
        string name "varchar 100"
        string code UK "varchar 10"
        int decimal_places "default 2"
        timestamp created_at
        timestamp updated_at
        timestamp deleted_at
    }

    Person {
        int id PK
        int userId FK
        string name "varchar 150"
        string alias "varchar 50"
        timestamp created_at
        timestamp updated_at
        timestamp deleted_at
    }

    AccountType {
        int id PK
        string name "varchar 100"
        string category "transactional | savings | investment | credit | loan"
        timestamp created_at
        timestamp updated_at
        timestamp deleted_at
    }

    Account {
        int id PK
        string name "varchar 150"
        string alias "varchar 50"
        int accountTypeId FK
        int personId FK
        timestamp created_at
        timestamp updated_at
        timestamp deleted_at
    }

    AccountCurrency {
        int accountId PK,FK
        int currencyId PK,FK
        boolean is_primary "default false"
        string status "active | inactive"
        timestamp created_at
        timestamp updated_at
        timestamp deleted_at
    }

    SavingsAccountDetail {
        int id PK
        int accountId FK,UK
        int monthly_withdrawal_limit "nullable"
        decimal expected_annual_rate "nullable"
        timestamp created_at
        timestamp updated_at
        timestamp deleted_at
    }

    InvestmentAccountDetail {
        int id PK
        int accountId FK,UK
        date maturity_date "nullable"
        decimal expected_annual_rate "nullable"
        timestamp created_at
        timestamp updated_at
        timestamp deleted_at
    }

    CreditAccountDetail {
        int id PK
        int accountId FK,UK
        decimal annual_interest_rate
        int statement_cut_day
        int payment_due_day
        timestamp created_at
        timestamp updated_at
        timestamp deleted_at
    }

    AccountStatement {
        int id PK
        int accountId FK
        int currencyId FK
        date statement_date
        date payment_due_date
        decimal total_balance "decimal 19,4"
        decimal minimum_payment "decimal 19,4"
        decimal previous_balance "decimal 19,4"
        decimal payments_received "decimal 19,4"
        decimal new_charges "decimal 19,4"
        decimal interest_charged "decimal 19,4"
        decimal fees_charged "decimal 19,4"
        string status "pending | paid_minimum | paid_full | overdue"
        timestamp created_at
        timestamp updated_at
        timestamp deleted_at
    }

    Transaction {
        int id PK
        timestamp transaction_date
        decimal amount "decimal 19,4"
        int accountId FK
        int currencyId FK
        int categoryId FK
        string description "varchar 300"
        decimal exchange_rate "decimal 20,10, nullable"
        text notes "nullable"
        timestamp created_at
        timestamp updated_at
        timestamp deleted_at
    }

    AppUser ||--o{ UserIdentity : "has provider identities"
    AppUser ||--o{ Person : "manages"
    Person ||--o{ Account : "owns"
    AccountType ||--o{ Account : "classifies"
    Account ||--|{ AccountCurrency : "supports"
    Currency ||--o{ AccountCurrency : "is enabled for"
    Account ||--o| SavingsAccountDetail : "has savings details"
    Account ||--o| InvestmentAccountDetail : "has investment details"
    Account ||--o| CreditAccountDetail : "has credit details"
    Account ||--o{ AccountStatement : "produces"
    Currency ||--o{ AccountStatement : "denominates"
    Account ||--o{ Transaction : "holds"
    Currency ||--o{ Transaction : "denominates"
    Category ||--o{ Transaction : "categorizes"
```
