# GET /v1/budgets/{month}

Last verified: 2026-12-29

Everything the current month's budget page shows. `month` is `YYYY-MM`. Saves nothing.

| Field in `data` | Contents |
| --- | --- |
| `month`, `timezone` | The month and the user's saved time zone |
| `saved`, `version` | `false` and null for a forecast: the month has not started |
| `figures` | One set for each currency: `available_now`, `reserve`, `income_expected`, `planned_expenses` (the full plan, also of an item carried over from an earlier month; once the month is over, its results count only what was still left when it arrived), `unpaid_expenses` (what is left of it), `card_payments_due`, `remaining_commitments`, `projected_money_left` and `health`: `covered`, `needs_reserve` or `short` |
| `accounts` | `account_id`, `name`, `role`, `balances`. A null role means not chosen yet, so its money is not counted |
| `cards` | `account_id`, `name`, currency, `payment_due`, `closing_pending`. When `closing_pending` is true, tell the user to close the bill: newer purchases are missing from `payment_due` |
| `items` | `id`, `version`, `type`, `name`, `category_id`, currency, `amount`, `expected_date`, `included`, `repeats`, `status` (`unpaid`, `partially_paid` or `paid`), `linked_amount`, `on_card_amount`, `unpaid_amount` and `links`. Each link has `id`, `transaction_id`, `description`, `transaction_date`, `amount`, `on_card` and `final_payment`. `repeats` is null, or has `template_id` and the rhythm as in [the templates](get__v1__budget-templates.md) |
| `unfinished_items` | What the last started month left to pay or receive, with the same fields as `items`. The figures do not count them. Empty for a forecast |
| `repeating_items` | For a forecast, what starting the month will add: `type`, `name`, currency, `amount`, `expected_date`. The figures already count them |

Amounts are decimal strings. Empty lists are `[]`.

| Error | When |
| --- | --- |
| 409 `budget_setup_required` | Budgets are not set up |
| 409 `budget_month_not_current` | It is another month in the user's time zone |

Needs a bearer token and a complete profile. Uses the standard envelopes: 400 invalid month, 401, 403 `profile_required`, 500.

See the [budget rules](../../domains/budgets/rules.md). Sources: [route and tests](../../../../crates/spendsense-http/src/budget.rs), [database tests](../../../../crates/spendsense-postgres/tests/budget_months.rs). Not tried against the deployed API or live sign-in.
