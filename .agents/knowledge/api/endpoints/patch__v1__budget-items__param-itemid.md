# PATCH /v1/budget-items/{itemId}

Last verified: 2026-12-29

Changes a planned item in the current month. No balance changes.

Body: `expected_version`, the item's version the change is based on, and at least one field from [adding an item](post__v1__budgets__param-month__items.md). Fields left out keep their value; null is refused. Changing `type` needs a category of the new type.

With `from_now_on: true`, the item's template gets the same changes, for the months to come. Only what this request really changes: an amount that was already different in this month is not copied. `included` never reaches the template. A date that would put both days of an item that repeats twice a month on the same day returns 400.

Returns 200 with `data.id` and the new `data.version`.

| Error | When |
| --- | --- |
| 400 `category_unavailable` | As when adding, but an item may keep a category that became inactive |
| 404 `not_found` | The item is missing, someone else's or removed |
| 409 `budget_month_not_current` | The item belongs to another month |
| 409 `budget_version_conflict` | The item changed since that version |
| 409 `budget_item_does_not_repeat` | `from_now_on` was sent for an item without a template |
| 409 `budget_has_links` | The type or currency would change while the item has links |

Needs a bearer token and a complete profile. Uses the standard envelopes: 400 invalid input, 401, 403 `profile_required`, 500.

See the [budget rules](../../domains/budgets/rules.md). Sources: [route and tests](../../../../crates/spendsense-http/src/budget.rs), [database tests](../../../../crates/spendsense-postgres/tests/budget_months.rs). Not tried against the deployed API or live sign-in.
