# POST /v1/budget-items/{itemId}/carry-over

Last verified: 2026-12-28

Moves an unfinished item of an earlier month to the current month, with its plan and links. It is expected today and no longer repeats. No balance changes. Takes no `Idempotency-Key`: the version stops a second request.

Body: `expected_version`, the item's version.

Returns 200 with `data.id`, which stays the same, and the new `data.version`.

| Error | When |
| --- | --- |
| 404 `not_found` | The item is missing, someone else's or removed |
| 409 `budget_month_not_started` | The current month has no budget yet |
| 409 `budget_version_conflict` | The item changed since that version, also when it was already carried over |
| 409 `budget_nothing_to_carry_over` | It is in the current month, excluded, or fully paid or received |

Needs a bearer token and a complete profile. Uses the standard envelopes: 400 invalid input, 401, 403 `profile_required`, 500.

See the [budget rules](../../domains/budgets/rules.md). Sources: [route and tests](../../../../crates/spendsense-http/src/budget.rs), [database tests](../../../../crates/spendsense-postgres/tests/budget_links.rs). Not tried against the deployed API or live sign-in.
