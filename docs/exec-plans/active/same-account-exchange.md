# Exchange currencies inside one account

**Status:** Building
**Updated:** 2027-01-02

## Purpose

A person whose account holds more than one currency can record a conversion inside that
account: MXN leaves its MXN position and USD arrives in its USD position, as one atomic
transfer. Today this is refused, so that conversion cannot be recorded at all. The only
workarounds are two unlinked adjustments, which breaks the atomic `transfer_out` /
`transfer_in` pair, or inventing a second account.

## Why now

The test run of 2027-01-01 found that the two copies of `spendsense-product-requirements.md`
contradict each other on the same numbered decision, and that commit `a3fde81` in the frontend
deleted the test for this feature rather than resolving the disagreement.

| Source | Says |
| --- | --- |
| BE-10 bullet list, **identical in both copies** | "Reject transfers between the same account and currency position where they have no meaningful effect." |
| Frontend copy §8.7 | "The source and destination **account-currency pairs** must be different. Transfers between different currencies within the same account are allowed, following BE-10." |
| Frontend copy decision 7 | "Resolved in favor of BE-10: a user may exchange currencies within the same account." |
| Frontend copy FE-12 | "Allow the same account when source and destination currencies differ, following BE-10." |
| `components/finance/transfers.tsx:200` | "Move money between your accounts, **or exchange currencies within one account**." |
| API copy §8.7 | "The source and destination **accounts** must be different." |
| API copy decision 7 | "Resolved (BE-10, 2026-11-13): transfers require different accounts." |
| API copy, BE-10 contract resolution (2026-11-13) | "…accounts must differ." |

BE-10's own bullet rejects a transfer only where the account **and** the currency position are
both the same, which is a transfer with no effect. The 2026-11-13 contract resolution narrowed
that to "accounts must differ", which changed BE-10 rather than clarifying it. The frontend was
built to the original wording and still promises the feature in its own UI.

The owner decided on 2027-01-02 to keep the requirement and change the API.

## Scope

**Included**

- `TransferDraft::normalize` rejects a transfer only when the account and the currency position
  are both the same.
- The two HTTP refusal messages stop claiming the accounts must differ.
- Unit tests for the allowed and the refused shape.
- A database test that the two movements land on the right positions of one account and that
  both balances change exactly once.
- The API's copy of the requirements and the BE-10 contract resolution are corrected.

**Not included**

- The frontend. Its requirements copy, its restored browser test and the wording of the form are
  a separate pull request in the other project, built on this one.
- Any other transfer rule: the rate, the amounts, the currency checks and atomicity are unchanged.

## Steps

1. Change the rule in `crates/spendsense-app/src/transfer.rs`.
2. Correct the two messages in `crates/spendsense-http/src/transfer.rs`.
3. Extend the unit test with the same-account, different-currency case.
4. Add a database test for the balances of both positions.
5. Correct the API's requirements copy: §8.7, decision 7 and the BE-10 contract resolution.
6. Update the knowledge page for transfers.

## How we know it works

- `./scripts/verify` passes.
- `make test` passes, including the new database test.
- A transfer of MXN 400 to USD 20 at rate 0.05 inside one account holding MXN 20,000 and USD 10
  leaves MXN 19,600.00 and USD 30.00 — the figures the deleted frontend test expected.
- A transfer with the same account **and** the same currency is still refused.

## Progress

- [x] Step 1, rule changed, 2027-01-02
- [x] Step 2, messages corrected, 2027-01-02
- [x] Step 3, unit test extended, 2027-01-02
- [x] Step 4, database test added, 2027-01-02
- [x] Step 5, requirements corrected, 2027-01-02
- [x] Step 6, knowledge page updated, 2027-01-02

## Surprises & Discoveries

- `TransferPatch::apply` ends in `normalize()`, so editing an existing transfer is covered by the
  same single change; no separate patch rule was needed.
- The existing unit case sets the destination account **and** leaves the destination currency
  equal to the source, so it still describes a transfer with no effect and still passes. No test
  had to be weakened or removed.

## Decision Log

| Date | Decision | Why | Replaces |
| --- | --- | --- | --- |
| 2027-01-02 | A transfer is refused only when the account and the currency position are both the same | BE-10's own wording rejects only a transfer with "no meaningful effect"; the product supports several currencies in one account, so a conversion inside one account is a real movement of money | The BE-10 contract resolution of 2026-11-13, "accounts must differ", and decision 7 in the API's copy of the requirements |

## Outcomes & Retrospective

To be filled in when the frontend pull request has landed too.
