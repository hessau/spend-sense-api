# POST /v1/budget-purchase-preview

Last verified: 2026-12-29

What a purchase would do to each month. Saves nothing, so it needs no key.

| Input | Meaning |
| --- | --- |
| `currency_id` | An active currency |
| `amount` | The whole price, as a decimal string |
| `first_month` | To pay with cash or a debit card. `YYYY-MM`: the current month or one of the next 12 |
| `card` | To pay with a credit card: `account_id` and `purchase_date`, from today to 12 months from now. Send this or `first_month` |
| `payments` | 1 to 24, one each month |

`data` has the currency, `card` (null without one), `health` (the worst month with the purchase), `health_without` (the worst without it), `closing_pending` and `roles_missing` as in the [outlook](get__v1__budget-outlook.md), and `months`. Each month has `month`, `payment`, `money_left_without`, `money_left_with` and `health`. With a card, each payment is in the month its bill is due. They start this month and end with the last payment, or six months after this one if that is later.

| Error | When |
| --- | --- |
| 400 `validation_error` | Invalid input. An amount with too many decimals, or too small to divide, is reported under `input` |
| 404 `not_found` | The card is missing, someone else's or not active |
| 409 `budget_setup_required` | Budgets are not set up |

`card` has `account_id`, `name` and `over_limit_amount`: how much the purchase would pass the credit limit by with today's balance. It is `0` when it fits, and null when the card has no limit saved. It is a warning, not an error.

Needs a bearer token and a complete profile. Uses the standard envelopes: 401, 403 `profile_required`, 500.

See the [budget rules](../../domains/budgets/rules.md). Sources: [route and tests](../../../../crates/spendsense-http/src/budget.rs), [database tests](../../../../crates/spendsense-postgres/tests/budget_months.rs). Not tried against the deployed API or live sign-in.
