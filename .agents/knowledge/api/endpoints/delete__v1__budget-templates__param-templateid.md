# DELETE /v1/budget-templates/{templateId}

Last verified: 2026-12-29

Stops something that repeats. Items already planned stay, and no longer repeat.

Query: `expected_version`. It is required. Returns 204. Stopping it again also returns 204, whatever the version.

| Error | When |
| --- | --- |
| 404 `not_found` | It is missing or someone else's |
| 409 `budget_version_conflict` | It changed since that version |

Needs a bearer token and a complete profile. Uses the standard envelopes: 400 invalid input, 401, 403 `profile_required`, 500.

See the [budget rules](../../domains/budgets/rules.md). Sources: [route and tests](../../../../crates/spendsense-http/src/budget_template.rs), [database tests](../../../../crates/spendsense-postgres/tests/budget_months.rs). Not tried against the deployed API or live sign-in.
