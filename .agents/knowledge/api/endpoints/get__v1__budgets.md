# GET /v1/budgets

Last verified: 2026-12-28

The months before the current one that were started, newest first. `data` lists objects with `month` (`YYYY-MM`). The current month is not in it.

| Error | When |
| --- | --- |
| 409 `budget_setup_required` | Budgets are not set up |

Needs a bearer token and a complete profile. Uses the standard envelopes: 400 invalid input, 401, 403 `profile_required`, 500.

See the [budget rules](../../domains/budgets/rules.md). Sources: [route and tests](../../../../crates/spendsense-http/src/budget.rs), [database tests](../../../../crates/spendsense-postgres/tests/budget_links.rs). Not tried against the deployed API or live sign-in.
