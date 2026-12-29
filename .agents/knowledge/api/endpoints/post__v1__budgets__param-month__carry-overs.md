# POST /v1/budgets/{month}/carry-overs

Last verified: 2026-12-29

Moves unfinished items of earlier months to the current month, with their plan and links. `month` is the current one, as `YYYY-MM`. They are expected today and no longer repeat. No balance changes. Takes no `Idempotency-Key`: the versions stop a second request.

Body: `items`, at least one and each once, with its `id` and `expected_version`.

Returns 200 with `data`: the `id` of each item, which stays the same, and its new `version`. When one item cannot move, none does.

| Error | When |
| --- | --- |
| 404 `not_found` | An item is missing, someone else's or removed |
| 409 `budget_setup_required`, `budget_month_not_current` or `budget_month_not_started` | About the month |
| 409 `budget_version_conflict` | An item changed since that version, also when it was already carried over |
| 409 `budget_nothing_to_carry_over` | An item is in the current month, excluded, or fully paid or received |

Needs a bearer token and a complete profile. Uses the standard envelopes: 400 invalid input, 401, 403 `profile_required`, 500.

See the [budget rules](../../domains/budgets/rules.md). Sources: [route and tests](../../../../crates/spendsense-http/src/budget.rs), [database tests](../../../../crates/spendsense-postgres/tests/budget_links.rs). Not tried against the deployed API or live sign-in.
