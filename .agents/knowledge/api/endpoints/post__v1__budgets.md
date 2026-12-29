# POST /v1/budgets

Last verified: 2026-12-29

Starts the current month. Needs one `Idempotency-Key`.

Body: `month` (`YYYY-MM`) and optional `account_roles`, a list of `{account_id, role}`. Last month's roles are copied; list only the accounts that are new or should change. The items of the [templates](get__v1__budget-templates.md) that fall in the month are added too.

Returns 201 with `data.month` and `data.version`. A retry returns the same.

| Error | When |
| --- | --- |
| 404 `not_found` | An account is missing, someone else's, a card or not active |
| 409 `budget_setup_required` | Budgets are not set up |
| 409 `budget_month_not_current` | It is another month in the user's time zone |
| 409 `budget_month_exists` | The month has already started |
| 409 `budget_roles_required` | Accounts without a role; `fields` names each one |
| 409 `idempotency_conflict` | The key was used for other content |

Needs a bearer token and a complete profile. Uses the standard envelopes: 400 invalid input, 401, 403 `profile_required`, 500.

See the [budget rules](../../domains/budgets/rules.md). Sources: [route and tests](../../../../crates/spendsense-http/src/budget.rs), [database tests](../../../../crates/spendsense-postgres/tests/budget_months.rs). Not tried against the deployed API or live sign-in.
