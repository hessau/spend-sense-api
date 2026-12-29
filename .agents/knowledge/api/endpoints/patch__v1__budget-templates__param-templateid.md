# PATCH /v1/budget-templates/{templateId}

Last verified: 2026-12-29

Replaces all fields of something that repeats. It counts from the next month that is started: items already planned stay as they are.

Body: `expected_version`, and `template` as when [adding one](post__v1__budget-templates.md).

Returns 200 with `data.id` and the new `data.version`.

| Error | When |
| --- | --- |
| 400 `category_unavailable` | As when adding, but it may keep a category that became inactive |
| 404 `not_found` | It is missing, someone else's or stopped |
| 409 `budget_version_conflict` | It changed since that version |

Needs a bearer token and a complete profile. Uses the standard envelopes: 400 invalid input, 401, 403 `profile_required`, 500.

See the [budget rules](../../domains/budgets/rules.md). Sources: [route and tests](../../../../crates/spendsense-http/src/budget_template.rs), [database tests](../../../../crates/spendsense-postgres/tests/budget_months.rs). Not tried against the deployed API or live sign-in.
