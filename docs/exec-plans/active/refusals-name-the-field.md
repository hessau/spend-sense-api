# A refusal names the field that is wrong

**Status:** Building (unattended run: the owner has not agreed to the intent yet)
**Updated:** January 2, 2027

## Purpose

Every invalid transaction, transfer and date filter answered with one field called `input` and one sentence about "amount, date, category or direction", whatever was wrong. The test run of December 30, 2026 traced about a third of its 50 findings to it (cluster_a). Afterwards a refusal names the field, so the app can mark it.

## Scope

Included: the field and sentence of a `400 validation_error` for transactions, transfers, the transaction list and the dashboard summary.

Not included: what is valid. No request that was accepted is refused now, and none that was refused is accepted. The rule that the destination amount is the source amount times the rate is unchanged.

## Steps

1. `Explain` in the HTTP layer: when the app refuses, check each field and name it.
2. The checks `Explain` uses are the app's own, made public so that each rule has one place: `validate_notes`, `valid_id`, `valid_limit`, `valid_offset`, `validate_rate`, `same_currency_amounts`, `same_currency_rate`. `TransferDraft::normalize` and `TransactionFilter::validate` call the same functions. This is the only change in `spendsense-app`, and it moves code without changing a rule.
3. A transfer patch names ids, description and notes before the merge. A change refused after the merge answers with field `input` and the three things the two sides must agree on, because the request alone cannot show which saved value it meets.

## How we know it works

`./scripts/verify-full` passes. `a_refusal_names_the_field_that_is_wrong` and `a_refused_transfer_names_the_field_that_is_wrong` send one wrong field at a time and read the field named. No existing test changed.

## Progress

- [x] Step 1 (December 31, 2026)
- [x] Steps 2 and 3, from the review (January 2, 2027)

## Surprises & Discoveries

- The first version copied seven app rules into the HTTP layer. The quality review found it.
- A transfer patch can be refused only after it is merged with the saved transfer. The first version blamed `destination_amount` for all of those, also for a long description. The breaker review found it.
- `budget.rs` and `credit_card.rs` in the HTTP layer have older copies of the page and notes limits. Not changed here.

## Decision Log

| Date | Decision | Why | Replaces |
| --- | --- | --- | --- |
| 2026-12-31 | The HTTP layer names the field; the app error stays without one | Giving `TransactionError::InvalidInput` a field touches the app, the adapter and about ten database tests | |
| 2027-01-02 | The HTTP layer calls the app's checks instead of its own copies | One place for each rule (AGENTS.md) | |
| 2027-01-02 | A change refused after the merge names `input`, not `destination_amount` | The cause can be the accounts, the currencies or the amounts, and the request cannot tell which | The first version's `destination_amount` for every such refusal |

## Outcomes & Retrospective

Open until the owner has looked at it.
