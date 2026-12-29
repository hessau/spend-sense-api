# DELETE /v1/budget-links/{linkId}

Last verified: 2026-12-28

Removes a link, in any month. The transaction and the item stay, and the item's status is calculated again.

Returns 204 with no content. Removing the same link again also returns 204. 404 `not_found` means the link is missing or someone else's.

Needs a bearer token and a complete profile. Uses the standard envelopes: 400 invalid input, 401, 403 `profile_required`, 500.

See the [budget rules](../../domains/budgets/rules.md). Sources: [route and tests](../../../../crates/spendsense-http/src/budget.rs), [database tests](../../../../crates/spendsense-postgres/tests/budget_links.rs). Not tried against the deployed API or live sign-in.
