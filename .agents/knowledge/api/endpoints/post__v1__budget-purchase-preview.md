# POST /v1/budget-purchase-preview

Last verified: 2026-12-28

What a purchase would do to each month. Saves nothing, so it needs no key.

| Input | Meaning |
| --- | --- |
| `currency_id` | An active currency |
| `amount` | The whole price, as a decimal string |
| `first_month` | `YYYY-MM`: the current month or one of the next 12 |
| `payments` | 1 to 24, one each month |

`data` has the currency, `health` (the worst month with the purchase), `health_without` (the worst without it), `closing_pending` and `roles_missing` as in the [outlook](get__v1__budget-outlook.md), and `months`. Each month has `month`, `payment`, `money_left_without`, `money_left_with` and `health`. They start this month and end with the last payment, or six months after this one if that is later.

| Error | When |
| --- | --- |
| 400 `validation_error` | Invalid input. An amount with too many decimals, or too small to divide, is reported under `input` |
| 409 `budget_setup_required` | Budgets are not set up |

Needs a bearer token and a complete profile. Uses the standard envelopes: 401, 403 `profile_required`, 500.

See the [budget rules](../../domains/budgets/rules.md). Sources: [route and tests](../../../../crates/spendsense-http/src/budget.rs), [database tests](../../../../crates/spendsense-postgres/tests/budget_months.rs). Not tried against the deployed API or live sign-in.
