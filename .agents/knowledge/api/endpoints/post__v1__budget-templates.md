# POST /v1/budget-templates

Last verified: 2026-12-29

Adds something that repeats. Needs one `Idempotency-Key`.

Body: `template` with the fields that [the list](get__v1__budget-templates.md) shows, without `id` and `version`, and optional `add_to_month`. With the current month as `YYYY-MM`, its items are also added to that month. Without it, the first ones come with the next month that is started. Unknown fields are refused.

Returns 201 with the template's `data.id` and `data.version`. A retry returns the same.

| Error | When |
| --- | --- |
| 400 `category_unavailable` | As when [adding an item](post__v1__budgets__param-month__items.md) |
| 409 `idempotency_conflict` | The key was used for different content |
| 409 `budget_setup_required`, `budget_month_not_current` or `budget_month_not_started` | Only with `add_to_month` |

Needs a bearer token and a complete profile. Uses the standard envelopes: 400 invalid input, 401, 403 `profile_required`, 500.

See the [budget rules](../../domains/budgets/rules.md). Sources: [route and tests](../../../../crates/spendsense-http/src/budget_template.rs), [database tests](../../../../crates/spendsense-postgres/tests/budget_months.rs). Not tried against the deployed API or live sign-in.
