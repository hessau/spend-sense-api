# POST /v1/budget-settings

Last verified: 2026-12-27

Sets up budgets and starts the current month. Needs one `Idempotency-Key`.

Body: `timezone`, one of the IDs in `GET /v1/timezones`, and `account_roles`, a list of `{account_id, role}` with one entry for every active account that is not a credit card. Unknown fields are refused.

Returns 201 with `data.month` and `data.version`. A retry returns the same.

| Error | When |
| --- | --- |
| 404 `not_found` | An account is missing, someone else's, a card or not active |
| 409 `budget_already_set_up` | Setup was done before |
| 409 `budget_roles_required` | Accounts without a role; `fields` names each one |
| 409 `idempotency_conflict` | The key was used for other content |

Needs a bearer token and a complete profile. Uses the standard envelopes: 400 invalid input, 401, 403 `profile_required`, 500.

See the [budget rules](../../domains/budgets/rules.md). Sources: [route and tests](../../../../crates/spendsense-http/src/budget.rs), [database tests](../../../../crates/spendsense-postgres/tests/budget_months.rs). Not tried against the deployed API or live sign-in.
