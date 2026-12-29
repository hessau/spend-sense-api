# POST /v1/budget-items/{itemId}/links

Last verified: 2026-12-29

Links part or all of an existing transaction to an item of any month. No balance changes. Needs one `Idempotency-Key`.

Body: `transaction_id`, `amount`, a decimal string above zero, and optional `final_payment` (false when left out). With `true`, nothing more will be paid or received for the item: it is paid and has nothing left, also when less than planned was linked. Unknown fields are refused. Returns 201 with `data.id`, the link's ID. A retry returns the same, even if the link was removed since.

| Error | When |
| --- | --- |
| 404 `not_found` | The item or the transaction is missing, someone else's, removed or deleted |
| 409 `budget_link_mismatch` | The type or currency differs, or it is a transfer or an adjustment |
| 409 `budget_already_linked` | The two already have a link |
| 409 `budget_link_too_large` | The transaction does not have that much left |
| 409 `idempotency_conflict` | The key was used for other content |

Needs a bearer token and a complete profile. Uses the standard envelopes: 400 invalid input, 401, 403 `profile_required`, 500.

See the [budget rules](../../domains/budgets/rules.md). Sources: [route and tests](../../../../crates/spendsense-http/src/budget.rs), [database tests](../../../../crates/spendsense-postgres/tests/budget_links.rs). Not tried against the deployed API or live sign-in.
