# Budget storage

Last verified: 2026-12-29

The [budget rules](../../domains/budgets/rules.md) say how the tables are used.

| Table | Holds | One row for each |
| --- | --- | --- |
| `budget_month` | A saved month, stored as its first day, with a version | User and month |
| `budget_account_role` | `available`, `reserve` or `excluded` | Month and account; no row means no role yet |
| `budget_item` | Planned income or expense: name, category, amount, currency, expected date, included, the template it came from (empty when it does not repeat), version | Item; its ID never changes |
| `budget_template` | What repeats: the same fields as an item without a date, and its rhythm: `month`, `half_month` with a second day, or `year` with a month | Template |
| `budget_item_past_month` | The name, category, currency, expected date and planned amount an item had when it was carried over from that month. Which payments count in that month is decided by their own dates | Item and month it left |
| `budget_link` | How much of a transaction belongs to an item, and whether it was the final payment | Link; at most one that is not removed for each transaction and item |
| `budget_create_receipt` | The first request and response of each create | User, operation and `Idempotency-Key` |

`app_user.reporting_timezone` is the user's time zone for budgets. It is empty until they set up budgets.

## What the database refuses

- A second budget for the same user and month, or a month not stored as its first day.
- A role outside the three, or a second role for the same account and month.
- An item with an empty name, an amount of zero or less, or a category of the other kind. The same for a template.
- A template whose days and month do not fit its rhythm.
- Carrying the same item over from one month twice.
- A link of zero or less, or a second link between the same transaction and item.
- Changing the type of a category that has items or templates, including removed ones. The API answers `category_type_referenced`, as it does for transactions.

There are no triggers. Removed items, templates and links keep their row, with `removed_at` set.

## What the application must check

The database accepts all of these, so the code that writes must refuse them. The budget adapter does.

- An account, category, month or template that belongs to another user.
- A role for a credit card or for a closed account.
- An amount with more decimals than its currency allows.
- An expected date outside the item's month. This is not a database rule because carryover will move items to later months.
- A link between two users' data, between different types or currencies, or for more than the transaction has left.
- A time zone that is not in `GET /v1/timezones`.

Sources: [months migration](../../../../crates/spendsense-postgres/migrations/20261228000000_budget_month.sql), [links migration](../../../../crates/spendsense-postgres/migrations/20261229000000_budget_links.sql), [repeating migration](../../../../crates/spendsense-postgres/migrations/20261230000000_budget_repeat.sql), [carryover migration](../../../../crates/spendsense-postgres/migrations/20261231000000_budget_carryover.sql), [database tests](../../../../crates/spendsense-postgres/tests/budgets.rs), [rules](../../../../crates/spendsense-domain/src/budget.rs), [budget adapter](../../../../crates/spendsense-postgres/src/budget.rs), [category adapter](../../../../crates/spendsense-postgres/src/category.rs).
