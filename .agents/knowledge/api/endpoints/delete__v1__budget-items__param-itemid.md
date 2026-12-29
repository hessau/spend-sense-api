# DELETE /v1/budget-items/{itemId}

Last verified: 2026-12-29

Removes a planned item from the current month. No balance changes.

Query: `expected_version`, the item's version the removal is based on. It is required. With `from_now_on=true`, its template is stopped too.

Returns 204 with no content. Removing the same item again also returns 204, whatever the version. Only `from_now_on` on an item that was removed for its month alone is refused, because it still repeats.

| Error | When |
| --- | --- |
| 404 `not_found` | The item is missing or someone else's |
| 409 `budget_month_not_current` | The item belongs to another month |
| 409 `budget_item_does_not_repeat` | `from_now_on` was sent for an item without a template |
| 409 `budget_version_conflict` | The item changed since that version, or `from_now_on` was sent after it was removed for its month alone |

Needs a bearer token and a complete profile. Uses the standard envelopes: 400 invalid input, 401, 403 `profile_required`, 500.

See the [budget rules](../../domains/budgets/rules.md). Sources: [route and tests](../../../../crates/spendsense-http/src/budget.rs), [database tests](../../../../crates/spendsense-postgres/tests/budget_months.rs). Not tried against the deployed API or live sign-in.
