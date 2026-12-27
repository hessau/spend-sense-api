# Budget storage

Last verified: 2026-12-27

The [budget rules](../../domains/budgets/rules.md) say how the tables are used. Nothing writes `budget_item` yet; see the [plan](../../../../docs/exec-plans/active/budget-this-month.md).

| Table | Holds | One row for each |
| --- | --- | --- |
| `budget_month` | A saved month, stored as its first day, with a version | User and month |
| `budget_account_role` | `available`, `reserve` or `excluded` | Month and account; no row means no role yet |
| `budget_item` | Planned income or expense: name, category, amount, currency, expected date, included, version | Item; its ID never changes |
| `budget_create_receipt` | The first request and response of each create | User, operation and `Idempotency-Key` |

`app_user.reporting_timezone` is the user's time zone for budgets. It is empty until they set up budgets.

## What the database refuses

- A second budget for the same user and month, or a month not stored as its first day.
- A role outside the three, or a second role for the same account and month.
- An item with an empty name, an amount of zero or less, or a category of the other kind.
- Changing the type of a category that has items, including removed ones. The API answers `category_type_referenced`, as it does for transactions.

There are no triggers. Removed items keep their row, with `removed_at` set.

## What the application must check

The database accepts all of these, so the code that writes must refuse them. The adapter already does for months, roles and time zones; items come with step 4.

- An account, category or month that belongs to another user.
- A role for a credit card or for a closed account.
- An amount with more decimals than its currency allows.
- An expected date outside the item's month. This is not a database rule because carryover will move items to later months.
- A time zone that is not in `GET /v1/timezones`.

Sources: [migration](../../../../crates/spendsense-postgres/migrations/20261228000000_budget_month.sql), [database tests](../../../../crates/spendsense-postgres/tests/budgets.rs), [rules](../../../../crates/spendsense-domain/src/budget.rs), [budget adapter](../../../../crates/spendsense-postgres/src/budget.rs), [category adapter](../../../../crates/spendsense-postgres/src/category.rs).
