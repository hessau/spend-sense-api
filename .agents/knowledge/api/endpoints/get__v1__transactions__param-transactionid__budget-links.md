# GET /v1/transactions/{transactionId}/budget-links

Last verified: 2026-12-29

`data` has `unlinked_amount`, `links` and `linkable_items`. Each link has `id`, `item_id`, `item_name`, the item's `month`, `item_removed` and `amount`. Links to removed items and to earlier months are listed, because they still use the transaction.

`linkable_items` are the planned items of the current month, and those that the last started month left unfinished, that more of the transaction can be linked to: the same type and currency, not linked to it yet, and only while some of it is not linked. Each has `id`, `name`, `month` and `expected_date`.

404 `not_found` means the transaction is missing, deleted or someone else's.

Needs a bearer token and a complete profile. Uses the standard envelopes: 400 invalid input, 401, 403 `profile_required`, 500.

See the [budget rules](../../domains/budgets/rules.md). Sources: [route and tests](../../../../crates/spendsense-http/src/budget.rs), [database tests](../../../../crates/spendsense-postgres/tests/budget_links.rs). Not tried against the deployed API or live sign-in.
