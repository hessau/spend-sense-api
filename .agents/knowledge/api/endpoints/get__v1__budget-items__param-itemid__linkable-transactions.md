# GET /v1/budget-items/{itemId}/linkable-transactions

Last verified: 2026-12-28

The transactions of the item's type and currency that are not linked to it and still have an amount to link. Newest first. Query: `limit` 1 to 100, 50 unless sent, and `offset`.

`data` lists `id`, `account_name`, `description`, `transaction_date`, `amount` and `unlinked_amount`, the most that can be linked. `pagination` has `limit`, `offset` and `has_more`.

| Error | When |
| --- | --- |
| 404 `not_found` | The item is missing, someone else's or removed |
| 409 `budget_month_not_current` | The item belongs to another month |

Needs a bearer token and a complete profile. Uses the standard envelopes: 400 invalid input, 401, 403 `profile_required`, 500.

See the [budget rules](../../domains/budgets/rules.md). Sources: [route and tests](../../../../crates/spendsense-http/src/budget.rs), [database tests](../../../../crates/spendsense-postgres/tests/budget_links.rs). Not tried against the deployed API or live sign-in.
