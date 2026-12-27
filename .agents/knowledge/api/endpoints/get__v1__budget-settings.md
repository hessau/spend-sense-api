# GET /v1/budget-settings

Last verified: 2026-12-27

Answers whether budgets are set up. `data` has `setup_required`, `timezone` and `current_month` (`YYYY-MM`). The last two are null until setup. Saves nothing.

Needs a bearer token and a complete profile. Uses the standard envelopes: 400 invalid input, 401, 403 `profile_required`, 500.

See the [budget rules](../../domains/budgets/rules.md). Sources: [route and tests](../../../../crates/spendsense-http/src/budget.rs), [database tests](../../../../crates/spendsense-postgres/tests/budget_months.rs). Not tried against the deployed API or live sign-in.
