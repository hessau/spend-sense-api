# GET /v1/budget-outlook

Last verified: 2026-12-28

The six months after the current one, in order. Saves nothing.

`data.months` lists `month` (`YYYY-MM`) and `figures`, one for each currency: `income`, `expenses`, `card_payments`, `money_left` and `health` (`covered`, `needs_reserve` or `short`). `money_left` starts from what the month before leaves, and can be negative. Amounts are decimal strings.

Two fields say that the figures are not complete. `closing_pending`: a card has a bill to close, so its newer purchases are missing. `roles_missing`: some account has no role yet, so its money is not counted.

It has repeating items and the card payments already known, with their installments. Tell the user that later card purchases are not in it.

| Error | When |
| --- | --- |
| 409 `budget_setup_required` | Budgets are not set up |

Needs a bearer token and a complete profile. Uses the standard envelopes: 401, 403 `profile_required`, 500.

See the [budget rules](../../domains/budgets/rules.md). Sources: [route and tests](../../../../crates/spendsense-http/src/budget.rs), [database tests](../../../../crates/spendsense-postgres/tests/budget_months.rs). Not tried against the deployed API or live sign-in.
