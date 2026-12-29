# GET /v1/budget-templates

Last verified: 2026-12-29

What repeats in the user's budgets, by name. Stopped ones are left out.

Each has `id`, `version`, `type`, `name`, `category_id`, `currency_id`, `amount`, and its rhythm:

| `every` | Other fields | Items it adds |
| --- | --- | --- |
| `month` | `day` | One in each month |
| `half_month` | `day` and `second_day`, which must differ | Two in each month |
| `year` | `day` and `month`, from 1 to 12 | One in that month |

`second_day` and `month` are null where they do not apply. A shorter month uses its last day.

Needs a bearer token and a complete profile. Uses the standard envelopes: 400 invalid input, 401, 403 `profile_required`, 500.

See the [budget rules](../../domains/budgets/rules.md). Sources: [route and tests](../../../../crates/spendsense-http/src/budget_template.rs), [database tests](../../../../crates/spendsense-postgres/tests/budget_months.rs). Not tried against the deployed API or live sign-in.
