# POST /v1/budgets/{month}/items

Last verified: 2026-12-28

Adds planned income or an expense to the current month. No balance changes. Needs one `Idempotency-Key`.

| Field | Contents |
| --- | --- |
| `type` | `income` or `expense` |
| `name` | 1 to 100 characters; spaces around it are removed |
| `category_id` | An active category of the same type |
| `currency_id` | Any in `GET /v1/currencies` |
| `amount` | Decimal string above zero, with no more decimals than the currency has |
| `expected_date` | `YYYY-MM-DD`, a day in the month |
| `included` | Optional, `true` unless sent. `false` keeps the item listed but out of every figure |
| `repeats` | Optional, `false` unless sent. `true` copies the item into each new month, on the same day |

Unknown fields are refused. Returns 201 with `data.id` and `data.version`. A retry returns the same, even if the item has changed since.

| Error | When |
| --- | --- |
| 400 `category_unavailable` | The category is missing, someone else's, inactive or of the other type |
| 409 `budget_setup_required` | Budgets are not set up |
| 409 `budget_month_not_current` | It is another month in the user's time zone |
| 409 `budget_month_not_started` | The month has no budget yet |
| 409 `idempotency_conflict` | The key was used for other content |

Needs a bearer token and a complete profile. Uses the standard envelopes: 400 invalid input, 401, 403 `profile_required`, 500.

See the [budget rules](../../domains/budgets/rules.md). Sources: [route and tests](../../../../crates/spendsense-http/src/budget.rs), [database tests](../../../../crates/spendsense-postgres/tests/budget_months.rs). Not tried against the deployed API or live sign-in.
