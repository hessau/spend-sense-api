# GET /v1/budgets/{month}/results

Last verified: 2026-12-29

How an earlier month turned out. Saves nothing.

| Field in `data` | Contents |
| --- | --- |
| `month` | `YYYY-MM` |
| `totals` | For each currency: `planned_income`, `received_income`, `planned_expenses`, `paid_expenses`. Included items only |
| `items` | `id`, `type`, `name`, `category_id`, currency, `expected_date`, `included`, `status`, `planned_amount`, `linked_amount`, `carried_over` |

The amounts of an item that was carried over are only that month's part. It is not listed when both are zero. Amounts are decimal strings.

| Error | When |
| --- | --- |
| 404 `not_found` | It is the current or a later month, or it was never started |
| 409 `budget_setup_required` | Budgets are not set up |

Needs a bearer token and a complete profile. Uses the standard envelopes: 400 invalid input, 401, 403 `profile_required`, 500.

See the [budget rules](../../domains/budgets/rules.md). Sources: [route and tests](../../../../crates/spendsense-http/src/budget.rs), [database tests](../../../../crates/spendsense-postgres/tests/budget_links.rs). Not tried against the deployed API or live sign-in.
