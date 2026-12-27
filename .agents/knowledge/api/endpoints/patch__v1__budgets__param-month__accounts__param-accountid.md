# PATCH /v1/budgets/{month}/accounts/{accountId}

Last verified: 2026-12-27

Changes one account's role in the current month, or gives a new account its first one.

Body: `role` (`available`, `reserve` or `excluded`) and `expected_version`, the month's version the change is based on. Both are required.

Returns 200 with `data.month` and the new `data.version`.

| Error | When |
| --- | --- |
| 404 `not_found` | The account is missing, someone else's, a card or not active |
| 409 `budget_setup_required` | Budgets are not set up |
| 409 `budget_month_not_current` | It is another month in the user's time zone |
| 409 `budget_month_not_started` | The month has no budget yet |
| 409 `budget_version_conflict` | The month changed since that version |

Needs a bearer token and a complete profile. Uses the standard envelopes: 400 invalid input, 401, 403 `profile_required`, 500.

See the [budget rules](../../domains/budgets/rules.md). Sources: [route and tests](../../../../crates/spendsense-http/src/budget.rs), [database tests](../../../../crates/spendsense-postgres/tests/budget_months.rs). Not tried against the deployed API or live sign-in.
