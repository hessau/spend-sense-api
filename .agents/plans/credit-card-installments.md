# Credit cards, installments, statements, and payment tracking

Status: **Complete — approved backend implementation, checked frontend contracts and documentation delivered. Frontend/deployed integration remains an external release check.**
Prepared: 2026-11-15. Baseline: `main` at `8c79ffb` plus the working-tree proposal/requirements edits described below.

## Final acceptance evidence — 2026-11-15

Backend implementation scope is complete. Frontend rendering/interaction and deployed Auth0/bank integration are outside this repository; the explicitly named manual checks below remain unobserved release checks. Their contracts and examples are delivered rather than represented as implemented UI.

Evidence suites: [C: exact core](../../crates/spendsense-app/src/credit_card.rs), [K: card setup/upgrade/preview](../../crates/spendsense-postgres/tests/credit_cards.rs), [I: purchases/installments](../../crates/spendsense-postgres/tests/installments.rs), [S: statements/closing](../../crates/spendsense-postgres/tests/statements.rs), [P: payments/allocations](../../crates/spendsense-postgres/tests/statement_payments.rs), [R: summary/forecast](../../crates/spendsense-postgres/tests/credit_card_reporting.rs), [H: HTTP/schema/fixture tests](../../crates/spendsense-http/src/credit_card.rs), [T: legacy transactions](../../crates/spendsense-postgres/tests/transactions.rs), [X: transfers/dashboard](../../crates/spendsense-postgres/tests/transfers_reporting.rs). Named tests below are current source functions executed by the final suite.

| Scenario | Authoritative backend evidence / external check |
| --- | --- |
| AC-01 | I full_expense_schedule_and_original_metadata_reconcile: one expense/plan/12 portions. |
| AC-02 | I full_expense_schedule_and_original_metadata_reconcile and X dashboard reconciliation preserve full expense once. |
| AC-03 | S bills_combine_regular_and_old_new_installments_without_double_expense; R summary_reconciles_mixed_bills_multiple_payments_and_future_principal. |
| AC-04 | I database_rejects_incomplete_or_nonconserving_schedules plus C thirds_and_all_precisions_conserve_money verify exact thirds. |
| AC-05 | I invalid_financing_and_dates_never_leave_partial_records rejects zero portions and leaves no records. |
| AC-06 | C original_anchor_survives_short_months_and_leap_years; I sql_periods_match_date_only_rust_rules_in_any_connection_timezone. |
| AC-07 | S local_midnight_boundary_and_closed_purchase_protection. |
| AC-08 | I SQL/Rust equivalence under UTC/Mexico City/Kiritimati and S local midnight use saved timezone, not browser input; frontend display-timezone check remains external. |
| AC-09 | R delayed_first_installment_keeps_full_debt_and_empty_earlier_bills persists delayed portions and closes earlier empty bills. |
| AC-10 | I concurrent retry/original metadata, K configured-create retry and P payment original-result replay/closure checks. |
| AC-11 | I full_expense_schedule_and_original_metadata_reconcile changes normalized intent and conflicts; P changed amount conflicts. |
| AC-12 | P partial_then_full_payment_replays_original_result_and_allows_settled_closure proves 3800/2000/1800 and one movement pair. |
| AC-13 | P prepayment_allocation_moves_no_money_and_excess_remains_visible. |
| AC-14 | P concurrent_payment_retries_create_one_transfer_and_competing_funds_cannot_overpay and one_transfer_cannot_overfund_two_bills_and_future_schedule_survives_payment. |
| AC-15 | P combined_payment_failure_rolls_back_transfer_movements_receipt_and_allocation rejects excess and leaves no movement; unallocated excess discovery tested separately. |
| AC-16 | P prepayment_allocation_moves_no_money_and_excess_remains_visible rejects draft allocation and exposes available funds. |
| AC-17 | P one_transfer_cannot_overfund_two_bills_and_future_schedule_survives_payment; R forecast stays unallocated after full prepayment. |
| AC-18 | S closing_is_concurrent_idempotent_and_rolls_back_if_next_draft_fails. |
| AC-19 | S purchase_committing_before_close_invalidates_reviewed_version and close_committing_before_purchase_rejects_late_source use observed lock waiters. |
| AC-20 | K concurrent_settings_updates_use_expected_version, I stale preview/create and H strict version tests. |
| AC-21 | I planned_financial_fields_are_immutable_but_labels_can_change and S local_midnight_boundary_and_closed_purchase_protection; H immutable error fixtures. |
| AC-22 | P partial/full protection plus allocation_and_transfer_mutation_serialize_in_both_orders; raw SQL guards and API error mapping verified. |
| AC-23 | S closed-period write and close-before-purchase race reject late sources and roll back receipts. |
| AC-24 | C calendar/date tests, I cross-timezone SQL equivalence and R due_month_forecast_keeps_two_periods_in_one_month_and_excludes_closed_portions. |
| AC-25 | C overdue_requires_positive_remainder_after_due_date; S historical overdue and P full payment clears overdue. |
| AC-26 | R mixed bills retains earliest unpaid actual obligation plus separate current draft. |
| AC-27 | K/I/S/P/R owner checks use matching 404 semantics; H malformed/missing/foreign route checks. |
| AC-28 | S inactive history/close, P inactive writes/closed-card replay, R lifecycle capabilities/history. |
| AC-29 | S versions_change_only_for_relevant_sources_and_future_obligations_block_close; raw closure waiting on debt test. |
| AC-30 | K all_card_migrations_preserve_populated_transfers_tombstones_and_receipts plus I legacy metadata, T and X regressions. |
| AC-31 | R reporting_aggregates_multiple_plans_without_page_or_join_inflation and H paging/null contracts. Frontend loading/failure display remains an external check. |
| AC-32 | K unsupported income/adjustment guards, immutable purchase guards and P preserved future schedule. No refund/rescheduling endpoint exists; guide explicitly excludes these actions. |
| AC-33 | I full-expense purchase has 8000 available from 20000 after 12000 principal. |
| AC-34 | K/I/H successful nonblocking warnings and committed over-limit writes; frontend Record anyway interaction remains external. |
| AC-35 | I previews_are_read_only_and_plan_reads_are_paged_and_owner_scoped verifies no writes; frontend Go back preserves draft and submits no save, documented as an external check. |
| AC-36 | C limits_warn_without_rejecting_and_payments_restore_credit includes exact-limit zero availability/no warning. |
| AC-37 | K limit clearing, C no-limit impact, R no-limit summary and H null-limit fixture. |
| AC-38 | C already-over-limit impact reports full projected excess; R recorded debt/limit aggregates agree. |
| AC-39 | K card_limits_are_informational_and_identity_is_preserved permits reducing limits below debt without changing debt. |
| AC-40 | I concurrent_independent_purchases_can_exceed_limit_with_committed_impacts: both save after safe preview; one committed warning and accurate final 30000 debt. |
| AC-41 | P payment releases credit and existing allocation leaves both balances/credit unchanged. |
| AC-42 | C positive credit formula; R empty_no_limit_credit_and_lifecycle_states_are_distinct. |
| AC-43 | K/I stale versions and read-only preview; H rejects unsupported fields. Frontend acknowledgement reset/re-preview after changed inputs is an external check. |
| AC-44 | K settings_and_credit_preview_are_owned_exact_and_read_only verifies replacement impact; transaction update calls expense_impact with the locked previous draft, then returns committed set_impact. |
| AC-45 | I saved original metadata after source/limit changes, P original operation replay and independent purchase race; clients refetch live summary per shared contract. |

Final commands: make test passed 126 tests (21 application, 40 HTTP, 65 PostgreSQL) on isolated SQLx-created databases; cargo fmt --all -- --check and cargo clippy --workspace --all-targets --locked -- -D warnings passed. Local Docker PostgreSQL readiness was verified by make test. Populated-schema upgrades were tested twice without application data resets. The 20 saved fixtures match newly serialized responses and the generated API has 41 operations/31 paths. Documentation links, source inventory and whitespace checks are recorded after final review.

The final source uses existing BigDecimal/chrono/SQLx dependencies. No commits, push, merge, application database migration, frontend work or deployment was requested/performed. Preserve immutable historical bills and migrate forward; unsupported imports/refunds/calendar changes remain explicit future work rather than unfinished initial scope.

## Goal and accepted scope

Implement manually tracked credit cards that recognize a purchase's full expense immediately, schedule monthly interest-free installments, produce full statements, and track payments against those statements. Show the next actual payment and its regular-purchase/installment breakdown separately from total debt and open-period estimates. Track optional credit limits with a warning and **Record anyway**, never a rejection solely for exceeding a limit.

On 2026-11-15 the user selected **full statements and payment tracking**, **one currency per card**, **monthly interest-free installments**, and **new cards starting at zero debt**. The user also accepted the billing defaults and initial payment/unsupported-movement rules recorded below. Existing-debt imports and refunds require a later design. These accepted choices supersede the corresponding open-scope rows in the earlier [proposal](../../docs/proposals/credit-card-installments.md); remaining technical proposals are identified separately.

No frontend source exists in this repository. This plan covers backend work and the contract/fixtures the frontend needs; it does not authorize creating a frontend here.

### Observable outcomes

- One $12,000 purchase in 12 installments creates one $12,000 expense and twelve scheduled $1,000 portions, not twelve future ledger expenses.
- A bill includes regular purchases in full plus eligible installments from both current and older purchases. Expense charts still count the original purchase only once.
- A $3,800 bill receiving $2,000 has $1,800 remaining. Payment changes source/card balances once; allocation alone changes no ledger balance.
- Full financed principal consumes credit immediately; an incoming payment releases credit before allocation. An over-limit purchase can still be recorded.
- Statement contents/dates are frozen at closing. Payment status remains derived and can change independently.
- Requests remain owner-scoped, exact-decimal, retry-safe, and consistent under concurrent closing, edits, and payment allocation.
- Existing non-card account, transfer, transaction, dashboard, and legacy receipt behavior remains compatible.
- All 45 [proposal acceptance scenarios](../../docs/proposals/credit-card-installments.md#13-acceptance-scenarios) are mapped to verification, subject to the decisions below.

## Evidence and current-state findings

Read alongside the [knowledge index](../knowledge/INDEX.md), [accounts](../knowledge/domains/accounts/rules.md), [transactions](../knowledge/domains/transactions/rules.md), [transfers/reporting](../knowledge/domains/transfers/rules.md), and [HTTP conventions](../../README.md#http-contract).

Original planning-baseline findings (historical; subsequent implementation notes and the current checkpoint supersede changed areas):

1. [`AccountStore::create`](../../crates/spendsense-app/src/account.rs) has no card settings or idempotency key; account category allowlists exist in app, PostgreSQL, and HTTP. [`check_type`](../../crates/spendsense-postgres/src/account.rs) explicitly excludes credit.
2. [`financial_transaction` balance projection](../../crates/spendsense-postgres/src/account.rs) includes every live row, regardless of date. Scheduling through future expense rows would immediately alter balances and double-count expense if the original purchase also exists.
3. [`TransactionStore::create`](../../crates/spendsense-postgres/src/transaction.rs) reserves a receipt, locks the account, writes one row, and stores `to_jsonb(ft)`. Replay decodes that stored composite, not the current transaction. Adding plan identity or warnings requires a historical metadata snapshot too.
4. [`TransferStore::update_transfer` and `delete_transfer`](../../crates/spendsense-postgres/src/transfer.rs) lock the existing transfer **before** sorted accounts. New allocations must respect that ordering. Statement closing must not later take a transfer lock while holding a card lock.
5. [`DashboardStore::dashboard`](../../crates/spendsense-postgres/src/dashboard.rs) uses a repeatable-read snapshot and separates lifetime balances from UTC period expenses. Preserve it; add card summaries through separate routes rather than reinterpret existing fields.
6. [`guard_transaction_write`](../../crates/spendsense-postgres/migrations/20261112000002_transactions.sql) enforces lifecycle and category rules. Existing SQL guards need complementary card protections, not only HTTP checks.
7. [`reference_data.rs` tests](../../crates/spendsense-postgres/tests/reference_data.rs) expect exactly two types and currently reject inserting a `credit` type. Those assertions must change intentionally.

Known stale knowledge: account rules still say transfers remain BE-10 even though transfers are implemented; old table pages/test counts do not establish the current suite result. Correct verified descriptions in stage 7; do not carry forward old test counts as new evidence.

### Working-tree boundary

At planning start there are existing edits to `README.md`, `spendsense-product-requirements.md`, `spendsense-future-features.md`, `.agents/knowledge/INDEX.md`, `.agents/knowledge/architecture/components/backend-workstream-status.md`, `.agents/knowledge/data/tables/reference-data.md`, and untracked `docs/`. Preserve them. Read the proposal from that working tree; do not reset, overwrite, commit, or infer implementation from those edits. This planning turn changes only this file and the plans index.

## Decisions, defaults, and readiness gates

The accepted scope and completed code checkpoints below define the implemented backend contract. The original planning proposals/gates are retained as history and superseded by final acceptance evidence. D2, the current-closing-date default in D3, manual allocation in D5, closed-statement immutability, and deferred calendar changes in D7 are confirmed by the user's latest answers. Numeric bounds, API mechanics, and other technical details below remain design choices rather than additional user selections.

### Confirmed billing and payment decisions — 2026-11-15

- Include the entire closing day in the card's IANA timezone. A purchase after that local day belongs to the next billing period.
- Calculate the due date using a configurable number of calendar days after closing, without a business-day adjustment in this version.
- Default the first installment to the closing date of the purchase's eligible current period. Monthly portions remain separate from the original full-price expense.
- Preserve closed statement contents and billing dates. Payment totals/status may change through allocations without changing the closed purchase snapshot.
- Defer billing-calendar changes; continue allowing credit-limit changes. Exceeding a limit remains a nonblocking warning with **Go back** and **Record anyway** choices.
- Allocate payments manually to closed statements. Show prepayments and excess incoming funds as unallocated until the user assigns them; do not automatically settle the oldest bill.
- Reject card income, adjustments, outgoing transfers, and purchases backdated into closed periods, so unsupported movements cannot introduce obligations outside the billing model.

These confirmations settle the financial questions; they do not establish that unfinished code is verified or that the remaining code proposals are ready for implementation.

### Historical confirmation checkpoint (superseded by final acceptance evidence)

The working tree contains statement schema, application models/ports, and PostgreSQL close/read logic in addition to the previously recorded card/installment work. The HTTP card router currently exposes settings, credit preview, installment preview and plan reads; it does not yet expose statement, payment, summary or forecast routes. The payment migration and payment/reporting test files listed in the inventory are not present. Existing knowledge pages that say statement storage is absent are therefore stale relative to this partial working tree, but must not be upgraded to a verified implementation claim without completing the corresponding checks.

This confirmation turn edits only this plan and its index. Existing source edits are preserved. Historical implementation notes and verification records below describe earlier work; no application tests or migrations are run as part of recording these decisions.

The remaining sequence is: finish and verify statement snapshots/closing and APIs (stage 4), implement atomic payments and allocation protections (stage 5), add authoritative summary/forecast responses and frontend fixtures (stage 6), then reconcile documentation and run release checks (stage 7). Complete the exact code proposals required by each stage before coding its outstanding changes.

| ID | Proposed default | Required before |
| --- | --- | --- |
| D1 | Category `credit`, type `Credit Card`; one immutable account currency; zero opening balance | Stage 2 |
| D2 | Closing day 1–31 clamped to month end; due 1–90 calendar days after close; card IANA timezone; closing day fully included | Calendar/storage code |
| D3 | First billing date defaults to current eligible closing date; override only to a later open period; count 2–120; remainder minor units go to earliest installments | Schedule DTO/constraints |
| D4 | Initial statement starts at the current billing cycle on card creation; manual idempotent close after period end creates the next draft; GETs never persist/close bills | Statement routes |
| D5 | Manual allocation to closed bills; prepayments/excess remain discoverable and unallocated; no automatic oldest-due allocation | Payment routes |
| D6 | No financial edits or deletion of planned/billed purchases; description/notes allowed; category changes blocked once planned/billed | Transaction guards |
| D7 | Block calendar changes after any statement has been created initially; limit-only edits remain allowed. A later effective-date design can relax this | Settings PATCH |
| D8 | New optional account-create idempotency key, required for cards, preserving unkeyed non-card create | Account contracts |
| D9 | No runtime rollout flag initially; deploy only the complete release after all stages pass; no partial-stage production deployment | Deployment |
| D10 | Forecast windows up to 24 due-months per request; ordinary list default 50/max 100; the full plan still supports up to 120 months | Read contracts |

D4 needs an exact draft-version policy: source-changing card writes should invalidate the affected draft's version, including metadata visible in the draft. A replay should return a closed statement even if the submitted version is old, provided it is the same statement already closed. A new close must check the reviewed version and eligibility under locks.

### Original readiness gates (resolved by the implemented checkpoints below)

- The initial period policy must define the earliest allowed backdated purchase and first installment. Recommend no earlier than the card's first tracked period; do not invent historical statements or accept expenses that can never be billed.
- Unsupported card income, adjustments and outgoing transfers are now explicitly rejected by the accepted scope. Remaining payment work must verify transfer-date edits and allocated-transfer protection so later changes cannot undermine settlement history.
- Missing-period advancement must be bounded and explicit. Decide whether closing one period creates only its immediate successor, or whether a separate advance operation can materialize a bounded sequence of empty drafts.
- IANA date-to-instant conversion around midnight transitions needs a tested policy. Prefer PostgreSQL timezone conversion initially, avoiding a second timezone database in the app. Validate names using `pg_timezone_names`; ambiguous/nonexistent local boundaries need explicit behavior before marking calendar code ready.
- Account-create response snapshot encoding has prior implementation notes below. Outstanding shared transfer helper boundaries, payment receipt codecs, capabilities, payment/reporting DTOs, and payment SQL guards still need complete file-by-file code proposals before those stages are ready.

There are **no placeholders authorized for coding** below. Code blocks are focused design proposals, not a claim that the whole feature is already specified. Where a step says “readiness gate,” complete its missing exact edits in this plan and obtain agreement on material behavior before implementing that stage. Do not improvise missing business rules from a helper name.

## Single candidate change inventory

This inventory is the outer boundary of the proposed work. Being listed does not authorize an unresolved edit. Paths are repository-relative; no deletions, schema resets, old migration edits, frontend files, or configuration changes are planned.

| Exact path | Action | Stage | Code area / purpose |
| --- | --- | --- | --- |
| `crates/spendsense-app/src/credit_card.rs` | Create | 1–5 | Domain values, schedule/calendar functions, ports, credit impact, statement/payment commands |
| `crates/spendsense-app/src/lib.rs` | Edit | 1 | Export credit-card module |
| `crates/spendsense-app/src/account.rs` | Edit | 2 | Card create command/settings, category allowlist, result metadata, errors; recording-store tests |
| `crates/spendsense-app/src/transaction.rs` | Edit | 3 | Optional plan create command, result metadata, errors, use-case delegation and tests |
| `crates/spendsense-postgres/migrations/20261115000000_credit_card_foundation.sql` | Create | 2 | Credit reference data, settings, account receipts, card account invariants |
| `crates/spendsense-postgres/migrations/20261115000001_installment_statements.sql` | Create | 3–4 | Plans, schedule, statements/items, transaction receipt metadata, source immutability and billing guards |
| `crates/spendsense-postgres/migrations/20261115000002_statement_payments.sql` | Create | 5 | Allocations, payment operation receipts, allocated transfer protections |
| `crates/spendsense-postgres/src/credit_card.rs` | Create | 2–6 | Shared SQL helpers, CardStore adapter, statement/forecast/payment queries |
| `crates/spendsense-postgres/src/lib.rs` | Edit | 2 | Register adapter module; existing reference-data query stays generic |
| `crates/spendsense-postgres/src/account.rs` | Edit | 2,4 | Create settings/initial statement atomically; projections; card type/currency/closure guards |
| `crates/spendsense-postgres/src/transaction.rs` | Edit | 3–4 | Atomic plan creation, enriched receipts, protected edits/deletes, draft invalidation |
| `crates/spendsense-postgres/src/transfer.rs` | Edit | 5 | Reusable in-transaction transfer creation, allocated-transfer edit/delete guard |
| `crates/spendsense-http/src/credit_card.rs` | Create | 2–6 | New handlers/DTOs/errors, in-module routed tests |
| `crates/spendsense-http/src/account.rs` | Edit | 2 | Settings input/output, card category, optional create key, errors, Store mock |
| `crates/spendsense-http/src/transaction.rs` | Edit | 3 | Optional plan input, additive response fields, warning mapping, Store fixtures |
| `crates/spendsense-http/src/lib.rs` | Edit | 2,6 | AppState card port; backward-compatible router composition; protected routes; existing routed fixtures |
| `crates/spendsense-http/src/main.rs` | Edit | 2 | Supply PostgreSQL card port to new router entry point |
| `crates/spendsense-http/src/docs.rs` | Edit | 2–6 | Register operations/schemas/tags and update contract assertions |
| `crates/spendsense-postgres/tests/credit_cards.rs` | Create | 2 | Settings, migration preservation, safe create retries, type/currency/closure |
| `crates/spendsense-postgres/tests/installments.rs` | Create | 3 | Schedule persistence, rollback, full expense, legacy/new receipt replay |
| `crates/spendsense-postgres/tests/statements.rs` | Create | 4 | Membership, boundary/timezone, closing, mutation races and history |
| `crates/spendsense-postgres/tests/statement_payments.rs` | Create | 5 | Combined payment, allocations, lock races, rollback, transfer protections |
| `crates/spendsense-postgres/tests/credit_card_reporting.rs` | Create | 6 | Summary/forecast reconciliation, pagination, ownership, query behavior |
| `crates/spendsense-postgres/tests/reference_data.rs` | Edit | 2 | Credit seed/order/retirement and invalid-category assertions |
| `crates/spendsense-postgres/tests/accounts.rs` | Edit | 2 | Existing create helper compatibility and card-specific regression |
| `crates/spendsense-postgres/tests/transactions.rs` | Edit | 3 | Existing create signatures/fixtures and legacy replay regression |
| `crates/spendsense-postgres/tests/transfers_reporting.rs` | Edit | 3,5 | Transaction fixture metadata and non-card transfer/dashboard regression |
| `README.md` | Edit | 7 | Actual shipped card behavior, operations and limitations |
| `spendsense-product-requirements.md` | Edit | 7 | Accepted scope, implementation status; retain MVP/extension distinction unless separately changed |
| `spendsense-future-features.md` | Edit | 7 | F-09 status and remaining deferred behavior |
| `docs/proposals/credit-card-installments.md` | Edit | 0,7 | Resolve accepted choices and reconcile candidate/actual contracts |
| `docs/fixtures/credit-card-contracts.json` | Create | 6 | Validated frontend fixtures: settings, preview, create, bill, payment, summary, errors |
| `.agents/knowledge/domains/credit-cards/rules.md` | Create | 7 | Verified card/calendar/limit invariants |
| `.agents/knowledge/data/tables/credit-card-billing.md` | Create | 7 | Verified settings/plan/schedule/statement/allocation/receipt storage |
| `.agents/knowledge/flows/credit-card-purchase-to-payment.md` | Create | 7 | Verified atomic flow and payment-vs-expense behavior |
| `.agents/knowledge/api/credit-card-contracts.md` | Create | 7 | Shared money/date/warning/version/capability conventions; link generated route docs |
| `.agents/knowledge/domains/accounts/rules.md` | Edit | 7 | Card creation/currency/lifecycle rules; remove stale transfer claim |
| `.agents/knowledge/domains/transactions/rules.md` | Edit | 7 | Plans, immutable sources, response receipts |
| `.agents/knowledge/domains/transfers/rules.md` | Edit | 7 | Allocation guards, payment lock order |
| `.agents/knowledge/data/tables/reference-data.md` | Edit | 7 | Credit category/type seeds and retirement |
| `.agents/knowledge/data/tables/account.md` | Edit | 7 | Card settings projection and atomic creation |
| `.agents/knowledge/data/tables/financial-transaction.md` | Edit | 7 | Receipt extensions and source protections |
| `.agents/knowledge/data/tables/transfer.md` | Edit | 7 | Combined operation helper and allocation restrictions |
| `.agents/knowledge/architecture/components/backend-workstream-status.md` | Edit | 7 | Only verified delivered card coverage and limits |
| `.agents/knowledge/INDEX.md` | Edit | 7 | Link new verified pages |
| `.agents/plans/credit-card-installments.md` | Create/update | All | Resolve gates, track evidence, permitted deviations and checks |
| `.agents/plans/INDEX.md` | Edit | 0,7 | Plan link/status |
| `.agents/knowledge/api/documentation-coverage.md` | Create/update | 7 | Documentation-only verified contract/coverage refresh; previously recorded knowledge deviation |
| `.agents/knowledge/api/endpoints/delete__v1__transactions__param-transactionid.md` | Create/update | 7 | Documentation-only verified contract/coverage refresh; previously recorded knowledge deviation |
| `.agents/knowledge/api/endpoints/get__v1__accounts.md` | Create/update | 7 | Documentation-only verified contract/coverage refresh; previously recorded knowledge deviation |
| `.agents/knowledge/api/endpoints/get__v1__accounts__param-accountid__credit-card-settings.md` | Create/update | 7 | Documentation-only verified contract/coverage refresh; previously recorded knowledge deviation |
| `.agents/knowledge/api/endpoints/get__v1__accounts__param-accountid__credit-card-summary.md` | Create/update | 7 | Documentation-only verified contract/coverage refresh; previously recorded knowledge deviation |
| `.agents/knowledge/api/endpoints/get__v1__accounts__param-accountid__installment-forecast.md` | Create/update | 7 | Documentation-only verified contract/coverage refresh; previously recorded knowledge deviation |
| `.agents/knowledge/api/endpoints/get__v1__accounts__param-accountid__installment-plans.md` | Create/update | 7 | Documentation-only verified contract/coverage refresh; previously recorded knowledge deviation |
| `.agents/knowledge/api/endpoints/get__v1__accounts__param-accountid__statements.md` | Create/update | 7 | Documentation-only verified contract/coverage refresh; previously recorded knowledge deviation |
| `.agents/knowledge/api/endpoints/get__v1__accounts__param-accountid__unallocated-card-payments.md` | Create/update | 7 | Documentation-only verified contract/coverage refresh; previously recorded knowledge deviation |
| `.agents/knowledge/api/endpoints/get__v1__installment-plans__param-planid.md` | Create/update | 7 | Documentation-only verified contract/coverage refresh; previously recorded knowledge deviation |
| `.agents/knowledge/api/endpoints/get__v1__statements__param-statementid.md` | Create/update | 7 | Documentation-only verified contract/coverage refresh; previously recorded knowledge deviation |
| `.agents/knowledge/api/endpoints/get__v1__statements__param-statementid__items.md` | Create/update | 7 | Documentation-only verified contract/coverage refresh; previously recorded knowledge deviation |
| `.agents/knowledge/api/endpoints/get__v1__statements__param-statementid__payments.md` | Create/update | 7 | Documentation-only verified contract/coverage refresh; previously recorded knowledge deviation |
| `.agents/knowledge/api/endpoints/get__v1__transactions.md` | Create/update | 7 | Documentation-only verified contract/coverage refresh; previously recorded knowledge deviation |
| `.agents/knowledge/api/endpoints/get__v1__transactions__param-transactionid.md` | Create/update | 7 | Documentation-only verified contract/coverage refresh; previously recorded knowledge deviation |
| `.agents/knowledge/api/endpoints/patch__v1__accounts__param-accountid__credit-card-settings.md` | Create/update | 7 | Documentation-only verified contract/coverage refresh; previously recorded knowledge deviation |
| `.agents/knowledge/api/endpoints/patch__v1__transactions__param-transactionid.md` | Create/update | 7 | Documentation-only verified contract/coverage refresh; previously recorded knowledge deviation |
| `.agents/knowledge/api/endpoints/post__v1__accounts.md` | Create/update | 7 | Documentation-only verified contract/coverage refresh; previously recorded knowledge deviation |
| `.agents/knowledge/api/endpoints/post__v1__accounts__param-accountid__credit-impact-preview.md` | Create/update | 7 | Documentation-only verified contract/coverage refresh; previously recorded knowledge deviation |
| `.agents/knowledge/api/endpoints/post__v1__accounts__param-accountid__installment-preview.md` | Create/update | 7 | Documentation-only verified contract/coverage refresh; previously recorded knowledge deviation |
| `.agents/knowledge/api/endpoints/post__v1__statements__param-statementid__close.md` | Create/update | 7 | Documentation-only verified contract/coverage refresh; previously recorded knowledge deviation |
| `.agents/knowledge/api/endpoints/post__v1__statements__param-statementid__payment-allocations.md` | Create/update | 7 | Documentation-only verified contract/coverage refresh; previously recorded knowledge deviation |
| `.agents/knowledge/api/endpoints/post__v1__statements__param-statementid__payments.md` | Create/update | 7 | Documentation-only verified contract/coverage refresh; previously recorded knowledge deviation |
| `.agents/knowledge/api/endpoints/post__v1__transactions.md` | Create/update | 7 | Documentation-only verified contract/coverage refresh; previously recorded knowledge deviation |

No new external dependency is required by the current candidate: use existing `BigDecimal`, `chrono::NaiveDate`/`Months`, SQLx, and PostgreSQL timezone conversion. If dependency/API investigation reveals a required manifest or lockfile change, inventory it and update the plan before editing.

## Stage 0 — Freeze contracts and resolve remaining defaults

**Outcome:** approved financial rules and DTOs, with no claim that a warning is strict credit enforcement. Depends on accepted scope above.

### Code map and preview

| File | Preview | Step |
| --- | --- | --- |
| `docs/proposals/credit-card-installments.md` | `Full statements; one currency; zero opening debt; interest-free monthly plans` | 0.1 |
| `.agents/plans/credit-card-installments.md` | `Draft -> Ready for review only after complete diffs and decisions` | 0.2 |
| `.agents/plans/INDEX.md` | `Credit cards ... — Draft` | 0.2 |

### 0.1 Resolve proposal differences

Focused documentation replacement to make during plan finalization:

```diff
- Full statements or forecast only? — open
+ Full statements and payment tracking — selected 2026-11-15
- One currency / zero-debt onboarding / interest-free scope — proposed
+ One currency, zero-debt onboarding, monthly interest-free installments — selected 2026-11-15
```

Keep D2–D10 and correction gaps marked proposed until resolved. D7 is deliberately stricter than the earlier “open period” wording: a card normally always has an open period, so otherwise the calendar-settings UI would suggest an operation that is almost never available. Limit-only edits must remain possible.

### 0.2 Finalize the implementation boundary

```markdown
Status: Draft
Implementation gate: final schema guards, receipt codecs, DTOs, and handler diffs
must be present before the corresponding stage can be approved for coding.
```

This text prevents schematic SQL/helper proposals from being mistaken for executable instructions. The plans-index entry points to this document and summarizes the accepted scope.

### Verification checklist

- [x] Record the selected scope in the proposal without accepting unrelated defaults.
- [x] Resolve calendar, allocation, source mutation, safe creation, and period-advancement decisions.
- [x] Expand every readiness-gated edit into concrete code/diffs before approving its stage.
- [x] Freeze frontend fixture/error contracts and the backend release boundary; deliver checked handoff artifacts.

## Stage 1 — Exact schedule and credit-impact rules

**Outcome:** pure Rust functions for money and dates, independently testable without PostgreSQL. Depends on D2/D3 for bounds and anchor policy.

### Code map and preview

| File | Preview | Step |
| --- | --- | --- |
| `crates/spendsense-app/src/lib.rs` | `pub mod credit_card;` | 1.1 |
| `crates/spendsense-app/src/credit_card.rs` | `credit_impact`, `split_principal`, `monthly_date`, values/errors/tests | 1.2–1.4 |

### 1.1 Export the domain

```rust
pub mod credit_card;
```

The new module belongs in the application crate because money and installment rules must not depend on Axum or SQLx.

### 1.2 Credit impact

Proposed new types and meaningful function body:

```rust
use bigdecimal::{BigDecimal, Zero};
use chrono::{Months, NaiveDate};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CardError {
    InvalidInput,
    NotFound,
    VersionConflict,
    ClosedPeriod,
    ImmutablePurchase,
    AllocationConflict,
    LifecycleConflict,
    Storage,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreditImpact {
    pub credit_limit: Option<BigDecimal>,
    pub current_balance: BigDecimal,
    pub projected_balance: BigDecimal,
    pub available_credit: Option<BigDecimal>,
    pub projected_available_credit: Option<BigDecimal>,
    pub projected_over_limit_amount: Option<BigDecimal>,
}

impl CreditImpact {
    pub fn warns(&self) -> bool {
        self.projected_over_limit_amount
            .as_ref().is_some_and(|v| v > &BigDecimal::zero())
    }
}

pub fn credit_impact(
    limit: Option<&BigDecimal>,
    current: &BigDecimal,
    projected: &BigDecimal,
) -> CreditImpact {
    let available = |balance: &BigDecimal| {
        limit.map(|v| (v + balance).max(BigDecimal::zero()))
    };
    CreditImpact {
        credit_limit: limit.cloned(),
        current_balance: current.clone(),
        projected_balance: projected.clone(),
        available_credit: available(current),
        projected_available_credit: available(projected),
        projected_over_limit_amount:
            limit.map(|v| (-projected - v).max(BigDecimal::zero())),
    }
}
```

`Option` represents an unconfigured limit; it is not infinity or zero. References borrow exact decimals instead of moving caller-owned values; returned values own their copies. This function never rejects excess debt. Validation of a configured positive, currency-precision limit happens before calling it. A new expense uses `projected = current - amount`; an allowed expense edit uses `current + old_amount - new_amount`.

### 1.3 Schedule amounts and dates

```rust
pub fn split_principal(
    total: &BigDecimal, count: u16, places: i16,
) -> Result<Vec<BigDecimal>, CardError> {
    if !(2..=120).contains(&count) || !(0..=4).contains(&places) {
        return Err(CardError::InvalidInput);
    }
    crate::transaction::validate_amount(total, places)
        .map_err(|_| CardError::InvalidInput)?;
    let unit = BigDecimal::new(1.into(), i64::from(places));
    let base = (total / BigDecimal::from(count)).with_scale(i64::from(places));
    if base < unit {
        return Err(CardError::InvalidInput);
    }
    let mut remainder = total - &base * BigDecimal::from(count);
    let mut values = vec![base; usize::from(count)];
    for value in &mut values {
        if remainder >= unit {
            *value += &unit;
            remainder -= &unit;
        }
    }
    if !remainder.is_zero() {
        return Err(CardError::InvalidInput);
    }
    Ok(values)
}

pub fn monthly_date(anchor: NaiveDate, offset: u32)
    -> Result<NaiveDate, CardError>
{
    anchor.checked_add_months(Months::new(offset))
        .ok_or(CardError::InvalidInput)
}
```

All division stays decimal and the total is conserved. The candidate count bound follows D3. Derive every monthly date from the **original** anchor; repeatedly adding a month to February's clamped date would drift. The final stage must pass warnings-denied Clippy.

Readiness gate: add complete `CardSettings`, `PlanInput`, `InstallmentDraft`, period/close-date calculation and timezone-port result types once D2/D3 and earliest-date rules are frozen. Their final definitions must agree with database/DTO types; this step does not authorize guessing their omitted fields.

### 1.4 Domain tests in `credit_card.rs`

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Datelike;

    #[test]
    fn thirds_conserve_principal() {
        let parts = split_principal(&BigDecimal::from(100), 3, 2).unwrap();
        let expected = ["33.34", "33.33", "33.33"]
            .map(|v| v.parse::<BigDecimal>().unwrap());
        assert_eq!(parts, expected.to_vec());
        assert_eq!(parts.into_iter().sum::<BigDecimal>(), BigDecimal::from(100));
    }

    #[test]
    fn full_purchase_consumes_credit() {
        let v = credit_impact(
            Some(&BigDecimal::from(20000)),
            &BigDecimal::zero(), &BigDecimal::from(-12000),
        );
        assert_eq!(v.projected_available_credit, Some(BigDecimal::from(8000)));
        assert!(!v.warns());
    }

    #[test]
    fn original_anchor_does_not_drift() {
        let anchor = NaiveDate::from_ymd_opt(2027, 1, 31).unwrap();
        assert_eq!(monthly_date(anchor, 1).unwrap().day(), 28);
        assert_eq!(monthly_date(anchor, 2).unwrap().day(), 31);
    }
}
```

Tests check financial outcomes, not only that a function returns its own intermediate values. Expand the same module for null/exact/over limits, positive card credits, counts too large for the amount, currencies with 0–4 places, leap years, overflow, and due dates crossing years.

### Verification checklist

- [x] Add module/types/functions and resolve the omitted calendar/type definitions, using the final Stage 1 source below.
- [x] Validate decimal conservation and no zero installments over accepted counts/precisions.
- [x] Verify full-amount credit consumption, null/exact/exceeded limits, credit balances, edit replacement, and payment restoration (AC-04–06, 24, 33–44).
- [x] Run `cargo test -p spendsense-app --locked` (20 tests passed, including nine new card tests); formatting and crate-targeted Clippy with warnings denied passed on 2026-11-15.

## Stage 2 — Card foundation, settings, and safe account creation

**Outcome:** one-currency zero-debt cards can be created atomically and retried safely. Do not deploy this partial stage to users. Depends on stage 1 and D1/D2/D7/D8.

### Code map and preview

| File | Preview | Step |
| --- | --- | --- |
| `crates/spendsense-postgres/migrations/20261115000000_credit_card_foundation.sql` | `credit_card_settings`, `account_create_receipt`, deferred card invariant | 2.1 |
| `crates/spendsense-app/src/account.rs` | `create_configured(..., key, settings)`; allow `credit` | 2.2 |
| `crates/spendsense-app/src/credit_card.rs` | `CardStore` settings/preview methods | 2.2 |
| `crates/spendsense-postgres/src/account.rs` | create through one internal transaction, optional settings projection | 2.3 |
| `crates/spendsense-postgres/src/credit_card.rs` | settings validation, credit projection, receipt helpers | 2.3 |
| `crates/spendsense-postgres/src/lib.rs` | `mod credit_card;` | 2.3 |
| `crates/spendsense-http/src/account.rs` | nullable settings DTO, optional header key; category `credit` | 2.4 |
| `crates/spendsense-http/src/credit_card.rs` | settings/detail/update/credit-impact-preview | 2.4 |
| `crates/spendsense-http/src/lib.rs` | optional `Arc<dyn CardStore>`, new composition entry point | 2.4 |
| `crates/spendsense-http/src/main.rs` | `Some(database.clone())` for cards | 2.4 |
| `crates/spendsense-http/src/docs.rs` | register settings/preview operations and auth/error contracts | 2.4 |
| `crates/spendsense-postgres/tests/credit_cards.rs` | create/replay/settings/raw-SQL guard scenarios | 2.5 |
| `crates/spendsense-postgres/tests/reference_data.rs` | three categories; invalid category is `unknown` | 2.5 |
| `crates/spendsense-postgres/tests/accounts.rs` | non-card create remains valid | 2.5 |

### 2.1 Forward-only schema

Focused migration proposal:

```sql
INSERT INTO account_category(code) VALUES ('credit');
INSERT INTO account_type(name, category) VALUES ('Credit Card', 'credit');

CREATE TABLE credit_card_settings (
    account_id BIGINT PRIMARY KEY REFERENCES account(id),
    credit_limit NUMERIC(19,4),
    closing_day SMALLINT NOT NULL CHECK (closing_day BETWEEN 1 AND 31),
    due_days_after_close SMALLINT NOT NULL
        CHECK (due_days_after_close BETWEEN 1 AND 90),
    billing_timezone TEXT NOT NULL,
    version BIGINT NOT NULL DEFAULT 1 CHECK (version > 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (credit_limit IS NULL OR
        (credit_limit > 0 AND credit_limit < 1000000000000000))
);

CREATE TABLE account_create_receipt (
    user_id BIGINT NOT NULL REFERENCES app_user(id),
    key VARCHAR(128) NOT NULL,
    request JSONB NOT NULL,
    account_id BIGINT REFERENCES account(id),
    snapshot JSONB,
    PRIMARY KEY (user_id, key),
    CHECK ((account_id IS NULL) = (snapshot IS NULL))
);
```

`credit_limit` has no comparison with current debt: excess debt is permitted. A deferred completion trigger must reject unfinished account receipts at commit, matching existing financial receipt guarantees. Add the existing key syntax constraint too.

Readiness gate: expand full trigger definitions for card/settings equivalence, exactly one immutable currency, zero opening onboarding, valid IANA timezone, and limit precision. Guard account-type/settings/currency changes under the parent lock; do not impose card rules on old non-card rows. Verify that this migration can apply to populated databases without deleting/backfilling financial history. Initial statement creation is completed in stage 4; no partial production deploy is allowed.

### 2.2 Application interface compatibility

Prefer keeping the existing non-card `Accounts::create` signature for callers/tests, delegating to a new command. Introduce a configured-create method on the store with an explicit default for mocks until they are updated:

```rust
// spendsense-app/src/account.rs — focused interface proposal
pub struct AccountCreateOptions {
    pub key: Option<String>,
    pub card_settings: Option<crate::credit_card::CardSettings>,
}

// Add to AccountStore; final concrete return/errors must match the existing trait.
// create_configured takes the existing creation arguments plus AccountCreateOptions.
// Accounts::create_configured validates the key/settings and delegates once.

// Existing category validation changes only this allowlist:
matches!(category, "transactional" | "savings" | "credit")
```

Readiness gate: write the full configured-create method signature/body, compatibility forwarding method, Account settings field, typed settings-change command and error mappings. New defaults must not silently drop settings in a mock/adapter; a default may return an explicit unsupported/storage result for nonempty options, never create an unconfigured card.

For `credit_card.rs`, the port is the application boundary, not a SQL abstraction leak:

```rust
#[async_trait::async_trait]
pub trait CardStore: Send + Sync {
    async fn settings(&self, owner: i64, account: i64)
        -> Result<CardSettings, CardError>;
    async fn credit_preview(&self, owner: i64, input: CreditPreviewInput)
        -> Result<CreditPreview, CardError>;
}
```

`async_trait` permits storing a shared trait object behind `Arc`. Inputs/results need complete field definitions in stage 0/1. Settings PATCH must distinguish omitted limit (retain) from null (clear); keep the established nullable-patch approach rather than ordinary `Option` that merges both cases.

### 2.3 Account persistence and settings

In `account.rs`, change `check_type` to return the selected category under its existing SHARE lock. Before insert, validate card iff settings exist, one zero-opening position, configured limit precision, and timezone. Reserve keyed account intent before account locks; identical retries return the saved original account result, different intents conflict. Keep receipt namespace separate from transaction/transfer receipts.

```sql
-- credit_card.rs: validate IANA input without accepting arbitrary abbreviations.
SELECT EXISTS(SELECT 1 FROM pg_timezone_names WHERE name = $1);

-- Update only if the supplied version still matches; null limit is permitted.
UPDATE credit_card_settings
SET credit_limit = $3, version = version + 1, updated_at = now()
WHERE account_id = $1 AND version = $2
RETURNING account_id, credit_limit, closing_day,
          due_days_after_close, billing_timezone, version;
```

The update runs after owned-account locking and lifecycle checks. Reducing the limit below debt succeeds. A true no-op preserves version/timestamps; the final SQL must compare intended values before updating. Calendar fields cannot be changed under D7. Extend the account projection with one nullable settings object, preserving full existing currency arrays and signs. Avoid a query per account.

Readiness gate: expand Row/decode changes and normalized request/original account-snapshot codecs. Specify legacy unkeyed create behavior and exact error variants. Register `mod credit_card;` in adapter `lib.rs`.

### 2.4 HTTP/composition

```rust
// spendsense-http/src/account.rs — additive fields, not renamed existing ones
credit_card_settings: Option<CardSettingsInput>, // CreateAccount
credit_card_settings: Option<CardSettingsResponse>, // AccountResponse
```

The create handler accepts an optional `Idempotency-Key`; require it for cards after category resolution. Keep all existing normalization and ownership behavior. Update in-module `Store`/`row()` fixtures so the existing tests compile and non-card responses return null settings.

```rust
// spendsense-http/src/credit_card.rs — route preview
Router::new()
    .route("/v1/accounts/{accountId}/credit-card-settings",
        get(settings).patch(update_settings))
    .route("/v1/accounts/{accountId}/credit-impact-preview",
        post(credit_preview))
```

Readiness gate: show the full DTOs, typed parsing/validation, handlers and error maps, plus Utoipa operations. Do not use a stringly generic JSON handler for all operations. New card preview returns `credit_limit_exceeded` in a successful warnings array, never an HTTP error for exceeding a limit.

Composition changes: add `mod credit_card;` and optional card port to `AppState`; preserve existing `router_with_services` and `router_with_auth` by having them call a new `router_with_card_services` with `cards=None`. Main uses the new entry point with `Some(database.clone())`. Merge routes inside the same authenticated/completed-profile group. `docs.rs` must register every new handler and schema. Expand the exact constructor forwarding diff before editing any signature.

### 2.5 Verification changes

```diff
--- crates/spendsense-postgres/tests/reference_data.rs
- vec!["savings", "transactional"]
+ vec!["credit", "savings", "transactional"]
- VALUES ('Other', 'credit')
+ VALUES ('Other', 'unknown')
- assert_eq!(database.account_types().await.unwrap().len(), 1);
+ assert_eq!(database.account_types().await.unwrap().len(), 2);
```

Add `credit_cards.rs` database tests using existing `#[sqlx::test(migrations = false)]` fixture style: populated-schema migration preservation, repeat migration, card create with final settings, two-user isolation, settings-key mismatch, failed create rollback, concurrent identical create keys, optional limit null/clear, reduced-limit success, invalid timezone/precision, and raw-SQL invariant failures. Keep `accounts.rs` existing non-card create regression.

### Verification checklist

- [x] Complete exact migration/guard definitions and configured-create/DTO/composition diffs, including recorded equivalent card adapter injection.
- [x] Add foundation, store, HTTP and OpenAPI changes; retain old constructors/create APIs and non-card payload behavior.
- [x] Card/reference/account checks passed on isolated SQLx databases; latest targeted runs cover eight card and seven account tests, and reference tests remain unchanged from the passing full baseline.
- [x] PostgreSQL tests prove over-limit debt and reducing a configured limit below debt are allowed.
- [x] Verify AC-27–30, 33–39, 42 and safe account retries; record actual checks/results, not old knowledge counts.

## Stage 3 — Atomic installment purchases and safe retry snapshots

**Outcome:** card purchases optionally create a complete schedule in the same transaction. Depends on stages 1–2, D3/D6, earliest-date rule, and receipt codec decision.

### Code map and preview

| File | Preview | Step |
| --- | --- | --- |
| `crates/spendsense-app/src/credit_card.rs` | `PlanInput`, `PlanSummary`, `CardWarning`, preview port | 3.1 |
| `crates/spendsense-app/src/transaction.rs` | separate `TransactionCreate` command; enriched `Transaction` | 3.1 |
| `crates/spendsense-postgres/migrations/20261115000001_installment_statements.sql` | plan/installment DDL; receipt `response_metadata`; source guard | 3.2 |
| `crates/spendsense-postgres/src/credit_card.rs` | insert schedule / batch load plan summaries | 3.3 |
| `crates/spendsense-postgres/src/transaction.rs` | reserve normalized intent; create row/plan; save original metadata | 3.3 |
| `crates/spendsense-http/src/transaction.rs` | plan input; impact/warnings output and fixtures | 3.4 |
| `crates/spendsense-http/src/credit_card.rs` | installment-preview and plan read handlers | 3.4 |
| `crates/spendsense-http/src/docs.rs` | plan/preview operation contracts | 3.4 |
| `crates/spendsense-postgres/tests/installments.rs` | exact schedule, rollback, receipt compatibility/races | 3.5 |
| `crates/spendsense-postgres/tests/transactions.rs` | constructor/receipt regression changes | 3.5 |
| `crates/spendsense-postgres/tests/transfers_reporting.rs` | transaction fixture metadata defaults | 3.5 |

### 3.1 Keep creation intent separate from ledger movement

```rust
// spendsense-app/src/transaction.rs
#[derive(Clone, Debug)]
pub struct TransactionCreate {
    pub fields: TransactionDraft,
    pub installment_plan: Option<crate::credit_card::PlanInput>,
}

// Add to Transaction, not TransactionDraft:
// pub installment_plan: Option<PlanSummary>,
// pub credit_impact: Option<CreditImpact>,
// pub warnings: Vec<CardWarning>,
```

`TransactionDraft` is also used by transfer movement creation, so avoid making financing mandatory on every ledger draft. Add `Transactions::create_with_plan` and a corresponding store entry point; retain ordinary `create` as a no-plan wrapper. Metadata must default to null/empty on old non-card fixtures and replay. Plan input is forbidden for non-card/non-expense movements, and no plan is accepted through ordinary PATCH.

Readiness gate: provide complete trait forwarding signatures and validation bodies for `PlanInput`/`TransactionCreate`, typed error variants, and legacy fixture changes before editing. Do not add an extra required field to every existing movement constructor without listing those edits.

### 3.2 Schedule schema and response metadata

```sql
CREATE TABLE installment_plan (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    purchase_transaction_id BIGINT NOT NULL UNIQUE REFERENCES financial_transaction(id),
    installment_count SMALLINT NOT NULL CHECK (installment_count BETWEEN 2 AND 120),
    first_billing_date DATE NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE installment (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    installment_plan_id BIGINT NOT NULL REFERENCES installment_plan(id),
    installment_number SMALLINT NOT NULL CHECK (installment_number > 0),
    principal_amount NUMERIC(19,4) NOT NULL CHECK (principal_amount > 0),
    scheduled_billing_date DATE NOT NULL,
    UNIQUE (installment_plan_id, installment_number)
);
CREATE INDEX installment_billing_date_idx ON installment(scheduled_billing_date, id);
ALTER TABLE transaction_create_receipt
    ADD COLUMN response_metadata JSONB NOT NULL DEFAULT '{}'::jsonb;
```

No additional ledger expense is written for an installment. Plan status can be derived as fully billed when every scheduled portion belongs to a closed statement; do not add a `paid` flag. This is a deliberate normalization of the earlier candidate status column and must be reconciled in the proposal in stage 7.

At commit, verify purchase is an owned eligible card expense; numbers cover 1..count exactly; count and principal sum match; dates follow the accepted anchor; currency precision holds. Disallow direct mutation of an established schedule. Readiness gate: include complete deferred checks/triggers and source financial-edit guard definitions in this migration. A row-level CHECK cannot validate a sum across all installments.

### 3.3 Receipt/transaction algorithm

Focused SQL for optional intent compatibility:

```sql
-- Extend existing normalized REQUEST with the plan only when supplied.
-- Old non-plan request JSON remains byte-semantically comparable as JSONB.
SELECT legacy_request ||
    CASE WHEN $1::jsonb IS NULL THEN '{}'::jsonb
         ELSE jsonb_build_object('installment_plan', $1::jsonb) END;
```

Normalize count/date/settings version deliberately. Include expected settings version as part of creation intent if required on input; an identical successful replay bypasses later settings validation and returns the original snapshot. A retry with changed plan count/date is a conflict.

In `transaction.rs` replace the create body with this ordering, preserving existing category/position checks:

```text
validate key and normalized purchase/plan input
begin transaction
reserve normalized receipt, or return original row + saved metadata on replay
lock owned account and re-read settings/position/category
validate version, tracked period, purchase eligibility and first billing date
read starting signed balance under the account lock
insert ONE financial_transaction
if a plan exists: insert plan and every exact scheduled installment
refresh/invalidate affected draft under the same transaction (stage 4)
calculate operation credit impact; excess is a nonblocking warning
save original ledger snapshot + original plan/impact/warnings metadata
commit and return the saved operation result
```

This is an algorithm, not a complete authorized replacement body. Expand `reserve`, response metadata codec, plan insertion SQL, batch summary loading for get/list, decode initialization and new error-to-constraint mappings into exact Rust/SQL before stage approval. Do not load current plan/warnings on receipt replay; that breaks historical-response semantics.

For live list/get, batch-load plan identity/summary for returned IDs; do not issue a query per transaction. Current credit impact belongs to operation results/previews; history can return null rather than pretend a historical operation preview is the current credit state.

### 3.4 HTTP additions

```rust
// spendsense-http/src/transaction.rs — CreateTransaction addition
installment_plan: Option<InstallmentPlanInput>,

// TransactionResponse additions (old fields retain names/signs)
installment_plan: Option<PlanSummaryResponse>,
credit_impact: Option<CreditImpactResponse>,
warnings: Vec<CardWarningResponse>,
```

Update parsing, `row()` and CreateTransaction fixtures in the same file. Map the full plan request into `TransactionCreate`; never substitute installment amount for original `amount`. `credit_card.rs` adds installment preview and plan detail/list; register in `docs.rs`. Preview is read-only and returns exact schedule plus credit impact, settings version and candidate dates; no receipt/key is required.

Readiness gate: define all response fields/nullability, bounded list filters and full handlers/annotations. The UI warning is confirmed before save, but the backend requires no override flag. A changed post-save warning is informational and must not prompt duplicate submission.

### 3.5 Tests

New `installments.rs` scenarios:

```text
create 12000/12 -> one expense, 12 schedule rows, expense report = 12000
fail inserting last installment -> no expense/plan/schedule/receipt survives
same key in concurrent creates -> one purchase/plan, original snapshots equal
same key changed count/date -> conflict; unchanged original persists
replay pre-feature receipt with metadata={} -> null plan/impact, empty warnings
replay after allowed metadata edit -> original create description/metadata returned
invalid category/foreign card/non-expense/precision/version -> no partial data
over limit -> successful create, projected excess warning; no DB limit rejection
```

Update existing fixture constructors in `transactions.rs`/`transfers_reporting.rs` and in-module app/HTTP tests for additive defaults. Keep old replay/transfer/dashboard assertions. Add direct-SQL partial/inconsistent-plan commit failures so database guarantees are tested beyond application helpers.

### Verification checklist

- [x] Complete command/trait, receipt codec, schedule/source guards, adapter, plan reads and HTTP/OpenAPI diffs.
- [x] Implement atomic creation and read-only preview with no scheduled ledger expenses; database and reporting tests reconcile the full purchase once.
- [x] Verify AC-01–06, 09–11, 21, 30, 33–45 in appropriate unit/HTTP/DB layers.
- [x] Full workspace passed 96 tests (20 app, 36 HTTP, 40 PostgreSQL); transaction/installment/transfer reporting regressions pass. Final active-card SQL guard receives a targeted installment rerun.

## Stage 4 — Statement membership, closure, and protected history

**Outcome:** stable bills with source-linked breakdowns and consistent draft estimates. Depends on stage 3 and D2/D4/D6/D7.

### Code map and preview

| File | Preview | Step |
| --- | --- | --- |
| `crates/spendsense-app/src/credit_card.rs` | statement values, versioned close command, port methods | 4.1 |
| `crates/spendsense-postgres/migrations/20261115000001_installment_statements.sql` | statement/item DDL and final immutability/membership guards | 4.1 |
| `crates/spendsense-postgres/src/credit_card.rs` | eligibility query, draft projection, close, bounded read methods | 4.2 |
| `crates/spendsense-postgres/src/account.rs` | create initial statement; card closure/type/currency checks | 4.3 |
| `crates/spendsense-postgres/src/transaction.rs` | version invalidation, closed-period and immutable-source checks | 4.3 |
| `crates/spendsense-http/src/credit_card.rs` | statement list/detail/items and close handlers | 4.4 |
| `crates/spendsense-http/src/docs.rs` | statement schema/operation registration | 4.4 |
| `crates/spendsense-postgres/tests/statements.rs` | boundaries, closing/edits races, history invariants | 4.5 |

### 4.1 Statement structure

```sql
CREATE TABLE credit_card_statement (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    account_id BIGINT NOT NULL,
    currency_id BIGINT NOT NULL,
    period_start DATE NOT NULL,
    period_end_exclusive DATE NOT NULL,
    closing_date DATE NOT NULL,
    due_date DATE NOT NULL,
    billing_timezone TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft','closed')),
    version BIGINT NOT NULL DEFAULT 1 CHECK (version > 0),
    closed_at TIMESTAMPTZ,
    FOREIGN KEY (account_id,currency_id) REFERENCES account_currency(account_id,currency_id),
    UNIQUE (account_id,currency_id,period_start),
    CHECK (period_start < period_end_exclusive),
    CHECK (closing_date = period_end_exclusive - 1),
    CHECK (due_date >= closing_date),
    CHECK ((status='closed') = (closed_at IS NOT NULL))
);
CREATE TABLE credit_card_statement_item (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    statement_id BIGINT NOT NULL REFERENCES credit_card_statement(id),
    transaction_id BIGINT UNIQUE REFERENCES financial_transaction(id),
    installment_id BIGINT UNIQUE REFERENCES installment(id),
    billed_amount NUMERIC(19,4) NOT NULL,
    description_snapshot VARCHAR(300) NOT NULL,
    installment_number SMALLINT,
    installment_count SMALLINT,
    CHECK ((transaction_id IS NOT NULL) <> (installment_id IS NOT NULL))
);
CREATE INDEX statement_due_idx
    ON credit_card_statement(account_id,currency_id,due_date,id);
CREATE INDEX statement_items_idx ON credit_card_statement_item(statement_id,id);
```

Snapshots retain labels/sequence; source links retain traceability. Do not equate `closed` with paid. Readiness gate: complete nonoverlap checks, snapshot shape checks, source/period/currency/amount validation, direct-vs-plan exclusion, and immutable closed/item/schedule/source guards. The migration is drafted across stages but written/run as one final file, not amended after it has shipped.

Application port additions need typed `Statement`, `StatementItem`, `Page<T>`, `CloseStatement { expected_version }` results. Freeze their complete fields from the proposal before implementation; the stable status machine is draft → closed, with payment status/overdue derived separately.

### 4.2 Eligibility and closing

Focused regular-purchase eligibility query:

```sql
SELECT ft.id, ft.amount, ft.description
FROM financial_transaction ft
WHERE ft.account_id=$1 AND ft.currency_id=$2
  AND ft.type='expense' AND ft.deleted_at IS NULL
  AND ft.transaction_date >= ($3::date::timestamp AT TIME ZONE $5)
  AND ft.transaction_date <  ($4::date::timestamp AT TIME ZONE $5)
  AND NOT EXISTS (SELECT 1 FROM installment_plan p
                  WHERE p.purchase_transaction_id=ft.id)
  AND NOT EXISTS (SELECT 1 FROM credit_card_statement_item i
                  WHERE i.transaction_id=ft.id);
```

Installment eligibility uses `scheduled_billing_date >= start AND < end`, joins through plan to the live eligible purchase, and excludes installments already billed. Return a normalized source list and exact aggregate without changing the ledger.

Proposed locking/closing sequence in `credit_card.rs`:

```text
discover owned statement and account without taking child locks
lock parent account (ownership check; separate lifecycle policy allows inactive closure)
lock statement; if already closed return it without regenerating items
check expected_version and end boundary against server time
recompute eligible source set in a fresh statement after lock wait
write snapshot items and mark closed in the same transaction
create the next draft using snapshotted settings/rules; do not skip missing periods
commit; return closed contents and derived payment state
```

Account lock serializes ordinary purchases with close. Closing performs no transfer row locking. Read-only detail uses one consistent database snapshot for metadata/items/totals. Candidate simplification: drafts have persisted dates/versions but computed items; persist item rows only at close. Draft item IDs are therefore null with stable source IDs, while closed item IDs are real. This differs from an always-persisted draft-item interpretation and needs final DTO agreement before coding.

Readiness gate: expand the exact close/create-next functions, timezone/calendar conversion, draft-version invalidation, repeatable-read query bodies, and period advancement policy. Do not call the existing `lock_accounts` unchanged for inactive closing: it rejects inactive accounts even though obligations must remain closable.

### 4.3 Mutations and lifecycle

In `transaction.rs`, after account/source locks and before SQL mutation:

```text
if source has a plan OR belongs to a closed bill:
    reject amount/date/account/currency/type/category changes and deletion
    allow description/notes; preserve closed snapshots
else:
    validate resulting expense belongs to an open tracked period
    remove/refresh its draft contribution and bump affected version atomically
```

On create, reject future-dated manual card purchases and backdates into closed/untracked periods, per the approved earliest-date policy. Do not change existing non-card future-date behavior.

In `account.rs`, configured cards cannot change account type or gain another currency. Initial creation adds the first draft atomically with account/settings. Closing requires zero ledger balance, no unbilled schedule, no unpaid statement, and no unresolved payment/credit/reconciliation state. A zero ledger balance alone is insufficient. Inactive cards retain readable/closable statements; recording a payment still follows active-account rules. Block calendar-setting mutations once statements exist; allow limit-only changes.

Readiness gate: add exact card-conflict variants and matching adapter/HTTP mappings. SQL guards must mirror app checks and use parent locks to prevent direct-SQL races. Existing non-card closure semantics remain unchanged.

### 4.4 HTTP and docs

```rust
// credit_card.rs routes added to the existing card router
.route("/v1/accounts/{accountId}/statements", get(statements))
.route("/v1/statements/{statementId}", get(statement))
.route("/v1/statements/{statementId}/items", get(statement_items))
.route("/v1/statements/{statementId}/close", post(close_statement))
```

`close_statement` accepts `{ "expected_version": 3 }`. GET draft items returns estimates; closed items return snapshots. Backend returns exact totals independently of paginated items, payment status null for drafts, and local-date overdue calculations with `calculated_at`. Every route must include auth/profile/404/validation/conflict schemas in `docs.rs`. Complete handler/DTO/annotation diffs are a readiness gate.

### 4.5 Statement tests

`statements.rs` must cover regular + old/current installments; purchase on both sides of the local midnight boundary; timezone differing from UTC; short/leap months; delayed first installment; closure snapshot stability; repeated/concurrent close; stale version; late entry conflict; inactive history/closure; parent-lock write/close races; rejected direct SQL source mutation; and advancing empty periods without duplicated sources. Inject deterministic time into application commands/tests rather than relying on wall-clock sleeps.

### Verification checklist

- [x] Resolve computed-vs-persisted draft items, versioning and period advancement; complete all guard/handler diffs.
- [x] Verify no item both directly bills the full financed purchase and an installment.
- [x] Verify AC-03, 07–09, 17–21, 23–29 under HTTP and raw SQL/concurrency tests.
- [x] Run statement and existing transaction/account regressions; verify ordinary expenses still reconcile.

## Stage 5 — Payments, allocation, and transfer protection

**Outcome:** one atomic transfer + allocation operation, partial settlement, existing-payment allocation, and no double movement. Depends on stage 4 and D5 plus unsupported-debt-change policy.

### Code map and preview

| File | Preview | Step |
| --- | --- | --- |
| `crates/spendsense-postgres/migrations/20261115000002_statement_payments.sql` | allocation and scoped operation receipt; guards | 5.1 |
| `crates/spendsense-app/src/credit_card.rs` | `PayStatement`, `AllocatePayment`, `PaymentResult`, port additions | 5.2 |
| `crates/spendsense-postgres/src/transfer.rs` | transaction-scoped transfer helper, allocated transfer restrictions | 5.2 |
| `crates/spendsense-postgres/src/credit_card.rs` | combined payment, allocation, unallocated-payment discovery | 5.2 |
| `crates/spendsense-http/src/credit_card.rs` | payments/list/allocate/unallocated handlers | 5.3 |
| `crates/spendsense-http/src/docs.rs` | payment schemas/idempotency/errors | 5.3 |
| `crates/spendsense-postgres/tests/statement_payments.rs` | settlement, rollback, races, duplicate keys | 5.4 |
| `crates/spendsense-postgres/tests/transfers_reporting.rs` | non-card transfer behavior preserved | 5.4 |

### 5.1 Allocation schema and receipts

```sql
CREATE TABLE statement_payment_allocation (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    statement_id BIGINT NOT NULL REFERENCES credit_card_statement(id),
    transfer_id BIGINT NOT NULL REFERENCES transfer(id),
    amount NUMERIC(19,4) NOT NULL CHECK (amount>0 AND amount<1000000000000000),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (statement_id,transfer_id)
);
CREATE INDEX statement_payment_transfer_idx ON statement_payment_allocation(transfer_id);
CREATE TABLE card_operation_receipt (
    user_id BIGINT NOT NULL REFERENCES app_user(id),
    operation TEXT NOT NULL CHECK (operation IN ('pay_statement','allocate_payment')),
    key VARCHAR(128) NOT NULL,
    request JSONB NOT NULL,
    snapshot JSONB,
    PRIMARY KEY (user_id,operation,key)
);
```

Separate operation scopes prevent colliding with existing transfer keys. A deferred completion trigger prevents null snapshots surviving commit. Add key format constraints and exact snapshot references during schema finalization.

Allocation guards require a live owned incoming transfer to the same card/currency, a closed bill, currency precision, sum allocated to transfer ≤ destination amount, and sum allocated to statement ≤ bill total. Lock/read again after waiting. Block changes/deletions of allocated transfers, including both movement rows. No arbitrary allocation deletion/reversal route is authorized initially.

### 5.2 Reuse transfer writes inside the caller's transaction

Proposed helper boundary in `transfer.rs`:

```rust
pub(crate) async fn insert_transfer_locked(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    owner: i64,
    draft: &TransferDraft,
) -> Result<Transfer, TransactionError> {
    // Final body extracts existing INSERT + write_movements + linked-ID UPDATE
    // + fetch logic, after the caller has acquired sorted account locks.
    // It must not reserve an ordinary transfer receipt or commit the caller's tx.
}
```

Readiness gate: replace this design skeleton with the actual extracted body and focused before/after create_transfer diff. Ordinary transfer create retains its own existing receipt and calls the same helper; no nested independently committed transfer call is allowed. The helper reuses existing normalization/rate/category/position validation; it must not weaken the two-movement integrity checks.

Lock protocol:

1. Reserve the operation's own receipt; replay completes without acquiring later state locks.
2. For **existing** transfer allocation/update/delete: discover/read existing transfer, lock transfer row first, then all involved accounts in ascending ID order, then target statement. Revalidate discovered ownership/destination after locks.
3. For **new** combined payment: lock source/card accounts in order, then target statement, create a new transfer without waiting on an existing transfer row, then allocate. No other transaction can see the new transfer before commit.
4. Statement close takes account → statement and never an existing transfer lock. Account closure checks allocation/transfer state through nonlocking reads after the parent lock, not `FOR UPDATE` transfer scans.

Combined same-currency payment derives destination from statement; source must be another owned active account. Reject amount above statement remainder in this convenience flow; create a normal transfer separately for intentional excess. Existing allocation accepts only available destination-currency funds and does not move money. Prepayments remain visible/discoverable until allocated to a closed bill.

`update_transfer`/`delete_transfer` must check allocations after acquiring their existing locks; reject if any exist. Database guards protect direct SQL too. Do not take statement→transfer locks in a later helper: that would reverse the existing ordering and invite deadlocks.

Readiness gate: complete command/result types, normalized receipt JSON and response codecs, combined/allocation functions and guard definitions. Decide whether repeated allocation to the same pair is rejected or treated as an absolute amendment; recommendation is reject except identical key replay.

### 5.3 HTTP payment routes

```rust
.route("/v1/statements/{statementId}/payments", get(payments).post(pay_statement))
.route("/v1/statements/{statementId}/payment-allocations", post(allocate_payment))
.route("/v1/accounts/{accountId}/unallocated-card-payments", get(unallocated_payments))
```

Payment input: source account, exact amount, explicit-offset timestamp, optional description/notes; allocation input: existing transfer ID and amount. Require operation-scoped idempotency keys. Results include transfer/allocation IDs and the original operation result; clients refetch current status after replay. Freeze complete DTOs, capabilities and error maps in this step before implementing handlers or `docs.rs` registrations.

### 5.4 Tests

In `statement_payments.rs`: $3,800/$2,000 partial settlement; second payment settles without canceling future schedule; transfer and second-movement failure rollback; allocation failure rollback of the entire combined operation; concurrent same-key create; changed-key content conflicts; two transfers racing to finish one bill; one transfer racing to fund two bills; allocated transfer edit/delete racing allocation; raw SQL over-allocation; foreign/inactive cases; prepayments/excess discovery; credit restored exactly once. Keep non-card transfer replay/edit/delete/report tests in `transfers_reporting.rs`.

### Verification checklist

- [x] Complete helper extraction and payment/receipt/guard/handler code proposals before coding.
- [x] Verify AC-12–17, 22, 26–28, 40–41, 45 and repeated operation snapshots.
- [x] Exercise lock races with independent connections and barriers, not arbitrary sleeps.
- [x] Check combined failure leaves neither transfer, movements, allocation nor receipt.
- [x] Run statement-payment and existing transfer/report suites.

## Stage 6 — Card summary, due-month forecast, and frontend handoff

**Outcome:** frontend can read authoritative debt, obligations, estimates, available credit, and exact due-month commitments. Depends on stages 4–5 and finalized paging/capability DTOs.

### Code map and preview

| File | Preview | Step |
| --- | --- | --- |
| `crates/spendsense-app/src/credit_card.rs` | `CardSummary`, `ForecastMonth`, bounded query values/port methods | 6.1 |
| `crates/spendsense-postgres/src/credit_card.rs` | repeatable-read summary/forecast; aggregate queries | 6.1 |
| `crates/spendsense-http/src/credit_card.rs` | summary and forecast handlers and routed coverage | 6.2 |
| `crates/spendsense-http/src/docs.rs` | all card operations and schema examples | 6.2 |
| `crates/spendsense-http/src/lib.rs` | authenticated card routed tests/fixtures | 6.2 |
| `crates/spendsense-postgres/tests/credit_card_reporting.rs` | report reconciliation and bounded/paged read cases | 6.3 |
| `docs/fixtures/credit-card-contracts.json` | frontend examples matching the tested DTOs | 6.3 |

### 6.1 Authoritative read models

Summary uses a repeatable-read read-only transaction as the existing dashboard does. Include signed balance, `max(-balance,0)` debt, positive card credit, nullable limit/availability/excess flags, earliest unpaid closed statement, overdue obligations, draft estimate, close-pending state, unallocated payments, and calculation time.

Focused allocation aggregation:

```sql
SELECT s.id, COALESCE(items.total,0) AS statement_total,
       COALESCE(paid.total,0) AS allocated_payments,
       greatest(COALESCE(items.total,0)-COALESCE(paid.total,0),0) AS remaining_payment
FROM credit_card_statement s
LEFT JOIN LATERAL (
    SELECT sum(billed_amount) AS total FROM credit_card_statement_item
    WHERE statement_id=s.id
) items ON true
LEFT JOIN LATERAL (
    SELECT sum(amount) AS total FROM statement_payment_allocation
    WHERE statement_id=s.id
) paid ON true
WHERE s.account_id=$1 AND s.currency_id=$2 AND s.status='closed';
```

Aggregate sides independently so joining multiple items to multiple payments cannot multiply totals. Sum in unrestricted numeric arithmetic. Pick earliest obligation by due date/ID; do not replace older unpaid bills with the current draft.

Forecast groups unbilled installments by computed **due month**, retaining exact due dates and period references. It is scheduled principal, not predicted future purchases and not a promise of unpaid debt after prepayments. Calendar snapshots or final accepted rule version must be used consistently. Readiness gate: complete typed read models, all SQL and no-limit/no-statement/null/capability semantics; do not infer totals from paginated lists.

### 6.2 Routes and OpenAPI

```rust
.route("/v1/accounts/{accountId}/credit-card-summary", get(summary))
.route("/v1/accounts/{accountId}/installment-forecast", get(forecast))
```

Finalize `currency_id`, `from_month`, `months` query fields and 24-month maximum; reject unknown fields and invalid ranges. All list routes use deterministic order and a typed page envelope with `has_more`. Complete the OpenAPI path/schema list and contract assertions for every card route, monetary string, date-only field, nullable impact, optional plan input, and warning success. Include authenticated missing/foreign behavior, pending-profile restrictions, empty lists and errors in `lib.rs` / card module routed tests.

The dashboard implementation is intentionally not in the change inventory: spending remains full-purchase based and frontend reads card obligations separately. If integration requires a new dashboard aggregate, replan that path instead of slipping in new semantics.

### 6.3 Frontend fixtures and reporting tests

Candidate fixture shape in `docs/fixtures/credit-card-contracts.json`:

```json
{
  "schema_status": "candidate_until_openapi_review",
  "over_limit_preview": {
    "data": {
      "credit_impact": {
        "credit_limit": "20000.00",
        "current_balance": "-19500.00",
        "projected_balance": "-20500.00",
        "available_credit": "500.00",
        "projected_available_credit": "0.00",
        "projected_over_limit_amount": "500.00"
      },
      "warnings": [{"code":"credit_limit_exceeded","blocking":false}]
    }
  }
}
```

Before stage implementation, expand fixtures to complete actual response shapes for card create, null-limit summary, regular/plan preview, 12-installment create, old-plan bill item, draft vs closed detail, partial/full payment, unallocated transfer, stale version, validation and immutable-source conflict. Keep them checked against serialized DTO responses in tests; examples must not become an independent stale contract.

`credit_card_reporting.rs` reconciles the worked example, keeps debt separate from bill remainder, tests UTC expense chart vs card-timezone bill boundaries, multiple overdue bills, zero/no data, card credits, pagination and owner isolation. Use representative data to check query plans/round trips where new correlated reads could cause regressions; do not add broad performance targets without a baseline.

### Verification checklist

- [x] Complete/read-model/DTO/query diffs and frontend mock fixtures.
- [x] Verify AC-02–03, 07–08, 17, 25–31, 33–45; confirm no duplicated expenses or joined-sum inflation.
- [x] Verify every proposed operation appears in `/openapi.json` with correct security/examples/errors.
- [x] Share fixture/contract location in the handoff; no message to another team is sent automatically.
- [x] Run card reporting, HTTP/documentation contracts and existing dashboard regressions.

## Stage 7 — Final verification, rollout notes, and verified knowledge

**Outcome:** one coherent release and a maintained explanation of what actually shipped. Depends on all previous stages passing; no old test-run counts are reused as evidence.

### Code map and preview

The exact documentation paths below are part of the single inventory. Each gets a focused content change described in step 7.2, not unrelated cleanup.

| File | Preview | Step |
| --- | --- | --- |
| `README.md` | shipped card routes, setup, exact-money/limit rules, manual close/limitations | 7.2 |
| `spendsense-product-requirements.md` | accepted extension status and integration criteria | 7.2 |
| `spendsense-future-features.md` | F-09 delivered/remaining scope | 7.2 |
| `docs/proposals/credit-card-installments.md` | actual contract vs remaining deferred decisions | 7.2 |
| `.agents/knowledge/domains/credit-cards/rules.md` | `Last verified: <actual date>`; card/calendar/limit invariants | 7.2 |
| `.agents/knowledge/data/tables/credit-card-billing.md` | final table/guard/receipt structure | 7.2 |
| `.agents/knowledge/flows/credit-card-purchase-to-payment.md` | purchase → bill → transfer → allocation | 7.2 |
| `.agents/knowledge/api/credit-card-contracts.md` | shared card wire conventions and OpenAPI pointers | 7.2 |
| `.agents/knowledge/domains/accounts/rules.md` | card closure/currency/type semantics; implemented transfers | 7.2 |
| `.agents/knowledge/domains/transactions/rules.md` | source immutability, plan create and saved metadata | 7.2 |
| `.agents/knowledge/domains/transfers/rules.md` | transfer-first lock order and allocation restrictions | 7.2 |
| `.agents/knowledge/data/tables/reference-data.md` | three supported categories, exact seed verification | 7.2 |
| `.agents/knowledge/data/tables/account.md` | atomic card create and settings projection | 7.2 |
| `.agents/knowledge/data/tables/financial-transaction.md` | extended receipt, full purchase remains one ledger row | 7.2 |
| `.agents/knowledge/data/tables/transfer.md` | allocation linkage and protected movements | 7.2 |
| `.agents/knowledge/architecture/components/backend-workstream-status.md` | verified coverage, excluded corrections/frontend/deployment limits | 7.2 |
| `.agents/knowledge/INDEX.md` | link four new knowledge topics | 7.2 |
| `.agents/plans/credit-card-installments.md` | actual results and unchecked external checks | 7.3 |
| `.agents/plans/INDEX.md` | actual status only | 7.3 |

### 7.1 Required checks

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
make test
```

Use isolated test databases. Verify upgrading a populated pre-feature schema with accounts, transactions, transfers, legacy receipts and tombstones; fresh migrations alone do not prove safe upgrades. Run each targeted suite at its stage, then the full checks once after final code changes. Re-run only when new changes/failures justify it.

Review whether refunds, corrections, prepayment allocation and zero-debt-only onboarding are acceptable for the actual audience. Frontend integration should validate warning cancellation/Record anyway, loading/error/null states, timezone display, refresh after replay, statement breakdown and payment tracking before a general release.

### 7.2 Exact knowledge/documentation edits

New knowledge pages use this structure, with actual date and supporting paths after implementation:

```markdown
# Credit card rules
Last verified: <actual verification date>

## Implemented behavior
Describe only behavior demonstrated by current code/tests.

## Limits and unverified behavior
State excluded refunds/imports/corrections and any missing frontend/deployment checks.

## Sources
Link application, adapter, HTTP, migration and tests supporting each major rule.
```

Apply the same standard to the billing storage, purchase-to-payment flow and shared API page. Existing account/transaction/transfer/table pages get the exact behavioral updates named in the map. `reference-data.md` must replace the two-category statement only after the migration/selection tests pass. `backend-workstream-status.md` records actual new test evidence and external limits, not “complete” merely because files exist.

Add these four links to `.agents/knowledge/INDEX.md`:

```markdown
- [Credit card rules](domains/credit-cards/rules.md) — Billing, limits and lifecycle.
- [Credit card billing storage](data/tables/credit-card-billing.md) — Plans, statements and allocations.
- [Credit card purchase to payment](flows/credit-card-purchase-to-payment.md) — Atomic tracking flow.
- [Shared credit card API rules](api/credit-card-contracts.md) — Money, dates, warnings and versions.
```

README gains actual route/operation examples and manual-close runbook; the PRD links agreed scope/status without silently changing the committed MVP; future features retain explicit refunds/imports/interest/shared-currency deferrals. Reconcile the original proposal's accepted scope, derived plan status, draft-item model and final DTO fields with the implementation. Keep historic rationale rather than falsely claiming the initial proposal was already shipped.

### 7.3 Status and readiness review

```markdown
Verification: record command, date, result, and environment limitation.
External checks: frontend/deployed integration is unchecked until observed.
Status: Complete only when the approved implementation boundary is satisfied.
```

If material code or behavior outside this inventory is needed, update the plan before implementing it. Preserve preexisting working-tree changes; no commit, push, merge, or deployment is requested by this plan.

### Final verification checklist

- [x] All 45 accepted/applicable scenarios have an implementation test or explicit frontend/manual check; any scope changes are agreed and recorded.
- [x] Full workspace formatting, Clippy and database-backed tests pass with actual recorded results.
- [x] Existing populated databases and legacy receipts survive the new migrations/replay paths.
- [x] Lock-order review and controlled races cover purchase/close and transfer/allocation/edit/delete.
- [x] Credit warnings never become a database or HTTP hard limit; cancellation persists nothing.
- [x] Frontend contracts and fixtures match OpenAPI; no missing/null amount is rendered as an assumed zero.
- [x] New/updated knowledge states only verified behavior, cites evidence, has actual dates and reachable index links.
- [x] README/requirements/proposal/tracker agree about shipped and deferred behavior.
- [x] Deployment/frontend integration checks are recorded as observed or explicitly outstanding.

## Risks and rollback

- Bills are historical records: do not delete/rebuild closed bills to recover a faulty release. Prefer forward fixes and explicit corrections.
- Never down-migrate by deleting card tables once they contain records. Disabling future creation still requires preserving readable card history and safe payment handling.
- Without a runtime flag, deploying partial stages would expose incomplete behavior; release all stages together or replan a narrowly scoped rollout flag with exact configuration paths.
- Adding `credit` changes reference options, and allocated-transfer guards change available actions. Coordinate frontend support before exposure.
- Manual prepayment allocation can make a bill look unpaid until funds are assigned. Expose that state explicitly; automatic allocation is separate scope.
- A backend cannot make the bank's actual bill authoritative without imports/reconciliation. Preserve the distinction between app estimates and closed tracked bills.

## Deviations

| Date | Stage and step | Planned code | Actual code | Reason | Verification |
| --- | --- | --- | --- | --- | --- |
| 2026-11-15 | Stage 3 compile/lint | Nested optional-plan validation; inferred test get method | Equivalent is_some_and validation and explicit AccountStore::get in the test | Warnings-denied Clippy and two imported get traits require disambiguation | Re-run installment/transaction regressions and workspace Clippy |
| 2026-11-15 | Stage 2.4 composition | Optional CardStore field in AppState | Equivalent Arc<dyn CardStore> Extension on protected card routes; new router constructor preserves old constructors | Avoid unrelated AppState literal edits while retaining routes/authentication and adapter boundary | Protected-router bearer checks, routed tests, OpenAPI and Clippy pass |
| 2026-11-15 | Stage 2 knowledge | Shared API page planned at final refresh | Add three per-operation pages now and revise account pages | Documentation-only deviation to preserve verified route knowledge | Check source links and index after tests |
| 2026-11-15 | Stage 2.3 account Row/decode | Five additional settings tuple columns | One nullable JSON settings tuple column, decoded into the same CardSettings | SQLx does not implement FromRow for the proposed 20-element tuple; grouping keeps 16 columns and avoids a dependency or public-contract change | Workspace check and account/card DB tests required before stage completion |
| 2026-11-15 | Stage 1 | Original compact sketches and unresolved types | Final Stage 1 source appended below; rustfmt expands compact formatting | User confirmed financial defaults; finalize local-date calendar and settings before implementation | 20 app tests and warnings-denied app Clippy passed; no new dependency |

## Implementation results

### Final implementation and verification result — 2026-11-15

All seven implementation stages are complete within the approved backend boundary. make test passed 126 tests (21 app, 40 HTTP, 65 PostgreSQL), including the final delayed-first-bill persistence regression. Warnings-denied workspace Clippy, formatting and git diff whitespace checks pass. All 70 knowledge pages have valid local links and index reachability. The final working-tree audit finds 69 changed files, none outside the consolidated inventory; 24 per-operation/coverage knowledge pages are consolidated documentation-only deviations. No dependency/configuration or generated runtime API file was added. Twenty complete checked examples match fresh serialization; all 45 scenarios have the backend/evidence or explicitly external frontend/manual mapping above.

Source/knowledge review resolved the month-end duplicate-period hole, volatile test movement date and host/database timestamp fixture boundary. Temporary fixture exporter and empty candidate were removed; the restored credit-preview route is included in the passing HTTP suite. Build-cache cleanup removed generated HTTP artifacts only. No open backend blocker remains. Existing comments about incomplete stages below are historical checkpoint records, not current status.

External release checks remain unobserved and outside this backend implementation: actual frontend Go back/Record anyway behavior, input acknowledgement reset, loading/error/date display/refresh, deployed Auth0 integration, and bank reconciliation. Their requirements and fixtures are supplied; no deployed/visual frontend success is claimed. Imports/refunds/interest/minimum payments/calendar rescheduling were expressly deferred and are not incomplete initial work.


### Stage 7 documentation reconciliation — exact final update

The exact documentation patch below supersedes obsolete partial-stage claims, adds the inventoried API/flow and reporting pages, refreshes checked examples and records the final contracts. Documentation-only additions are api/documentation-coverage.md and the two reporting endpoint pages. Historical MVP boundaries and external frontend/deployment limits remain explicit. make test passes 126 tests after the delayed-billing check; final lint/link/inventory results follow separately.

```diff
*** Begin Patch
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/.agents/knowledge/domains/credit-cards/rules.md
@@
 
 Last verified: 2026-11-15
 
-## Implemented: application calculations only
+## Purchases and credit
 
-The application [credit_card module](../../../../crates/spendsense-app/src/credit_card.rs) implements exact principal splitting, monthly schedule dates, local-date billing periods, optional credit impact and structural settings validation. It is exported from [the application crate](../../../../crates/spendsense-app/src/lib.rs).
+Configured `credit` accounts start at zero debt, require a durable create key/settings, and have one immutable currency. The credit limit is optional, positive and informational. One full-price expense is recorded at purchase; monthly installment rows create no additional ledger expenses. Regular card expenses bill in full, while financed purchases bill through their scheduled portions only.
 
-Schedules support 2–120 installments and currency precision of 0–4 places. All amounts are positive and fit the existing transaction amount range; too-small amounts that would create zero installments are rejected. Minor-unit remainders are distributed to earlier installments, and the complete schedule sums exactly to the purchase amount. Every monthly date derives from the original anchor, so January 31 clamps in February and returns to March 31.
+Interest-free plans support 2–120 portions, exact currency precision and earliest-portion remainder distribution. Original monthly date anchors clamp in short months and recover afterward. Every portion must belong to a successive billing period: explicit dates that collapse two portions into one bill are invalid. First date defaults to the eligible closing date and can be delayed. Settings versions protect reviewed schedules. Future card purchase instants, untracked/closed-period backdates, card income, adjustments and outgoing transfers are rejected.
 
-Billing periods use local dates supplied by the caller: closing day 1–31 is clamped to the last valid day of the month; the closing day is included and the following day is the exclusive end. Payment due date is 1–90 calendar days after close. Overdue means positive remaining payment after the local due date. Schedule generation requires the expected settings version and a purchase in the supplied open period. First installment defaults to the period closing date and may be explicitly delayed.
+Full principal consumes credit immediately. Available credit is max(limit + signed balance, 0), including positive card credit. Projected excess is max(-projected balance - limit, 0). No limit yields null availability/excess and no warning. Exact-limit purchases do not warn. Successful over-limit writes return credit_limit_exceeded with blocking=false, including accurate committed impact after concurrent purchases. Permitted expense-edit preview replaces the previous effect. Reducing/clearing the limit changes no debt; calendar changes are deferred.
 
-Available credit is `max(limit + signed_balance, 0)`; projected excess is `max(-projected_balance - limit, 0)`. No configured limit yields null credit calculations and no warning. A full financed purchase consumes its full price; payment increases the signed balance. Exceeding a configured limit returns a warning flag, never a calculation error.
+## Bills and obligations
 
-## Implemented: database foundation
+Closing days 1–31 clamp to month end and include the whole local day in the card's validated IANA timezone. Due dates are 1–90 calendar days after close. Initial tracking begins in the creation cycle. One persisted draft computes items; GET never creates/closes periods. Manual close after period end snapshots source amounts/labels, freezes dates, and creates only the immediate next draft atomically. Parent-account locks serialize source writes with closing; stale review versions conflict and already-closed retries are idempotent. Draft item IDs are null; closed IDs are saved, with stable source identity and a parent version on item pages.
 
-The [forward-only foundation migration](../../../../crates/spendsense-postgres/migrations/20261115000000_credit_card_foundation.sql) adds the `credit` category and Credit Card type, card settings, and account-create receipt storage. Deferred guards require a credit account to have settings and exactly one active immutable currency. Calendar fields are immutable; limit-only changes increment the settings version and preserve no-op timestamps. IANA timezone existence and currency limit precision are checked in PostgreSQL. Settings cannot be removed or changed on a closed account.
+Planned/billed financial fields, category, date, account/currency and deletion are immutable. Description/notes can change while closed labels remain snapshots. Plan active/fully_billed status derives from closed items, independently of settlement. Payment status is null for drafts; closed bills derive unpaid/partially_paid/paid from allocations. Overdue requires positive remainder after the local due date. Inactive card obligations remain readable and closable. Closure requires zero balance and no unbilled/future or unpaid obligations; a net-zero prepayment does not erase future portions.
 
-Database card movements are restricted to expenses and incoming transfers; opening adjustments, income, other adjustments and outgoing transfers are rejected. Debt may exceed the limit, and reducing the limit below recorded debt is allowed. Card expense guards now reject future instants and dates before the first tracked cycle; closed-statement guards remain stage 4 work.
+## Payments and reporting
 
-See [billing storage](../../data/tables/credit-card-billing.md) for the implemented subset and outstanding tables.
+Combined same-currency payment creates a transfer, two movements, allocation and original-result receipt in one transaction. It rejects an amount above the closed bill remainder. Manual allocation of an existing incoming transfer moves no money, enforcing both transfer availability and bill remainder. Prepayments/excess remain visible and unallocated. Each bill/transfer pair has one immutable allocation; repeat the same key to retry, rather than adding to the pair with another key. Allocated transfers and movements cannot be edited/deleted. Existing allocation locks transfer → sorted parents → statement; closing never locks existing transfers.
 
-## Implemented: configured account application/storage API
+Separate operation-scoped receipts preserve original payment/credit output after later payments, limit edits or closure. Clients refetch current views after replay. Summary reads exact debt, card credit, all unpaid/overdue obligations, the earliest actual unpaid bill, a separate open estimate/breakdown, unbilled principal, unallocated funds/count and action capabilities in one repeatable-read snapshot. Missing actual bill is null, not a fabricated zero bill. Forecast returns 1–24 due months (default 12), includes zero months and exact billing dates/period references, excludes closed portions and unknown future purchases, and does not net unallocated prepayments. Multiple billing periods can share one due month.
 
-`Accounts::create_configured` accepts the existing account fields plus `AccountCreateOptions` with optional create key and settings. Cards require settings, a valid create key, version 1, and exactly one zero-opening currency. Non-card creation still works through the original `create` method. Settings are forbidden for non-card types. PostgreSQL commits the account, currency, settings and original result receipt together; identical retries replay the saved account including its original settings even after later name/limit changes. Changed content conflicts and failed creates leave no account/receipt. Concurrent identical requests create one card.
+## Verification and limits
 
-Account storage reads/list projections include optional `credit_card_settings` in the application model. SQL uses one nullable settings JSON column to keep the projection within SQLx's tuple limit. Configured card types/currencies cannot be replaced; application closure also rejects a nonzero card balance. Full closure checks for schedules/statements/payments await those tables.
+The backend suite passes 126 tests (21 app, 40 HTTP, 65 PostgreSQL) through make test on 2026-11-15. Coverage includes exact amounts, mixed bills, timezone boundaries, original-result replay, rollback, ownership, lifecycle, controlled closing/allocation races, concurrent independent over-limit purchases, and populated pre-feature upgrades preserving transfers/tombstones/receipts. Twenty frontend fixtures are checked against fresh serialized responses.
 
-## Not implemented / not yet verified
+No frontend source, live Auth0 tenant, bank import/reconciliation or deployment was verified. Refunds/reversals, opening debt imports, early-payoff rescheduling, interest/minimum payments, automatic allocation/closing, calendar changes and shared/multiple card currencies remain deferred. The frontend must implement warning cancellation/Record anyway and view refresh/error states; this repository supplies their contract.
 
-Card creation/settings/credit-impact HTTP routes are connected. Account responses include credit_card_settings (null for non-card); cards require a create key. Filtering accepts credit. CardStore supports owned settings/history reads, versioned limit-only updates and read-only repeatable-read previews. No-op retains version; stale concurrent edits conflict. Preview edits replace the prior amount. Card routes share completed-profile authentication and receive their Arc adapter via router Extension.
-
-Installment creation/storage and reads are implemented. One full expense, exact schedule and receipt metadata commit atomically; no future ledger expense rows are generated. Planned financial fields/category/date/account/currency/deletion are immutable; labels/notes remain editable. Live transaction/history/dashboard rows include plan identity. Saved create results replay original plan/credit-warning metadata even after source label or limit changes. Failed last-installment insertion rolls back the entire operation. Preview is read-only and uses the full purchase for credit impact; owner-scoped plan detail/list preserves inactive history.
-
-Statement storage and HTTP reads/closing are implemented. One persisted draft per card computes eligible regular purchases and scheduled portions; closing snapshots exact source amounts/labels and atomically creates its immediate successor. Closing is allowed only after the whole local closing day; stale reviewed versions conflict and already-closed retries return the bill. Draft item IDs are null, closed item IDs are persisted, and each item page identifies its parent version. Closed source financial fields/category/deletion are protected while notes/labels can change without rewriting snapshots. Plan status and installment statement links now derive from closed items. Inactive obligations remain readable and closable. Account closure rejects outstanding or future obligations even when prepayments bring the ledger to zero.
-
-Payment tracking is implemented. Combined same-currency payment writes a transfer, two movements, immutable allocation and original-result receipt atomically. Manual allocation of an existing incoming transfer changes no ledger rows; prepayments and excess remain discoverable. Allocation is allowed only for closed bills and owned active eligible accounts, respecting currency precision and both bill/transfer availability. One immutable allocation exists per bill/transfer pair; identical retry replays it, while new-key additions to the same pair conflict. Allocated transfers and movements cannot be edited or deleted. The account closure check now compares gross bills against actual allocations. Closed, paid and overdue remain distinct: unpaid/partially_paid/paid derive from remaining amounts; overdue also depends on the local due date. Receipt scopes for payment and allocation are separate from ordinary transfer creation; replay returns original totals/credit impact even after later payments, limit changes or card closure. Clients refetch live statement state separately.
-
-Card summaries/forecasts, frontend fixtures and UI remain incomplete. Do not deploy this intermediate state as a complete card feature.
-
-## Verification
-
-Seven [payment integration tests](../../../../crates/spendsense-postgres/tests/statement_payments.rs) pass with eight statement and five existing transfer/reporting tests; all 38 HTTP tests pass. Tests prove 3800/2000 partial settlement, full settlement and closure, replay after later payments/limits/closure, no ledger change from allocation, visible prepayments/excess, combined rollback, availability under concurrent writes, and both allocation-versus-transfer-mutation orders. Scope/lifecycle/precision/duplicate-pair guards and unfinished receipt rejection are exercised.
-
-Stage 4 targeted verification passed eight statement integration tests, eight card tests, eight installment tests and 37 HTTP tests. Statement tests cover mixed regular/old/new installment totals, local midnight, immutable snapshots, rollback if successor creation fails, concurrent repeated close, and both purchase-versus-close lock orders using observed PostgreSQL waiters. Workspace warnings-denied Clippy passed after statement HTTP/test additions. These targeted runs do not establish completion of the payment/reporting release.
-
-`cargo test -p spendsense-app --locked` passed 20 tests, including nine card tests covering exact schedule amounts, all accepted counts/precisions, invalid inputs, month-end/leap behavior, boundaries, due dates, versions, optional/exact/exceeded limits and positive card credits. `cargo clippy -p spendsense-app --all-targets --locked -- -D warnings` passed. Existing application baseline was 11 tests; existing HTTP baseline of 31 tests passed before feature changes. No frontend or deployed card behavior was tested.
-
-The latest full workspace suite passed 20 application tests, 31 HTTP tests and 31 PostgreSQL integration tests, including six new card tests. Card tests cover configuration, exact precision, informational limits, identity/calendar/movement guards, incomplete receipt rollback, populated-schema upgrades, original configured-create snapshots, failure rollback and concurrent retries. The first adapter upgrade check failed because its old-schema fixture invoked the new projection before the settings table existed; the fixtures now use historical SQL until upgrade, and both upgrade tests pass. Sandbox escalation was needed for localhost database access; tests used SQLx-created isolated databases and did not reset application data.
-
-Full workspace passed 96 tests (20 app, 36 HTTP, 40 PostgreSQL) before the final focused guard/calendar additions. The latest eight installment tests pass, including active-card plan insertion rules, successful persisted 100/3 rounding and SQL-vs-Rust date-only period equivalence under UTC, Mexico City and Kiritimati. Warnings-denied workspace Clippy and formatting pass. The [plan](../../../plans/credit-card-installments.md) records remaining statement/payment work. No application database or frontend was deployed/migrated.
+Sources: [core](../../../../crates/spendsense-app/src/credit_card.rs), [adapter](../../../../crates/spendsense-postgres/src/credit_card.rs), [HTTP/tests](../../../../crates/spendsense-http/src/credit_card.rs), [billing storage](../../data/tables/credit-card-billing.md), [reporting tests](../../../../crates/spendsense-postgres/tests/credit_card_reporting.rs), [frontend fixtures](../../../../docs/fixtures/credit-card-contracts.json), [implementation plan](../../../plans/credit-card-installments.md).
*** Add File: /Users/essau/Documents/Dev/SpendSenseApi/.agents/knowledge/api/credit-card-contracts.md
+# Shared credit card API contracts
+
+Last verified: 2026-11-15
+
+The live /openapi.json schemas and [20 checked frontend examples](../../../docs/fixtures/credit-card-contracts.json) define wire fields. Examples are independent mocked scenarios with illustrative IDs; discover real account types, categories and currencies rather than hardcoding example IDs. [Product/frontend guide](../../../docs/proposals/credit-card-installments.md) explains the intended screens and refresh behavior.
+
+All card operations require completed-profile bearer authentication and owner scope. Missing/foreign/non-card resources share 404. A summary/forecast currency different from the card's currency returns 404. Money is an exact decimal string; billing dates are YYYY-MM-DD in the card timezone, ledger timestamps include offsets, forecast months are YYYY-MM. List pages default to 50/max 100 with offset and has_more; totals never depend on page size. Forecast is a complete bounded month window with has_more for later unbilled principal.
+
+Settings PATCH and installment preview/create use expected settings versions. Closing uses the reviewed statement version and returns 409 statement_version_conflict if sources changed; retrying an already closed bill returns it. Item pages identify statement_version so clients can detect mixed-version pagination. Draft item IDs are null; source IDs remain stable. Closed items retain saved labels/amounts.
+
+Card creation, purchases, combined payments and allocation require durable idempotency keys in their documented scopes. Identical retries return original financial results; changed intent conflicts. Refetch current balances/status after replay. No acknowledgement field is needed to record an over-limit purchase: warnings are successful, nonblocking output. Frontend shows the projected excess with Go back / Record anyway, refreshes preview when credit inputs change, and sends no save when cancelled.
+
+Summary next_payment is the earliest unpaid closed bill, including overdue obligations. It is independent of open_statement, whose total is an estimate and whose payment status/remainder are null. Debt includes future principal. No configured limit yields null credit_limit/available_credit/over_limit_amount/is_over_limit, not zero. Closed bills derive payment status from allocations; closed is not synonymous with paid.
+
+Capabilities contain allowed and blocked_reason. Summary describes card-level actions; statement capabilities describe close/payment/allocation for that bill. Initial calendar edits are always blocked; inactive/closed cards expose lifecycle reasons. Servers still revalidate at write time. Purchase financial edit/delete restrictions return installment_purchase_immutable or billed_purchase_immutable; allocated transfer mutations return payment_allocation_conflict. Refund/import/rescheduling routes are absent by design.
+
+Evidence: [HTTP DTOs/routed tests](../../../crates/spendsense-http/src/credit_card.rs), [generated documentation](../../../crates/spendsense-http/src/docs.rs), [card rules](../domains/credit-cards/rules.md), [purchase-to-payment flow](../flows/credit-card-purchase-to-payment.md). Current generated OpenAPI has 41 operations across 31 paths; category/reference endpoints retain separate README contracts. Frontend/deployed integration remains unverified.
*** Add File: /Users/essau/Documents/Dev/SpendSenseApi/.agents/knowledge/flows/credit-card-purchase-to-payment.md
+# Credit card purchase to payment
+
+Last verified: 2026-11-15
+
+1. Discover the Credit Card reference type and currency/category IDs. Create an owned card with one zero-opening currency, settings and a stable create key. Account/settings/first draft/original-result receipt commit together.
+2. Preview a regular expense's credit impact or an installment purchase's exact schedule and impact. Preview writes nothing. Review the returned settings version and optional nonblocking warning. Cancelling sends no purchase request; recording uses one stable purchase key.
+3. Save one full-price expense and, when financed, its plan/schedule atomically. Saved response metadata freezes plan identity, operation credit impact and warnings for retries. Spending/history count that purchase once.
+4. Read the draft's regular purchases plus eligible old/current installments. Refetch when item-page versions differ. At local period end, close using the reviewed version: parent account → statement locks, exact snapshot, close and immediate successor creation in one commit. Already-closed retry does not duplicate items.
+5. Read summary for the earliest unpaid closed bill, other overdue totals and separate open estimate. Forecast groups unbilled portions by due month, without predicting purchases or treating prepayments as allocated.
+6. Pay a closed bill using an owned active source in the same currency. Sorted account locks, new transfer/two movements, allocation and operation receipt commit once; late failure rolls all of them back. Payment increases card balance/releases credit. For an existing incoming transfer, lock transfer → sorted accounts → statement and allocate only available funds; no ledger rows change.
+7. Refresh source/card balances, bill status/history, unallocated funds and summary after payment; allocation refreshes bill/unallocated views while balances stay unchanged. Retry the original key after timeout, then refetch live state. Unallocated excess remains discoverable. Allocated transfers and billed/planned financial fields stay immutable.
+
+Sources: [rules](../domains/credit-cards/rules.md), [API conventions](../api/credit-card-contracts.md), [adapter](../../../crates/spendsense-postgres/src/credit_card.rs), [transfer writer](../../../crates/spendsense-postgres/src/transfer.rs), [statement tests](../../../crates/spendsense-postgres/tests/statements.rs), [payment tests](../../../crates/spendsense-postgres/tests/statement_payments.rs), [fixtures](../../../docs/fixtures/credit-card-contracts.json).
+
+Backend verification is automated. Actual frontend warning/modal, display-timezone, loading/error, refresh and deployed Auth0 flows remain external integration checks; no frontend code is present here.
*** Add File: /Users/essau/Documents/Dev/SpendSenseApi/.agents/knowledge/api/endpoints/get__v1__accounts__param-accountid__credit-card-summary.md
+# GET /v1/accounts/{accountId}/credit-card-summary
+
+Last verified: 2026-11-15
+
+Optional currency_id must match the card. Returns data with signed_balance, total_debt, card_credit, nullable credit_limit/available_credit/over_limit_amount/is_over_limit, exact unpaid/overdue totals and counts, earliest unpaid next_payment, separate open_statement estimate/breakdown, unbilled principal, unallocated payment amount/count, closing_pending, capabilities and calculated_at. No unpaid closed bill produces null next_payment. Backend derives totals independently of list pages in one repeatable-read snapshot.
+
+Completed-profile bearer authentication and ownership are required. Missing/foreign/non-card or mismatched-currency resources return 404; invalid/unknown queries return 400; auth/profile failures return 401/403; internal failures return generic 500. GET writes nothing and supports inactive/closed history. Money is exact decimal strings, dates are date-only, timestamps include offsets.
+
+Evidence: [handlers/routed tests](../../../../crates/spendsense-http/src/credit_card.rs), [adapter](../../../../crates/spendsense-postgres/src/credit_card.rs), [reporting tests](../../../../crates/spendsense-postgres/tests/credit_card_reporting.rs), [shared API conventions](../credit-card-contracts.md). Six reporting tests and 40 HTTP tests pass; frontend/deployed integration remains unverified.
*** Add File: /Users/essau/Documents/Dev/SpendSenseApi/.agents/knowledge/api/endpoints/get__v1__accounts__param-accountid__installment-forecast.md
+# GET /v1/accounts/{accountId}/installment-forecast
+
+Last verified: 2026-11-15
+
+Optional currency_id, from_month (strict YYYY-MM; default current card-local month) and months (1–24; default 12). Returns data containing every requested month, zero months included, scheduled_principal/count, bills with exact period/closing/due dates and optional existing statement ID, and has_more for later unbilled commitments. Groups by due month; two periods may share a month. Excludes closed portions, unknown purchases and prepayment netting. Calendar dates use the immutable card rules.
+
+Completed-profile bearer authentication and ownership are required. Missing/foreign/non-card or mismatched-currency resources return 404; invalid/unknown queries return 400; auth/profile failures return 401/403; internal failures return generic 500. GET writes nothing and supports inactive/closed history. Money is exact decimal strings, dates are date-only, timestamps include offsets.
+
+Evidence: [handlers/routed tests](../../../../crates/spendsense-http/src/credit_card.rs), [adapter](../../../../crates/spendsense-postgres/src/credit_card.rs), [reporting tests](../../../../crates/spendsense-postgres/tests/credit_card_reporting.rs), [shared API conventions](../credit-card-contracts.md). Six reporting tests and 40 HTTP tests pass; frontend/deployed integration remains unverified.
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/.agents/knowledge/INDEX.md
@@
 As discovery questions are answered, list each new page below under its area with a short description and a direct link. If an area becomes too large to scan, add an `INDEX.md` in that area's folder and link to it here. Every topic page must be reachable from this index.
 
 ## API
+
+- [Shared card API contracts](api/credit-card-contracts.md) — Exact money, nulls, dates, capabilities, retry and fixture conventions.
+- [GET card summary](api/endpoints/get__v1__accounts__param-accountid__credit-card-summary.md) — Actual obligations, separate estimates, credit and unallocated funds.
+- [GET installment forecast](api/endpoints/get__v1__accounts__param-accountid__installment-forecast.md) — Bounded due-month commitments and exact billing references.
 
 - [POST /v1/statements/{statementId}/payments](api/endpoints/post__v1__statements__param-statementid__payments.md) — Verified payment/allocation contract.
 - [POST /v1/statements/{statementId}/payment-allocations](api/endpoints/post__v1__statements__param-statementid__payment-allocations.md) — Verified payment/allocation contract.
@@
 
 ## Domains
 
-- [Credit card rules](domains/credit-cards/rules.md) — Verified card/installment, statement and payment rules; reporting remains outstanding.
+- [Credit card rules](domains/credit-cards/rules.md) — Verified purchase, statement, payment, credit and reporting behavior.
 
 - [Transaction rules](domains/transactions/rules.md) — Exact ledger effects, locks, lifecycle, patches and durable create receipts.
 
@@
 - [Category rules](domains/categories/rules.md) — Ownership, names, lifecycle and compatibility.
 
 ## Flows
+
+- [Card purchase to payment](flows/credit-card-purchase-to-payment.md) — Atomic purchases, reviewed close, payment/allocation and frontend refresh.
 
 - [Sign-in and local profile onboarding](flows/sign-in-and-profile.md) — Auth0 browser login, first-request account provisioning, completion gate, and self Person creation.
 
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/.agents/knowledge/data/tables/credit-card-billing.md
@@
 
 ## Not implemented
 
-Summary/forecast projections and final frontend fixtures remain planned. Plan billing status and installment statement links derive from saved closed items, independently of payment status. This is not a release-ready full card feature.
+Summary and due-month forecast projections use repeatable-read read-only transactions, aggregate items/allocations independently, and expose bounded windows without deriving totals from list pages. Twenty checked frontend examples cover complete serialized contracts. Plan billing status and statement links derive from closed items independently of payment status. External frontend/deployment checks remain outstanding; refunds/imports/calendar changes remain deferred.
 
 ## Evidence
+
+Final backend verification: make test passes 126 tests (21 app, 40 HTTP, 65 PostgreSQL). Six reporting tests cover exact aggregates, delayed first bills, null/credit/lifecycle, due months and monthly-period guard validation. Upgrade tests preserve pre-feature populated transfers, tombstones, movements and original receipt snapshots across all three card migrations and repeat application. No application database was migrated/reset.
 
 Seven [payment integration tests](../../../../crates/spendsense-postgres/tests/statement_payments.rs), eight statement tests and five transfer/reporting tests pass; all 38 HTTP tests pass. Payment tests cover receipt/transfer/allocation rollback, settlement, original snapshots, concurrency, direct-SQL protections, discovery and lifecycle/precision limits.
 
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/.agents/knowledge/domains/accounts/rules.md
@@
 # Account rules
 
-Last verified: 2026-11-13
+Last verified: 2026-11-15
 
-Card extension verification: 2026-11-15. Application/storage/HTTP creation supports credit accounts with settings, a create key, exactly one zero-opening currency and optional positive currency-precision limit. Original results replay after metadata/settings changes; failed creates roll back. Card type/currency identity is immutable and nonzero card balances block adapter closure. Settings reads/versioned limit updates and read-only credit previews are connected. Full installment/billing/payment behavior remains incomplete; see [card rules](../credit-cards/rules.md). The following rules describe existing non-card behavior unless the card extension explicitly differs.
+Card extension verification: 2026-11-15. Application/storage/HTTP creation supports credit accounts with settings, a create key, exactly one zero-opening currency and optional positive currency-precision limit. Original results replay after metadata/settings changes; failed creates roll back. Card type/currency identity is immutable. Card closure requires zero balance, no unbilled/future portions and no unpaid closed bills; net-zero prepayments alone do not settle those obligations. Settings reads/versioned limit updates and read-only credit previews are connected. Installment, statement, payment and reporting behavior is implemented; see [card rules](../credit-cards/rules.md). The following rules describe existing non-card behavior unless the card extension explicitly differs.
 
 Accounts belong to the authenticated user's self Person, assigned by the server. Create requires an active self Person and selectable transactional/savings type. Missing and foreign resources share 404; reads allow inactive Persons and preserve retired reference metadata. Names/aliases retain BE-07 normalization and length limits; PATCH metadata cannot change ownership, balances or currencies. Closed accounts are terminal/read-only, including all currency changes; repeated closure is idempotent. No balance precondition is added to account closure.
 
@@
 
 Opening balances are plain decimal strings, range-limited to NUMERIC(19,4), validated against currency decimal places without rounding (insignificant trailing zeros allowed). Optional RFC3339 timestamps include an offset and normalize to UTC; defaults share one server UTC timestamp per operation. Nonzero openings use positive amounts plus increase/decrease direction, description Opening balance and an audit marker. Zero creates no transaction.
 
-Balances sum non-deleted income, expense and directional adjustments independently per account/currency; negative balances are allowed. Account responses include all active/inactive positions. Currency filtering matches active positions but does not trim responses. BE-09 transaction CRUD/history is implemented; ordinary mutations require active self Person/accounts and active old/new positions. Opening entries remain read-only. Deactivation and history edits share parent-account locks, preventing inactive zero-balance positions acquiring a nonzero balance through historical mutation. Transfers remain BE-10. See [transaction rules](../transactions/rules.md).
+Balances sum non-deleted income, expense and directional adjustments independently per account/currency; negative balances are allowed. Account responses include all active/inactive positions. Currency filtering matches active positions but does not trim responses. BE-09 transaction CRUD/history is implemented; ordinary mutations require active self Person/accounts and active old/new positions. Opening entries remain read-only. Deactivation and history edits share parent-account locks, preventing inactive zero-balance positions acquiring a nonzero balance through historical mutation. Atomic transfers are implemented; see the transfer domain rules. See [transaction rules](../transactions/rules.md).
 
 Sources: [application](../../../../crates/spendsense-app/src/account.rs), [HTTP and routed tests](../../../../crates/spendsense-http/src/account.rs), [adapter](../../../../crates/spendsense-postgres/src/account.rs), [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs). Verification: 34 unit tests and nine PostgreSQL integration tests passed; no live Auth0 tenant was tested.
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/.agents/knowledge/data/tables/account.md
@@
 
 Last verified: 2026-11-12
 
-Card storage verification: 2026-11-15. The [account adapter](../../../../crates/spendsense-postgres/src/account.rs) joins nullable card settings into a 16-column projection and supports atomic keyed account/currency/settings/receipt creation. Typed snapshot codecs preserve original results; upgrade/concurrent-create tests pass. HTTP card create/settings DTOs are connected. Billing tables and full closure obligations remain outstanding; [billing storage](credit-card-billing.md) records latest evidence.
+Card storage verification: 2026-11-15. The [account adapter](../../../../crates/spendsense-postgres/src/account.rs) joins nullable card settings into a 16-column projection and supports atomic keyed account/currency/settings/receipt creation. Typed snapshot codecs preserve original results; upgrade/concurrent-create tests pass. HTTP card create/settings DTOs are connected. Initial drafts are created atomically and full billing/future/payment obligation checks protect closure; [billing storage](credit-card-billing.md) records latest evidence.
 
 Account retains its BE-07 metadata, person/type foreign keys, status (active/inactive/closed) and audit timestamps. There is no stored balance or opening-balance column.
 
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/.agents/knowledge/domains/transactions/rules.md
@@
 
 Credit-card extension: POST optionally accepts installment_plan on a card expense only, with count, optional first billing date and expected settings version. One full expense, exact schedule and original response metadata commit atomically with the receipt. No future expense rows are generated. Live reads/history/dashboard project plan identity in their existing SQL statement. Create and allowed edit results include operation credit impact/warnings; live reads use null impact/empty warnings. Original retry metadata is restored, not recalculated; legacy empty metadata yields additive defaults.
 
-Planned sources cannot change financial fields, category, account/currency/date or deletion state; description/notes remain editable. Parent locks and database guards enforce the same immutability. Card manual purchases cannot be future-dated or precede their first tracked billing cycle. Card income, adjustments and outgoing transfers are unsupported. Credit excess produces nonblocking warnings and never a limit rejection. Closed-statement source rules remain stage 4 work; [card rules](../credit-cards/rules.md) describe that limit.
+Planned sources cannot change financial fields, category, account/currency/date or deletion state; description/notes remain editable. Parent locks and database guards enforce the same immutability. Card manual purchases cannot be future-dated or precede their first tracked billing cycle. Card income, adjustments and outgoing transfers are unsupported. Credit excess produces nonblocking warnings and never a limit rejection. Closed billed sources have the same protected financial/category/deletion fields, while closed labels remain immutable snapshots. [Card rules](../credit-cards/rules.md) describe statement/payment/reporting semantics.
 
 Income adds, expense subtracts, adjustments use increase/decrease direction. Amounts are positive exact decimals below 10^15 and must respect the selected currency precision. Negative balances are allowed. Income/expense require caller-visible compatible categories; adjustments are uncategorized and require direction, other types forbid direction. Description is trimmed 1–300 Unicode scalar values without controls. Notes allow newlines, reject NUL and are limited to 4,000 scalar values.
 
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/.agents/knowledge/data/tables/financial-transaction.md
@@
 
 Last verified: 2026-11-15
 
-Installment extension: [migration](../../../../crates/spendsense-postgres/migrations/20261115000001_installment_statements.sql) adds plans/schedules and receipt response_metadata JSONB defaulting to an empty object for old receipts. No extra installment ledger rows are written. A planned source's financial fields/deletion state are immutable, but labels/notes can change. Card expense date guards reject future instants and dates before the card's tracked cycle. See [billing storage](credit-card-billing.md).
+Installment extension: [migration](../../../../crates/spendsense-postgres/migrations/20261115000001_installment_statements.sql) adds plans/schedules and receipt response_metadata JSONB defaulting to an empty object for old receipts. No extra installment ledger rows are written. Planned and billed sources have immutable financial/category/date/account/currency/deletion fields, but labels/notes can change without rewriting closed snapshots. Allocated transfer movement changes are also blocked. Card expense date guards reject future instants and dates before the card's tracked cycle. See [billing storage](credit-card-billing.md).
 
 financial_transaction supports income, expense, adjustment, transfer_in and transfer_out. Movements require transfer_id; see [transfer storage](transfer.md). amount is positive NUMERIC(19,4) below 10^15. Composite account/currency FK preserves positions. category_id references category; income/expense require it and adjustments forbid it. adjustment_direction references increase/decrease and is nonnull exactly for adjustments. transaction_date is TIMESTAMPTZ. Description, notes, opening marker and created/updated/deleted timestamps preserve history.
 
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/.agents/knowledge/api/endpoints/post__v1__statements__param-statementid__close.md
@@
 
 Requires completed-profile bearer authentication. Missing/foreign resources return 404 not_found; invalid path/query/body returns 400; auth/profile failures return 401/403. Errors use the standard request-ID envelope. All queries are owner-scoped. Internal failures return generic 500.
 
-See [card rules](../../domains/credit-cards/rules.md), [HTTP handlers and routed tests](../../../../crates/spendsense-http/src/credit_card.rs), [persistence](../../../../crates/spendsense-postgres/src/credit_card.rs), and [statement tests](../../../../crates/spendsense-postgres/tests/statements.rs). Eight statement integration tests and 37 HTTP tests pass. Payment/reporting completion and frontend verification remain outstanding.
+See [card rules](../../domains/credit-cards/rules.md), [HTTP handlers and routed tests](../../../../crates/spendsense-http/src/credit_card.rs), [persistence](../../../../crates/spendsense-postgres/src/credit_card.rs), and [statement tests](../../../../crates/spendsense-postgres/tests/statements.rs). Eight statement integration tests and 37 HTTP tests pass. Frontend/deployed verification remains outstanding; payment/reporting backend integration is implemented.
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/.agents/knowledge/api/endpoints/get__v1__accounts__param-accountid__statements.md
@@
 
 Requires completed-profile bearer authentication. Missing/foreign resources return 404 not_found; invalid path/query/body returns 400; auth/profile failures return 401/403. Errors use the standard request-ID envelope. All queries are owner-scoped. Internal failures return generic 500.
 
-See [card rules](../../domains/credit-cards/rules.md), [HTTP handlers and routed tests](../../../../crates/spendsense-http/src/credit_card.rs), [persistence](../../../../crates/spendsense-postgres/src/credit_card.rs), and [statement tests](../../../../crates/spendsense-postgres/tests/statements.rs). Eight statement integration tests and 37 HTTP tests pass. Payment/reporting completion and frontend verification remain outstanding.
+See [card rules](../../domains/credit-cards/rules.md), [HTTP handlers and routed tests](../../../../crates/spendsense-http/src/credit_card.rs), [persistence](../../../../crates/spendsense-postgres/src/credit_card.rs), and [statement tests](../../../../crates/spendsense-postgres/tests/statements.rs). Eight statement integration tests and 37 HTTP tests pass. Frontend/deployed verification remains outstanding; payment/reporting backend integration is implemented.
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/.agents/knowledge/api/endpoints/get__v1__statements__param-statementid__items.md
@@
 
 Requires completed-profile bearer authentication. Missing/foreign resources return 404 not_found; invalid path/query/body returns 400; auth/profile failures return 401/403. Errors use the standard request-ID envelope. All queries are owner-scoped. Internal failures return generic 500.
 
-See [card rules](../../domains/credit-cards/rules.md), [HTTP handlers and routed tests](../../../../crates/spendsense-http/src/credit_card.rs), [persistence](../../../../crates/spendsense-postgres/src/credit_card.rs), and [statement tests](../../../../crates/spendsense-postgres/tests/statements.rs). Eight statement integration tests and 37 HTTP tests pass. Payment/reporting completion and frontend verification remain outstanding.
+See [card rules](../../domains/credit-cards/rules.md), [HTTP handlers and routed tests](../../../../crates/spendsense-http/src/credit_card.rs), [persistence](../../../../crates/spendsense-postgres/src/credit_card.rs), and [statement tests](../../../../crates/spendsense-postgres/tests/statements.rs). Eight statement integration tests and 37 HTTP tests pass. Frontend/deployed verification remains outstanding; payment/reporting backend integration is implemented.
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/.agents/knowledge/api/endpoints/get__v1__statements__param-statementid.md
@@
 
 Requires completed-profile bearer authentication. Missing/foreign resources return 404 not_found; invalid path/query/body returns 400; auth/profile failures return 401/403. Errors use the standard request-ID envelope. All queries are owner-scoped. Internal failures return generic 500.
 
-See [card rules](../../domains/credit-cards/rules.md), [HTTP handlers and routed tests](../../../../crates/spendsense-http/src/credit_card.rs), [persistence](../../../../crates/spendsense-postgres/src/credit_card.rs), and [statement tests](../../../../crates/spendsense-postgres/tests/statements.rs). Eight statement integration tests and 37 HTTP tests pass. Payment/reporting completion and frontend verification remain outstanding.
+See [card rules](../../domains/credit-cards/rules.md), [HTTP handlers and routed tests](../../../../crates/spendsense-http/src/credit_card.rs), [persistence](../../../../crates/spendsense-postgres/src/credit_card.rs), and [statement tests](../../../../crates/spendsense-postgres/tests/statements.rs). Eight statement integration tests and 37 HTTP tests pass. Frontend/deployed verification remains outstanding; payment/reporting backend integration is implemented.
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/.agents/knowledge/domains/transfers/rules.md
@@
 
 Tests cover two-user isolation, second-movement create/update/delete rollback, concurrent retries,
 reconciliation, precision, historical filters and constraints. Live Auth0/frontend deployment is unverified.
+
+Final card integration verification: 126 backend tests pass through make test; transfer behavior and original receipts survive populated-schema upgrades. Frontend/deployed acceptance remains external.
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/.agents/knowledge/architecture/components/backend-workstream-status.md
@@
 # Backend workstream status against the MVP requirements
 
-Last verified: 2026-11-13
+Last verified: 2026-11-15
 
 Backend repository features BE-01–04 and BE-06–13 are implemented. BE-05 additional people
 management remains explicitly deferred. Live Auth0 tenant setup and frontend/deployed end-to-end
@@
 | BE-11 | Snapshot-consistent dashboard balances, period totals, category spending and recent history, UTC filters and separate currency sums. |
 | BE-12/13 | Constraints/indexes, automated validation/ownership/reconciliation/concurrency/rollback/idempotency/history tests and representative performance measurements. |
 
-Verification: 42 unit/HTTP tests and 25 real PostgreSQL tests pass on PostgreSQL 16.4.
+Historical 2026-11-13 verification: 42 unit/HTTP tests and 25 real PostgreSQL tests passed on PostgreSQL 16.4.
 A 20,000-movement fixture measured dashboard 13 ms and list 1 ms with an indexed history query.
 These local measurements are not deployment guarantees. Docker was unresponsive, so tests used
 an isolated temporary PostgreSQL server at localhost:55432; no application data was reset.
@@
 [rules](../../domains/transfers/rules.md),
 [tests](../../../../crates/spendsense-postgres/tests/transfers_reporting.rs),
 [HTTP contracts](../../../../README.md).
+
+## Credit-card extension — 2026-11-15
+
+Backend card setup, informational limits, exact installment purchases, immutable statements, manual payment allocation, summary and due-month forecast are implemented. make test passes 126 tests (21 app, 40 HTTP, 65 PostgreSQL), with warnings-denied workspace Clippy, formatting and whitespace checks. Populated pre-feature upgrade and controlled financial races are covered. Twenty checked frontend examples accompany generated OpenAPI. See [card rules](../../domains/credit-cards/rules.md), [API contracts](../../api/credit-card-contracts.md) and [plan](../../../plans/credit-card-installments.md). Refunds/imports/calendar changes/interest/minimum payments remain deferred. Frontend/deployed Auth0 and bank reconciliation were not verified. This extension does not silently promote other deferred features into MVP scope.
 
 ## Requirements audit on 2026-11-12 (before BE-08 integration)
 
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/.agents/knowledge/api/documentation-coverage.md
@@
 # API response documentation coverage
 
-Last verified: 2026-11-13
+Last verified: 2026-11-15
 
-Public Scalar/OpenAPI covers 25 operations across 17 paths: health, profiles, accounts,
-account currencies, transactions, transfers and dashboard. Category and shared reference-data
+Public Scalar/OpenAPI covers 41 operations across 31 paths: health, profiles, accounts,
+account currencies, transactions, transfers, dashboard and credit-card operations. Category and shared reference-data
 operations retain their existing README contracts but are excluded from generated OpenAPI.
 
 New transfer schemas include decimal-string amounts/rates, required Idempotency-Key,
@@
 
 Tests check operation/path counts, security, response codes, strict inputs, required currencies,
 string balances, schema references, transfer/dashboard HTTP extraction and serialization,
-and authentication/profile gates. Full workspace tests pass (42 unit/HTTP, 25 PostgreSQL),
+and authentication/profile gates. Full backend checks pass (21 app, 40 HTTP, 65 PostgreSQL),
 with formatting and Clippy warnings denied. Live Auth0/Scalar browser integration is unverified.
 
 Sources: [aggregation](../../../crates/spendsense-http/src/docs.rs),
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/README.md
@@
 # SpendSense API
 
-Rust API for the [SpendSense MVP](spendsense-product-requirements.md). BE-01 provides the service foundation. BE-02 adds OIDC access-token validation and local profile creation. Finance routes follow in later backend increments.
+Rust API for the [SpendSense MVP](spendsense-product-requirements.md). Includes OIDC/profile onboarding, owned accounts/currencies, transactions/transfers, reporting and the credit-card extension.
 
 ## Feature proposals
 
-- [Credit cards, installments, and monthly payments](docs/proposals/credit-card-installments.md) — Draft product/backend/frontend handoff with the proposed ERD, API contracts, UI behavior, acceptance scenarios, and open decisions. This feature is not implemented or approved by the proposal.
+- [Credit cards, installments, and monthly payments](docs/proposals/credit-card-installments.md) — Implemented backend contract and frontend planning guide, with ERD, billing/payment rules and acceptance scenarios. Checked examples are in [credit-card-contracts.json](docs/fixtures/credit-card-contracts.json); frontend/deployed integration remains external.
+
+## Credit cards and monthly payments
+
+Create a Credit Card reference type account with exactly one zero-opening currency, credit_card_settings and Idempotency-Key. Discover actual reference IDs from the API. Settings contain optional positive credit_limit, closing_day (1–31), due_days_after_close (1–90), and an IANA billing_timezone. Limit-only edits use expected_version; calendar/currency/type identity remains fixed.
+
+A $12,000 purchase in 12 installments creates one $12,000 expense and twelve $1,000 principal portions. A monthly bill combines regular purchases with current/older installment portions. Payments are transfers, and allocation to a closed bill does not move money again. Exceeding a configured limit succeeds with credit_limit_exceeded/blocking=false; frontend offers Go back / Record anyway using the actual projected excess. Cancellation sends no purchase save. Preview and committed impacts can differ under concurrency; display the saved result and refetch summary.
+
+| Operation | Route |
+| --- | --- |
+| Read/update settings | GET/PATCH /v1/accounts/{accountId}/credit-card-settings |
+| Preview expense credit | POST /v1/accounts/{accountId}/credit-impact-preview |
+| Preview exact schedule | POST /v1/accounts/{accountId}/installment-preview |
+| List/read plans | GET /v1/accounts/{accountId}/installment-plans; GET /v1/installment-plans/{planId} |
+| List/read bill | GET /v1/accounts/{accountId}/statements; GET /v1/statements/{statementId} |
+| Bill breakdown | GET /v1/statements/{statementId}/items |
+| Close reviewed bill | POST /v1/statements/{statementId}/close |
+| Pay/list allocations | POST/GET /v1/statements/{statementId}/payments |
+| Allocate incoming transfer | POST /v1/statements/{statementId}/payment-allocations |
+| Discover unused funds | GET /v1/accounts/{accountId}/unallocated-card-payments |
+| Actual obligations/estimate | GET /v1/accounts/{accountId}/credit-card-summary |
+| Due-month commitments | GET /v1/accounts/{accountId}/installment-forecast |
+
+Use /openapi.json for complete schemas/errors and [20 checked examples](docs/fixtures/credit-card-contracts.json) for frontend mocks. Money is decimal strings; billing dates are local date-only values. Summary separates next_payment (earliest unpaid closed bill) from open_statement (estimate), total_debt and future principal. Forecast accepts from_month=YYYY-MM and months=1..24 (default 12), preserving each due date. Null limit/next bill is different from zero. Capabilities include blocked reasons.
+
+Manual-close runbook: after the full local closing day, fetch the draft and review its item/version snapshot, then POST {"expected_version":N} to close. A stale version requires refetch/review; an already-closed retry is safe. Closing atomically creates only the immediate next draft. To catch up missed periods, explicitly review/close each ended draft. GET never closes or creates periods; there is no automatic scheduler in this version.
+
+Payment/allocation writes require their own stable Idempotency-Key. A combined payment uses source_account_id, amount and transfer_date (offset required), optional description/notes, and cannot exceed bill remainder. Intentional excess uses an ordinary incoming transfer; assign it manually later. One immutable allocation is allowed per bill/transfer pair. Retry the original key after timeout and refetch current status afterward. Allocated transfers and planned/billed financial fields cannot be edited/deleted; descriptions/notes can change on purchases without rewriting bill snapshots.
+
+Initial limits: one currency/card, zero-debt onboarding, monthly interest-free 2–120 installments. Refunds/reversals, existing-debt imports, early-payoff rescheduling, interest/minimum payments, calendar changes and automatic allocation/closing are deferred. No frontend source or deployment is included. Apply the full migration set through normal startup/deployment; no application database was migrated during implementation. Preserve historical bills and use forward fixes rather than deleting records to roll back.
 
 ## Architecture
 
@@
 
 ## Run locally
 
-Requires Rust and PostgreSQL. For a local database, run `docker compose up -d postgres`. Copy `.env.example` to `.env` and load it in your shell (`set -a; source .env; set +a`), then run `cargo run -p spendsense-http`. The service fails startup if it cannot connect or migrate. Migrations create the local `app_user`, `user_identity`, and `person` tables. Later backend increments add finance tables.
+Requires Rust and PostgreSQL. For a local database, run `docker compose up -d postgres`. Copy `.env.example` to `.env` and load it in your shell (`set -a; source .env; set +a`), then run `cargo run -p spendsense-http`. The service fails startup if it cannot connect or migrate. Migrations create the local `app_user`, `user_identity`, and `person` tables. Migrations also create finance, card schedule, statement and payment tables.
 
 | Variable | Purpose | Default |
 | --- | --- | --- |
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/spendsense-future-features.md
@@
 | F-06 | Split transactions | Candidate | — | — |
 | F-07 | Savings account details | Candidate | — | — |
 | F-08 | Investment accounts | Candidate | — | — |
-| F-09 | Credit accounts and statements | Candidate | — | — |
+| F-09 | Credit accounts and statements | Backend implemented; frontend integration pending | 2026-11-15 | Full statements, payments and due-month forecast |
 | F-10 | Loan accounts | Candidate | — | — |
 | F-11 | Recurring transactions | Candidate | — | — |
 | F-12 | Bank and credit-card integrations | Candidate | — | — |
@@
 
 ### 2.3 Credit accounts, installments, and statements
 
-Detailed product/frontend/backend requirements and the proposed ERD are maintained in [Credit cards, installments, and monthly payments](docs/proposals/credit-card-installments.md). That document supersedes the earlier candidate statement fields/statuses here. Its database/API details remain a draft; no implementation or release commitment is implied.
+Detailed product/frontend/backend requirements and the proposed ERD are maintained in [Credit cards, installments, and monthly payments](docs/proposals/credit-card-installments.md). That document supersedes the earlier candidate statement fields/statuses here. The backend implementation and checked wire examples are now available; frontend/deployed integration remains pending. See README for final routes and release limitations.
 
 **Agreed behavior:** record the full purchase as an expense immediately. Installment schedules determine monthly billed portions. Show the upcoming payment as regular purchases plus installments from current and older purchases. Record card payments as transfers without creating another expense.
 
 **Agreed credit-limit policy (2026-11-13):** track the configured limit and available credit. A financed purchase consumes credit for its full price immediately; actual incoming payments release credit. When a purchase would exceed the limit, show “This purchase would put your card $500.00 MXN over its configured credit limit. Record it anyway?” with **Go back** and **Record anyway** actions. Use the actual projected excess/currency. Exceeding the limit alone must not prevent recording the purchase, and cancelling the warning must persist nothing. No configured limit means no limit warning; an exact-limit purchase does not exceed the limit.
 
-**Backend scope:** optional exact decimal credit limit, authoritative credit-impact preview and nonblocking success warnings, schedule generation, statement/item persistence if accepted, payment allocations, consistency/concurrency guards, and card-specific lifecycle rules. Strict limit enforcement is excluded. Lowering the limit below recorded debt is allowed and updates the over-limit state without changing debt.
+**Backend scope:** optional exact decimal credit limit, authoritative credit-impact preview and nonblocking success warnings, schedule generation, immutable statement/item persistence, payment allocations, consistency/concurrency guards, and card-specific lifecycle rules. Strict limit enforcement is excluded. Lowering the limit below recorded debt is allowed and updates the over-limit state without changing debt.
 
 **Frontend scope:** optional limit setting; debt/available-credit/over-limit display; regular and installment purchase previews and warning confirmation; statement breakdowns and payment history; partial payments; future monthly commitments. Warning confirmation applies to the reviewed draft, not later changed purchase inputs. Credit-impact and schedule calculations come from the backend.
 
-**Open questions:** full statements versus forecast-only, billing calendar and first installment rules, financing limits, refunds/reversals, existing-debt onboarding, allocation/prepayments, multi-currency scope, and rollout. See the proposal's decision table and acceptance scenarios. Minimum-payment calculation, automatic interest, bank reconciliation, and shared multi-currency limits remain deferred.
+**Accepted initial scope:** full statements/payment tracking; one currency; zero-debt onboarding; 2–120 monthly interest-free portions; whole local closing day; due offset 1–90 calendar days; manual closed-bill allocations with visible prepayments/excess. Calendar edits are deferred while limit edits remain available. Refunds/reversals, imports, early-payoff rescheduling, minimum payments, interest, bank reconciliation and shared multi-currency limits remain deferred. Frontend warning/modal, refresh and deployed integration checks remain pending.
 
 ### 2.4 Loan accounts
 
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/spendsense-product-requirements.md
@@
 
 ## 18. Credit-card extension requirements reference
 
-The planned credit-card extension is documented in [Credit cards, installments, and monthly payments](docs/proposals/credit-card-installments.md) and tracked as F-09 in [Future Features](spendsense-future-features.md#23-credit-accounts-installments-and-statements). This reference records agreed extension requirements without promoting the entire draft card design into the committed MVP scope.
+The implemented backend credit-card extension is documented in [Credit cards, installments, and monthly payments](docs/proposals/credit-card-installments.md) and tracked as F-09 in [Future Features](spendsense-future-features.md#23-credit-accounts-installments-and-statements). This reference records agreed extension requirements without promoting the entire draft card design into the committed MVP scope.
 
 **Credit-limit decision (2026-11-13):** provide informational credit-limit and available-credit tracking with a nonblocking purchase warning. Both regular and installment purchases consume credit for their full purchase amount; actual payments release credit. If a purchase would exceed the configured limit, show its projected excess and offer **Go back** or **Record anyway**. Go back preserves only the unsaved form; Record anyway records the valid purchase normally. Do not reject solely for exceeding the limit. No configured limit means no warning; exactly reaching the limit is not exceeding it. Limits, projected effects, concurrency behavior, API examples, and acceptance scenarios are defined in the extension proposal.
 
 This decision does not authorize implementation or settle the remaining statement, refund, onboarding, and billing-calendar design questions.
+
+**Backend implementation status (2026-11-15):** card setup/limits, full-price installment purchases, immutable statements, partial payments/manual allocations, next-obligation summary and due-month forecast are implemented and covered by 126 backend tests. [Checked frontend examples](docs/fixtures/credit-card-contracts.json) and README/OpenAPI define final fields. This extension leaves the historical committed-MVP boundaries above intact. Frontend/deployed integration is pending; refunds/imports/calendar changes and other deferred card behaviors remain excluded.
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/docs/proposals/credit-card-installments.md
@@
 # Credit cards, installments, and monthly payments
 
-Status: **Draft proposal for product, frontend, and backend review — not approved for implementation.**  
+Status: **Backend implemented and verified; frontend/deployed integration pending.**  
 Prepared: 2026-11-13. Current-code references checked on that date.
 
-This document describes the requested experience and a proposed backend contract so the frontend team can estimate and design the feature. It is not a migration specification, a committed API, or an executable implementation plan. No routes, fields, tables, or behaviors marked **proposed** exist merely because they appear here. Changes to source code, migrations, and tests require a separate implementation request.
+The requested backend implementation was subsequently authorized and completed on 2026-11-15. This guide retains the original financial rationale and frontend planning requirements. Final wire fields are defined by generated /openapi.json, [20 checked examples](../fixtures/credit-card-contracts.json) and [README routes/runbook](../../README.md#credit-cards-and-monthly-payments); these supersede earlier candidate wording. [Implementation/acceptance evidence](../../.agents/plans/credit-card-installments.md) records verification. No frontend or deployment was implemented in this repository.
 
 ## Contents
 
@@
 
 ## 2. Current backend
 
+This section records the original 2026-11-13 baseline. The backend now includes the extension; use README/OpenAPI and the checked fixtures for current state.
+
 The following are current implementation facts, not proposed features:
 
 | Area | Current behavior | Required extension |
@@
 1. **Spending:** full expenses grouped by purchase date. Installments and payments add no second expense.
 2. **Signed ledger balance:** expenses decrease it; incoming payment transfers increase it. Debt is negative.
 3. **Outstanding debt:** `max(-ledger_balance, 0)`. A positive ledger balance is a card credit, not negative debt.
-4. **Statement total:** sum of signed statement item amounts; positive charges and negative credits.
+4. **Statement total:** sum of billed regular expenses and installment portions. Credits/refunds are deferred in the initial release.
 5. **Remaining statement payment:** `max(statement_total - active_payment_allocations, 0)` for the initial model.
 6. **Estimated upcoming payment:** regular purchases and installments eligible for the open billing period. It is not a closed bill and can change.
 
-Items 3–6 are proposed derived fields, not existing database balance columns. In the initial scope there are no refund/credit allocations beyond explicitly supported statement items; their future rules must not be inferred from the formula.
+Items 3–6 are derived backend fields rather than independently editable database balances. In the initial scope there are no refund/credit allocations beyond explicitly supported statement items; their future rules must not be inferred from the formula.
 
 Total outstanding debt may exceed the next statement payment because it includes future installment principal. Conversely, after an unallocated prepayment, a statement may show an unpaid allocation amount even though total debt has decreased. That inconsistency is resolved by allocation, not by recording another expense or transfer.
 
@@
         bigint purchase_transaction_id FK,UK
         int installment_count
         date first_billing_date
-        string status
     }
     INSTALLMENT {
         bigint id PK
@@
 
 ### Do we need statements at all?
 
-A forecast-only version could calculate eligible regular purchases plus installments without persisting bills. It would need fewer tables, but would not preserve closed bill contents or track partial payments against a particular bill. This document proposes the full statement model for those capabilities. Choosing forecast-only changes scope and API contracts and remains a review decision.
+A forecast-only version could calculate eligible regular purchases plus installments without persisting bills. It would need fewer tables, but would not preserve closed bill contents or track partial payments against a particular bill. This document proposes the full statement model for those capabilities. Full statements and payment tracking were selected for this implementation.
 
 ## 6. Proposed database structure
 
@@
 | `account_id` | Primary key and FK; exactly one settings row per configured card |
 | `credit_limit` | Nullable positive exact decimal in the card’s single active currency; null means not configured, not unlimited or zero |
 | `closing_day` | Integer 1–31; clamp to the last day of short months |
-| `due_days_after_close` | Positive calendar-day offset; maximum to be agreed |
+| `due_days_after_close` | Positive calendar-day offset; 1–90 days |
 | `billing_timezone` | Valid IANA timezone identifier; never infer from browser timezone |
 | `version` | Optimistic concurrency token for settings changes |
 
@@
 | --- | --- |
 | `id` | Generated identifier |
 | `purchase_transaction_id` | Unique FK to a live card expense; purchase is the source of account, currency, category, and original amount |
-| `installment_count` | At least 2; maximum still to be agreed |
+| `installment_count` | 2–120 monthly interest-free portions |
 | `first_billing_date` | Date assigned to first eligible billing period, not the actual payment due date |
-| `status` | Candidate values `active`, `fully_billed`; not a payment status |
+| `status` | Derived API values `active`, `fully_billed` from closed items; no editable status column and no payment meaning |
 
 Avoid an independent editable purchase-total column; it could diverge from the ledger. For initial scope, financial fields of a purchase with a plan are immutable. A completed billing schedule does not mean the card has been paid.
 
@@
 
 ### 10.3 Account creation example
 
-Proposed extension of existing create input. `credit_card_settings` is required for the card type and forbidden for non-card types. Existing non-card payloads remain valid.
+Independent illustrative fixture; discover actual reference IDs. Request:
 
 ```json
 {
-  "name": "Main credit card",
-  "alias": null,
-  "account_type_id": 3,
+  "account_type_id": 10,
+  "credit_card_settings": {
+    "billing_timezone": "America/Mexico_City",
+    "closing_day": 20,
+    "credit_limit": "20000",
+    "due_days_after_close": 20
+  },
   "currencies": [
-    { "currency_id": 2, "is_primary": true, "opening_balance": "0.00" }
+    {
+      "currency_id": 2,
+      "is_primary": true
+    }
   ],
-  "credit_card_settings": {
-    "credit_limit": "20000.00",
-    "closing_day": 20,
-    "due_days_after_close": 20,
-    "billing_timezone": "America/Mexico_City"
+  "name": "Travel"
+}
+```
+
+Response (201):
+
+```json
+{
+  "data": {
+    "account_type_id": 10,
+    "account_type_name": "Credit Card",
+    "alias": null,
+    "category": "credit",
+    "credit_card_settings": {
+      "billing_timezone": "America/Mexico_City",
+      "closing_day": 20,
+      "credit_limit": "20000",
+      "due_days_after_close": 20,
+      "version": 1
+    },
+    "currencies": [
+      {
+        "balance": "0.00",
+        "code": "MXN",
+        "currency_id": 2,
+        "decimal_places": 2,
+        "is_primary": true,
+        "name": "Mexican Peso",
+        "status": "active"
+      }
+    ],
+    "id": 7,
+    "name": "Travel",
+    "status": "active"
   }
 }
 ```
 
-For this proposal, add optional top-level `credit_card_settings` to account responses (`null` for non-card accounts). Preserve existing currency balance semantics and fields. Account creation does not currently have financial-create idempotency semantics; adding them for safe retry of configured card creation needs contract work. At minimum, prevent a frontend retry from creating duplicate cards.
-
 ### 10.4 Purchase creation example
 
-Send the existing create idempotency header. The settings version prevents silently accepting a schedule generated under different rules.
+Independent illustrative fixture; discover actual reference IDs. Request:
 
 ```json
 {
-  "account_id": 10,
+  "account_id": 7,
+  "amount": "12000",
+  "category_id": 1,
   "currency_id": 2,
-  "type": "expense",
-  "category_id": 7,
-  "amount": "12000.00",
-  "transaction_date": "2026-11-13T12:00:00-06:00",
   "description": "Product",
-  "notes": null,
   "installment_plan": {
-    "installment_count": 12,
-    "first_billing_date": "2026-11-20",
-    "expected_settings_version": 1
+    "expected_settings_version": 1,
+    "installment_count": 12
+  },
+  "transaction_date": "2026-11-15T12:00:00-06:00",
+  "type": "expense"
+}
+```
+
+Response (201):
+
+```json
+{
+  "data": {
+    "account_id": 7,
+    "adjustment_direction": null,
+    "amount": "12000",
+    "category_id": 1,
+    "created_at": "2026-11-15T12:00:00+00:00",
+    "credit_impact": {
+      "available_credit": "20000",
+      "credit_limit": "20000",
+      "current_balance": "0",
+      "projected_available_credit": "8000",
+      "projected_balance": "-12000",
+      "projected_over_limit_amount": "0"
+    },
+    "currency_id": 2,
+    "description": "Product",
+    "id": 101,
+    "installment_plan": {
+      "first_billing_date": "2026-11-20",
+      "id": 51,
+      "installment_count": 12
+    },
+    "is_opening_balance": false,
+    "notes": null,
+    "transaction_date": "2026-11-15T18:00:00+00:00",
+    "transfer_id": null,
+    "type": "expense",
+    "updated_at": "2026-11-15T12:00:00+00:00",
+    "warnings": []
   }
 }
 ```
 
-Regular expenses omit `installment_plan`; they bill in full. Reject plans on income, adjustments, transfer movements, or non-card accounts. Extend transaction responses with nullable plan identity/summary, not twelve extra transaction rows. Preserve `amount: "12000.00"` in transaction detail/history. Canonicalized plan fields must participate in idempotency comparisons and snapshots.
-
-The preview endpoint takes currency, full amount, purchase timestamp, count, first billing date, and expected settings version. Its response includes validated settings version, exact schedule, and candidate statement/due dates. Creating the purchase repeats validation; a preview is not a reservation.
-
 ### 10.5 Closed statement detail example
 
-Candidate response fields; source item/payment lists are paginated through separate routes.
+Independent illustrative fixture; discover actual reference IDs. Response (200):
 
 ```json
 {
   "data": {
-    "id": 201,
-    "account_id": 10,
+    "account_id": 7,
+    "allocated_payments": "0",
+    "billing_timezone": "America/Mexico_City",
+    "calculated_at": "2026-11-15T12:00:00+00:00",
+    "can_close": false,
+    "capabilities": {
+      "allocate_payment": {
+        "allowed": true,
+        "blocked_reason": null
+      },
+      "close": {
+        "allowed": false,
+        "blocked_reason": "statement_closed"
+      },
+      "record_payment": {
+        "allowed": true,
+        "blocked_reason": null
+      }
+    },
+    "closed_at": "2026-11-15T12:00:00+00:00",
+    "closing_date": "2025-02-20",
+    "currency_code": "MXN",
     "currency_id": 2,
-    "currency_code": "MXN",
-    "period_start": "2026-10-21",
-    "period_end_exclusive": "2026-11-21",
-    "closing_date": "2026-11-20",
-    "due_date": "2026-12-10",
-    "billing_timezone": "America/Mexico_City",
+    "due_date": "2025-03-12",
+    "id": 82,
+    "is_overdue": true,
+    "item_count": 1,
+    "payment_status": "unpaid",
+    "period_end_exclusive": "2025-02-21",
+    "period_start": "2025-01-21",
+    "remaining_payment": "3800",
+    "statement_total": "3800",
     "status": "closed",
-    "payment_status": "partially_paid",
-    "statement_total": "3800.00",
-    "allocated_payments": "2000.00",
-    "remaining_payment": "1800.00",
-    "is_overdue": false,
-    "calculated_at": "2026-11-25T18:00:00Z",
-    "version": 2
+    "version": 3
   }
 }
 ```
 
-`payment_status` for a draft should be `null`; do not show it as an unpaid finalized bill. Zero/negative statement totals have zero remaining payment; detailed credit carry-forward is deferred. The statement version must not imply that closed contents change when allocations change; define a separate payment revision if frontend concurrency needs it.
-
 ### 10.6 Statement item example
+
+Independent illustrative fixture; discover actual reference IDs. Response (200):
 
 ```json
 {
-  "id": 9001,
-  "statement_id": 201,
-  "kind": "installment",
-  "purchase_transaction_id": 101,
-  "installment_plan_id": 51,
-  "installment_id": 601,
-  "description": "Product",
-  "purchase_amount": "12000.00",
-  "billed_amount": "1000.00",
-  "installment_number": 1,
-  "installment_count": 12,
-  "scheduled_billing_date": "2026-11-20"
+  "data": [
+    {
+      "billed_amount": "1000",
+      "description": "Product",
+      "id": 901,
+      "installment_count": 12,
+      "installment_id": 600,
+      "installment_number": 1,
+      "installment_plan_id": 51,
+      "purchase_amount": "12000",
+      "purchase_transaction_id": 101,
+      "scheduled_billing_date": "2025-02-20",
+      "statement_id": 82
+    }
+  ],
+  "pagination": {
+    "has_more": false,
+    "limit": 1,
+    "offset": 0
+  },
+  "statement_id": 82,
+  "statement_version": 3
 }
 ```
 
-For regular items, `kind` is `purchase`; plan/installment fields are explicitly null and billed amount equals the original purchase amount. Currency is inherited from the statement; mixed currencies in one statement are invalid.
-
 ### 10.7 Combined payment example
 
-`POST /v1/statements/201/payments`, with a new idempotency key:
+Independent illustrative fixture; discover actual reference IDs. Request:
 
 ```json
 {
-  "source_account_id": 4,
-  "amount": "2000.00",
-  "transfer_date": "2026-11-25T12:00:00-06:00",
-  "description": "Card payment",
-  "notes": null
+  "amount": "2000",
+  "source_account_id": 8,
+  "transfer_date": "2025-02-10T12:00:00-06:00"
 }
 ```
 
-Backend derives destination card/currency and the same-currency source position. Return the transfer and allocation identifiers plus the original operation result. For this initial combined flow, payment amount must not exceed the statement remainder. For larger payments, create a normal transfer and explicitly allocate its eligible portion, leaving the excess visible as unallocated.
-
-Existing-transfer allocation input is `{ "transfer_id": 301, "amount": "2000.00" }`. It moves no money. The backend must prevent two simultaneous requests from allocating the same available amount twice.
+Response (201):
+
+```json
+{
+  "data": {
+    "allocated_payments": "2000",
+    "allocation": {
+      "amount": "2000",
+      "created_at": "2026-11-15T12:00:00+00:00",
+      "id": 601,
+      "statement_id": 82,
+      "transfer_id": 91
+    },
+    "credit_impact": {
+      "available_credit": "16200",
+      "credit_limit": "20000",
+      "current_balance": "-3800",
+      "projected_available_credit": "18200",
+      "projected_balance": "-1800",
+      "projected_over_limit_amount": "0"
+    },
+    "payment_status": "partially_paid",
+    "remaining_payment": "1800",
+    "statement_total": "3800"
+  }
+}
+```
 
 ### 10.8 Summary and forecast requirements
 
@@
 
 ### 10.10 Error handling
 
-Preserve the current error envelope. The following new codes are proposals and must be finalized in OpenAPI:
+Use the current error envelope and final OpenAPI codes:
 
 | HTTP | Candidate code | Frontend response |
 | --- | --- | --- |
@@
 | 404 | `not_found` | Resource unavailable; do not reveal foreign ownership |
 | 409 | `idempotency_conflict` | Do not blindly retry changed content with old key |
 | 409 | `settings_version_conflict`, `statement_version_conflict` | Refetch, re-preview, ask user to review changed result |
-| 409 | `statement_closed`, `closed_period` | Explain bill is frozen; do not silently change transaction date |
+| 409 | `statement_not_ready`, `closed_period` | Explain bill is frozen; do not silently change transaction date |
 | 409 | `installment_purchase_immutable`, `billed_purchase_immutable` | Disable/reject unsupported edit/delete |
 | 409 | `payment_allocation_conflict` | Refetch remaining statement and transfer amounts |
-| 409 | `allocated_transfer_immutable` | Explain correction flow is required |
+| 409 | `payment_allocation_conflict` on allocated transfer mutation | Explain correction flow is required |
 | 409 | Card lifecycle/settings conflict | Show blocking reasons and available recovery action |
 | 500 | `internal_error` | Retain intent/key and offer retry; show request ID for support |
 
 After a timeout, do not assume failure and submit a new key. Retry the same operation/key or retrieve its result. A rejected combined payment creates neither transfer nor allocation.
+
+### 10.11 Final reporting, capabilities and release limits
+
+Summary returns signed_balance, total_debt, card_credit, nullable credit_limit/available_credit/over_limit_amount/is_over_limit, unpaid/overdue totals and counts, next_payment (earliest unpaid closed bill, including overdue), separate open_statement estimate, regular/installment draft breakdown, unbilled principal, unallocated amount/count and closing_pending. No actual unpaid bill means null; draft remaining/payment status are null. All totals come from backend aggregates independent of list pages.
+
+Forecast accepts optional card currency, strict from_month=YYYY-MM and months=1..24 (default 12/current local month). It includes zero months and exact period/closing/due dates, groups only unbilled principal by due month, preserves two periods that share a due month, excludes already billed portions even when unpaid, and does not net prepayments or predict purchases. has_more indicates later unbilled commitments.
+
+Capabilities return allowed/blocked_reason for card and statement actions. Purchase edit/delete restrictions also have explicit immutable-source errors. Calendar fields are fixed initially; limit-only changes remain allowed. Explicit first-date overrides that collapse successive monthly portions into one billing period are invalid; choose the desired closing date. Manual close after the whole local day creates only the immediate next period; GET never advances periods. Lists default to 50/max 100, offset 0. Payment/allocation writes return 201 with original operation snapshots on retry, then clients refetch live state. One immutable allocation is permitted per bill/transfer pair.
+
+The initial release supports one currency, zero-debt onboarding and interest-free monthly plans. Income/adjustments/outgoing card transfers, future purchase instants and closed/untracked purchase backdates are rejected. Refunds/reversals, opening debt imports, early-payoff rescheduling, interest/minimum payments, automatic closing/allocation and calendar changes remain deferred. UI warning cancellation/Record anyway, loading/error states, refresh behavior and deployed Auth0 integration are frontend/release checks, not demonstrated by backend tests.
 
 ## 11. Frontend planning guide
 
@@
 
 Frontend can begin layouts, user flows, formatting, loading/error states, and mocks using the agreed behavior. Final network integration depends on reviewed DTOs, limits, capabilities, and error codes. UI must not expose partially delivered behavior that can create debt without a reliable billing view.
 
-## 15. Decisions required before implementation
+## 15. Accepted initial decisions and deferred scope
 
 The warning-only credit-limit policy is agreed: track the limit and show a confirmation that allows recording anyway; strict enforcement is excluded. Other recommendations below remain open. Earlier conversation agreed expense/payment behavior, not these technical choices.
 
@@
 | Closing-date boundary | Entire closing day in card timezone | Purchase membership |
 | First installment default/override | Current eligible period, explicit override to later open period | Accurate next payment |
 | Rounding remainder | Earliest installments receive extra minor units | Exact previews and persisted schedules |
-| Count and calendar limits | Not yet specified | Validation, pagination, forecast bounds |
+| Count and calendar limits | 2–120 portions; due offset 1–90 days; forecast 1–24 months; list max 100 | Validation, pagination, forecast bounds |
 | Statement closing trigger | Explicit backend operation; optional scheduler later | Operational completeness and UI close action |
 | Billing-calendar changes | Block if open period/unbilled schedule exists initially; limit-only edits remain allowed | Needs effective-date UX for broader use |
 | Payment allocation | Manual to closed bills; expose unallocated transfers | Prepayments and partial payment UX |
 | Overpayments | Ordinary transfer, excess unallocated | Avoid ambiguous automatic future settlement |
 | Existing debt/plan onboarding | Zero-balance cards only initially | Avoid invented upcoming obligations |
 | Refunds, late corrections, reversals | Dedicated follow-up design before enabling | Material limitation for general release |
-| Category edits on billed/planned purchases | Still unresolved | Historical analytics vs bill snapshots |
-| Account create safe retries | Extend idempotency or agree recovery approach | Prevent duplicate configured cards |
+| Category edits on billed/planned purchases | Blocked with other financial fields | Historical analytics vs bill snapshots |
+| Account create safe retries | Required stable card-create key; original snapshot replay | Prevent duplicate configured cards |
 | Rollout audience and gating | Controlled release until correction gaps are resolved | Determines practical release readiness |
 
 ## 16. Repository references
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/.agents/knowledge/data/tables/reference-data.md
@@
 
 `currency.code` is unique and three uppercase letters, `decimal_places` is 0–4, and names are nonblank. MXN, USD, and EUR start at 2. `account_category.code` initially contains `transactional` and `savings`; `account_type.category` references it, and `(category,name)` is unique. Initial types are Transactional and Savings. The [adapter queries](../../../../crates/spendsense-postgres/src/lib.rs) omit rows with `deleted_at` set. Deployment migrations make later changes and should retire referenced rows rather than delete them. [Integration tests](../../../../crates/spendsense-postgres/tests/reference_data.rs) verify seeds, constraints, reruns, and filtering.
 
-The [account adapter](../../../../crates/spendsense-postgres/src/account.rs), `check_type`, accepts non-retired types in transactional, savings and credit. Credit creation requires settings/key/one zero-opening currency; unrestricted conversion into/out of credit is rejected. Type names are not restricted to seed names. Application/HTTP filtering and HTTP configured creation are connected; installment/billing/payment integration remains outstanding.
+The [account adapter](../../../../crates/spendsense-postgres/src/account.rs), `check_type`, accepts non-retired types in transactional, savings and credit. Credit creation requires settings/key/one zero-opening currency; unrestricted conversion into/out of credit is rejected. Type names are not restricted to seed names. Application/HTTP filtering and HTTP configured creation are connected; installment/billing/payment/reporting integration is implemented; see card rules.
 
-The [card foundation migration](../../../../crates/spendsense-postgres/migrations/20261115000000_credit_card_foundation.sql) adds credit/Credit Card without changing seed IDs/history. Generic reference reads return the third category. Card account HTTP setup and filtering are connected; installment/billing/payment flows remain outstanding, so this is not yet a complete card workflow. [Card billing storage](credit-card-billing.md) records current verification and limitations.
+The [card foundation migration](../../../../crates/spendsense-postgres/migrations/20261115000000_credit_card_foundation.sql) adds credit/Credit Card without changing seed IDs/history. Generic reference reads return the third category. Card account HTTP setup and filtering are connected; installment, statement, payment and reporting flows are implemented, with frontend/deployed checks remaining external. [Card billing storage](credit-card-billing.md) records current verification and limitations.
 
-The account balance projection applies the same signed ledger calculation to every type: expenses and outgoing transfers subtract, income and incoming transfers add. The [dashboard](../../../../crates/spendsense-postgres/src/dashboard.rs) likewise does not distinguish account types in balances. There is no credit-card-specific balance treatment in these projections. A credit-card type using a negative balance to represent debt could reuse these calculations; that convention is a proposed use, not an implemented credit-card feature.
+The account balance projection applies the same signed ledger calculation to every type: expenses and outgoing transfers subtract, income and incoming transfers add. The [dashboard](../../../../crates/spendsense-postgres/src/dashboard.rs) likewise does not distinguish account types in balances. There is no credit-card-specific balance treatment in these projections. Configured credit cards use negative balances for debt through these existing projections; obligation/forecast reporting remains separate from full-purchase spending.
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/.agents/knowledge/api/endpoints/get__v1__accounts.md
@@
 # GET /v1/accounts
 
-Credit extension verified 2026-11-15: category also accepts credit. Account results include nullable credit_card_settings with exact optional limit, calendar/timezone and version, preserving existing currencies/balance fields. See [card rules](../../domains/credit-cards/rules.md); installment/statement/payment integration remains outstanding. Sources: [HTTP](../../../../crates/spendsense-http/src/account.rs), [projection](../../../../crates/spendsense-postgres/src/account.rs).
+Credit extension verified 2026-11-15: category also accepts credit. Account results include nullable credit_card_settings with exact optional limit, calendar/timezone and version, preserving existing currencies/balance fields. See [card rules](../../domains/credit-cards/rules.md); installment/statement/payment/reporting integration is implemented; frontend/deployed verification remains external. Sources: [HTTP](../../../../crates/spendsense-http/src/account.rs), [projection](../../../../crates/spendsense-postgres/src/account.rs).
 
 Last verified: 2026-11-12
 
*** End Patch
```


### AC-09 delayed first bill persistence check

Add the exact reporting regression below so delayed financing is verified through saved purchases, two empty closed periods and the eventual first bill, rather than relying on a core-only schedule assertion. This verifies the existing accepted override behavior; it does not change code/contracts. Rerun reporting and final required checks after the addition.

```diff
*** Begin Patch
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/tests/credit_card_reporting.rs
@@
         .bind(card).fetch_one(&pool).await.unwrap();
     assert!(plan[0]["Plan"]["Actual Rows"].is_number());
 }
+
+#[sqlx::test(migrations=false)]
+async fn delayed_first_installment_keeps_full_debt_and_empty_earlier_bills(pool:PgPool) {
+    let (db,u,card,c)=fixture(pool.clone()).await;
+    let purchase=Transactions::new(db.clone()).create_with_plan(u,"delayed",TransactionCreate {fields:expense(card,c,1200,"2025-01-15T12:00:00-06:00","Delayed"),
+        installment_plan:Some(PlanInput {installment_count:3,first_billing_date:Some("2025-03-20".parse().unwrap()),expected_settings_version:1})}).await.unwrap();
+    assert_eq!(purchase.fields.amount,BigDecimal::from(1200));
+    let before=summary(db.as_ref(),u,card).await;assert_eq!(before.total_debt,BigDecimal::from(1200));assert_eq!(before.open_installment_total,BigDecimal::from(0));
+    assert_eq!(finish(db.as_ref(),u,card).await.statement_total,BigDecimal::from(0));assert_eq!(finish(db.as_ref(),u,card).await.statement_total,BigDecimal::from(0));
+    let bill=finish(db.as_ref(),u,card).await;assert_eq!(bill.statement_total,BigDecimal::from(400));assert_eq!(bill.period.due_date.to_string(),"2025-04-09");
+    let after=summary(db.as_ref(),u,card).await;assert_eq!(after.total_debt,BigDecimal::from(1200));assert_eq!(after.unbilled_installment_total,BigDecimal::from(800));
+    assert_eq!(after.next_payment.unwrap().id,bill.id);
+}
*** End of File
*** End Patch
```


### Final acceptance evidence additions — exact tests

The audit identifies three checks needing stronger evidence within existing inventoried test files. Add the exact tests below for all migrations over populated pre-feature transfers/tombstones/legacy receipts with byte-equivalent snapshots and replay; two independent purchases both saving after a safe preview while final debt exceeds the informational limit; and direct SQL card closure waiting behind a purchase rechecking committed debt. These are verification of already accepted preservation, nonblocking-limit and closure invariants, not new features. Do not mark final checks passed until these tests run.

```diff
*** Begin Patch
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/tests/credit_cards.rs
@@
     assert_eq!(failure, CardError::VersionConflict);
     assert_eq!(db.settings(user, card).await.unwrap().version, 2);
 }
+
+#[sqlx::test(migrations=false)]
+async fn all_card_migrations_preserve_populated_transfers_tombstones_and_receipts(pool:PgPool) {
+    use spendsense_app::transfer::{TransferDraft,TransferStore};
+    let all=sqlx::migrate!("./migrations");
+    let old=sqlx::migrate::Migrator {migrations:std::borrow::Cow::Owned(all.iter().filter(|m|m.version<20261115000000).cloned().collect()),..sqlx::migrate::Migrator::DEFAULT};
+    old.run(&pool).await.unwrap();let db=Arc::new(Postgres::from_pool(pool.clone()));let u=owner(db.as_ref()).await;
+    let mut tx=pool.begin().await.unwrap();let mut accounts=vec![];
+    for name in ["Legacy source","Legacy destination"] {
+        let id:i64=sqlx::query_scalar("INSERT INTO account(name,account_type_id,person_id) SELECT $2,1,id FROM person WHERE user_id=$1 AND is_self RETURNING account.id").bind(u).bind(name).fetch_one(&mut *tx).await.unwrap();
+        sqlx::query("INSERT INTO account_currency(account_id,currency_id,is_primary) VALUES($1,2,true)").bind(id).execute(&mut *tx).await.unwrap();accounts.push(id);
+    }
+    sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,adjustment_direction,amount,transaction_date,description,is_opening_balance) VALUES($1,2,'adjustment','increase',123,now(),'Opening',true)").bind(accounts[0]).execute(&mut *tx).await.unwrap();
+    let category:i64=sqlx::query_scalar("SELECT id FROM category WHERE type='expense' AND is_system LIMIT 1").fetch_one(&mut *tx).await.unwrap();
+    sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,category_id,amount,transaction_date,description) VALUES($1,2,'expense',$2,7,now(),'Live'),($1,2,'expense',$2,11,now(),'Tombstone')").bind(accounts[0]).bind(category).execute(&mut *tx).await.unwrap();
+    sqlx::query("UPDATE financial_transaction SET deleted_at=now() WHERE description='Tombstone'").execute(&mut *tx).await.unwrap();
+    sqlx::query("INSERT INTO transaction_create_receipt(user_id,key,request,transaction_id,snapshot) SELECT $1,'old-expense','{}',id,to_jsonb(ft) FROM financial_transaction ft WHERE description='Tombstone'").bind(u).execute(&mut *tx).await.unwrap();
+    tx.commit().await.unwrap();
+    let movement=|amount:i64|TransferDraft {source_account_id:accounts[0],source_currency_id:2,source_amount:amount.into(),destination_account_id:accounts[1],destination_currency_id:2,destination_amount:amount.into(),exchange_rate:1.into(),transfer_date:"2026-01-01T12:00:00Z".parse().unwrap(),description:Some("Legacy transfer".into()),notes:None};
+    let live=db.create_transfer(u,"old-live",movement(20)).await.unwrap();let deleted=db.create_transfer(u,"old-deleted",movement(3)).await.unwrap();db.delete_transfer(u,deleted.id).await.unwrap();
+    let snapshot_sql="SELECT jsonb_build_object('ledger',(SELECT jsonb_agg(to_jsonb(ft) ORDER BY id) FROM financial_transaction ft),'transfers',(SELECT jsonb_agg(to_jsonb(t) ORDER BY id) FROM transfer t),'transfer_receipts',(SELECT jsonb_agg(to_jsonb(r) ORDER BY key) FROM transfer_create_receipt r),'transaction_snapshots',(SELECT jsonb_agg(snapshot ORDER BY key) FROM transaction_create_receipt))";
+    let before:serde_json::Value=sqlx::query_scalar(snapshot_sql).fetch_one(&pool).await.unwrap();all.run(&pool).await.unwrap();all.run(&pool).await.unwrap();
+    let after:serde_json::Value=sqlx::query_scalar(snapshot_sql).fetch_one(&pool).await.unwrap();assert_eq!(before,after);
+    assert_eq!(db.create_transfer(u,"old-live",movement(20)).await.unwrap(),live);assert_eq!(db.create_transfer(u,"old-deleted",movement(3)).await.unwrap(),deleted);
+    assert_eq!(AccountStore::get(db.as_ref(),u,accounts[0]).await.unwrap().unwrap().currencies[0].balance,BigDecimal::from(96));
+    assert_eq!(AccountStore::get(db.as_ref(),u,accounts[1]).await.unwrap().unwrap().currencies[0].balance,BigDecimal::from(20));
+}
*** End of File
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/tests/statements.rs
@@
         .bind(card).fetch_one(&pool).await.unwrap();
     assert_eq!(counts, (0, 0));
 }
+
+#[sqlx::test(migrations=false)]
+async fn raw_card_closure_waiting_on_purchase_rechecks_committed_obligations(pool:PgPool) {
+    let (_db,_u,card,c)=fixture(pool.clone()).await;
+    let mut writer=pool.begin().await.unwrap();
+    let pid:i32=sqlx::query_scalar("SELECT pg_backend_pid()").fetch_one(&mut *writer).await.unwrap();
+    sqlx::query("SELECT id FROM account WHERE id=$1 FOR UPDATE").bind(card).execute(&mut *writer).await.unwrap();
+    let closing={let pool=pool.clone();tokio::spawn(async move {sqlx::query("UPDATE account SET status='closed' WHERE id=$1").bind(card).execute(&pool).await})};
+    wait_for_blocked_connection(&pool,pid).await;
+    sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,category_id,amount,transaction_date,description) VALUES($1,2,'expense',$2,25,'2025-01-15T18:00:00Z','Closing race')").bind(card).bind(c).execute(&mut *writer).await.unwrap();writer.commit().await.unwrap();
+    let result=closing.await.unwrap();assert!(result.is_err(),"raw closure ignored committed debt");
+    let status:String=sqlx::query_scalar("SELECT status FROM account WHERE id=$1").bind(card).fetch_one(&pool).await.unwrap();assert_eq!(status,"active");
+}
*** End of File
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/tests/installments.rs
@@
         tx.rollback().await.unwrap();
     }
 }
+
+#[sqlx::test(migrations=false)]
+async fn concurrent_independent_purchases_can_exceed_limit_with_committed_impacts(pool:PgPool) {
+    let (db,u,card,c)=fixture(pool.clone()).await;
+    let command=purchase(&pool,card,c,"15000").await;let svc=Transactions::new(db.clone());
+    let preview=db.installment_preview(u,spendsense_app::credit_card::InstallmentPreviewInput {account_id:card,currency_id:2,amount:15000.into(),transaction_date:command.fields.transaction_date,plan:command.installment_plan.clone().unwrap()}).await.unwrap();assert!(!preview.credit_impact.warns());
+    let (a,b)=tokio::join!(svc.create_with_plan(u,"separate-a",command.clone()),svc.create_with_plan(u,"separate-b",command));
+    let a=a.unwrap();let b=b.unwrap();assert_ne!(a.id,b.id);assert_eq!(usize::from(!a.warnings.is_empty())+usize::from(!b.warnings.is_empty()),1);
+    let summary=db.summary(u,spendsense_app::credit_card::SummaryInput {account_id:card,currency_id:None}).await.unwrap();assert_eq!(summary.total_debt,BigDecimal::from(30000));assert_eq!(summary.credit_impact.projected_over_limit_amount,Some(10000.into()));
+    assert_eq!(counts(&pool).await,(2,2,24,2));
+}
*** End of File
*** End Patch
```


### Frontend fixture verification corrections

Generated/reviewed all 20 candidate cases and removed the temporary exporter. Cleanup initially removed the following existing credit_preview handler as well; compilation caught this and the exact handler was restored unchanged. The drift test then isolated a volatile unallocated mock transfer_date, which should be a fixed historical movement instant rather than an audit timestamp. Set that mock and the corresponding fixture value to 2025-02-10T12:00:00+00:00; do not normalize actual transfer dates globally. Compare fixture cases individually for useful failure messages while preserving whole-document coverage. A disk-full rebuild failure required cargo clean -p spendsense-http (generated artifacts only); no source or application data was removed. These corrections change test generation/diagnostics only; rerun HTTP tests and Clippy before recording verification.

### Stage 6.3 frontend fixture generation and drift-test checkpoint

The exact test generator below defines 20 complete request/response cases from actual routed mocks, serialized account/transaction DTOs and error envelopes: setup, warning/schedule previews, saved plan, draft/closed/items, partial/full/allocation/excess, summary/null limit/forecast, stale/invalid and immutable errors. It normalizes only volatile audit timestamps/request IDs. The final artifact is docs/fixtures/credit-card-contracts.json generated by serde_json::to_string_pretty(frontend_contract_samples()). The permanent test compares the complete saved document with newly serialized samples and requires at least 20 cases. Examples explicitly identify independent mocks and reference-ID discovery; database tests remain the persistence evidence.

Generation procedure within the inventoried HTTP test area: temporarily create an empty JSON candidate solely to compile include_str, run only the temporary exporter into /private/tmp/spendsense-stage6/credit-card-contracts.json, inspect the generated scenarios/statuses, replace the candidate with that exact output, then remove the temporary exporter and narrow frontend_contract_samples back to private. The empty candidate cannot pass the permanent drift test and must not remain in the final worktree. No new production configuration or dependency is added.

```diff
*** Begin Patch
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/credit_card.rs
@@
         }
         (status, v)
     }
+    fn normalize_fixture(v:&mut serde_json::Value) {
+        match v {
+            serde_json::Value::Object(m)=>for (key,value) in m {
+                if key=="request_id" { *value=serde_json::json!("fixture-request-id"); }
+                else if ["calculated_at","created_at","updated_at","closed_at"].contains(&key.as_str())&&!value.is_null() {
+                    *value=serde_json::json!("2026-11-15T12:00:00+00:00");
+                } else {normalize_fixture(value);}
+            },
+            serde_json::Value::Array(a)=>for value in a {normalize_fixture(value);},
+            _=>{}
+        }
+    }
+    pub(super) async fn frontend_contract_samples()->serde_json::Value {
+        let mut cases=vec![];
+        for (name,method,path,body,key) in [
+            ("card_settings","GET","/v1/accounts/7/credit-card-settings","",None),
+            ("over_limit_regular_preview","POST","/v1/accounts/7/credit-impact-preview",r#"{"currency_id":2,"amount":"1000"}"#,None),
+            ("twelve_installment_preview","POST","/v1/accounts/7/installment-preview",r#"{"currency_id":2,"amount":"12000","transaction_date":"2026-11-15T12:00:00-06:00","installment_count":12,"expected_settings_version":1}"#,None),
+            ("saved_plan","GET","/v1/installment-plans/51","",None),
+            ("draft_statement","GET","/v1/statements/81","",None),
+            ("closed_statement","GET","/v1/statements/82","",None),
+            ("installment_bill_item","GET","/v1/statements/82/items?limit=1","",None),
+            ("partial_payment","POST","/v1/statements/82/payments",r#"{"source_account_id":8,"amount":"2000","transfer_date":"2025-02-10T12:00:00-06:00"}"#,Some("partial-payment")),
+            ("full_payment","POST","/v1/statements/82/payments",r#"{"source_account_id":8,"amount":"3800","transfer_date":"2025-02-10T12:00:00-06:00"}"#,Some("full-payment")),
+            ("existing_payment_allocation","POST","/v1/statements/82/payment-allocations",r#"{"transfer_id":91,"amount":"2000"}"#,Some("allocate-payment")),
+            ("unallocated_excess","GET","/v1/accounts/7/unallocated-card-payments","",None),
+            ("card_summary","GET","/v1/accounts/7/credit-card-summary","",None),
+            ("due_month_forecast","GET","/v1/accounts/7/installment-forecast?from_month=2025-03&months=3","",None),
+            ("stale_statement_version","POST","/v1/statements/81/close",r#"{"expected_version":2}"#,None),
+            ("invalid_forecast_window","GET","/v1/accounts/7/installment-forecast?months=25","",None),
+        ] {
+            let (status,response)=if key.is_some() {payment_request(app(),path,body,key).await}else{request(app(),method,path,body).await};
+            cases.push(serde_json::json!({"name":name,"verification":"routed_mock","method":method,"path":path,"request":if body.is_empty(){serde_json::Value::Null}else{serde_json::from_str::<serde_json::Value>(body).unwrap()},"idempotency_key":key,"status":status.as_u16(),"response":response}));
+        }
+        let app=app();request(app.clone(),"PATCH","/v1/accounts/7/credit-card-settings",r#"{"expected_version":1,"credit_limit":null}"#).await;
+        let (status,response)=request(app,"GET","/v1/accounts/7/credit-card-summary","").await;
+        cases.push(serde_json::json!({"name":"no_limit_summary","verification":"routed_mock","method":"GET","path":"/v1/accounts/7/credit-card-summary","precondition":"credit_limit has been cleared","status":status.as_u16(),"response":response}));
+        use spendsense_app::{account::{Account,AccountCurrency,AccountStatus},transaction::{Transaction,TransactionDraft,TransactionType}};
+        let account=Account {id:7,person_id:1,name:"Travel".into(),alias:None,account_type_id:10,account_type_name:"Credit Card".into(),category:"credit".into(),status:AccountStatus::Active,credit_card_settings:Some(initial()),
+            currencies:vec![AccountCurrency {currency_id:2,code:"MXN".into(),name:"Mexican Peso".into(),decimal_places:2,status:"active".into(),is_primary:true,balance:0.into()}]};
+        cases.push(serde_json::json!({"name":"zero_debt_card_create","verification":"serialized_dto","method":"POST","path":"/v1/accounts","idempotency_key":"new-card",
+            "request":{"name":"Travel","account_type_id":10,"currencies":[{"currency_id":2,"is_primary":true}],"credit_card_settings":{"credit_limit":"20000","closing_day":20,"due_days_after_close":20,"billing_timezone":"America/Mexico_City"}},"status":201,
+            "response":serde_json::to_value(DataEnvelope {data:crate::account::AccountResponse::from(account)}).unwrap()}));
+        let transaction=Transaction {id:101,transfer_id:None,installment_plan:Some(PlanSummary {id:51,installment_count:12,first_billing_date:"2026-11-20".parse().unwrap()}),credit_impact:Some(credit_impact(Some(&20000.into()),&0.into(),&(-12000).into())),warnings:vec![],
+            fields:TransactionDraft {account_id:7,currency_id:2,kind:TransactionType::Expense,category_id:Some(1),adjustment_direction:None,amount:12000.into(),transaction_date:"2026-11-15T18:00:00Z".parse().unwrap(),description:"Product".into(),notes:None},is_opening_balance:false,created_at:chrono::Utc::now(),updated_at:chrono::Utc::now()};
+        cases.push(serde_json::json!({"name":"full_price_financed_purchase","verification":"serialized_dto","method":"POST","path":"/v1/transactions","idempotency_key":"purchase",
+            "request":{"account_id":7,"currency_id":2,"type":"expense","category_id":1,"amount":"12000","transaction_date":"2026-11-15T12:00:00-06:00","description":"Product","installment_plan":{"installment_count":12,"expected_settings_version":1}},"status":201,
+            "response":serde_json::to_value(DataEnvelope {data:crate::transaction::TransactionResponse::from(transaction)}).unwrap()}));
+        use axum::response::IntoResponse;
+        for (name,e) in [("planned_financial_edit_conflict",CardError::ImmutablePurchase),("billed_financial_edit_conflict",CardError::BilledPurchaseImmutable)] {
+            let response=map_error(e,RequestId("fixture-request-id".into())).into_response();let status=response.status();
+            let value:serde_json::Value=serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes()).unwrap();
+            cases.push(serde_json::json!({"name":name,"verification":"serialized_error","method":"PATCH","path":"/v1/transactions/101","request":{"amount":"13000"},"status":status.as_u16(),"response":value}));
+        }
+        let mut result=serde_json::json!({"schema_status":"verified_against_serialized_responses","notes":"Independent mock scenarios, not one connected account timeline. Discover actual currency/account/category IDs from reference endpoints. Timestamp/request IDs are normalized. Persistence/concurrency behavior is verified separately by PostgreSQL integration tests.","cases":cases});
+        normalize_fixture(&mut result);result
+    }
+    #[tokio::test]
+    async fn frontend_contract_fixtures_match_serialized_responses() {
+        let saved:serde_json::Value=serde_json::from_str(include_str!("../../../docs/fixtures/credit-card-contracts.json")).unwrap();
+        assert_eq!(saved,frontend_contract_samples().await);
+        assert!(saved["cases"].as_array().unwrap().len()>=20);
+    }
+
     #[tokio::test]
     async fn summary_and_forecast_routes_keep_obligations_estimates_and_null_limits_distinct() {
         let app = app();
@@
         data: result.into(),
     }))
 }
+
+#[cfg(test)]
+mod fixture_export {
+    #[tokio::test]
+    async fn export_credit_card_fixture_candidates() {
+        let value=super::tests::frontend_contract_samples().await;
+        std::fs::write("/private/tmp/spendsense-stage6/credit-card-contracts.json",serde_json::to_string_pretty(&value).unwrap()+"\n").unwrap();
+    }
+}
*** Add File: /Users/essau/Documents/Dev/SpendSenseApi/docs/fixtures/credit-card-contracts.json
+{}
*** End Patch
```


### Stage 6.2 routed reporting test checkpoint

The exact mocks/routed checks below exercise authoritative debt versus actual bills versus open estimates, nullable limits/availability/over-limit state, action blocked reasons, due-month/period serialization, bounded window continuation, strict query validation and registered security/errors. Five reporting database tests and eight installment regressions pass before these HTTP additions. Small compiler-required test deviations: import AccountStore for lifecycle change dispatch and use explicit BigDecimal values in vector comparison to avoid ambiguous Into inference. No business behavior changed by those compiler fixes.

```diff
*** Begin Patch
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/credit_card.rs
@@
     }
     #[async_trait::async_trait]
     impl CardStore for Store {
+        async fn summary(&self,owner:i64,input:SummaryInput)->Result<CardSummary,CardError> {
+            let settings=self.settings(owner,input.account_id).await?;
+            if input.currency_id.is_some_and(|c|c!=2) {return Err(CardError::NotFound);}
+            let mut next=self.statement(owner,82).await?;next.statement_total=300.into();next.remaining_payment=Some(300.into());
+            next.period=BillingPeriod::containing("2025-01-15".parse().unwrap(),20,20)?;
+            let mut open=self.statement(owner,81).await?;open.statement_total=1300.into();open.period=BillingPeriod::containing("2025-03-15".parse().unwrap(),20,20)?;
+            Ok(CardSummary {account_id:input.account_id,currency_id:2,currency_code:"MXN".into(),signed_balance:(-16300).into(),total_debt:16300.into(),card_credit:0.into(),
+                credit_impact:credit_impact(settings.credit_limit.as_ref(),&(-16300).into(),&(-16300).into()),unpaid_statement_count:2,unpaid_statement_total:4100.into(),
+                overdue_statement_count:2,overdue_statement_total:4100.into(),next_payment:Some(next),open_statement:Some(open),open_regular_total:0.into(),open_installment_total:1300.into(),
+                unbilled_installment_total:12200.into(),unallocated_payment_total:0.into(),unallocated_payment_count:0,closing_pending:true,
+                capabilities:CardCapabilities {record_purchase:ActionCapability::from_reason(None),record_payment:ActionCapability::from_reason(None),allocate_payment:ActionCapability::from_reason(None),
+                    edit_credit_limit:ActionCapability::from_reason(None),edit_billing_calendar:ActionCapability::from_reason(Some("billing_calendar_immutable")),close_card:ActionCapability::from_reason(Some("card_obligations"))},calculated_at:chrono::Utc::now()})
+        }
+        async fn forecast(&self,owner:i64,input:ForecastInput)->Result<InstallmentForecast,CardError> {
+            self.settings(owner,input.account_id).await?;input.validate()?;
+            if input.currency_id.is_some_and(|c|c!=2) {return Err(CardError::NotFound);}
+            let from=input.from_month.unwrap_or("2026-11-01".parse().unwrap());
+            let mut items=vec![];
+            for n in 0..input.months {
+                let month=from.checked_add_months(chrono::Months::new(u32::from(n))).ok_or(CardError::InvalidInput)?;
+                let scheduled=month>="2025-04-01".parse().unwrap()&&month<="2025-06-01".parse().unwrap();
+                let bills=if scheduled {let prior=month.checked_sub_months(chrono::Months::new(1)).unwrap();vec![ForecastBill {statement_id:if n==1 {Some(81)}else{None},
+                    period:BillingPeriod::containing(prior,20,20)?,scheduled_principal:1300.into(),installment_count:2}]}else{vec![]};
+                items.push(ForecastMonth {month,scheduled_principal:if scheduled {1300.into()}else{0.into()},installment_count:if scheduled {2}else{0},bills});
+            }
+            let end=from.checked_add_months(chrono::Months::new(u32::from(input.months))).ok_or(CardError::InvalidInput)?;
+            Ok(InstallmentForecast {account_id:input.account_id,currency_id:2,currency_code:"MXN".into(),from_month:from,months:input.months,items,has_more:end<="2025-06-01".parse().unwrap(),calculated_at:chrono::Utc::now()})
+        }
+
         async fn pay_statement(
             &self,
             owner: i64,
@@
         }
         (status, v)
     }
+    #[tokio::test]
+    async fn summary_and_forecast_routes_keep_obligations_estimates_and_null_limits_distinct() {
+        let app=app();
+        let (status,v)=request(app.clone(),"GET","/v1/accounts/7/credit-card-summary","").await;
+        assert_eq!(status,StatusCode::OK);assert_eq!(v["data"]["total_debt"],"16300");assert_eq!(v["data"]["signed_balance"],"-16300");
+        assert_eq!(v["data"]["next_payment"]["remaining_payment"],"300");assert_eq!(v["data"]["open_statement"]["statement_total"],"1300");
+        assert!(v["data"]["open_statement"]["remaining_payment"].is_null());assert_eq!(v["data"]["unpaid_statement_total"],"4100");
+        assert_eq!(v["data"]["available_credit"],"3700");assert_eq!(v["data"]["is_over_limit"],false);
+        assert_eq!(v["data"]["capabilities"]["edit_billing_calendar"]["blocked_reason"],"billing_calendar_immutable");
+        assert_eq!(v["data"]["open_statement"]["capabilities"]["record_payment"]["allowed"],false);
+        let (status,v)=request(app.clone(),"GET","/v1/accounts/7/installment-forecast?from_month=2025-03&months=3","").await;
+        assert_eq!(status,StatusCode::OK);assert_eq!(v["data"]["items"].as_array().unwrap().len(),3);
+        assert_eq!(v["data"]["items"][0]["scheduled_principal"],"0");assert_eq!(v["data"]["items"][1]["scheduled_principal"],"1300");
+        assert_eq!(v["data"]["items"][1]["month"],"2025-04");assert_eq!(v["data"]["items"][1]["bills"][0]["due_date"],"2025-04-09");assert_eq!(v["data"]["has_more"],true);
+        request(app.clone(),"PATCH","/v1/accounts/7/credit-card-settings",r#"{"expected_version":1,"credit_limit":null}"#).await;
+        let (_,v)=request(app.clone(),"GET","/v1/accounts/7/credit-card-summary","").await;
+        for field in ["credit_limit","available_credit","over_limit_amount","is_over_limit"] {assert!(v["data"][field].is_null(),"{field}");}
+        for query in ["from_month=2025-2","from_month=2025-02-01","from_month=2025-13","from_month=0000-01","from_month=9998-01","months=0","months=25","months=-1","currency_id=0","offset=1"] {
+            assert_eq!(request(app.clone(),"GET",&format!("/v1/accounts/7/installment-forecast?{query}"),"").await.0,StatusCode::BAD_REQUEST,"{query}");
+        }
+        for path in ["/v1/accounts/7/credit-card-summary?currency_id=0","/v1/accounts/7/credit-card-summary?limit=1"] {assert_eq!(request(app.clone(),"GET",path,"").await.0,StatusCode::BAD_REQUEST);}
+        for path in ["/v1/accounts/99/credit-card-summary","/v1/accounts/99/installment-forecast","/v1/accounts/7/credit-card-summary?currency_id=1"] {assert_eq!(request(app.clone(),"GET",path,"").await.0,StatusCode::NOT_FOUND);}
+        let (_,spec)=request(app.clone(),"GET","/openapi.json","").await;
+        for path in ["/v1/accounts/{accountId}/credit-card-summary","/v1/accounts/{accountId}/installment-forecast"] {
+            let op=&spec["paths"][path]["get"];assert_eq!(op["security"],serde_json::json!([{"bearer_auth":[]}]));
+            for status in ["200","400","401","403","404","500"] {assert!(op["responses"][status].is_object());}
+        }
+    }
+
     #[tokio::test]
     async fn payment_routes_validate_keys_and_preserve_exact_operation_results() {
         let app = app();
*** End Patch
```


### Stage 6.3 reporting integration-test checkpoint — ready for implementation

Create the inventoried reporting test file below. It reconciles regular/old/new installment bills, multiple payments and overdue aggregates without join inflation; distinguishes empty/no-limit/card-credit/lifecycle states; verifies due-month grouping with two periods in one month, forecast exclusion of billed portions and prepayment non-netting; checks monthly collision rejection through preview/raw SQL; and verifies 20 plans/480 portions independent of paginated plan lists. EXPLAIN ANALYZE is exercised on representative unbilled-principal aggregation without inventing an unsupported latency target. Fixed historical origins remain isolated test fixtures.

```rust
use bigdecimal::BigDecimal;
use chrono::{DateTime, Utc};
use spendsense_app::{
    account::{AccountChange, AccountStatus, Accounts, CurrencySetup},
    credit_card::*,
    identity::{CompleteFields, Identity, IdentityStore},
    transaction::*,
    transfer::{TransferDraft, TransferStore},
};
use spendsense_postgres::Postgres;
use sqlx::PgPool;
use std::sync::Arc;
fn time(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s).unwrap().to_utc()
}
async fn fixture(pool: PgPool) -> (Arc<Postgres>, i64, i64, i64) {
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    let identity = Identity {
        issuer: "https://statements.test/".into(),
        subject: "owner".into(),
    };
    let u = db
        .provision(&identity, "owner@statements.test")
        .await
        .unwrap();
    db.complete(
        &identity,
        &CompleteFields {
            username: "owner".into(),
            first_name: "Card".into(),
            last_name: "Owner".into(),
        },
    )
    .await
    .unwrap();
    let mut tx = pool.begin().await.unwrap();
    let card:i64=sqlx::query_scalar("INSERT INTO account(name,account_type_id,person_id) SELECT 'Historical test card',t.id,p.id FROM account_type t CROSS JOIN person p WHERE t.category='credit' AND p.user_id=$1 AND p.is_self RETURNING account.id")
        .bind(u.id).fetch_one(&mut *tx).await.unwrap();
    sqlx::query(
        "INSERT INTO account_currency(account_id,currency_id,is_primary) VALUES($1,2,true)",
    )
    .bind(card)
    .execute(&mut *tx)
    .await
    .unwrap();
    // Historical origin is fixture-only; production HTTP always starts at actual creation.
    sqlx::query("INSERT INTO credit_card_settings(account_id,credit_limit,closing_day,due_days_after_close,billing_timezone,created_at) VALUES($1,20000,20,20,'America/Mexico_City','2025-01-10T18:00:00Z')")
        .bind(card).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    let category: i64 = sqlx::query_scalar(
        "SELECT id FROM category WHERE type='expense' AND is_system ORDER BY id LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    (db, u.id, card, category)
}
fn filter(card: i64, status: Option<StatementStatus>) -> StatementFilter {
    StatementFilter {
        account_id: card,
        currency_id: Some(2),
        status,
        limit: 100,
        offset: 0,
    }
}
async fn draft(db: &Postgres, user: i64, card: i64) -> Statement {
    db.statements(user, filter(card, Some(StatementStatus::Draft)))
        .await
        .unwrap()
        .items
        .into_iter()
        .next()
        .unwrap()
}
fn expense(card: i64, category: i64, amount: i64, date: &str, label: &str) -> TransactionDraft {
    TransactionDraft {
        account_id: card,
        currency_id: 2,
        kind: TransactionType::Expense,
        category_id: Some(category),
        adjustment_direction: None,
        amount: amount.into(),
        transaction_date: time(date),
        description: label.into(),
        notes: None,
    }
}
async fn buy(
    db: &Arc<Postgres>,
    user: i64,
    key: &str,
    v: TransactionDraft,
    count: Option<u16>,
) -> spendsense_app::transaction::Transaction {
    Transactions::new(db.clone())
        .create_with_plan(
            user,
            key,
            TransactionCreate {
                fields: v,
                installment_plan: count.map(|installment_count| PlanInput {
                    installment_count,
                    first_billing_date: None,
                    expected_settings_version: 1,
                }),
            },
        )
        .await
        .unwrap()
}
async fn finish(db: &Postgres, user: i64, card: i64) -> Statement {
    let s = draft(db, user, card).await;
    db.close_statement(user, s.id, s.version).await.unwrap()
}
async fn bank(db: &Arc<Postgres>, u: i64) -> i64 {
    Accounts::new(db.clone())
        .create(u, "Bank", None, 1, &[CurrencySetup::zero(2, true)])
        .await
        .unwrap()
        .id
}
fn pay(sid: i64, source: i64, amount: i64) -> PayStatement {
    PayStatement {
        statement_id: sid,
        source_account_id: source,
        amount: amount.into(),
        transfer_date: time("2025-02-10T12:00:00Z"),
        description: Some("Card payment".into()),
        notes: None,
    }
}
async fn incoming(
    db: &Arc<Postgres>,
    u: i64,
    source: i64,
    card: i64,
    amount: i64,
    key: &str,
) -> i64 {
    db.create_transfer(
        u,
        key,
        TransferDraft {
            source_account_id: source,
            source_currency_id: 2,
            source_amount: amount.into(),
            destination_account_id: card,
            destination_currency_id: 2,
            destination_amount: amount.into(),
            exchange_rate: 1.into(),
            transfer_date: time("2025-02-10T12:00:00Z"),
            description: None,
            notes: None,
        },
    )
    .await
    .unwrap()
    .id
}
async fn summary(db:&Postgres,u:i64,card:i64)->CardSummary {db.summary(u,SummaryInput {account_id:card,currency_id:Some(2)}).await.unwrap()}
fn window(card:i64,month:&str,months:u8)->ForecastInput {ForecastInput {account_id:card,currency_id:Some(2),from_month:Some(format!("{month}-01").parse().unwrap()),months}}
async fn calendar_card(pool:&PgPool,u:i64,closing:i16,due:i16)->i64 {
    let mut tx=pool.begin().await.unwrap();
    let id:i64=sqlx::query_scalar("INSERT INTO account(name,account_type_id,person_id) SELECT 'Calendar card',t.id,p.id FROM account_type t CROSS JOIN person p WHERE t.category='credit' AND p.user_id=$1 AND p.is_self RETURNING account.id").bind(u).fetch_one(&mut *tx).await.unwrap();
    sqlx::query("INSERT INTO account_currency(account_id,currency_id,is_primary) VALUES($1,2,true)").bind(id).execute(&mut *tx).await.unwrap();
    sqlx::query("INSERT INTO credit_card_settings(account_id,closing_day,due_days_after_close,billing_timezone,created_at) VALUES($1,$2,$3,'America/Mexico_City','2025-01-10T18:00:00Z')")
        .bind(id).bind(closing).bind(due).execute(&mut *tx).await.unwrap();tx.commit().await.unwrap();id
}
#[sqlx::test(migrations=false)]
async fn summary_reconciles_mixed_bills_multiple_payments_and_future_principal(pool:PgPool) {
    let (db,u,card,c)=fixture(pool.clone()).await;let source=bank(&db,u).await;
    buy(&db,u,"old",expense(card,c,1800,"2024-12-26T12:00:00-06:00","Old plan"),Some(6)).await;
    let january=finish(db.as_ref(),u,card).await;
    buy(&db,u,"new",expense(card,c,12000,"2025-02-15T12:00:00-06:00","New plan"),Some(12)).await;
    buy(&db,u,"regular",expense(card,c,2500,"2025-02-16T12:00:00-06:00","Groceries and dinner"),None).await;
    let february=finish(db.as_ref(),u,card).await;
    let before=summary(db.as_ref(),u,card).await;
    assert_eq!(before.total_debt,BigDecimal::from(16300));assert_eq!(before.signed_balance,BigDecimal::from(-16300));
    assert_eq!(before.unpaid_statement_count,2);assert_eq!(before.unpaid_statement_total,BigDecimal::from(4100));
    assert_eq!(before.overdue_statement_count,2);assert_eq!(before.overdue_statement_total,BigDecimal::from(4100));
    assert_eq!(before.next_payment.unwrap().id,january.id);assert_eq!(before.open_installment_total,BigDecimal::from(1300));
    assert_eq!(before.open_regular_total,BigDecimal::from(0));assert_eq!(before.unbilled_installment_total,BigDecimal::from(12200));
    assert_eq!(before.unpaid_statement_total+before.unbilled_installment_total,before.total_debt);
    db.pay_statement(u,"january-part",pay(january.id,source,200)).await.unwrap();
    db.pay_statement(u,"february-part-1",pay(february.id,source,1000)).await.unwrap();
    db.pay_statement(u,"february-part-2",pay(february.id,source,500)).await.unwrap();
    let after=summary(db.as_ref(),u,card).await;
    assert_eq!(after.total_debt,BigDecimal::from(14600));assert_eq!(after.unpaid_statement_total,BigDecimal::from(2400));
    assert_eq!(after.next_payment.unwrap().remaining_payment,Some(100.into()));
    assert_eq!(after.overdue_statement_total,BigDecimal::from(2400));assert_eq!(after.credit_impact.available_credit,Some(5400.into()));
    let forecast=db.forecast(u,window(card,"2025-03",3)).await.unwrap();
    assert_eq!(forecast.items.iter().map(|m|m.scheduled_principal.clone()).collect::<Vec<_>>(),vec![0.into(),1300.into(),1300.into()]);
    assert_eq!(forecast.items[1].bills[0].period.due_date.to_string(),"2025-04-09");assert!(forecast.has_more);
    assert_eq!(forecast.items[1].bills[0].statement_id,after.open_statement.map(|s|s.id));
    let expenses:i64=sqlx::query_scalar("SELECT count(*) FROM financial_transaction WHERE account_id=$1 AND type='expense'").bind(card).fetch_one(&pool).await.unwrap();assert_eq!(expenses,3);
}
#[sqlx::test(migrations=false)]
async fn empty_no_limit_credit_and_lifecycle_states_are_distinct(pool:PgPool) {
    let (db,u,card,_)=fixture(pool.clone()).await;let source=bank(&db,u).await;
    let empty=summary(db.as_ref(),u,card).await;assert!(empty.next_payment.is_none());assert!(empty.open_statement.is_some());
    assert_eq!(empty.unpaid_statement_total,BigDecimal::from(0));assert!(empty.closing_pending);assert!(empty.capabilities.record_purchase.allowed);
    assert!(!empty.capabilities.edit_billing_calendar.allowed);assert_eq!(empty.capabilities.edit_billing_calendar.blocked_reason.as_deref(),Some("billing_calendar_immutable"));
    let f=db.forecast(u,window(card,"2025-01",24)).await.unwrap();assert_eq!(f.items.len(),24);assert!(!f.has_more);assert!(f.items.iter().all(|m|m.bills.is_empty()&&m.scheduled_principal==0));
    finish(db.as_ref(),u,card).await;assert!(summary(db.as_ref(),u,card).await.next_payment.is_none());
    db.update_settings(u,card,SettingsChange {expected_version:1,credit_limit:NullablePatch::Set(None)}).await.unwrap();
    incoming(&db,u,source,card,1000,"prepay").await;
    let credit=summary(db.as_ref(),u,card).await;assert_eq!(credit.total_debt,BigDecimal::from(0));assert_eq!(credit.card_credit,BigDecimal::from(1000));
    assert!(credit.credit_impact.credit_limit.is_none());assert!(credit.credit_impact.available_credit.is_none());
    assert_eq!(credit.unallocated_payment_total,BigDecimal::from(1000));assert_eq!(credit.unallocated_payment_count,1);assert!(!credit.capabilities.close_card.allowed);
    db.change(u,card,AccountChange::SetStatus(AccountStatus::Inactive)).await.unwrap();
    let inactive=summary(db.as_ref(),u,card).await;assert_eq!(inactive.capabilities.record_payment.blocked_reason.as_deref(),Some("card_inactive"));
    let open=inactive.open_statement.unwrap();assert!(open.capabilities.close.allowed);assert!(!open.capabilities.record_payment.allowed);
    assert_eq!(db.summary(u+1000,SummaryInput {account_id:card,currency_id:None}).await.unwrap_err(),CardError::NotFound);
    assert_eq!(db.summary(u,SummaryInput {account_id:card,currency_id:Some(1)}).await.unwrap_err(),CardError::NotFound);
    assert_eq!(db.forecast(u+1000,window(card,"2025-01",1)).await.unwrap_err(),CardError::NotFound);
    assert_eq!(db.summary(u,SummaryInput {account_id:source,currency_id:None}).await.unwrap_err(),CardError::NotFound);
    assert!(summary(db.as_ref(),u,card).await.calculated_at<=Utc::now()+chrono::Duration::seconds(1));
}
#[sqlx::test(migrations=false)]
async fn due_month_forecast_keeps_two_periods_in_one_month_and_excludes_closed_portions(pool:PgPool) {
    let (db,u,_,c)=fixture(pool.clone()).await;let card=calendar_card(&pool,u,31,30).await;
    buy(&db,u,"plan",expense(card,c,300,"2025-01-15T12:00:00-06:00","Three months"),Some(3)).await;
    let forecast=db.forecast(u,window(card,"2025-03",2)).await.unwrap();
    assert_eq!(forecast.items[0].scheduled_principal,BigDecimal::from(200));assert_eq!(forecast.items[0].bills.len(),2);
    assert_eq!(forecast.items[0].bills[0].period.due_date.to_string(),"2025-03-02");assert_eq!(forecast.items[0].bills[1].period.due_date.to_string(),"2025-03-30");
    assert_eq!(forecast.items[1].scheduled_principal,BigDecimal::from(100));assert!(!forecast.has_more);
    let first=finish(db.as_ref(),u,card).await;assert_eq!(first.statement_total,BigDecimal::from(100));
    let forecast=db.forecast(u,window(card,"2025-03",1)).await.unwrap();assert_eq!(forecast.items[0].bills.len(),1);assert_eq!(forecast.items[0].scheduled_principal,BigDecimal::from(100));assert!(forecast.has_more);
    // These remain unallocated commitments even when prepayments eliminate ledger debt.
    let source=bank(&db,u).await;incoming(&db,u,source,card,300,"full-prepay").await;
    assert_eq!(summary(db.as_ref(),u,card).await.total_debt,BigDecimal::from(0));
    assert_eq!(db.forecast(u,window(card,"2025-03",2)).await.unwrap().items[0].scheduled_principal,BigDecimal::from(100));
}
#[sqlx::test(migrations=false)]
async fn monthly_period_collision_is_rejected_by_preview_and_direct_sql(pool:PgPool) {
    let (db,u,_,c)=fixture(pool.clone()).await;let card=calendar_card(&pool,u,29,20).await;
    let date=time("2025-01-15T12:00:00-06:00");
    let plan=PlanInput {installment_count:2,first_billing_date:Some("2025-01-30".parse().unwrap()),expected_settings_version:1};
    assert_eq!(db.installment_preview(u,InstallmentPreviewInput {account_id:card,currency_id:2,amount:100.into(),transaction_date:date,plan}).await,Err(CardError::InvalidInput));
    let p=buy(&db,u,"regular",expense(card,c,100,"2025-01-15T12:00:00-06:00","Regular"),None).await;
    let mut tx=pool.begin().await.unwrap();
    let id:i64=sqlx::query_scalar("INSERT INTO installment_plan(purchase_transaction_id,installment_count,first_billing_date) VALUES($1,2,'2025-01-30') RETURNING id").bind(p.id).fetch_one(&mut *tx).await.unwrap();
    sqlx::query("INSERT INTO installment(installment_plan_id,installment_number,principal_amount,scheduled_billing_date) VALUES($1,1,50,'2025-01-30'),($1,2,50,'2025-02-28')").bind(id).execute(&mut *tx).await.unwrap();
    let error=tx.commit().await.unwrap_err();assert_eq!(error.as_database_error().and_then(|e|e.constraint()),Some("card_installment_integrity"));
    for months in [0,25] {assert_eq!(db.forecast(u,window(card,"2025-01",months)).await.unwrap_err(),CardError::InvalidInput);}
    let mut bad=window(card,"2025-01",1);bad.from_month=Some("2025-01-02".parse().unwrap());assert_eq!(db.forecast(u,bad).await.unwrap_err(),CardError::InvalidInput);
    assert_eq!(summary(db.as_ref(),u,card).await.open_regular_total,BigDecimal::from(100));
}
#[sqlx::test(migrations=false)]
async fn reporting_aggregates_multiple_plans_without_page_or_join_inflation(pool:PgPool) {
    let (db,u,card,c)=fixture(pool.clone()).await;
    for n in 0..20 {buy(&db,u,&format!("plan-{n}"),expense(card,c,2400,"2025-01-15T12:00:00-06:00","Twenty four months"),Some(24)).await;}
    let summary=summary(db.as_ref(),u,card).await;assert_eq!(summary.total_debt,BigDecimal::from(48000));
    assert_eq!(summary.open_installment_total,BigDecimal::from(2000));assert_eq!(summary.unbilled_installment_total,BigDecimal::from(48000));
    assert!(summary.credit_impact.warns());
    let page=db.list_plans(u,PlanFilter {account_id:card,currency_id:None,status:None,limit:1,offset:0}).await.unwrap();assert!(page.has_more);
    let f=db.forecast(u,window(card,"2025-02",24)).await.unwrap();assert_eq!(f.items.len(),24);
    assert!(f.items.iter().all(|m|m.scheduled_principal==2000&&m.installment_count==20));
    assert_eq!(f.items.iter().fold(BigDecimal::from(0),|a,m|a+&m.scheduled_principal),BigDecimal::from(48000));assert!(!f.has_more);
    let plan:serde_json::Value=sqlx::query_scalar("EXPLAIN (ANALYZE,FORMAT JSON) SELECT sum(i.principal_amount) FROM installment i JOIN installment_plan ip ON ip.id=i.installment_plan_id JOIN financial_transaction ft ON ft.id=ip.purchase_transaction_id WHERE ft.account_id=$1 AND NOT EXISTS(SELECT 1 FROM credit_card_statement_item bi WHERE bi.installment_id=i.id)")
        .bind(card).fetch_one(&pool).await.unwrap();assert!(plan[0]["Plan"]["Actual Rows"].is_number());
}
```


### Stage 6.2 reporting HTTP checkpoint — ready for implementation

The exact HTTP additions below expose the inventoried summary/forecast routes and decimal-string/date-only/capability response DTOs. Summary includes explicit nullable limit/availability/excess/is_over_limit fields; forecast strictly parses YYYY-MM and 1–24 months, with a bounded complete window and has_more computed from later unbilled commitments. Statement responses gain action capabilities without removing can_close. Default forecast horizon is 12 months in the card timezone. Generated coverage becomes 31 paths and 41 operations. Query validation, owner/non-card/mismatched-currency 404 behavior and normal authentication/error schemas are registered. No frontend implementation or automatic close is introduced. Routed mocks/fixtures and PostgreSQL reporting tests remain required.

```diff
*** Begin Patch
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-app/src/credit_card.rs
@@
 #[derive(Clone,Debug)]
 pub struct InstallmentForecast {
     pub account_id:i64,pub currency_id:i64,pub currency_code:String,pub from_month:NaiveDate,pub months:u8,
-    pub items:Vec<ForecastMonth>,pub calculated_at:chrono::DateTime<chrono::Utc>,
+    pub items:Vec<ForecastMonth>,pub has_more:bool,pub calculated_at:chrono::DateTime<chrono::Utc>,
 }
 
 #[cfg(test)]
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/src/credit_card.rs
@@
             LEFT JOIN credit_card_statement s ON s.account_id=$1 AND s.currency_id=$2 AND s.period_start=parts.period_start
             WHERE parts.due_date>=$3 AND parts.due_date<$4 GROUP BY s.id,parts.period_start,parts.closing_date,parts.due_date ORDER BY parts.due_date,parts.period_start")
             .bind(input.account_id).bind(context.currency_id).bind(from).bind(end).fetch_all(&mut *tx).await.map_err(storage)?;
+        let has_more:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM installment i JOIN installment_plan ip ON ip.id=i.installment_plan_id JOIN financial_transaction ft ON ft.id=ip.purchase_transaction_id JOIN credit_card_settings cc ON cc.account_id=ft.account_id WHERE ft.account_id=$1 AND ft.currency_id=$2 AND card_period_close(i.scheduled_billing_date,cc.closing_day)+cc.due_days_after_close>=$3 AND NOT EXISTS(SELECT 1 FROM credit_card_statement_item bi WHERE bi.installment_id=i.id))")
+            .bind(input.account_id).bind(context.currency_id).bind(end).fetch_one(&mut *tx).await.map_err(storage)?;
         let mut items=Vec::with_capacity(input.months as usize);
         for n in 0..input.months {items.push(ForecastMonth {month:from.checked_add_months(chrono::Months::new(u32::from(n))).ok_or(CardError::InvalidInput)?,scheduled_principal:0.into(),installment_count:0,bills:vec![]});}
         for (statement_id,period_start,closing_date,due_date,scheduled_principal,installment_count) in rows {
@@
             bucket.bills.push(ForecastBill {statement_id,period:BillingPeriod {period_start,period_end_exclusive:closing_date.checked_add_days(chrono::Days::new(1)).ok_or(CardError::Storage)?,closing_date,due_date},scheduled_principal,installment_count});
         }
         tx.commit().await.map_err(storage)?;
-        Ok(InstallmentForecast {account_id:input.account_id,currency_id:context.currency_id,currency_code:context.currency_code,from_month:from,months:input.months,items,calculated_at:context.calculated_at})
+        Ok(InstallmentForecast {account_id:input.account_id,currency_id:context.currency_id,currency_code:context.currency_code,from_month:from,months:input.months,items,has_more,calculated_at:context.calculated_at})
     }
 
     async fn pay_statement(
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/credit_card.rs
@@
 
 pub(crate) fn routes() -> Router<Arc<AppState>> {
     Router::new()
+        .route("/v1/accounts/{accountId}/credit-card-summary",get(summary))
+        .route("/v1/accounts/{accountId}/installment-forecast",get(forecast))
         .route(
             "/v1/statements/{statementId}/payments",
             get(payments).post(pay_statement),
@@
     is_overdue: bool,
     item_count: i64,
     can_close: bool,
+    capabilities:StatementCapabilitiesResponse,
     #[schema(format=DateTime)]
     calculated_at: String,
 }
@@
             is_overdue: v.is_overdue,
             item_count: v.item_count,
             can_close: v.can_close,
+            capabilities:v.capabilities.into(),
             calculated_at: v.calculated_at.to_rfc3339(),
         }
     }
@@
             has_more: page.has_more,
         },
     }))
+}
+
+#[derive(Serialize,utoipa::ToSchema)]
+pub(crate) struct ActionCapabilityResponse {allowed:bool,blocked_reason:Option<String>}
+impl From<ActionCapability> for ActionCapabilityResponse {fn from(v:ActionCapability)->Self {Self {allowed:v.allowed,blocked_reason:v.blocked_reason}}}
+#[derive(Serialize,utoipa::ToSchema)]
+pub(crate) struct StatementCapabilitiesResponse {close:ActionCapabilityResponse,record_payment:ActionCapabilityResponse,allocate_payment:ActionCapabilityResponse}
+impl From<StatementCapabilities> for StatementCapabilitiesResponse {fn from(v:StatementCapabilities)->Self {Self {close:v.close.into(),record_payment:v.record_payment.into(),allocate_payment:v.allocate_payment.into()}}}
+#[derive(Serialize,utoipa::ToSchema)]
+pub(crate) struct CardCapabilitiesResponse {record_purchase:ActionCapabilityResponse,record_payment:ActionCapabilityResponse,allocate_payment:ActionCapabilityResponse,
+    edit_credit_limit:ActionCapabilityResponse,edit_billing_calendar:ActionCapabilityResponse,close_card:ActionCapabilityResponse}
+impl From<CardCapabilities> for CardCapabilitiesResponse {
+    fn from(v:CardCapabilities)->Self {Self {record_purchase:v.record_purchase.into(),record_payment:v.record_payment.into(),allocate_payment:v.allocate_payment.into(),
+        edit_credit_limit:v.edit_credit_limit.into(),edit_billing_calendar:v.edit_billing_calendar.into(),close_card:v.close_card.into()}}
+}
+#[derive(Serialize,utoipa::ToSchema)]
+pub(crate) struct CardSummaryResponse {
+    account_id:i64,currency_id:i64,currency_code:String,signed_balance:String,total_debt:String,card_credit:String,
+    credit_limit:Option<String>,available_credit:Option<String>,over_limit_amount:Option<String>,is_over_limit:Option<bool>,
+    unpaid_statement_count:i64,unpaid_statement_total:String,overdue_statement_count:i64,overdue_statement_total:String,
+    next_payment:Option<StatementResponse>,open_statement:Option<StatementResponse>,open_regular_total:String,open_installment_total:String,
+    unbilled_installment_total:String,unallocated_payment_total:String,unallocated_payment_count:i64,closing_pending:bool,
+    capabilities:CardCapabilitiesResponse,#[schema(format=DateTime)]calculated_at:String,
+}
+impl From<CardSummary> for CardSummaryResponse {
+    fn from(v:CardSummary)->Self {
+        Self {account_id:v.account_id,currency_id:v.currency_id,currency_code:v.currency_code,signed_balance:v.signed_balance.normalized().to_plain_string(),
+            total_debt:v.total_debt.normalized().to_plain_string(),card_credit:v.card_credit.normalized().to_plain_string(),
+            is_over_limit:v.credit_impact.credit_limit.as_ref().map(|_|v.credit_impact.warns()),credit_limit:v.credit_impact.credit_limit.map(|n|n.normalized().to_plain_string()),
+            available_credit:v.credit_impact.available_credit.map(|n|n.normalized().to_plain_string()),over_limit_amount:v.credit_impact.projected_over_limit_amount.map(|n|n.normalized().to_plain_string()),
+            unpaid_statement_count:v.unpaid_statement_count,unpaid_statement_total:v.unpaid_statement_total.normalized().to_plain_string(),
+            overdue_statement_count:v.overdue_statement_count,overdue_statement_total:v.overdue_statement_total.normalized().to_plain_string(),
+            next_payment:v.next_payment.map(Into::into),open_statement:v.open_statement.map(Into::into),open_regular_total:v.open_regular_total.normalized().to_plain_string(),
+            open_installment_total:v.open_installment_total.normalized().to_plain_string(),unbilled_installment_total:v.unbilled_installment_total.normalized().to_plain_string(),
+            unallocated_payment_total:v.unallocated_payment_total.normalized().to_plain_string(),unallocated_payment_count:v.unallocated_payment_count,closing_pending:v.closing_pending,
+            capabilities:v.capabilities.into(),calculated_at:v.calculated_at.to_rfc3339()}
+    }
+}
+#[derive(Serialize,utoipa::ToSchema)]
+pub(crate) struct ForecastBillResponse {
+    statement_id:Option<i64>,#[schema(format=Date)]period_start:String,#[schema(format=Date)]period_end_exclusive:String,
+    #[schema(format=Date)]closing_date:String,#[schema(format=Date)]due_date:String,scheduled_principal:String,installment_count:i64,
+}
+#[derive(Serialize,utoipa::ToSchema)]
+pub(crate) struct ForecastMonthResponse {month:String,scheduled_principal:String,installment_count:i64,bills:Vec<ForecastBillResponse>}
+#[derive(Serialize,utoipa::ToSchema)]
+pub(crate) struct InstallmentForecastResponse {
+    account_id:i64,currency_id:i64,currency_code:String,from_month:String,months:u8,items:Vec<ForecastMonthResponse>,has_more:bool,
+    #[schema(format=DateTime)]calculated_at:String,
+}
+impl From<InstallmentForecast> for InstallmentForecastResponse {
+    fn from(v:InstallmentForecast)->Self {Self {account_id:v.account_id,currency_id:v.currency_id,currency_code:v.currency_code,from_month:v.from_month.format("%Y-%m").to_string(),months:v.months,has_more:v.has_more,
+        items:v.items.into_iter().map(|m|ForecastMonthResponse {month:m.month.format("%Y-%m").to_string(),scheduled_principal:m.scheduled_principal.normalized().to_plain_string(),installment_count:m.installment_count,
+            bills:m.bills.into_iter().map(|b|ForecastBillResponse {statement_id:b.statement_id,period_start:b.period.period_start.to_string(),period_end_exclusive:b.period.period_end_exclusive.to_string(),closing_date:b.period.closing_date.to_string(),due_date:b.period.due_date.to_string(),scheduled_principal:b.scheduled_principal.normalized().to_plain_string(),installment_count:b.installment_count}).collect()}).collect(),calculated_at:v.calculated_at.to_rfc3339()}}
+}
+#[derive(Deserialize)]
+#[serde(deny_unknown_fields)]
+pub(crate) struct SummaryQuery {currency_id:Option<i64>}
+#[derive(Deserialize)]
+#[serde(deny_unknown_fields)]
+pub(crate) struct ForecastQuery {currency_id:Option<i64>,from_month:Option<String>,months:Option<u8>}
+impl ForecastQuery {
+    fn input(self,account_id:i64)->Result<ForecastInput,CardError> {
+        let from_month=self.from_month.map(|s| {
+            if s.len()!=7||s.as_bytes()[4]!=b'-'||!s.bytes().enumerate().all(|(i,c)|i==4||c.is_ascii_digit()) {return Err(CardError::InvalidInput);}
+            chrono::NaiveDate::parse_from_str(&format!("{s}-01"),"%Y-%m-%d").map_err(|_|CardError::InvalidInput)
+        }).transpose()?;
+        let input=ForecastInput {account_id,currency_id:self.currency_id,from_month,months:self.months.unwrap_or(12)};input.validate()?;Ok(input)
+    }
+}
+#[utoipa::path(get,path="/v1/accounts/{accountId}/credit-card-summary",tag="Credit cards",security(("bearer_auth"=[])),
+    params(("accountId"=i64,Path,description="Owned card ID"),("currency_id"=Option<i64>,Query,description="Optional card currency")),
+    description="Authoritative exact debt, credit, all unpaid/overdue obligations and unallocated funds from one snapshot. next_payment is the earliest unpaid closed bill, including overdue bills; null means none. open_statement is a separate estimate. Capabilities carry blocked reasons. No limit produces null limit/availability/excess/is_over_limit.",
+    responses((status=200,description="Card summary",body=DataEnvelope<CardSummaryResponse>),(status=400,description="validation_error",body=crate::error::ErrorEnvelope),
+    (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
+    (status=404,description="not_found; includes non-card or mismatched currency",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
+pub(crate) async fn summary(
+    Extension(cards):Extension<Arc<dyn CardStore>>,Extension(id):Extension<RequestId>,Extension(profile):Extension<AuthenticatedProfile>,Path(raw):Path<String>,
+    query:Result<axum::extract::Query<SummaryQuery>,axum::extract::rejection::QueryRejection>,
+)->Result<Json<DataEnvelope<CardSummaryResponse>>,ApiError> {
+    let account_id=path_id(&raw,id.clone())?;
+    let axum::extract::Query(q)=query.map_err(|_|map_error(CardError::InvalidInput,id.clone()))?;
+    if q.currency_id.is_some_and(|c|c<=0) {return Err(map_error(CardError::InvalidInput,id));}
+    let result=cards.summary(profile.user.id,SummaryInput {account_id,currency_id:q.currency_id}).await.map_err(|e|map_error(e,id))?;
+    Ok(Json(DataEnvelope {data:result.into()}))
+}
+#[utoipa::path(get,path="/v1/accounts/{accountId}/installment-forecast",tag="Credit cards",security(("bearer_auth"=[])),
+    params(("accountId"=i64,Path,description="Owned card ID"),("currency_id"=Option<i64>,Query,description="Optional card currency"),
+    ("from_month"=Option<String>,Query,description="YYYY-MM, default current local month"),("months"=Option<u8>,Query,description="1–24, default 12")),
+    description="Unbilled installment principal by payment due month, including zero months. Bills retain exact closing/due/period dates; multiple periods may share a due month. Excludes already billed portions, unknown future purchases and prepayment netting. has_more means scheduled unbilled principal exists after the requested window. Read-only, including inactive/closed history.",
+    responses((status=200,description="Bounded monthly forecast",body=DataEnvelope<InstallmentForecastResponse>),(status=400,description="validation_error",body=crate::error::ErrorEnvelope),
+    (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
+    (status=404,description="not_found; includes non-card or mismatched currency",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
+pub(crate) async fn forecast(
+    Extension(cards):Extension<Arc<dyn CardStore>>,Extension(id):Extension<RequestId>,Extension(profile):Extension<AuthenticatedProfile>,Path(raw):Path<String>,
+    query:Result<axum::extract::Query<ForecastQuery>,axum::extract::rejection::QueryRejection>,
+)->Result<Json<DataEnvelope<InstallmentForecastResponse>>,ApiError> {
+    let account=path_id(&raw,id.clone())?;
+    let axum::extract::Query(q)=query.map_err(|_|map_error(CardError::InvalidInput,id.clone()))?;
+    let input=q.input(account).map_err(|e|map_error(e,id.clone()))?;
+    let result=cards.forecast(profile.user.id,input).await.map_err(|e|map_error(e,id))?;
+    Ok(Json(DataEnvelope {data:result.into()}))
 }
 
 #[cfg(test)]
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/docs.rs
@@
         title = "SpendSense API", version = "0.1.0",
         description = "All API responses carry a server-generated x-request-id header. JSON successes use data; errors use error with code, message, request_id, and optional fields. Unknown routes return 404 not_found; unsupported methods return 405 method_not_allowed. Profile GET/POST allow pending users; Category, reference-data, account, transaction, transfer and dashboard resources enforce 403 profile_required. The API never redirects to onboarding. Use an Auth0 RS256 access token, not an ID token."
     ),
-    paths(crate::credit_card::pay_statement,crate::credit_card::allocate_payment,crate::credit_card::payments,crate::credit_card::unallocated_payments,crate::credit_card::statements,crate::credit_card::statement,crate::credit_card::statement_items,crate::credit_card::close_statement,crate::credit_card::installment_preview,crate::credit_card::plan_detail,crate::credit_card::plan_list,crate::credit_card::settings,crate::credit_card::update_settings,crate::credit_card::credit_preview,crate::transfer::create,crate::transfer::detail,crate::transfer::update,crate::transfer::delete,crate::dashboard::summary,crate::transaction::list,crate::transaction::create,crate::transaction::detail,crate::transaction::update,crate::transaction::delete,crate::live, crate::ready, crate::profile::get_profile, crate::profile::complete_profile, crate::account::list, crate::account::create, crate::account::detail, crate::account::update, crate::account::deactivate, crate::account::reactivate, crate::account::close, crate::account::add_currency, crate::account::reactivate_currency, crate::account::make_primary, crate::account::deactivate_currency),
+    paths(crate::credit_card::summary,crate::credit_card::forecast,crate::credit_card::pay_statement,crate::credit_card::allocate_payment,crate::credit_card::payments,crate::credit_card::unallocated_payments,crate::credit_card::statements,crate::credit_card::statement,crate::credit_card::statement_items,crate::credit_card::close_statement,crate::credit_card::installment_preview,crate::credit_card::plan_detail,crate::credit_card::plan_list,crate::credit_card::settings,crate::credit_card::update_settings,crate::credit_card::credit_preview,crate::transfer::create,crate::transfer::detail,crate::transfer::update,crate::transfer::delete,crate::dashboard::summary,crate::transaction::list,crate::transaction::create,crate::transaction::detail,crate::transaction::update,crate::transaction::delete,crate::live, crate::ready, crate::profile::get_profile, crate::profile::complete_profile, crate::account::list, crate::account::create, crate::account::detail, crate::account::update, crate::account::deactivate, crate::account::reactivate, crate::account::close, crate::account::add_currency, crate::account::reactivate_currency, crate::account::make_primary, crate::account::deactivate_currency),
     modifiers(&BearerSecurity),
     tags(
         (name = "Credit cards", description = "Card settings, recorded credit and nonblocking warnings"),
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/lib.rs
@@
         let spec = json(response).await;
         assert_eq!(spec["openapi"], "3.1.0");
         assert_local_references(&spec, &spec);
-        assert_eq!(spec["paths"].as_object().unwrap().len(), 29);
+        assert_eq!(spec["paths"].as_object().unwrap().len(), 31);
         for (path, method, expected) in [
             (
                 "/v1/accounts/{accountId}/installment-preview",
@@
                 .count()
             })
             .sum();
-        assert_eq!(operation_count, 39);
+        assert_eq!(operation_count, 41);
         let account_key = &spec["paths"]["/v1/accounts"]["post"]["parameters"][0];
         assert_eq!(account_key["name"], "Idempotency-Key");
         assert_eq!(account_key["in"], "header");
*** End Patch
```


### Stage 6.1 authoritative reporting checkpoint — ready for implementation

The exact model/adapter patch below freezes the remaining report semantics. Summary reads exact signed debt/card credit, actual aggregate unpaid/overdue closed obligations, earliest due unpaid bill, separate current draft estimate with regular/installment breakdown, all unbilled scheduled principal, unallocated amount/count, closing-pending indicator and action capabilities. No pagination is used to derive totals; separate aggregate subqueries prevent item/payment multiplication. One repeatable-read read-only transaction supplies each report. No finalized bill produces null next_payment. Calendar edit capability is always blocked initially; inactive/closed lifecycle reasons remain explicit. Statement reads also expose independent close/payment/allocation capabilities.

Forecast accepts optional single-card currency and first-of-month start, defaults to current local month and 12 months, and rejects windows outside 1–24 months. It returns every requested month including empty months, grouping only unbilled principal by due month, with exact due/closing/period references and any existing draft ID. It neither predicts regular purchases nor nets prepayments. Two billing periods may fall in one due month and remain separately identified. Closed billed portions are excluded even if unpaid. No new dependency, dashboard reinterpretation or route beyond the inventoried stage 6 operations is introduced. HTTP DTOs/examples/tests follow before stage verification.

Rust structs hold exact values and Option distinguishes absent bills/limits. The report adapter borrows a transaction for each query, aggregates in PostgreSQL and maps sorted due-period rows into bounded month buckets; errors propagate through Result without partial writes.

```diff
*** Begin Patch
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-app/src/credit_card.rs
@@
 
 #[async_trait::async_trait]
 pub trait CardStore: Send + Sync {
+    async fn summary(&self,_owner:i64,_input:SummaryInput)->Result<CardSummary,CardError> {Err(CardError::Storage)}
+    async fn forecast(&self,_owner:i64,_input:ForecastInput)->Result<InstallmentForecast,CardError> {Err(CardError::Storage)}
     async fn pay_statement(
         &self,
         _owner: i64,
@@
     pub is_overdue: bool,
     pub item_count: i64,
     pub can_close: bool,
+    pub capabilities:StatementCapabilities,
     pub calculated_at: chrono::DateTime<chrono::Utc>,
 }
 #[derive(Clone, Debug)]
@@
     pub limit: i64,
     pub offset: i64,
     pub has_more: bool,
+}
+
+#[derive(Clone,Debug,PartialEq,Eq)]
+pub struct ActionCapability {pub allowed:bool,pub blocked_reason:Option<String>}
+impl ActionCapability {
+    pub fn from_reason(reason:Option<&str>)->Self {Self {allowed:reason.is_none(),blocked_reason:reason.map(str::to_owned)}}
+}
+#[derive(Clone,Debug,PartialEq,Eq)]
+pub struct StatementCapabilities {pub close:ActionCapability,pub record_payment:ActionCapability,pub allocate_payment:ActionCapability}
+#[derive(Clone,Debug)]
+pub struct CardCapabilities {
+    pub record_purchase:ActionCapability,pub record_payment:ActionCapability,pub allocate_payment:ActionCapability,
+    pub edit_credit_limit:ActionCapability,pub edit_billing_calendar:ActionCapability,pub close_card:ActionCapability,
+}
+#[derive(Clone,Debug)]
+pub struct SummaryInput {pub account_id:i64,pub currency_id:Option<i64>}
+#[derive(Clone,Debug)]
+pub struct CardSummary {
+    pub account_id:i64,pub currency_id:i64,pub currency_code:String,pub signed_balance:BigDecimal,pub total_debt:BigDecimal,
+    pub card_credit:BigDecimal,pub credit_impact:CreditImpact,pub unpaid_statement_count:i64,pub unpaid_statement_total:BigDecimal,
+    pub overdue_statement_count:i64,pub overdue_statement_total:BigDecimal,pub next_payment:Option<Statement>,
+    pub open_statement:Option<Statement>,pub open_regular_total:BigDecimal,pub open_installment_total:BigDecimal,
+    pub unbilled_installment_total:BigDecimal,pub unallocated_payment_total:BigDecimal,pub unallocated_payment_count:i64,pub closing_pending:bool,
+    pub capabilities:CardCapabilities,pub calculated_at:chrono::DateTime<chrono::Utc>,
+}
+#[derive(Clone,Debug)]
+pub struct ForecastInput {pub account_id:i64,pub currency_id:Option<i64>,pub from_month:Option<NaiveDate>,pub months:u8}
+impl ForecastInput {
+    pub fn validate(&self)->Result<(),CardError> {
+        if self.account_id<=0||self.currency_id.is_some_and(|id|id<=0)||!(1..=24).contains(&self.months)
+            ||self.from_month.is_some_and(|d|d.day()!=1||d.year()<1||d.year()>9997) {return Err(CardError::InvalidInput);}Ok(())
+    }
+}
+#[derive(Clone,Debug)]
+pub struct ForecastBill {pub statement_id:Option<i64>,pub period:BillingPeriod,pub scheduled_principal:BigDecimal,pub installment_count:i64}
+#[derive(Clone,Debug)]
+pub struct ForecastMonth {pub month:NaiveDate,pub scheduled_principal:BigDecimal,pub installment_count:i64,pub bills:Vec<ForecastBill>}
+#[derive(Clone,Debug)]
+pub struct InstallmentForecast {
+    pub account_id:i64,pub currency_id:i64,pub currency_code:String,pub from_month:NaiveDate,pub months:u8,
+    pub items:Vec<ForecastMonth>,pub calculated_at:chrono::DateTime<chrono::Utc>,
 }
 
 #[cfg(test)]
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/src/credit_card.rs
@@
 use crate::Postgres;
 use async_trait::async_trait;
 use bigdecimal::BigDecimal;
+use chrono::Datelike;
 use spendsense_app::{credit_card::*, transaction::NullablePatch};
 use sqlx::{Postgres as Pg, Transaction};
 
@@
 
 #[async_trait]
 impl CardStore for Postgres {
+    async fn summary(&self,owner:i64,input:SummaryInput)->Result<CardSummary,CardError> {
+        if input.account_id<=0||input.currency_id.is_some_and(|id|id<=0) {return Err(CardError::InvalidInput);}
+        let mut tx=self.pool.begin().await.map_err(storage)?;
+        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY").execute(&mut *tx).await.map_err(storage)?;
+        let context=report_context(&mut tx,owner,input.account_id,input.currency_id).await?;
+        let balance=card_balance(&mut tx,input.account_id,context.currency_id).await?;
+        let (unpaid_statement_count,unpaid_statement_total,overdue_statement_count,overdue_statement_total):(i64,BigDecimal,i64,BigDecimal)=sqlx::query_as(
+            "SELECT count(*) FILTER(WHERE remaining>0),COALESCE(sum(remaining),0),count(*) FILTER(WHERE remaining>0 AND due_date<$3),COALESCE(sum(remaining) FILTER(WHERE due_date<$3),0)
+            FROM (SELECT s.due_date,GREATEST(COALESCE((SELECT sum(billed_amount) FROM credit_card_statement_item WHERE statement_id=s.id),0)-COALESCE((SELECT sum(amount) FROM statement_payment_allocation WHERE statement_id=s.id),0),0) AS remaining
+            FROM credit_card_statement s WHERE s.account_id=$1 AND s.currency_id=$2 AND s.status='closed') bills")
+            .bind(input.account_id).bind(context.currency_id).bind(context.local_today).fetch_one(&mut *tx).await.map_err(storage)?;
+        let next:Option<StatementRow>=sqlx::query_as(&format!("SELECT * FROM (SELECT {STATEMENT_FIELDS} {STATEMENT_SCOPE} AND s.account_id=$2 AND s.currency_id=$3 AND s.status='closed') bills WHERE statement_total>allocated_payments ORDER BY due_date,id LIMIT 1"))
+            .bind(owner).bind(input.account_id).bind(context.currency_id).fetch_optional(&mut *tx).await.map_err(storage)?;
+        let open:Option<StatementRow>=sqlx::query_as(&format!("SELECT {STATEMENT_FIELDS} {STATEMENT_SCOPE} AND s.account_id=$2 AND s.currency_id=$3 AND s.status='draft'"))
+            .bind(owner).bind(input.account_id).bind(context.currency_id).fetch_optional(&mut *tx).await.map_err(storage)?;
+        let next_payment=next.map(StatementRow::model).transpose()?;
+        let open_statement=open.map(StatementRow::model).transpose()?;
+        let (open_regular_total,open_installment_total)=if let Some(s)=&open_statement {
+            sqlx::query_as::<_,(BigDecimal,BigDecimal)>("SELECT COALESCE(sum(billed_amount) FILTER(WHERE installment_id IS NULL),0),COALESCE(sum(billed_amount) FILTER(WHERE installment_id IS NOT NULL),0) FROM card_statement_sources($1)")
+                .bind(s.id).fetch_one(&mut *tx).await.map_err(storage)?
+        }else{(0.into(),0.into())};
+        let unbilled_installment_total:BigDecimal=sqlx::query_scalar("SELECT COALESCE(sum(i.principal_amount),0) FROM installment i JOIN installment_plan ip ON ip.id=i.installment_plan_id JOIN financial_transaction ft ON ft.id=ip.purchase_transaction_id WHERE ft.account_id=$1 AND ft.currency_id=$2 AND NOT EXISTS(SELECT 1 FROM credit_card_statement_item bi WHERE bi.installment_id=i.id)")
+            .bind(input.account_id).bind(context.currency_id).fetch_one(&mut *tx).await.map_err(storage)?;
+        let (unallocated_payment_total,unallocated_payment_count):(BigDecimal,i64)=sqlx::query_as("SELECT COALESCE(sum(available),0),count(*) FILTER(WHERE available>0) FROM (SELECT t.destination_amount-COALESCE((SELECT sum(amount) FROM statement_payment_allocation WHERE transfer_id=t.id),0) AS available FROM transfer t WHERE t.destination_account_id=$1 AND t.destination_currency_id=$2 AND t.deleted_at IS NULL) incoming")
+            .bind(input.account_id).bind(context.currency_id).fetch_one(&mut *tx).await.map_err(storage)?;
+        let obligations:bool=sqlx::query_scalar("SELECT card_has_obligations($1)").bind(input.account_id).fetch_one(&mut *tx).await.map_err(storage)?;
+        let closing_pending=open_statement.as_ref().is_some_and(|s|context.local_today>=s.period.period_end_exclusive);
+        let writable=context.write_reason();
+        let capabilities=CardCapabilities {
+            record_purchase:ActionCapability::from_reason(writable),record_payment:ActionCapability::from_reason(writable),
+            allocate_payment:ActionCapability::from_reason(writable),edit_credit_limit:ActionCapability::from_reason(if context.account_status=="closed"{Some("card_closed")}else{None}),
+            edit_billing_calendar:ActionCapability::from_reason(Some("billing_calendar_immutable")),
+            close_card:ActionCapability::from_reason(if context.account_status=="closed"{Some("card_closed")}else if obligations{Some("card_obligations")}else{None}),
+        };
+        let credit_impact=credit_impact(context.credit_limit.as_ref(),&balance,&balance);
+        let result=CardSummary {account_id:input.account_id,currency_id:context.currency_id,currency_code:context.currency_code,
+            total_debt:(-&balance).max(0.into()),card_credit:balance.clone().max(0.into()),signed_balance:balance,credit_impact,
+            unpaid_statement_count,unpaid_statement_total,overdue_statement_count,overdue_statement_total,next_payment,open_statement,
+            open_regular_total,open_installment_total,unbilled_installment_total,unallocated_payment_total,unallocated_payment_count,closing_pending,capabilities,calculated_at:context.calculated_at};
+        tx.commit().await.map_err(storage)?;Ok(result)
+    }
+    async fn forecast(&self,owner:i64,input:ForecastInput)->Result<InstallmentForecast,CardError> {
+        input.validate()?;
+        let mut tx=self.pool.begin().await.map_err(storage)?;
+        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY").execute(&mut *tx).await.map_err(storage)?;
+        let context=report_context(&mut tx,owner,input.account_id,input.currency_id).await?;
+        let from=input.from_month.unwrap_or(context.local_today.with_day(1).ok_or(CardError::InvalidInput)?);
+        let end=from.checked_add_months(chrono::Months::new(u32::from(input.months))).ok_or(CardError::InvalidInput)?;
+        let rows:Vec<(Option<i64>,chrono::NaiveDate,chrono::NaiveDate,chrono::NaiveDate,BigDecimal,i64)>=sqlx::query_as(
+            "SELECT s.id,parts.period_start,parts.closing_date,parts.due_date,sum(parts.principal_amount),count(*)
+            FROM (SELECT i.principal_amount,card_period_start(i.scheduled_billing_date,cc.closing_day) AS period_start,
+                card_period_close(i.scheduled_billing_date,cc.closing_day) AS closing_date,
+                card_period_close(i.scheduled_billing_date,cc.closing_day)+cc.due_days_after_close AS due_date
+                FROM installment i JOIN installment_plan ip ON ip.id=i.installment_plan_id JOIN financial_transaction ft ON ft.id=ip.purchase_transaction_id
+                JOIN credit_card_settings cc ON cc.account_id=ft.account_id WHERE ft.account_id=$1 AND ft.currency_id=$2
+                AND NOT EXISTS(SELECT 1 FROM credit_card_statement_item bi WHERE bi.installment_id=i.id)) parts
+            LEFT JOIN credit_card_statement s ON s.account_id=$1 AND s.currency_id=$2 AND s.period_start=parts.period_start
+            WHERE parts.due_date>=$3 AND parts.due_date<$4 GROUP BY s.id,parts.period_start,parts.closing_date,parts.due_date ORDER BY parts.due_date,parts.period_start")
+            .bind(input.account_id).bind(context.currency_id).bind(from).bind(end).fetch_all(&mut *tx).await.map_err(storage)?;
+        let mut items=Vec::with_capacity(input.months as usize);
+        for n in 0..input.months {items.push(ForecastMonth {month:from.checked_add_months(chrono::Months::new(u32::from(n))).ok_or(CardError::InvalidInput)?,scheduled_principal:0.into(),installment_count:0,bills:vec![]});}
+        for (statement_id,period_start,closing_date,due_date,scheduled_principal,installment_count) in rows {
+            let month=due_date.with_day(1).ok_or(CardError::Storage)?;
+            let bucket=items.iter_mut().find(|v|v.month==month).ok_or(CardError::Storage)?;
+            bucket.scheduled_principal+=&scheduled_principal;bucket.installment_count+=installment_count;
+            bucket.bills.push(ForecastBill {statement_id,period:BillingPeriod {period_start,period_end_exclusive:closing_date.checked_add_days(chrono::Days::new(1)).ok_or(CardError::Storage)?,closing_date,due_date},scheduled_principal,installment_count});
+        }
+        tx.commit().await.map_err(storage)?;
+        Ok(InstallmentForecast {account_id:input.account_id,currency_id:context.currency_id,currency_code:context.currency_code,from_month:from,months:input.months,items,calculated_at:context.calculated_at})
+    }
+
     async fn pay_statement(
         &self,
         owner: i64,
@@
     item_count: i64,
     local_today: chrono::NaiveDate,
     account_status: String,
+    person_status:String,
+    person_is_self:bool,
     calculated_at: chrono::DateTime<chrono::Utc>,
 }
 impl StatementRow {
@@
         let is_overdue = remaining_payment
             .as_ref()
             .is_some_and(|r| period.is_overdue(self.local_today, r));
+        let close_reason=if status==StatementStatus::Closed {Some("statement_closed")}
+            else if self.account_status=="closed" {Some("card_closed")}
+            else if self.local_today<period.period_end_exclusive {Some("period_not_ended")}else{None};
+        let payment_reason=if self.account_status=="closed" {Some("card_closed")}
+            else if self.account_status!="active" {Some("card_inactive")}
+            else if self.person_status!="active"||!self.person_is_self {Some("self_person_required")}
+            else if status!=StatementStatus::Closed {Some("statement_not_closed")}
+            else if remaining_payment.as_ref().is_none_or(|v|v<=&BigDecimal::from(0)) {Some("statement_paid")}else{None};
+        let capabilities=StatementCapabilities {close:ActionCapability::from_reason(close_reason),
+            record_payment:ActionCapability::from_reason(payment_reason),allocate_payment:ActionCapability::from_reason(payment_reason)};
         Ok(Statement {
+            capabilities,
             id: self.id,
             account_id: self.account_id,
             currency_id: self.currency_id,
@@
         })
     }
 }
-const STATEMENT_FIELDS:&str="s.*,c.code AS currency_code,a.status AS account_status,
+const STATEMENT_FIELDS:&str="s.*,c.code AS currency_code,a.status AS account_status,p.status AS person_status,p.is_self AS person_is_self,
     (clock_timestamp() AT TIME ZONE s.billing_timezone)::date AS local_today,clock_timestamp() AS calculated_at,
     COALESCE((SELECT SUM(amount) FROM statement_payment_allocation WHERE statement_id=s.id),0) AS allocated_payments,
     CASE WHEN s.status='closed' THEN COALESCE((SELECT SUM(billed_amount) FROM credit_card_statement_item WHERE statement_id=s.id),0)
@@
         credit_impact: credit_impact(limit.as_ref(), before, &after),
     })
 }
+
+#[derive(sqlx::FromRow)]
+struct ReportContext {
+    currency_id:i64,currency_code:String,credit_limit:Option<BigDecimal>,account_status:String,
+    person_status:String,person_is_self:bool,local_today:chrono::NaiveDate,calculated_at:chrono::DateTime<chrono::Utc>,
+}
+impl ReportContext {
+    fn write_reason(&self)->Option<&str> {
+        if self.account_status=="closed" {Some("card_closed")}else if self.account_status!="active" {Some("card_inactive")}
+        else if self.person_status!="active"||!self.person_is_self {Some("self_person_required")}else{None}
+    }
+}
+async fn report_context(tx:&mut Transaction<'_,Pg>,owner:i64,account:i64,currency:Option<i64>)->Result<ReportContext,CardError> {
+    sqlx::query_as("SELECT ac.currency_id,c.code AS currency_code,cc.credit_limit,a.status AS account_status,p.status AS person_status,p.is_self AS person_is_self,
+        (transaction_timestamp() AT TIME ZONE cc.billing_timezone)::date AS local_today,transaction_timestamp() AS calculated_at
+        FROM account a JOIN person p ON p.id=a.person_id JOIN credit_card_settings cc ON cc.account_id=a.id
+        JOIN account_currency ac ON ac.account_id=a.id AND ac.deleted_at IS NULL JOIN currency c ON c.id=ac.currency_id
+        WHERE a.id=$2 AND p.user_id=$1 AND a.deleted_at IS NULL AND p.deleted_at IS NULL AND ($3::bigint IS NULL OR ac.currency_id=$3)")
+        .bind(owner).bind(account).bind(currency).fetch_optional(&mut **tx).await.map_err(storage)?.ok_or(CardError::NotFound)
+}
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/credit_card.rs
@@
                 is_overdue: closed,
                 item_count: 1,
                 can_close: !closed,
+                capabilities:StatementCapabilities {close:ActionCapability::from_reason(if closed {Some("statement_closed")}else{None}),
+                    record_payment:ActionCapability::from_reason(if closed {None}else{Some("statement_not_closed")}),
+                    allocate_payment:ActionCapability::from_reason(if closed {None}else{Some("statement_not_closed")})},
                 calculated_at: chrono::Utc::now(),
             })
         }
*** End Patch
```


### Monthly billing invariant checkpoint — ready for implementation

The approved monthly-installment behavior requires one portion in each successive billing period. The focused code below validates that invariant in Rust and in the existing unshipped schedule migration while retaining the original monthly date anchor and exact amounts. Explicit date overrides that would duplicate/skip billing periods fail validation; choosing the desired period's closing date remains valid. This completes the already inventoried schedule validation rather than introducing another financing product. The unit regression covers the January 30/February 28 collision at closing day 29 and a valid delayed closing-date anchor. Add raw-SQL coverage with stage 6 reporting fixtures. No application database migration has been run.

```diff
*** Begin Patch
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-app/src/credit_card.rs
@@
     if first < purchase_local_date || first < open_period.period_start {
         return Err(CardError::InvalidInput);
     }
+    let first_period=BillingPeriod::containing(first,settings.closing_day,settings.due_days_after_close)?;
+    let first_month=first_period.closing_date.with_day(1).ok_or(CardError::InvalidInput)?;
     let amounts = split_principal(total, input.installment_count, places)?;
     amounts
         .into_iter()
         .enumerate()
         .map(|(index, principal_amount)| {
             let scheduled_billing_date = monthly_date(first, index as u32)?;
-            BillingPeriod::containing(
-                scheduled_billing_date,
-                settings.closing_day,
-                settings.due_days_after_close,
+            let actual=BillingPeriod::containing(
+                scheduled_billing_date, settings.closing_day, settings.due_days_after_close,
             )?;
+            let expected_close=closing_in_month(monthly_date(first_month,index as u32)?,settings.closing_day)?;
+            if actual.closing_date!=expected_close {return Err(CardError::InvalidInput);}
             Ok(InstallmentDraft {
                 installment_number: index as u16 + 1,
                 principal_amount,
@@
         for (day, due) in [(0, 20), (32, 20), (20, 0), (20, 91)] {
             assert!(BillingPeriod::containing(date("2026-11-13"), day, due).is_err());
         }
+    }
+
+    #[test]
+    fn monthly_installments_require_one_successive_billing_period_each() {
+        let mut settings=settings();settings.closing_day=29;
+        let purchase=date("2027-01-15");let period=BillingPeriod::containing(purchase,29,20).unwrap();
+        let mut input=PlanInput {installment_count:3,first_billing_date:Some(date("2027-01-30")),expected_settings_version:1};
+        assert_eq!(build_schedule(&money("300"),2,&input,&settings,purchase,&period),Err(CardError::InvalidInput));
+        input.first_billing_date=Some(date("2027-02-28"));
+        let schedule=build_schedule(&money("300"),2,&input,&settings,purchase,&period).unwrap();
+        let closing:Vec<_>=schedule.iter().map(|i|BillingPeriod::containing(i.scheduled_billing_date,29,20).unwrap().closing_date).collect();
+        assert_eq!(closing,vec![date("2027-02-28"),date("2027-03-29"),date("2027-04-29")]);
     }
 
     #[test]
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/migrations/20261115000001_installment_statements.sql
@@
 
 CREATE FUNCTION guard_card_complete_schedule() RETURNS trigger LANGUAGE plpgsql AS $$
 DECLARE pid BIGINT; p installment_plan%ROWTYPE; purchase financial_transaction%ROWTYPE;
-    n BIGINT; total NUMERIC; first_number SMALLINT; last_number SMALLINT; places SMALLINT;
+    n BIGINT; total NUMERIC; first_number SMALLINT; last_number SMALLINT; places SMALLINT; cut SMALLINT;
 BEGIN
     IF TG_TABLE_NAME='installment_plan' THEN pid:=NEW.id; ELSE pid:=NEW.installment_plan_id; END IF;
     SELECT * INTO p FROM installment_plan WHERE id=pid;
     SELECT * INTO purchase FROM financial_transaction WHERE id=p.purchase_transaction_id;
     PERFORM 1 FROM account WHERE id=purchase.account_id FOR UPDATE;
     SELECT decimal_places INTO places FROM currency WHERE id=purchase.currency_id;
+    SELECT closing_day INTO cut FROM credit_card_settings WHERE account_id=purchase.account_id;
     SELECT count(*),sum(principal_amount),min(installment_number),max(installment_number)
         INTO n,total,first_number,last_number FROM installment WHERE installment_plan_id=pid;
     IF n<>p.installment_count OR total IS DISTINCT FROM purchase.amount OR first_number<>1 OR last_number<>p.installment_count
         OR EXISTS(SELECT 1 FROM installment i WHERE i.installment_plan_id=pid
             AND (i.scheduled_billing_date<>(p.first_billing_date+((i.installment_number-1)||' months')::interval)::date
+                OR card_period_close(i.scheduled_billing_date,cut)<>card_period_close(
+                    (date_trunc('month',card_period_close(p.first_billing_date,cut)::timestamp)+((i.installment_number-1)||' months')::interval)::date,cut)
                 OR i.principal_amount<>trunc(purchase.amount/p.installment_count,places)+
                     CASE WHEN i.installment_number<=((purchase.amount-trunc(purchase.amount/p.installment_count,places)*p.installment_count)*power(10::numeric,places))
                         THEN 1/power(10::numeric,places) ELSE 0 END)) THEN
*** End Patch
```


### Stages 4–5 broad verification checkpoint — 2026-11-15

After the test-clock fixture correction, cargo test --workspace --locked passed all 114 tests: 20 application, 38 HTTP and 56 PostgreSQL integration tests. The prior broad run failed at intermittent host-versus-database purchase timestamp boundaries and is not counted as successful. The isolated installment rerun before correction passed, and the corrected complete run passed. Formatting/whitespace checks and warnings-denied Clippy are checked separately after the final fixture edits. This is an intermediate backend checkpoint, not feature completion: summary/forecast/capabilities, validated frontend fixtures, final requirements/knowledge reconciliation and the 45-scenario acceptance audit remain required.

Additional acceptance review to resolve before completion: when first_billing_date is explicitly chosen after a late-month closing day, an anchored short-month clamp can put two adjacent scheduled dates in the same billing period (for example January 30 and February 28 with a closing day of 29). Add a focused monthly-period invariant proposal/test before finalizing reporting; preserve full-price expense and exact principal conservation. The default closing-date anchor is unaffected.

### Broad-suite timing fixture correction — exact proposal

The first broad run failed six installment tests at the strict future-date boundary; the immediate isolated rerun passed all eight without a code change. Saved failed fixtures show valid tracked origin/month, so the evidence supports an intermittent cross-clock boundary rather than a deterministic statement/payment regression. The test purchase helper below obtains its valid instant from PostgreSQL, the same clock that judges eligibility, instead of assuming the host and container clocks agree exactly. Explicit old/future rejection tests retain their offsets. This is a test-fixture-only adjustment within the existing installment inventory; production future-purchase rejection is unchanged. Rerun the full suite after applying.

```diff
*** Begin Patch
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/tests/installments.rs
@@
     .unwrap();
     (db, user.id, card.id, category)
 }
-fn purchase(account: i64, category: i64, amount: &str) -> TransactionCreate {
+async fn purchase(pool:&PgPool,account: i64, category: i64, amount: &str) -> TransactionCreate {
+    let transaction_date=sqlx::query_scalar("SELECT clock_timestamp()").fetch_one(pool).await.unwrap();
     TransactionCreate {
         fields: TransactionDraft {
             account_id: account,
@@
             category_id: Some(category),
             adjustment_direction: None,
             amount: amount.parse().unwrap(),
-            transaction_date: Utc::now(),
+            transaction_date,
             description: "Product".into(),
             notes: None,
         },
@@
 async fn full_expense_schedule_and_original_metadata_reconcile(pool: PgPool) {
     let (db, user, card, category) = fixture(pool.clone()).await;
     let svc = Transactions::new(db.clone());
-    let command = purchase(card, category, "12000.00");
+    let command = purchase(&pool,card, category, "12000.00").await;
     let created = svc
         .create_with_plan(user, "purchase", command.clone())
         .await
@@
 async fn over_limit_is_nonblocking_and_concurrent_retry_creates_one_schedule(pool: PgPool) {
     let (db, user, card, category) = fixture(pool.clone()).await;
     let svc = Transactions::new(db.clone());
-    let command = purchase(card, category, "21000");
+    let command = purchase(&pool,card, category, "21000").await;
     let (a, b) = tokio::join!(
         svc.create_with_plan(user, "same", command.clone()),
         svc.create_with_plan(user, "same", command)
@@
     let svc = Transactions::new(db.clone());
     sqlx::raw_sql("CREATE FUNCTION fail_last_installment() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.installment_number=12 THEN RAISE EXCEPTION 'Injected last installment failure'; END IF; RETURN NEW; END $$; CREATE TRIGGER aa_fail_last BEFORE INSERT ON installment FOR EACH ROW EXECUTE FUNCTION fail_last_installment();")
         .execute(&pool).await.unwrap();
-    let command = purchase(card, category, "12000");
+    let command = purchase(&pool,card, category, "12000").await;
     assert_eq!(
         svc.create_with_plan(user, "retry-after-failure", command.clone())
             .await,
@@
     let (db, user, card, category) = fixture(pool.clone()).await;
     let svc = Transactions::new(db.clone());
     let created = svc
-        .create_with_plan(user, "planned", purchase(card, category, "12000"))
+        .create_with_plan(user, "planned", purchase(&pool,card, category, "12000").await)
         .await
         .unwrap();
     let immutable = TransactionError::Card(CardError::ImmutablePurchase);
@@
 async fn invalid_financing_and_dates_never_leave_partial_records(pool: PgPool) {
     let (db, user, card, category) = fixture(pool.clone()).await;
     let svc = Transactions::new(db.clone());
-    let mut stale = purchase(card, category, "12000");
+    let mut stale = purchase(&pool,card, category, "12000").await;
     stale
         .installment_plan
         .as_mut()
@@
         svc.create_with_plan(user, "stale", stale).await,
         Err(TransactionError::Card(CardError::VersionConflict))
     );
-    let mut small = purchase(card, category, "0.01");
+    let mut small = purchase(&pool,card, category, "0.01").await;
     small.installment_plan.as_mut().unwrap().installment_count = 2;
     assert!(svc.create_with_plan(user, "small", small).await.is_err());
-    let mut old = purchase(card, category, "12000");
+    let mut old = purchase(&pool,card, category, "12000").await;
     old.fields.transaction_date = Utc::now() - Duration::days(400);
     assert_eq!(
         svc.create_with_plan(user, "old", old).await,
         Err(TransactionError::Card(CardError::ClosedPeriod))
     );
-    let mut future = purchase(card, category, "12000");
+    let mut future = purchase(&pool,card, category, "12000").await;
     future.fields.transaction_date = Utc::now() + Duration::days(1);
     assert_eq!(
         svc.create_with_plan(user, "future", future).await,
@@
         .await
         .unwrap();
     assert_eq!(
-        svc.create_with_plan(user, "not-card", purchase(cash.id, category, "12000"))
+        svc.create_with_plan(user, "not-card", purchase(&pool,cash.id, category, "12000").await)
             .await,
         Err(TransactionError::InvalidInput)
     );
@@
 #[sqlx::test(migrations = false)]
 async fn database_rejects_incomplete_or_nonconserving_schedules(pool: PgPool) {
     let (db, user, card, category) = fixture(pool.clone()).await;
-    let command = purchase(card, category, "100");
+    let command = purchase(&pool,card, category, "100").await;
     for amounts in [
         vec!["33.34"],
         vec!["33.33", "33.33", "33.33"],
@@
 async fn previews_are_read_only_and_plan_reads_are_paged_and_owner_scoped(pool: PgPool) {
     use spendsense_app::credit_card::{InstallmentPreviewInput, PlanFilter, PlanStatus};
     let (db, user, card, category) = fixture(pool.clone()).await;
-    let command = purchase(card, category, "12000");
+    let command = purchase(&pool,card, category, "12000").await;
     let preview_input = InstallmentPreviewInput {
         account_id: card,
         currency_id: 2,
*** End Patch
```


### Stage 5 targeted verification — 2026-11-15

Seven payment integration tests pass, alongside eight statement and five transfer/reporting regressions. All 38 HTTP tests pass after connecting payment operations. Workspace warnings-denied Clippy passed before the final two payment tests; rerun during final verification. The first payment run exposed two incorrect test assumptions (nonexistent foreign user and preexisting nonzero-balance error precedence); both fixtures/assertions were corrected and rerun successfully. Allocation totals/status and closure checks now use actual saved allocations. Shared transfer creation borrows its caller's transaction, and ordinary transfer receipts retain their existing behavior. Summary/forecast/capabilities and frontend fixtures remain stage 6 work; feature completion is not claimed.

- [x] Extract and verify in-transaction transfer helper.
- [x] Implement guarded immutable allocations and operation-scoped original-result receipts.
- [x] Implement combined payment, existing-payment allocation and bounded discovery/history APIs.
- [x] Verify partial/full/excess/prepayment outcomes, rollback, retry and both transfer-mutation race orders.
- [ ] Complete broad release verification and AC audit after reporting/handoff work.

Documentation-only deviation: add four payment-operation endpoint knowledge pages following the repository naming standard; update statement/domain/storage pages now that allocations are real. These documentation paths extend the final refresh inventory without authorizing new application behavior.

### Stage 5.4 allocation mutation-race and validation tests

Add the following exact tests within statement_payments.rs. One blocks deletion behind an uncommitted allocation; the reverse ordering shrinks a transfer before a waiting allocation rechecks its funds. PostgreSQL blocking PIDs establish both orders. Additional checks exercise active lifecycle, currency precision, immutable same-pair allocation and failed-receipt rollback. These tests complete the outstanding stage 5 lock-order/eligibility coverage without changing public behavior.

```rust

async fn wait_payment_lock(pool:&PgPool,blocker:i32) {
    tokio::time::timeout(std::time::Duration::from_secs(10),async {
        loop {
            let blocked:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)))")
                .bind(blocker).fetch_one(pool).await.unwrap();
            if blocked {break;}tokio::task::yield_now().await;
        }
    }).await.expect("expected payment lock waiter");
}
#[sqlx::test(migrations=false)]
async fn allocation_and_transfer_mutation_serialize_in_both_orders(pool:PgPool) {
    let (db,u,card,c)=fixture(pool.clone()).await;let source=bank(&db,u).await;
    buy(&db,u,"purchase",expense(card,c,300,"2025-01-15T12:00:00-06:00","Regular"),None).await;
    let bill=finish(db.as_ref(),u,card).await;
    let transfer=incoming(&db,u,source,card,100,"incoming-a").await;
    let mut allocating=pool.begin().await.unwrap();
    let pid:i32=sqlx::query_scalar("SELECT pg_backend_pid()").fetch_one(&mut *allocating).await.unwrap();
    sqlx::query("INSERT INTO statement_payment_allocation(statement_id,transfer_id,amount) VALUES($1,$2,100)")
        .bind(bill.id).bind(transfer).execute(&mut *allocating).await.unwrap();
    let deleting={let db=db.clone();tokio::spawn(async move {db.delete_transfer(u,transfer).await})};
    wait_payment_lock(&pool,pid).await;allocating.commit().await.unwrap();
    assert_eq!(deleting.await.unwrap(),Err(TransactionError::Card(CardError::AllocationConflict)));
    let transfer=incoming(&db,u,source,card,100,"incoming-b").await;
    let mut editing=pool.begin().await.unwrap();
    let pid:i32=sqlx::query_scalar("SELECT pg_backend_pid()").fetch_one(&mut *editing).await.unwrap();
    sqlx::query("UPDATE transfer SET source_amount=50,destination_amount=50 WHERE id=$1").bind(transfer).execute(&mut *editing).await.unwrap();
    sqlx::query("UPDATE financial_transaction SET amount=50 WHERE transfer_id=$1").bind(transfer).execute(&mut *editing).await.unwrap();
    let allocation={let db=db.clone();tokio::spawn(async move {db.allocate_payment(u,"waiting",AllocatePayment {statement_id:bill.id,transfer_id:transfer,amount:100.into()}).await})};
    wait_payment_lock(&pool,pid).await;editing.commit().await.unwrap();
    assert_eq!(allocation.await.unwrap(),Err(CardError::AllocationConflict));
    assert_eq!(db.statement(u,bill.id).await.unwrap().allocated_payments,BigDecimal::from(100));
    assert_eq!(db.unallocated_payments(u,card,50,0).await.unwrap().items[0].unallocated_amount,BigDecimal::from(50));
}

#[sqlx::test(migrations=false)]
async fn allocation_revalidates_precision_lifecycle_and_duplicate_pair(pool:PgPool) {
    let (db,u,card,c)=fixture(pool.clone()).await;let source=bank(&db,u).await;
    buy(&db,u,"purchase",expense(card,c,300,"2025-01-15T12:00:00-06:00","Regular"),None).await;
    let bill=finish(db.as_ref(),u,card).await;let transfer=incoming(&db,u,source,card,500,"incoming").await;
    assert_eq!(db.allocate_payment(u,"precision",AllocatePayment {statement_id:bill.id,transfer_id:transfer,amount:"1.001".parse().unwrap()}).await,Err(CardError::AllocationConflict));
    db.change(u,card,AccountChange::SetStatus(AccountStatus::Inactive)).await.unwrap();
    assert_eq!(db.pay_statement(u,"inactive",pay(bill.id,source,1)).await,Err(CardError::LifecycleConflict));
    assert_eq!(db.allocate_payment(u,"inactive",AllocatePayment {statement_id:bill.id,transfer_id:transfer,amount:1.into()}).await,Err(CardError::LifecycleConflict));
    db.change(u,card,AccountChange::SetStatus(AccountStatus::Active)).await.unwrap();
    db.allocate_payment(u,"first",AllocatePayment {statement_id:bill.id,transfer_id:transfer,amount:100.into()}).await.unwrap();
    assert_eq!(db.allocate_payment(u,"another",AllocatePayment {statement_id:bill.id,transfer_id:transfer,amount:100.into()}).await,Err(CardError::AllocationConflict));
    let receipts:i64=sqlx::query_scalar("SELECT count(*) FROM card_operation_receipt").fetch_one(&pool).await.unwrap();assert_eq!(receipts,1);
}
```


### Stage 5.3 routed payment test checkpoint

Add the exact HTTP tests/mocks below for payment and allocation serialization, required valid retry headers, exact partial amounts/status, payment versus allocation credit impact, strict inputs and OpenAPI write security/conflicts. Persistence concurrency and replay use real database tests. Small compile/lint deviation: the positive BigDecimal comparison uses integer 0 directly, avoiding an ambiguous conversion and Clippy cmp_owned without changing behavior.

```diff
*** Begin Patch
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/credit_card.rs
@@
     }
     #[async_trait::async_trait]
     impl CardStore for Store {
+        async fn pay_statement(&self,owner:i64,key:&str,input:PayStatement)->Result<PaymentResult,CardError> {
+            let s=self.statement(owner,input.statement_id).await?;
+            if key=="changed" {return Err(CardError::IdempotencyConflict);}
+            if input.source_account_id==7 {return Err(CardError::InvalidInput);}
+            spendsense_app::transaction::validate_amount(&input.amount,2).map_err(|_|CardError::InvalidInput)?;
+            if s.status!=StatementStatus::Closed||input.amount>3800 {return Err(CardError::AllocationConflict);}
+            Ok(mock_payment(input.amount,true))
+        }
+        async fn allocate_payment(&self,owner:i64,_key:&str,input:AllocatePayment)->Result<PaymentResult,CardError> {
+            let s=self.statement(owner,input.statement_id).await?;
+            if input.transfer_id!=91 {return Err(CardError::NotFound);}
+            if s.status!=StatementStatus::Closed||input.amount>3800 {return Err(CardError::AllocationConflict);}
+            Ok(mock_payment(input.amount,false))
+        }
+        async fn payments(&self,owner:i64,id:i64,limit:i64,offset:i64)->Result<PaymentPage,CardError> {
+            self.statement(owner,id).await?;
+            Ok(PaymentPage {items:if offset==0 {vec![mock_payment(2000.into(),true).allocation]}else{vec![]},limit,offset,has_more:false})
+        }
+        async fn unallocated_payments(&self,owner:i64,id:i64,limit:i64,offset:i64)->Result<UnallocatedPaymentPage,CardError> {
+            self.settings(owner,id).await?;
+            Ok(UnallocatedPaymentPage {items:if offset==0 {vec![UnallocatedPayment {transfer_id:91,source_account_id:8,currency_id:2,destination_amount:5000.into(),allocated_amount:3800.into(),unallocated_amount:1200.into(),transfer_date:chrono::Utc::now()}]}else{vec![]},limit,offset,has_more:false})
+        }
+
         async fn statements(
             &self,
             owner: i64,
@@
         }
         (status, json)
     }
+    fn mock_payment(amount:bigdecimal::BigDecimal,moves:bool)->PaymentResult {
+        let remaining=bigdecimal::BigDecimal::from(3800)-&amount;
+        PaymentResult {allocation:PaymentAllocation {id:601,statement_id:82,transfer_id:91,amount:amount.clone(),created_at:chrono::Utc::now()},statement_total:3800.into(),allocated_payments:amount.clone(),
+            remaining_payment:remaining.clone(),payment_status:if remaining==0 {"paid"}else{"partially_paid"}.into(),
+            credit_impact:credit_impact(Some(&20000.into()),&(-3800).into(),&if moves {bigdecimal::BigDecimal::from(-3800)+amount}else{(-3800).into()})}
+    }
+    async fn payment_request(app:Router,path:&str,body:&str,key:Option<&str>)->(StatusCode,serde_json::Value) {
+        let mut builder=Request::builder().method("POST").uri(path).header("content-type","application/json");
+        if let Some(key)=key {builder=builder.header("Idempotency-Key",key);}
+        let response=app.oneshot(builder.body(Body::from(body.to_owned())).unwrap()).await.unwrap();
+        let status=response.status();let request_id=response.headers()["x-request-id"].to_str().unwrap().to_owned();
+        let v:serde_json::Value=serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes()).unwrap();
+        if !status.is_success() {assert_eq!(v["error"]["request_id"],request_id);} (status,v)
+    }
+    #[tokio::test]
+    async fn payment_routes_validate_keys_and_preserve_exact_operation_results() {
+        let app=app();let path="/v1/statements/82/payments";
+        let body=r#"{"source_account_id":8,"amount":"2000.00","transfer_date":"2025-02-10T12:00:00-06:00","description":" Payment "}"#;
+        let (status,v)=payment_request(app.clone(),path,body,Some("payment")).await;assert_eq!(status,StatusCode::CREATED);
+        assert_eq!(v["data"]["allocation"]["transfer_id"],91);assert_eq!(v["data"]["allocation"]["amount"],"2000");
+        assert_eq!(v["data"]["remaining_payment"],"1800");assert_eq!(v["data"]["payment_status"],"partially_paid");
+        assert_eq!(v["data"]["credit_impact"]["projected_balance"],"-1800");
+        let (status,v)=payment_request(app.clone(),"/v1/statements/82/payment-allocations",r#"{"transfer_id":91,"amount":"2000"}"#,Some("allocate")).await;
+        assert_eq!(status,StatusCode::CREATED);assert_eq!(v["data"]["credit_impact"]["projected_balance"],"-3800");
+        let (status,v)=request(app.clone(),"GET","/v1/accounts/7/unallocated-card-payments?limit=1","").await;
+        assert_eq!(status,StatusCode::OK);assert_eq!(v["data"][0]["unallocated_amount"],"1200");assert_eq!(v["pagination"]["limit"],1);
+        let (status,v)=request(app.clone(),"GET",path,"").await;assert_eq!(status,StatusCode::OK);assert_eq!(v["data"][0]["id"],601);
+        for key in [None,Some("bad key")] {assert_eq!(payment_request(app.clone(),path,body,key).await.0,StatusCode::BAD_REQUEST);}
+        let (status,v)=payment_request(app.clone(),path,body,Some("changed")).await;
+        assert_eq!(status,StatusCode::CONFLICT);assert_eq!(v["error"]["code"],"idempotency_conflict");
+        for body in [r#"{"source_account_id":0,"amount":"1","transfer_date":"2025-01-01T12:00:00Z"}"#,
+            r#"{"source_account_id":8,"amount":"-1","transfer_date":"2025-01-01T12:00:00Z"}"#,
+            r#"{"source_account_id":8,"amount":"1","transfer_date":"2025-01-01T12:00:00"}"#,
+            r#"{"source_account_id":8,"amount":"1","transfer_date":"2025-01-01T12:00:00Z","force":true}"#] {
+            assert_eq!(payment_request(app.clone(),path,body,Some("valid")).await.0,StatusCode::BAD_REQUEST);
+        }
+        assert_eq!(payment_request(app.clone(),"/v1/statements/81/payments",body,Some("valid")).await.0,StatusCode::CONFLICT);
+        for path in ["/v1/statements/82/payments?limit=0","/v1/accounts/7/unallocated-card-payments?offset=-1"] {
+            assert_eq!(request(app.clone(),"GET",path,"").await.0,StatusCode::BAD_REQUEST);
+        }
+        let (_,spec)=request(app.clone(),"GET","/openapi.json","").await;
+        for path in ["/v1/statements/{statementId}/payments","/v1/statements/{statementId}/payment-allocations"] {
+            let op=&spec["paths"][path]["post"];assert_eq!(op["parameters"][1]["name"],"Idempotency-Key");
+            assert_eq!(op["security"],serde_json::json!([{"bearer_auth":[]}]));assert!(op["responses"]["409"].is_object());
+        }
+    }
+
     #[tokio::test]
     async fn statement_routes_preserve_draft_nulls_snapshots_versions_and_errors() {
         let app = app();
*** End Patch
```


### Stage 5.3 payment HTTP checkpoint — ready for implementation

Expose the four inventoried payment operations below. Both writes require Idempotency-Key and return 201 for creation or original-result replay. All amounts use exact decimal strings, timestamps require offsets, query/body fields are strict and lists are bounded. Payment responses contain immutable allocation/transfer identity, original settlement totals/status and original credit impact. Frontend must refetch current statement after replay. Generated API coverage grows to 29 paths and 39 operations. Capabilities remain in stage 6 summary work rather than being inferred from payment error responses. The five new payment persistence tests plus eight statement and five transfer/reporting tests pass before this HTTP patch; routed payment coverage is still required.

```diff
*** Begin Patch
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/credit_card.rs
@@
 
 pub(crate) fn routes() -> Router<Arc<AppState>> {
     Router::new()
+        .route("/v1/statements/{statementId}/payments",get(payments).post(pay_statement))
+        .route("/v1/statements/{statementId}/payment-allocations",post(allocate_payment))
+        .route("/v1/accounts/{accountId}/unallocated-card-payments",get(unallocated_payments))
         .route("/v1/accounts/{accountId}/statements", get(statements))
         .route("/v1/statements/{statementId}", get(statement))
         .route("/v1/statements/{statementId}/items", get(statement_items))
@@
     Ok(Json(DataEnvelope {
         data: result.into(),
     }))
+}
+
+#[derive(Clone,Deserialize,utoipa::ToSchema)]
+#[serde(deny_unknown_fields)]
+pub(crate) struct PayStatementRequest {source_account_id:i64,amount:String,transfer_date:String,description:Option<String>,notes:Option<String>}
+impl PayStatementRequest {
+    fn input(&self,statement_id:i64)->Result<PayStatement,CardError> {
+        if self.source_account_id<=0 {return Err(CardError::InvalidInput);}
+        let amount=parse_money(&self.amount).map_err(|_|CardError::InvalidInput)?;
+        spendsense_app::transaction::validate_amount(&amount,4).map_err(|_|CardError::InvalidInput)?;
+        let description=self.description.as_ref().map(|s|spendsense_app::account::normalize_text(s,300).map_err(|_|CardError::InvalidInput)).transpose()?;
+        if self.notes.as_ref().is_some_and(|n|n.chars().count()>4000||n.contains('\0')) {return Err(CardError::InvalidInput);}
+        Ok(PayStatement {statement_id,source_account_id:self.source_account_id,amount,transfer_date:crate::transaction::date(&self.transfer_date).map_err(|_|CardError::InvalidInput)?,description,notes:self.notes.clone()})
+    }
+}
+impl ValidateInput for PayStatementRequest {fn validate(&self)->Vec<FieldError> {if self.input(1).is_ok(){vec![]}else{invalid_fields()}}}
+#[derive(Clone,Deserialize,utoipa::ToSchema)]
+#[serde(deny_unknown_fields)]
+pub(crate) struct AllocatePaymentRequest {transfer_id:i64,amount:String}
+impl AllocatePaymentRequest {
+    fn input(&self,statement_id:i64)->Result<AllocatePayment,CardError> {
+        if self.transfer_id<=0 {return Err(CardError::InvalidInput);}
+        let amount=parse_money(&self.amount).map_err(|_|CardError::InvalidInput)?;
+        spendsense_app::transaction::validate_amount(&amount,4).map_err(|_|CardError::InvalidInput)?;
+        Ok(AllocatePayment {statement_id,transfer_id:self.transfer_id,amount})
+    }
+}
+impl ValidateInput for AllocatePaymentRequest {fn validate(&self)->Vec<FieldError> {if self.input(1).is_ok(){vec![]}else{invalid_fields()}}}
+#[derive(Serialize,utoipa::ToSchema)]
+pub(crate) struct PaymentAllocationResponse {id:i64,statement_id:i64,transfer_id:i64,amount:String,#[schema(format=DateTime)]created_at:String}
+impl From<PaymentAllocation> for PaymentAllocationResponse {
+    fn from(v:PaymentAllocation)->Self {Self {id:v.id,statement_id:v.statement_id,transfer_id:v.transfer_id,amount:v.amount.normalized().to_plain_string(),created_at:v.created_at.to_rfc3339()}}
+}
+#[derive(Serialize,utoipa::ToSchema)]
+pub(crate) struct PaymentResponse {allocation:PaymentAllocationResponse,statement_total:String,allocated_payments:String,remaining_payment:String,payment_status:String,credit_impact:CreditImpactResponse}
+impl From<PaymentResult> for PaymentResponse {
+    fn from(v:PaymentResult)->Self {Self {allocation:v.allocation.into(),statement_total:v.statement_total.normalized().to_plain_string(),allocated_payments:v.allocated_payments.normalized().to_plain_string(),remaining_payment:v.remaining_payment.normalized().to_plain_string(),payment_status:v.payment_status,credit_impact:v.credit_impact.into()}}
+}
+#[derive(Serialize,utoipa::ToSchema)]
+pub(crate) struct PaymentListEnvelope {data:Vec<PaymentAllocationResponse>,pagination:CardPagination}
+#[derive(Serialize,utoipa::ToSchema)]
+pub(crate) struct UnallocatedPaymentResponse {transfer_id:i64,source_account_id:i64,currency_id:i64,destination_amount:String,allocated_amount:String,unallocated_amount:String,#[schema(format=DateTime)]transfer_date:String}
+impl From<UnallocatedPayment> for UnallocatedPaymentResponse {
+    fn from(v:UnallocatedPayment)->Self {Self {transfer_id:v.transfer_id,source_account_id:v.source_account_id,currency_id:v.currency_id,destination_amount:v.destination_amount.normalized().to_plain_string(),allocated_amount:v.allocated_amount.normalized().to_plain_string(),unallocated_amount:v.unallocated_amount.normalized().to_plain_string(),transfer_date:v.transfer_date.to_rfc3339()}}
+}
+#[derive(Serialize,utoipa::ToSchema)]
+pub(crate) struct UnallocatedPaymentsEnvelope {data:Vec<UnallocatedPaymentResponse>,pagination:CardPagination}
+fn item_page(query:Result<axum::extract::Query<ItemsQuery>,axum::extract::rejection::QueryRejection>,id:RequestId)->Result<(i64,i64),ApiError> {
+    let axum::extract::Query(q)=query.map_err(|_|map_error(CardError::InvalidInput,id.clone()))?;
+    let (limit,offset)=(q.limit.unwrap_or(50),q.offset.unwrap_or(0));
+    if !(1..=100).contains(&limit)||offset<0 {return Err(map_error(CardError::InvalidInput,id));}Ok((limit,offset))
+}
+
+#[utoipa::path(post,path="/v1/statements/{statementId}/payments",tag="Credit cards",security(("bearer_auth"=[])),params(("statementId"=i64,Path,description="Owned resource ID"),("Idempotency-Key"=String,Header,description="Required operation-scoped durable retry key")),
+    request_body=PayStatementRequest,
+    description="Atomically create a same-currency transfer and allocate it to a closed bill. Reject excess over remainder. Key scope is pay_statement; identical retry returns the original snapshot. Refetch the statement for current status.",responses((status=201,description="Operation result",body=DataEnvelope<PaymentResponse>),
+    (status=400,description="invalid_json or validation_error",body=crate::error::ErrorEnvelope),
+    (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
+    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),
+    (status=404,description="not_found",body=crate::error::ErrorEnvelope),
+    (status=409,description="idempotency_conflict, payment_allocation_conflict or card_lifecycle_conflict",body=crate::error::ErrorEnvelope),
+    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
+pub(crate) async fn pay_statement(
+    Extension(cards):Extension<Arc<dyn CardStore>>,Extension(id):Extension<RequestId>,Extension(profile):Extension<AuthenticatedProfile>,Path(raw):Path<String>,
+    headers:axum::http::HeaderMap,ValidatedJson(body):ValidatedJson<PayStatementRequest>,
+)->Result<(StatusCode,Json<DataEnvelope<PaymentResponse>>),ApiError> {
+    let resource=path_id(&raw,id.clone())?;
+    let key=crate::transaction::key(&headers,id.clone())?;
+    let input=body.input(resource).map_err(|e|map_error(e,id.clone()))?;
+    let result=cards.pay_statement(profile.user.id,key,input).await.map_err(|e|map_error(e,id))?;
+    Ok((StatusCode::CREATED,Json(DataEnvelope {data:result.into()})))
+}
+
+#[utoipa::path(post,path="/v1/statements/{statementId}/payment-allocations",tag="Credit cards",security(("bearer_auth"=[])),params(("statementId"=i64,Path,description="Owned resource ID"),("Idempotency-Key"=String,Header,description="Required operation-scoped durable retry key")),
+    request_body=AllocatePaymentRequest,
+    description="Allocate available incoming transfer funds to a closed bill without moving money. Key scope is allocate_payment. One immutable allocation per bill/transfer; identical key replay returns the original snapshot.",responses((status=201,description="Operation result",body=DataEnvelope<PaymentResponse>),
+    (status=400,description="invalid_json or validation_error",body=crate::error::ErrorEnvelope),
+    (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
+    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),
+    (status=404,description="not_found",body=crate::error::ErrorEnvelope),
+    (status=409,description="idempotency_conflict, payment_allocation_conflict or card_lifecycle_conflict",body=crate::error::ErrorEnvelope),
+    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
+pub(crate) async fn allocate_payment(
+    Extension(cards):Extension<Arc<dyn CardStore>>,Extension(id):Extension<RequestId>,Extension(profile):Extension<AuthenticatedProfile>,Path(raw):Path<String>,
+    headers:axum::http::HeaderMap,ValidatedJson(body):ValidatedJson<AllocatePaymentRequest>,
+)->Result<(StatusCode,Json<DataEnvelope<PaymentResponse>>),ApiError> {
+    let resource=path_id(&raw,id.clone())?;
+    let key=crate::transaction::key(&headers,id.clone())?;
+    let input=body.input(resource).map_err(|e|map_error(e,id.clone()))?;
+    let result=cards.allocate_payment(profile.user.id,key,input).await.map_err(|e|map_error(e,id))?;
+    Ok((StatusCode::CREATED,Json(DataEnvelope {data:result.into()})))
+}
+
+#[utoipa::path(get,path="/v1/statements/{statementId}/payments",tag="Credit cards",security(("bearer_auth"=[])),params(("statementId"=i64,Path,description="Owned resource ID"),("limit"=Option<i64>,Query,description="Default 50, max 100"),("offset"=Option<i64>,Query,description="Default 0")),
+    description="List immutable allocations by descending ID, including historical card records. Totals are available on statement detail.",responses((status=200,description="Operation result",body=PaymentListEnvelope),
+    (status=400,description="invalid_json or validation_error",body=crate::error::ErrorEnvelope),
+    (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
+    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),
+    (status=404,description="not_found",body=crate::error::ErrorEnvelope),
+    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
+pub(crate) async fn payments(
+    Extension(cards):Extension<Arc<dyn CardStore>>,Extension(id):Extension<RequestId>,Extension(profile):Extension<AuthenticatedProfile>,Path(raw):Path<String>,
+    query:Result<axum::extract::Query<ItemsQuery>,axum::extract::rejection::QueryRejection>,
+)->Result<Json<PaymentListEnvelope>,ApiError> {
+    let resource=path_id(&raw,id.clone())?;
+    let (limit,offset)=item_page(query,id.clone())?;
+    let page=cards.payments(profile.user.id,resource,limit,offset).await.map_err(|e|map_error(e,id))?;
+    Ok(Json(PaymentListEnvelope {data:page.items.into_iter().map(Into::into).collect(),pagination:CardPagination {limit:page.limit,offset:page.offset,has_more:page.has_more}}))
+}
+
+#[utoipa::path(get,path="/v1/accounts/{accountId}/unallocated-card-payments",tag="Credit cards",security(("bearer_auth"=[])),params(("accountId"=i64,Path,description="Owned resource ID"),("limit"=Option<i64>,Query,description="Default 50, max 100"),("offset"=Option<i64>,Query,description="Default 0")),
+    description="Discover incoming transfer amounts not yet allocated, including prepayments and excess. Funds already changed card credit when recorded; allocation does not move them again.",responses((status=200,description="Operation result",body=UnallocatedPaymentsEnvelope),
+    (status=400,description="invalid_json or validation_error",body=crate::error::ErrorEnvelope),
+    (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
+    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),
+    (status=404,description="not_found",body=crate::error::ErrorEnvelope),
+    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
+pub(crate) async fn unallocated_payments(
+    Extension(cards):Extension<Arc<dyn CardStore>>,Extension(id):Extension<RequestId>,Extension(profile):Extension<AuthenticatedProfile>,Path(raw):Path<String>,
+    query:Result<axum::extract::Query<ItemsQuery>,axum::extract::rejection::QueryRejection>,
+)->Result<Json<UnallocatedPaymentsEnvelope>,ApiError> {
+    let resource=path_id(&raw,id.clone())?;
+    let (limit,offset)=item_page(query,id.clone())?;
+    let page=cards.unallocated_payments(profile.user.id,resource,limit,offset).await.map_err(|e|map_error(e,id))?;
+    Ok(Json(UnallocatedPaymentsEnvelope {data:page.items.into_iter().map(Into::into).collect(),pagination:CardPagination {limit:page.limit,offset:page.offset,has_more:page.has_more}}))
 }
 
 #[cfg(test)]
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/docs.rs
@@
         title = "SpendSense API", version = "0.1.0",
         description = "All API responses carry a server-generated x-request-id header. JSON successes use data; errors use error with code, message, request_id, and optional fields. Unknown routes return 404 not_found; unsupported methods return 405 method_not_allowed. Profile GET/POST allow pending users; Category, reference-data, account, transaction, transfer and dashboard resources enforce 403 profile_required. The API never redirects to onboarding. Use an Auth0 RS256 access token, not an ID token."
     ),
-    paths(crate::credit_card::statements,crate::credit_card::statement,crate::credit_card::statement_items,crate::credit_card::close_statement,crate::credit_card::installment_preview,crate::credit_card::plan_detail,crate::credit_card::plan_list,crate::credit_card::settings,crate::credit_card::update_settings,crate::credit_card::credit_preview,crate::transfer::create,crate::transfer::detail,crate::transfer::update,crate::transfer::delete,crate::dashboard::summary,crate::transaction::list,crate::transaction::create,crate::transaction::detail,crate::transaction::update,crate::transaction::delete,crate::live, crate::ready, crate::profile::get_profile, crate::profile::complete_profile, crate::account::list, crate::account::create, crate::account::detail, crate::account::update, crate::account::deactivate, crate::account::reactivate, crate::account::close, crate::account::add_currency, crate::account::reactivate_currency, crate::account::make_primary, crate::account::deactivate_currency),
+    paths(crate::credit_card::pay_statement,crate::credit_card::allocate_payment,crate::credit_card::payments,crate::credit_card::unallocated_payments,crate::credit_card::statements,crate::credit_card::statement,crate::credit_card::statement_items,crate::credit_card::close_statement,crate::credit_card::installment_preview,crate::credit_card::plan_detail,crate::credit_card::plan_list,crate::credit_card::settings,crate::credit_card::update_settings,crate::credit_card::credit_preview,crate::transfer::create,crate::transfer::detail,crate::transfer::update,crate::transfer::delete,crate::dashboard::summary,crate::transaction::list,crate::transaction::create,crate::transaction::detail,crate::transaction::update,crate::transaction::delete,crate::live, crate::ready, crate::profile::get_profile, crate::profile::complete_profile, crate::account::list, crate::account::create, crate::account::detail, crate::account::update, crate::account::deactivate, crate::account::reactivate, crate::account::close, crate::account::add_currency, crate::account::reactivate_currency, crate::account::make_primary, crate::account::deactivate_currency),
     modifiers(&BearerSecurity),
     tags(
         (name = "Credit cards", description = "Card settings, recorded credit and nonblocking warnings"),
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/lib.rs
@@
         let spec = json(response).await;
         assert_eq!(spec["openapi"], "3.1.0");
         assert_local_references(&spec, &spec);
-        assert_eq!(spec["paths"].as_object().unwrap().len(), 26);
+        assert_eq!(spec["paths"].as_object().unwrap().len(), 29);
         for (path, method, expected) in [
             (
                 "/v1/accounts/{accountId}/installment-preview",
@@
                 .count()
             })
             .sum();
-        assert_eq!(operation_count, 35);
+        assert_eq!(operation_count, 39);
         let account_key = &spec["paths"]["/v1/accounts"]["post"]["parameters"][0];
         assert_eq!(account_key["name"], "Idempotency-Key");
         assert_eq!(account_key["in"], "header");
*** End Patch
```


### Stage 5 test-fixture corrections

The first payment run passed three of five tests. Two assertions need fixture/contract corrections, without changing financial behavior: a write's foreign owner must be an actual provisioned user because receipt user_id has a foreign key; and closing a card with nonzero debt reports the preexisting NonzeroBalance before the future-obligation check. Update those two test assertions and rerun all five tests; neither failed run is recorded as passing.

### Stage 5.4 payment persistence tests — ready for implementation

The exact inventoried test file below verifies partial/full settlement and original snapshot replay, closed-card replay, transfer mutation protection, unallocated prepayments/excess, allocation without money movement, late allocation failure rollback, concurrent retry/overpayment, one transfer competing across bills, incomplete receipts and preservation of future portions. Compile-only correction within the stage 5 statement model: spell the positive allocated comparison as BigDecimal::from(0) because integer .into() is ambiguous for PartialOrd.

```rust
use bigdecimal::BigDecimal;
use chrono::{DateTime, Utc};
use spendsense_app::{
    account::{AccountChange,AccountError,AccountStatus,AccountStore, Accounts, CurrencySetup},
    credit_card::*,
    identity::{CompleteFields, Identity, IdentityStore},
    transaction::*,
    transfer::{TransferDraft, TransferPatch, TransferStore},
};
use spendsense_postgres::Postgres;
use sqlx::PgPool;
use std::sync::Arc;
fn time(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s).unwrap().to_utc()
}
async fn fixture(pool: PgPool) -> (Arc<Postgres>, i64, i64, i64) {
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    let identity = Identity {
        issuer: "https://statements.test/".into(),
        subject: "owner".into(),
    };
    let u = db
        .provision(&identity, "owner@statements.test")
        .await
        .unwrap();
    db.complete(
        &identity,
        &CompleteFields {
            username: "owner".into(),
            first_name: "Card".into(),
            last_name: "Owner".into(),
        },
    )
    .await
    .unwrap();
    let mut tx = pool.begin().await.unwrap();
    let card:i64=sqlx::query_scalar("INSERT INTO account(name,account_type_id,person_id) SELECT 'Historical test card',t.id,p.id FROM account_type t CROSS JOIN person p WHERE t.category='credit' AND p.user_id=$1 AND p.is_self RETURNING account.id")
        .bind(u.id).fetch_one(&mut *tx).await.unwrap();
    sqlx::query(
        "INSERT INTO account_currency(account_id,currency_id,is_primary) VALUES($1,2,true)",
    )
    .bind(card)
    .execute(&mut *tx)
    .await
    .unwrap();
    // Historical origin is fixture-only; production HTTP always starts at actual creation.
    sqlx::query("INSERT INTO credit_card_settings(account_id,credit_limit,closing_day,due_days_after_close,billing_timezone,created_at) VALUES($1,20000,20,20,'America/Mexico_City','2025-01-10T18:00:00Z')")
        .bind(card).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    let category: i64 = sqlx::query_scalar(
        "SELECT id FROM category WHERE type='expense' AND is_system ORDER BY id LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    (db, u.id, card, category)
}
fn filter(card: i64, status: Option<StatementStatus>) -> StatementFilter {
    StatementFilter {
        account_id: card,
        currency_id: Some(2),
        status,
        limit: 100,
        offset: 0,
    }
}
async fn draft(db: &Postgres, user: i64, card: i64) -> Statement {
    db.statements(user, filter(card, Some(StatementStatus::Draft)))
        .await
        .unwrap()
        .items
        .into_iter()
        .next()
        .unwrap()
}
fn expense(card: i64, category: i64, amount: i64, date: &str, label: &str) -> TransactionDraft {
    TransactionDraft {
        account_id: card,
        currency_id: 2,
        kind: TransactionType::Expense,
        category_id: Some(category),
        adjustment_direction: None,
        amount: amount.into(),
        transaction_date: time(date),
        description: label.into(),
        notes: None,
    }
}
async fn buy(
    db: &Arc<Postgres>,
    user: i64,
    key: &str,
    v: TransactionDraft,
    count: Option<u16>,
) -> spendsense_app::transaction::Transaction {
    Transactions::new(db.clone())
        .create_with_plan(
            user,
            key,
            TransactionCreate {
                fields: v,
                installment_plan: count.map(|installment_count| PlanInput {
                    installment_count,
                    first_billing_date: None,
                    expected_settings_version: 1,
                }),
            },
        )
        .await
        .unwrap()
}
async fn finish(db: &Postgres, user: i64, card: i64) -> Statement {
    let s = draft(db, user, card).await;
    db.close_statement(user, s.id, s.version).await.unwrap()
}
async fn bank(db:&Arc<Postgres>,u:i64)->i64 {
    Accounts::new(db.clone()).create(u,"Bank",None,1,&[CurrencySetup::zero(2,true)]).await.unwrap().id
}
fn pay(sid:i64,source:i64,amount:i64)->PayStatement {
    PayStatement {statement_id:sid,source_account_id:source,amount:amount.into(),transfer_date:time("2025-02-10T12:00:00Z"),description:Some("Card payment".into()),notes:None}
}
async fn incoming(db:&Arc<Postgres>,u:i64,source:i64,card:i64,amount:i64,key:&str)->i64 {
    db.create_transfer(u,key,TransferDraft {source_account_id:source,source_currency_id:2,source_amount:amount.into(),destination_account_id:card,
        destination_currency_id:2,destination_amount:amount.into(),exchange_rate:1.into(),transfer_date:time("2025-02-10T12:00:00Z"),description:None,notes:None}).await.unwrap().id
}
async fn balance(db:&Postgres,u:i64,account:i64)->BigDecimal {AccountStore::get(db,u,account).await.unwrap().unwrap().currencies[0].balance.clone()}

#[sqlx::test(migrations=false)]
async fn partial_then_full_payment_replays_original_result_and_allows_settled_closure(pool:PgPool) {
    let (db,u,card,c)=fixture(pool.clone()).await;let source=bank(&db,u).await;
    buy(&db,u,"purchase",expense(card,c,3800,"2025-01-15T12:00:00-06:00","Regular"),None).await;
    let bill=finish(db.as_ref(),u,card).await;
    let first=db.pay_statement(u,"payment-1",pay(bill.id,source,2000)).await.unwrap();
    assert_eq!(first.remaining_payment,BigDecimal::from(1800));assert_eq!(first.payment_status,"partially_paid");
    assert_eq!(first.credit_impact.current_balance,BigDecimal::from(-3800));assert_eq!(first.credit_impact.projected_balance,BigDecimal::from(-1800));
    assert_eq!(balance(db.as_ref(),u,source).await,BigDecimal::from(-2000));
    db.update_settings(u,card,SettingsChange {expected_version:1,credit_limit:NullablePatch::Set(Some(25000.into()))}).await.unwrap();
    let last=db.pay_statement(u,"payment-2",pay(bill.id,source,1800)).await.unwrap();assert_eq!(last.payment_status,"paid");assert_eq!(last.remaining_payment,BigDecimal::from(0));
    assert_eq!(db.pay_statement(u,"payment-1",pay(bill.id,source,2000)).await.unwrap(),first);
    assert_eq!(db.pay_statement(u,"payment-1",pay(bill.id,source,2001)).await,Err(CardError::IdempotencyConflict));
    let current=db.statement(u,bill.id).await.unwrap();assert_eq!(current.allocated_payments,BigDecimal::from(3800));assert!(!current.is_overdue);
    let page=db.payments(u,bill.id,1,0).await.unwrap();assert_eq!(page.items.len(),1);assert!(page.has_more);
    let allocated=first.allocation.transfer_id;
    assert_eq!(db.update_transfer(u,allocated,TransferPatch {description:NullablePatch::Set(Some("Changed".into())),..Default::default()}).await,Err(TransactionError::Card(CardError::AllocationConflict)));
    assert_eq!(db.delete_transfer(u,allocated).await,Err(TransactionError::Card(CardError::AllocationConflict)));
    for query in ["UPDATE transfer SET notes='Changed' WHERE id=$1","UPDATE financial_transaction SET notes='Changed' WHERE transfer_id=$1","DELETE FROM statement_payment_allocation WHERE transfer_id=$1"] {
        assert!(sqlx::query(query).bind(allocated).execute(&pool).await.is_err());
    }
    db.change(u,card,AccountChange::SetStatus(AccountStatus::Closed)).await.unwrap();
    assert_eq!(db.pay_statement(u,"payment-1",pay(bill.id,source,2000)).await.unwrap(),first);
    let counts:(i64,i64)=sqlx::query_as("SELECT (SELECT count(*) FROM transfer),(SELECT count(*) FROM financial_transaction WHERE transfer_id IS NOT NULL)").fetch_one(&pool).await.unwrap();assert_eq!(counts,(2,4));
}

#[sqlx::test(migrations=false)]
async fn prepayment_allocation_moves_no_money_and_excess_remains_visible(pool:PgPool) {
    let (db,u,card,c)=fixture(pool.clone()).await;let source=bank(&db,u).await;
    buy(&db,u,"purchase",expense(card,c,3800,"2025-01-15T12:00:00-06:00","Regular"),None).await;
    let pending=draft(db.as_ref(),u,card).await;
    let transfer=incoming(&db,u,source,card,5000,"prepay").await;
    let before=balance(db.as_ref(),u,card).await;assert_eq!(before,BigDecimal::from(1200));
    let available=db.unallocated_payments(u,card,50,0).await.unwrap();assert_eq!(available.items[0].unallocated_amount,BigDecimal::from(5000));
    assert_eq!(db.allocate_payment(u,"early",AllocatePayment {statement_id:pending.id,transfer_id:transfer,amount:1000.into()}).await,Err(CardError::AllocationConflict));
    let bill=finish(db.as_ref(),u,card).await;
    let result=db.allocate_payment(u,"allocate",AllocatePayment {statement_id:bill.id,transfer_id:transfer,amount:3800.into()}).await.unwrap();
    assert_eq!(result.payment_status,"paid");assert_eq!(result.credit_impact.current_balance,result.credit_impact.projected_balance);
    assert_eq!(balance(db.as_ref(),u,card).await,before);assert_eq!(balance(db.as_ref(),u,source).await,BigDecimal::from(-5000));
    assert_eq!(db.unallocated_payments(u,card,50,0).await.unwrap().items[0].unallocated_amount,BigDecimal::from(1200));
    assert_eq!(db.allocate_payment(u,"allocate",AllocatePayment {statement_id:bill.id,transfer_id:transfer,amount:3800.into()}).await.unwrap(),result);
    assert_eq!(db.payments(u+10000,bill.id,50,0).await.unwrap_err(),CardError::NotFound);
    assert_eq!(db.unallocated_payments(u+10000,card,50,0).await.unwrap_err(),CardError::NotFound);
    assert_eq!(db.allocate_payment(u+10000,"foreign",AllocatePayment {statement_id:bill.id,transfer_id:transfer,amount:1.into()}).await,Err(CardError::NotFound));
}

#[sqlx::test(migrations=false)]
async fn combined_payment_failure_rolls_back_transfer_movements_receipt_and_allocation(pool:PgPool) {
    let (db,u,card,c)=fixture(pool.clone()).await;let source=bank(&db,u).await;
    buy(&db,u,"purchase",expense(card,c,100,"2025-01-15T12:00:00-06:00","Regular"),None).await;
    let bill=finish(db.as_ref(),u,card).await;
    sqlx::raw_sql("CREATE FUNCTION fail_test_allocation() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'Injected allocation failure'; END $$; CREATE TRIGGER zz_fail_allocation BEFORE INSERT ON statement_payment_allocation FOR EACH ROW EXECUTE FUNCTION fail_test_allocation();").execute(&pool).await.unwrap();
    assert_eq!(db.pay_statement(u,"fail",pay(bill.id,source,100)).await,Err(CardError::Storage));
    let counts:(i64,i64,i64,i64)=sqlx::query_as("SELECT (SELECT count(*) FROM transfer),(SELECT count(*) FROM financial_transaction WHERE transfer_id IS NOT NULL),(SELECT count(*) FROM card_operation_receipt),(SELECT count(*) FROM statement_payment_allocation)").fetch_one(&pool).await.unwrap();assert_eq!(counts,(0,0,0,0));
    assert_eq!(balance(db.as_ref(),u,card).await,BigDecimal::from(-100));assert_eq!(balance(db.as_ref(),u,source).await,BigDecimal::from(0));
    sqlx::query("DROP TRIGGER zz_fail_allocation ON statement_payment_allocation").execute(&pool).await.unwrap();
    assert_eq!(db.pay_statement(u,"excess",pay(bill.id,source,101)).await,Err(CardError::AllocationConflict));
    assert_eq!(db.pay_statement(u,"fail",pay(bill.id,source,100)).await.unwrap().payment_status,"paid");
}

#[sqlx::test(migrations=false)]
async fn concurrent_payment_retries_create_one_transfer_and_competing_funds_cannot_overpay(pool:PgPool) {
    let (db,u,card,c)=fixture(pool.clone()).await;let source=bank(&db,u).await;
    buy(&db,u,"purchase",expense(card,c,200,"2025-01-15T12:00:00-06:00","Regular"),None).await;
    let bill=finish(db.as_ref(),u,card).await;
    let (a,b)=tokio::join!(db.pay_statement(u,"same",pay(bill.id,source,100)),db.pay_statement(u,"same",pay(bill.id,source,100)));
    assert_eq!(a.unwrap(),b.unwrap());
    let (a,b)=tokio::join!(db.pay_statement(u,"finish-a",pay(bill.id,source,100)),db.pay_statement(u,"finish-b",pay(bill.id,source,100)));
    assert_eq!(usize::from(a.is_ok())+usize::from(b.is_ok()),1);
    assert_eq!(db.statement(u,bill.id).await.unwrap().allocated_payments,BigDecimal::from(200));
    let count:i64=sqlx::query_scalar("SELECT count(*) FROM transfer").fetch_one(&pool).await.unwrap();assert_eq!(count,2);
}

#[sqlx::test(migrations=false)]
async fn one_transfer_cannot_overfund_two_bills_and_future_schedule_survives_payment(pool:PgPool) {
    let (db,u,card,c)=fixture(pool.clone()).await;let source=bank(&db,u).await;
    let purchase=buy(&db,u,"purchase",expense(card,c,300,"2025-01-15T12:00:00-06:00","Installments"),Some(3)).await;
    let first=finish(db.as_ref(),u,card).await;let second=finish(db.as_ref(),u,card).await;
    let transfer=incoming(&db,u,source,card,100,"existing").await;
    let (a,b)=tokio::join!(db.allocate_payment(u,"a",AllocatePayment {statement_id:first.id,transfer_id:transfer,amount:100.into()}),
        db.allocate_payment(u,"b",AllocatePayment {statement_id:second.id,transfer_id:transfer,amount:100.into()}));
    assert_eq!(usize::from(a.is_ok())+usize::from(b.is_ok()),1);
    assert_eq!(db.get_plan(u,purchase.installment_plan.unwrap().id).await.unwrap().installments.len(),3);
    assert_eq!(balance(db.as_ref(),u,card).await,BigDecimal::from(-200));
    assert_eq!(db.change(u,card,AccountChange::SetStatus(AccountStatus::Closed)).await,Err(AccountError::CardObligations));
    let failed=sqlx::query("INSERT INTO card_operation_receipt(user_id,operation,key,request) VALUES($1,'pay_statement','unfinished','{}')").bind(u).execute(&pool).await.unwrap_err();
    assert_eq!(failed.as_database_error().and_then(|e|e.constraint()),Some("card_operation_incomplete"));
    let paid_statement=if a.is_ok(){first.id}else{second.id};
    assert!(sqlx::query("INSERT INTO statement_payment_allocation(statement_id,transfer_id,amount) VALUES($1,$2,1)").bind(paid_statement).bind(transfer).execute(&pool).await.is_err());
}
```


### Stage 5.1–5.2 persistence checkpoint — ready for implementation

The exact code below supersedes stage 5 schema/port/receipt skeletons. It adds operation-scoped primitive response snapshots, atomic same-currency pay-and-allocate using the verified transfer helper, existing-transfer allocation with transfer→sorted parents→statement locks, bounded allocation/unallocated lists, guarded immutable allocations and allocated transfers, and derived remaining/payment status in existing statement reads. Repeated allocation to the same statement/transfer pair is rejected except identical key replay; no amendment or reversal is introduced. A combined payment rejects excess over the closed bill, while an ordinary incoming transfer may leave excess unallocated. Existing allocation changes no ledger rows. Card closure compares billed amounts against allocations. Application model types carry exact BigDecimal values; HTTP will separately encode decimal strings. No new dependency or route is introduced in this persistence checkpoint. Integration tests and payment HTTP remain required before release.

```diff
*** Begin Patch
*** Add File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/migrations/20261115000002_statement_payments.sql
+CREATE TABLE statement_payment_allocation (
+    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
+    statement_id BIGINT NOT NULL REFERENCES credit_card_statement(id),
+    transfer_id BIGINT NOT NULL REFERENCES transfer(id),
+    amount NUMERIC(19,4) NOT NULL CHECK(amount>0 AND amount<1000000000000000),
+    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
+    UNIQUE(statement_id,transfer_id)
+);
+CREATE INDEX statement_payment_transfer_idx ON statement_payment_allocation(transfer_id);
+CREATE TABLE card_operation_receipt (
+    user_id BIGINT NOT NULL REFERENCES app_user(id),
+    operation TEXT NOT NULL CHECK(operation IN ('pay_statement','allocate_payment')),
+    key VARCHAR(128) NOT NULL CHECK(length(key)>0 AND key ~ '^[A-Za-z0-9_.:-]+$'),
+    request JSONB NOT NULL,
+    allocation_id BIGINT REFERENCES statement_payment_allocation(id),
+    snapshot JSONB,
+    PRIMARY KEY(user_id,operation,key),
+    CHECK((allocation_id IS NULL)=(snapshot IS NULL))
+);
+CREATE FUNCTION guard_completed_card_operation() RETURNS trigger LANGUAGE plpgsql AS $$
+BEGIN
+    IF EXISTS(SELECT 1 FROM card_operation_receipt WHERE user_id=NEW.user_id AND operation=NEW.operation AND key=NEW.key
+        AND (allocation_id IS NULL OR snapshot IS NULL)) THEN
+        RAISE EXCEPTION 'Incomplete card operation' USING ERRCODE='23514',CONSTRAINT='card_operation_incomplete';
+    END IF;
+    RETURN NULL;
+END $$;
+CREATE CONSTRAINT TRIGGER card_operation_complete AFTER INSERT OR UPDATE ON card_operation_receipt
+    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION guard_completed_card_operation();
+
+CREATE FUNCTION guard_statement_allocation() RETURNS trigger LANGUAGE plpgsql AS $$
+DECLARE t transfer%ROWTYPE; s credit_card_statement%ROWTYPE; places SMALLINT; paid NUMERIC; billed NUMERIC;
+BEGIN
+    IF TG_OP<>'INSERT' THEN
+        RAISE EXCEPTION 'Allocations are immutable' USING ERRCODE='23514',CONSTRAINT='card_allocation_conflict';
+    END IF;
+    -- Follow existing-transfer mutation order, including for direct SQL callers.
+    SELECT * INTO t FROM transfer WHERE id=NEW.transfer_id FOR UPDATE;
+    IF NOT FOUND THEN RAISE EXCEPTION 'Missing payment' USING ERRCODE='23514',CONSTRAINT='card_allocation_conflict'; END IF;
+    PERFORM 1 FROM account WHERE id IN (t.source_account_id,t.destination_account_id) ORDER BY id FOR UPDATE;
+    SELECT * INTO s FROM credit_card_statement WHERE id=NEW.statement_id FOR UPDATE;
+    IF NOT FOUND OR s.status<>'closed' OR t.deleted_at IS NOT NULL OR t.destination_account_id<>s.account_id
+        OR t.destination_currency_id<>s.currency_id OR t.source_transaction_id IS NULL OR t.destination_transaction_id IS NULL
+        OR NOT EXISTS(SELECT 1 FROM account a JOIN person p ON p.id=a.person_id JOIN credit_card_settings cc ON cc.account_id=a.id
+            WHERE a.id=s.account_id AND a.status='active' AND a.deleted_at IS NULL AND p.deleted_at IS NULL AND p.user_id=t.user_id)
+        OR NOT EXISTS(SELECT 1 FROM account a JOIN person p ON p.id=a.person_id WHERE a.id=t.source_account_id
+            AND a.status='active' AND a.deleted_at IS NULL AND p.deleted_at IS NULL AND p.user_id=t.user_id)
+        OR NOT EXISTS(SELECT 1 FROM account_currency WHERE account_id=s.account_id AND currency_id=s.currency_id AND status='active' AND deleted_at IS NULL)
+        OR NOT EXISTS(SELECT 1 FROM account_currency WHERE account_id=t.source_account_id AND currency_id=t.source_currency_id AND status='active' AND deleted_at IS NULL) THEN
+        RAISE EXCEPTION 'Payment cannot fund this bill' USING ERRCODE='23514',CONSTRAINT='card_allocation_conflict';
+    END IF;
+    SELECT decimal_places INTO places FROM currency WHERE id=s.currency_id;
+    SELECT COALESCE(sum(amount),0) INTO paid FROM statement_payment_allocation WHERE transfer_id=t.id;
+    IF NEW.amount<>trunc(NEW.amount,places) OR NEW.amount+paid>t.destination_amount THEN
+        RAISE EXCEPTION 'Payment availability exceeded' USING ERRCODE='23514',CONSTRAINT='card_allocation_conflict';
+    END IF;
+    SELECT COALESCE(sum(amount),0) INTO paid FROM statement_payment_allocation WHERE statement_id=s.id;
+    SELECT COALESCE(sum(billed_amount),0) INTO billed FROM credit_card_statement_item WHERE statement_id=s.id;
+    IF NEW.amount+paid>billed THEN
+        RAISE EXCEPTION 'Bill availability exceeded' USING ERRCODE='23514',CONSTRAINT='card_allocation_conflict';
+    END IF;
+    RETURN NEW;
+END $$;
+CREATE TRIGGER statement_allocation_write BEFORE INSERT OR UPDATE OR DELETE ON statement_payment_allocation
+    FOR EACH ROW EXECUTE FUNCTION guard_statement_allocation();
+
+CREATE FUNCTION guard_allocated_transfer() RETURNS trigger LANGUAGE plpgsql AS $$
+DECLARE tid BIGINT;
+BEGIN
+    IF TG_TABLE_NAME='transfer' THEN tid:=OLD.id;
+    ELSE tid:=OLD.transfer_id; END IF;
+    IF tid IS NOT NULL AND EXISTS(SELECT 1 FROM statement_payment_allocation WHERE transfer_id=tid) THEN
+        RAISE EXCEPTION 'Allocated payments cannot be changed' USING ERRCODE='23514',CONSTRAINT='card_allocated_transfer_immutable';
+    END IF;
+    IF TG_OP='DELETE' THEN RETURN OLD; ELSE RETURN NEW; END IF;
+END $$;
+CREATE TRIGGER zzzz_allocated_transfer BEFORE UPDATE OR DELETE ON transfer FOR EACH ROW EXECUTE FUNCTION guard_allocated_transfer();
+CREATE TRIGGER zzzz_allocated_movement BEFORE UPDATE OR DELETE ON financial_transaction FOR EACH ROW EXECUTE FUNCTION guard_allocated_transfer();
+
+CREATE OR REPLACE FUNCTION card_has_obligations(aid BIGINT) RETURNS BOOLEAN LANGUAGE SQL STABLE AS $$
+    SELECT EXISTS(SELECT 1 FROM account_currency ac WHERE ac.account_id=aid AND
+        COALESCE((SELECT SUM(CASE WHEN ft.type='transfer_in' THEN ft.amount ELSE -ft.amount END)
+            FROM financial_transaction ft WHERE ft.account_id=aid AND ft.currency_id=ac.currency_id AND ft.deleted_at IS NULL),0)<>0)
+    OR EXISTS(SELECT 1 FROM installment i JOIN installment_plan p ON p.id=i.installment_plan_id
+        JOIN financial_transaction ft ON ft.id=p.purchase_transaction_id WHERE ft.account_id=aid
+        AND NOT EXISTS(SELECT 1 FROM credit_card_statement_item bi JOIN credit_card_statement s ON s.id=bi.statement_id AND s.status='closed' WHERE bi.installment_id=i.id))
+    OR EXISTS(SELECT 1 FROM financial_transaction ft WHERE ft.account_id=aid AND ft.type='expense' AND ft.deleted_at IS NULL
+        AND NOT EXISTS(SELECT 1 FROM installment_plan p WHERE p.purchase_transaction_id=ft.id)
+        AND NOT EXISTS(SELECT 1 FROM credit_card_statement_item bi JOIN credit_card_statement s ON s.id=bi.statement_id AND s.status='closed' WHERE bi.transaction_id=ft.id))
+    OR EXISTS(SELECT 1 FROM credit_card_statement s WHERE s.account_id=aid AND s.status='closed'
+        AND COALESCE((SELECT SUM(billed_amount) FROM credit_card_statement_item WHERE statement_id=s.id),0)
+            >COALESCE((SELECT SUM(amount) FROM statement_payment_allocation WHERE statement_id=s.id),0));
+$$;
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-app/src/credit_card.rs
@@
     ClosedPeriod,
     ImmutablePurchase,
     AllocationConflict,
+    IdempotencyConflict,
     LifecycleConflict,
     Storage,
     StatementVersionConflict,
@@
 
 #[async_trait::async_trait]
 pub trait CardStore: Send + Sync {
+    async fn pay_statement(&self,_owner:i64,_key:&str,_input:PayStatement)->Result<PaymentResult,CardError> {Err(CardError::Storage)}
+    async fn allocate_payment(&self,_owner:i64,_key:&str,_input:AllocatePayment)->Result<PaymentResult,CardError> {Err(CardError::Storage)}
+    async fn payments(&self,_owner:i64,_statement:i64,_limit:i64,_offset:i64)->Result<PaymentPage,CardError> {Err(CardError::Storage)}
+    async fn unallocated_payments(&self,_owner:i64,_account:i64,_limit:i64,_offset:i64)->Result<UnallocatedPaymentPage,CardError> {Err(CardError::Storage)}
+
     async fn statements(
         &self,
         _owner: i64,
@@
     pub offset: i64,
     pub has_more: bool,
 }
+
+#[derive(Clone,Debug)]
+pub struct PayStatement {
+    pub statement_id:i64,pub source_account_id:i64,pub amount:BigDecimal,
+    pub transfer_date:chrono::DateTime<chrono::Utc>,pub description:Option<String>,pub notes:Option<String>,
+}
+#[derive(Clone,Debug)]
+pub struct AllocatePayment { pub statement_id:i64,pub transfer_id:i64,pub amount:BigDecimal }
+#[derive(Clone,Debug,PartialEq,Eq)]
+pub struct PaymentAllocation {
+    pub id:i64,pub statement_id:i64,pub transfer_id:i64,pub amount:BigDecimal,pub created_at:chrono::DateTime<chrono::Utc>,
+}
+#[derive(Clone,Debug,PartialEq,Eq)]
+pub struct PaymentResult {
+    pub allocation:PaymentAllocation,pub statement_total:BigDecimal,pub allocated_payments:BigDecimal,
+    pub remaining_payment:BigDecimal,pub payment_status:String,pub credit_impact:CreditImpact,
+}
+#[derive(Clone,Debug)]
+pub struct PaymentPage { pub items:Vec<PaymentAllocation>,pub limit:i64,pub offset:i64,pub has_more:bool }
+#[derive(Clone,Debug)]
+pub struct UnallocatedPayment {
+    pub transfer_id:i64,pub source_account_id:i64,pub currency_id:i64,pub destination_amount:BigDecimal,
+    pub allocated_amount:BigDecimal,pub unallocated_amount:BigDecimal,pub transfer_date:chrono::DateTime<chrono::Utc>,
+}
+#[derive(Clone,Debug)]
+pub struct UnallocatedPaymentPage {pub items:Vec<UnallocatedPayment>,pub limit:i64,pub offset:i64,pub has_more:bool}
 
 #[cfg(test)]
 mod tests {
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/src/credit_card.rs
@@
 
 pub(crate) fn storage(e: sqlx::Error) -> CardError {
     match e.as_database_error().and_then(|e| e.constraint()) {
+        Some("card_allocation_conflict" | "card_allocated_transfer_immutable" | "statement_payment_allocation_statement_id_transfer_id_key") => CardError::AllocationConflict,
         Some("card_statement_not_ready") => CardError::StatementNotReady,
         Some("card_statement_immutable") => CardError::LifecycleConflict,
         Some("card_statement_integrity") => CardError::InvalidInput,
@@
 
 #[async_trait]
 impl CardStore for Postgres {
+    async fn pay_statement(&self,owner:i64,key:&str,mut input:PayStatement)->Result<PaymentResult,CardError> {
+        payment_input(key,input.statement_id,&input.amount)?;
+        if input.source_account_id<=0 {return Err(CardError::InvalidInput);}
+        input.description=input.description.map(|s|spendsense_app::account::normalize_text(&s,300).map_err(|_|CardError::InvalidInput)).transpose()?;
+        if input.notes.as_ref().is_some_and(|n|n.chars().count()>4000||n.contains('\0')) {return Err(CardError::InvalidInput);}
+        let request=serde_json::json!({"statement_id":input.statement_id,"source_account_id":input.source_account_id,
+            "amount":input.amount.normalized().to_plain_string(),"transfer_date":input.transfer_date.to_rfc3339(),"description":input.description,"notes":input.notes});
+        let mut tx=self.pool.begin().await.map_err(storage)?;
+        if let Some(result)=reserve_payment(&mut tx,owner,"pay_statement",key,&request).await? {tx.commit().await.map_err(storage)?;return Ok(result);}
+        let discovered=read_statement(&mut tx,owner,input.statement_id).await?;
+        if discovered.account_id==input.source_account_id {return Err(CardError::InvalidInput);}
+        crate::transaction::lock_accounts(&mut tx,owner,&[input.source_account_id,discovered.account_id]).await.map_err(payment_error)?;
+        lock_payment_statement(&mut tx,input.statement_id).await?;
+        let s=read_statement(&mut tx,owner,input.statement_id).await?;
+        if s.status!=StatementStatus::Closed||s.remaining_payment.as_ref().is_none_or(|r|&input.amount>r) {return Err(CardError::AllocationConflict);}
+        let before=card_balance(&mut tx,s.account_id,s.currency_id).await?;
+        let v=spendsense_app::transfer::TransferDraft {source_account_id:input.source_account_id,source_currency_id:s.currency_id,source_amount:input.amount.clone(),
+            destination_account_id:s.account_id,destination_currency_id:s.currency_id,destination_amount:input.amount.clone(),exchange_rate:1.into(),
+            transfer_date:input.transfer_date,description:input.description,notes:input.notes}.normalize().map_err(payment_error)?;
+        let transfer=crate::transfer::insert_transfer_locked(&mut tx,owner,&v).await.map_err(payment_error)?;
+        let result=insert_allocation(&mut tx,owner,input.statement_id,transfer.id,&input.amount,&before).await?;
+        save_payment(&mut tx,owner,"pay_statement",key,&result).await?;
+        tx.commit().await.map_err(storage)?;Ok(result)
+    }
+    async fn allocate_payment(&self,owner:i64,key:&str,input:AllocatePayment)->Result<PaymentResult,CardError> {
+        payment_input(key,input.statement_id,&input.amount)?;
+        if input.transfer_id<=0 {return Err(CardError::InvalidInput);}
+        let request=serde_json::json!({"statement_id":input.statement_id,"transfer_id":input.transfer_id,"amount":input.amount.normalized().to_plain_string()});
+        let mut tx=self.pool.begin().await.map_err(storage)?;
+        if let Some(result)=reserve_payment(&mut tx,owner,"allocate_payment",key,&request).await? {tx.commit().await.map_err(storage)?;return Ok(result);}
+        let positions:Option<(i64,i64)>=sqlx::query_as("SELECT source_account_id,destination_account_id FROM transfer WHERE id=$2 AND user_id=$1 AND deleted_at IS NULL FOR UPDATE")
+            .bind(owner).bind(input.transfer_id).fetch_optional(&mut *tx).await.map_err(storage)?;
+        let (source,destination)=positions.ok_or(CardError::NotFound)?;
+        crate::transaction::lock_accounts(&mut tx,owner,&[source,destination]).await.map_err(payment_error)?;
+        lock_payment_statement(&mut tx,input.statement_id).await?;
+        let s=read_statement(&mut tx,owner,input.statement_id).await?;
+        if s.account_id!=destination {return Err(CardError::AllocationConflict);}
+        let before=card_balance(&mut tx,s.account_id,s.currency_id).await?;
+        let result=insert_allocation(&mut tx,owner,s.id,input.transfer_id,&input.amount,&before).await?;
+        save_payment(&mut tx,owner,"allocate_payment",key,&result).await?;
+        tx.commit().await.map_err(storage)?;Ok(result)
+    }
+    async fn payments(&self,owner:i64,id:i64,limit:i64,offset:i64)->Result<PaymentPage,CardError> {
+        payment_page(limit,offset)?;
+        let mut tx=self.pool.begin().await.map_err(storage)?;
+        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY").execute(&mut *tx).await.map_err(storage)?;
+        read_statement(&mut tx,owner,id).await?;
+        let mut rows:Vec<(i64,i64,i64,BigDecimal,chrono::DateTime<chrono::Utc>)>=sqlx::query_as("SELECT id,statement_id,transfer_id,amount,created_at FROM statement_payment_allocation WHERE statement_id=$1 ORDER BY id DESC LIMIT $2 OFFSET $3")
+            .bind(id).bind(limit+1).bind(offset).fetch_all(&mut *tx).await.map_err(storage)?;
+        let has_more=rows.len()>limit as usize;rows.truncate(limit as usize);
+        let items=rows.into_iter().map(|(id,statement_id,transfer_id,amount,created_at)|PaymentAllocation {id,statement_id,transfer_id,amount,created_at}).collect();
+        tx.commit().await.map_err(storage)?;Ok(PaymentPage {items,limit,offset,has_more})
+    }
+    async fn unallocated_payments(&self,owner:i64,account:i64,limit:i64,offset:i64)->Result<UnallocatedPaymentPage,CardError> {
+        payment_page(limit,offset)?;
+        let mut tx=self.pool.begin().await.map_err(storage)?;
+        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY").execute(&mut *tx).await.map_err(storage)?;
+        read_settings(&mut tx,owner,account).await?;
+        let mut rows:Vec<(i64,i64,i64,BigDecimal,BigDecimal,chrono::DateTime<chrono::Utc>)>=sqlx::query_as("SELECT t.id,t.source_account_id,t.destination_currency_id,t.destination_amount,COALESCE(a.paid,0),t.transfer_date FROM transfer t LEFT JOIN LATERAL (SELECT SUM(amount) AS paid FROM statement_payment_allocation WHERE transfer_id=t.id) a ON true WHERE t.user_id=$1 AND t.destination_account_id=$2 AND t.deleted_at IS NULL AND t.destination_amount>COALESCE(a.paid,0) ORDER BY t.id DESC LIMIT $3 OFFSET $4")
+            .bind(owner).bind(account).bind(limit+1).bind(offset).fetch_all(&mut *tx).await.map_err(storage)?;
+        let has_more=rows.len()>limit as usize;rows.truncate(limit as usize);
+        let items=rows.into_iter().map(|(transfer_id,source_account_id,currency_id,destination_amount,allocated_amount,transfer_date)|UnallocatedPayment {
+            unallocated_amount:&destination_amount-&allocated_amount,transfer_id,source_account_id,currency_id,destination_amount,allocated_amount,transfer_date }).collect();
+        tx.commit().await.map_err(storage)?;Ok(UnallocatedPaymentPage {items,limit,offset,has_more})
+    }
+
     async fn statements(
         &self,
         owner: i64,
@@
     version: i64,
     closed_at: Option<chrono::DateTime<chrono::Utc>>,
     statement_total: BigDecimal,
+    allocated_payments: BigDecimal,
     item_count: i64,
     local_today: chrono::NaiveDate,
     account_status: String,
@@
             due_date: self.due_date,
         };
         let remaining_payment =
-            (status == StatementStatus::Closed).then(|| self.statement_total.clone().max(0.into()));
+            (status == StatementStatus::Closed).then(|| (&self.statement_total-&self.allocated_payments).max(0.into()));
         let payment_status = remaining_payment.as_ref().map(|r| {
             if r == &BigDecimal::from(0) {
                 "paid".into()
+            } else if self.allocated_payments>0.into() {
+                "partially_paid".into()
             } else {
                 "unpaid".into()
             }
@@
             version: self.version,
             closed_at: self.closed_at,
             statement_total: self.statement_total,
-            allocated_payments: 0.into(),
+            allocated_payments: self.allocated_payments,
             remaining_payment,
             payment_status,
             is_overdue,
@@
 }
 const STATEMENT_FIELDS:&str="s.*,c.code AS currency_code,a.status AS account_status,
     (clock_timestamp() AT TIME ZONE s.billing_timezone)::date AS local_today,clock_timestamp() AS calculated_at,
+    COALESCE((SELECT SUM(amount) FROM statement_payment_allocation WHERE statement_id=s.id),0) AS allocated_payments,
     CASE WHEN s.status='closed' THEN COALESCE((SELECT SUM(billed_amount) FROM credit_card_statement_item WHERE statement_id=s.id),0)
         ELSE COALESCE((SELECT SUM(billed_amount) FROM card_statement_sources(s.id)),0) END AS statement_total,
     CASE WHEN s.status='closed' THEN (SELECT count(*) FROM credit_card_statement_item WHERE statement_id=s.id)
@@
         })
     }
 }
+
+fn payment_error(e:spendsense_app::transaction::TransactionError)->CardError {
+    use spendsense_app::transaction::TransactionError as E;
+    match e {E::Card(e)=>e,E::Storage=>CardError::Storage,E::NotFound=>CardError::NotFound,
+        E::InvalidInput|E::InvalidCategory=>CardError::InvalidInput,E::IdempotencyConflict=>CardError::IdempotencyConflict,
+        _=>CardError::LifecycleConflict}
+}
+fn payment_page(limit:i64,offset:i64)->Result<(),CardError> {
+    if !(1..=100).contains(&limit)||offset<0 {Err(CardError::InvalidInput)}else{Ok(())}
+}
+fn payment_input(key:&str,id:i64,amount:&BigDecimal)->Result<(),CardError> {
+    spendsense_app::transaction::validate_key(key).map_err(payment_error)?;
+    spendsense_app::transaction::validate_amount(amount,4).map_err(payment_error)?;
+    if id<=0 {return Err(CardError::InvalidInput);}Ok(())
+}
+async fn lock_payment_statement(tx:&mut Transaction<'_,Pg>,id:i64)->Result<(),CardError> {
+    sqlx::query("SELECT id FROM credit_card_statement WHERE id=$1 FOR UPDATE").bind(id).execute(&mut **tx).await.map_err(storage)?;Ok(())
+}
+async fn card_balance(tx:&mut Transaction<'_,Pg>,account:i64,currency:i64)->Result<BigDecimal,CardError> {
+    sqlx::query_scalar("SELECT COALESCE(SUM(CASE WHEN type='transfer_in' THEN amount ELSE -amount END),0) FROM financial_transaction WHERE account_id=$1 AND currency_id=$2 AND deleted_at IS NULL")
+        .bind(account).bind(currency).fetch_one(&mut **tx).await.map_err(storage)
+}
+// Stable primitive snapshot values preserve the original result independently of later payments/limits.
+type PaymentSnapshot=(i64,i64,i64,String,String,String,String,String,String,Option<String>,String,String);
+fn payment_snapshot(r:&PaymentResult)->PaymentSnapshot {
+    (r.allocation.id,r.allocation.statement_id,r.allocation.transfer_id,r.allocation.amount.normalized().to_plain_string(),r.allocation.created_at.to_rfc3339(),
+        r.statement_total.normalized().to_plain_string(),r.allocated_payments.normalized().to_plain_string(),r.remaining_payment.normalized().to_plain_string(),r.payment_status.clone(),
+        r.credit_impact.credit_limit.as_ref().map(|n|n.normalized().to_plain_string()),r.credit_impact.current_balance.normalized().to_plain_string(),r.credit_impact.projected_balance.normalized().to_plain_string())
+}
+fn decode_payment(value:serde_json::Value)->Result<PaymentResult,CardError> {
+    let (id,statement_id,transfer_id,amount,created_at,total,allocated,remaining,payment_status,limit,before,after):PaymentSnapshot=serde_json::from_value(value).map_err(|_|CardError::Storage)?;
+    let money=|v:String|v.parse::<BigDecimal>().map_err(|_|CardError::Storage);
+    let limit=limit.map(money).transpose()?;let before=money(before)?;let after=money(after)?;
+    Ok(PaymentResult {allocation:PaymentAllocation {id,statement_id,transfer_id,amount:money(amount)?,created_at:chrono::DateTime::parse_from_rfc3339(&created_at).map_err(|_|CardError::Storage)?.to_utc()},
+        statement_total:money(total)?,allocated_payments:money(allocated)?,remaining_payment:money(remaining)?,payment_status,credit_impact:credit_impact(limit.as_ref(),&before,&after)})
+}
+async fn reserve_payment(tx:&mut Transaction<'_,Pg>,owner:i64,operation:&str,key:&str,request:&serde_json::Value)->Result<Option<PaymentResult>,CardError> {
+    let inserted=sqlx::query("INSERT INTO card_operation_receipt(user_id,operation,key,request) VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING")
+        .bind(owner).bind(operation).bind(key).bind(request).execute(&mut **tx).await.map_err(storage)?.rows_affected();
+    if inserted==1 {return Ok(None);}
+    let (same,snapshot):(bool,serde_json::Value)=sqlx::query_as("SELECT request=$4,snapshot FROM card_operation_receipt WHERE user_id=$1 AND operation=$2 AND key=$3")
+        .bind(owner).bind(operation).bind(key).bind(request).fetch_one(&mut **tx).await.map_err(storage)?;
+    if !same {return Err(CardError::IdempotencyConflict);}Ok(Some(decode_payment(snapshot)?))
+}
+async fn save_payment(tx:&mut Transaction<'_,Pg>,owner:i64,operation:&str,key:&str,result:&PaymentResult)->Result<(),CardError> {
+    let snapshot=serde_json::to_value(payment_snapshot(result)).map_err(|_|CardError::Storage)?;
+    sqlx::query("UPDATE card_operation_receipt SET allocation_id=$4,snapshot=$5 WHERE user_id=$1 AND operation=$2 AND key=$3")
+        .bind(owner).bind(operation).bind(key).bind(result.allocation.id).bind(snapshot).execute(&mut **tx).await.map_err(storage)?;Ok(())
+}
+async fn insert_allocation(tx:&mut Transaction<'_,Pg>,owner:i64,statement:i64,transfer:i64,amount:&BigDecimal,before:&BigDecimal)->Result<PaymentResult,CardError> {
+    let (id,created_at):(i64,chrono::DateTime<chrono::Utc>)=sqlx::query_as("INSERT INTO statement_payment_allocation(statement_id,transfer_id,amount) VALUES($1,$2,$3) RETURNING id,created_at")
+        .bind(statement).bind(transfer).bind(amount).fetch_one(&mut **tx).await.map_err(storage)?;
+    let s=read_statement(tx,owner,statement).await?;
+    let limit=read_settings(tx,owner,s.account_id).await?.credit_limit;
+    let after=card_balance(tx,s.account_id,s.currency_id).await?;
+    Ok(PaymentResult {allocation:PaymentAllocation {id,statement_id:statement,transfer_id:transfer,amount:amount.clone(),created_at},
+        statement_total:s.statement_total,allocated_payments:s.allocated_payments,remaining_payment:s.remaining_payment.ok_or(CardError::Storage)?,
+        payment_status:s.payment_status.ok_or(CardError::Storage)?,credit_impact:credit_impact(limit.as_ref(),before,&after)})
+}
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/src/transaction.rs
@@
 }
 pub(crate) fn storage(e: sqlx::Error) -> TransactionError {
     match e.as_database_error().and_then(|e| e.constraint()) {
+        Some("card_allocated_transfer_immutable") => TransactionError::Card(spendsense_app::credit_card::CardError::AllocationConflict),
         Some("card_billed_purchase_immutable") => {
             TransactionError::Card(spendsense_app::credit_card::CardError::BilledPurchaseImmutable)
         }
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/credit_card.rs
@@
             "card_obligations",
             "Card obligations remain",
         ),
+        CardError::IdempotencyConflict => (StatusCode::CONFLICT,"idempotency_conflict","Key was already used with different content"),
         CardError::Storage => return ApiError::internal(id),
         CardError::InvalidInput => return ApiError::validation(id, invalid_fields()),
         CardError::NotFound => (StatusCode::NOT_FOUND, "not_found", "Resource not found"),
*** End Patch
```


### Stage 5.2 transaction-owned transfer helper — ready for implementation

The extraction below replaces the earlier helper skeleton. It retains the exact validation, two movements, links and owned result read, but borrows the caller's SQLx transaction through &mut. Ordinary transfer creation still reserves/finalizes its existing receipt and commits once. A later combined payment can call the same helper before allocation and roll back both together. No new financial decision or public contract is introduced by this extraction. Verify existing transfer/reporting tests before using it for payments.

```diff
*** Begin Patch
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/src/transfer.rs
@@
     }
     Ok((ids[0], ids[1]))
 }
+// The caller owns the transaction and must already hold sorted parent account locks.
+// No ordinary transfer receipt is reserved here: payment operations have their own scope.
+pub(crate) async fn insert_transfer_locked(
+    tx: &mut Tx<'_, Pg>, owner:i64, v:&TransferDraft,
+)->Result<Transfer,TransactionError> {
+    validate(tx, v).await?;
+    let id:i64=sqlx::query_scalar("INSERT INTO transfer(user_id,source_account_id,source_currency_id,source_amount,destination_account_id,destination_currency_id,destination_amount,exchange_rate,transfer_date,description,notes) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11) RETURNING id")
+        .bind(owner).bind(v.source_account_id).bind(v.source_currency_id).bind(&v.source_amount).bind(v.destination_account_id).bind(v.destination_currency_id).bind(&v.destination_amount).bind(&v.exchange_rate).bind(v.transfer_date).bind(&v.description).bind(&v.notes).fetch_one(&mut **tx).await.map_err(storage)?;
+    let (outbound, inbound) = write_movements(tx, id, v, true).await?;
+    sqlx::query("UPDATE transfer SET source_transaction_id=$2,destination_transaction_id=$3 WHERE id=$1").bind(id).bind(outbound).bind(inbound).execute(&mut **tx).await.map_err(storage)?;
+    fetch(tx,owner,id,false,false).await
+}
+
 #[async_trait]
 impl TransferStore for Postgres {
     async fn create_transfer(
@@
             &[v.source_account_id, v.destination_account_id],
         )
         .await?;
-        validate(&mut tx, &v).await?;
-        let id:i64=sqlx::query_scalar("INSERT INTO transfer(user_id,source_account_id,source_currency_id,source_amount,destination_account_id,destination_currency_id,destination_amount,exchange_rate,transfer_date,description,notes) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11) RETURNING id")
-            .bind(owner).bind(v.source_account_id).bind(v.source_currency_id).bind(&v.source_amount).bind(v.destination_account_id).bind(v.destination_currency_id).bind(&v.destination_amount).bind(&v.exchange_rate).bind(v.transfer_date).bind(&v.description).bind(&v.notes).fetch_one(&mut *tx).await.map_err(storage)?;
-        let (outbound, inbound) = write_movements(&mut tx, id, &v, true).await?;
-        sqlx::query("UPDATE transfer SET source_transaction_id=$2,destination_transaction_id=$3 WHERE id=$1").bind(id).bind(outbound).bind(inbound).execute(&mut *tx).await.map_err(storage)?;
+        let result=insert_transfer_locked(&mut tx,owner,&v).await?;
+        let id=result.id;
         sqlx::query("UPDATE transfer_create_receipt r SET snapshot=to_jsonb(t) FROM transfer t WHERE r.user_id=$1 AND r.key=$2 AND t.id=$3").bind(owner).bind(key).bind(id).execute(&mut *tx).await.map_err(storage)?;
-        let result = fetch(&mut tx, owner, id, false, false).await?;
         tx.commit().await.map_err(storage)?;
         Ok(result)
     }
*** End Patch
```


### Stage 4 verification results — 2026-11-15

Applied the exact storage, integration-test and HTTP checkpoints below. Eight statement tests pass, as do eight card and eight installment tests. All 37 HTTP tests pass; warnings-denied all-target workspace Clippy passes. Formatting applied within inventoried code. Closing tests cover both observed parent-lock race orders, full rollback of snapshot/close when successor insert fails, concurrent idempotent close, stale review, timezone membership, source immutability and plan status/history. Payment totals remain zero at this intermediate stage and card closure still treats positive gross closed bills as obligations; stage 5 must integrate allocations before release. No application database migration or frontend deployment was performed.

- [x] Persist computed drafts and immutable closed snapshots with immediate successor creation.
- [x] Add list/detail/items/close HTTP handlers and generated contract registration.
- [x] Verify mixed bills, local midnight, retry/version behavior and both purchase/close race orders.
- [ ] Integrate real payment totals/status and final closure accounting in stage 5.
- [ ] Complete full release acceptance/documentation audit after stages 5–6.

Documentation-only deviation: add four per-operation knowledge pages for the newly verified statement routes, following the repository knowledge naming standard, and link them from the knowledge index. Shared contract/flow pages remain part of the final refresh.

### Stage 4.5 deterministic lock-race test proposal

The following two tests cover both transaction orders: a purchase commits while close waits, invalidating the reviewed draft; close commits while a purchase waits, rejecting the late expense and rolling back its receipt. PostgreSQL blocking-PID observation supplies the barriers, with bounded timeouts rather than arbitrary sleeps. Advisory gating exists only in isolated test databases.

```rust

async fn wait_for_blocked_connection(pool:&PgPool,blocker:i32) {
    tokio::time::timeout(std::time::Duration::from_secs(10),async {
        loop {
            let waiting:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)))")
                .bind(blocker).fetch_one(pool).await.unwrap();
            if waiting {break;}
            tokio::task::yield_now().await;
        }
    }).await.expect("expected a database lock waiter");
}

#[sqlx::test(migrations=false)]
async fn purchase_committing_before_close_invalidates_reviewed_version(pool:PgPool) {
    let (db,u,card,c)=fixture(pool.clone()).await;
    let pending=draft(db.as_ref(),u,card).await;
    let mut writer=pool.begin().await.unwrap();
    let pid:i32=sqlx::query_scalar("SELECT pg_backend_pid()").fetch_one(&mut *writer).await.unwrap();
    sqlx::query("SELECT id FROM account WHERE id=$1 FOR UPDATE").bind(card).execute(&mut *writer).await.unwrap();
    let closing={let db=db.clone();tokio::spawn(async move {db.close_statement(u,pending.id,pending.version).await})};
    wait_for_blocked_connection(&pool,pid).await;
    sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,category_id,amount,transaction_date,description) VALUES($1,2,'expense',$2,25,'2025-01-15T18:00:00Z','Concurrent expense')")
        .bind(card).bind(c).execute(&mut *writer).await.unwrap();
    writer.commit().await.unwrap();
    assert_eq!(closing.await.unwrap(),Err(CardError::StatementVersionConflict));
    let current=draft(db.as_ref(),u,card).await;assert_eq!(current.statement_total,BigDecimal::from(25));
    assert_eq!(current.status,StatementStatus::Draft);
    let closed=db.close_statement(u,current.id,current.version).await.unwrap();assert_eq!(closed.item_count,1);
}

#[sqlx::test(migrations=false)]
async fn close_committing_before_purchase_rejects_late_source(pool:PgPool) {
    let (db,u,card,c)=fixture(pool.clone()).await;
    let pending=draft(db.as_ref(),u,card).await;
    // An advisory gate pauses close after it owns the parent account lock.
    sqlx::raw_sql("CREATE FUNCTION pause_test_close() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.status='closed' AND OLD.status='draft' THEN PERFORM pg_advisory_xact_lock(481729); END IF; RETURN NEW; END $$; CREATE TRIGGER z_pause_test_close BEFORE UPDATE ON credit_card_statement FOR EACH ROW EXECUTE FUNCTION pause_test_close();")
        .execute(&pool).await.unwrap();
    let mut gate=pool.begin().await.unwrap();
    let pid:i32=sqlx::query_scalar("SELECT pg_backend_pid()").fetch_one(&mut *gate).await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock(481729)").execute(&mut *gate).await.unwrap();
    let closing={let db=db.clone();tokio::spawn(async move {db.close_statement(u,pending.id,pending.version).await})};
    wait_for_blocked_connection(&pool,pid).await;
    let close_pid:i32=sqlx::query_scalar("SELECT pid FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)) LIMIT 1")
        .bind(pid).fetch_one(&pool).await.unwrap();
    let purchasing={let db=db.clone();tokio::spawn(async move {Transactions::new(db).create(u,"late-race",
        expense(card,c,25,"2025-01-15T12:00:00-06:00","Late expense")).await})};
    wait_for_blocked_connection(&pool,close_pid).await;
    gate.commit().await.unwrap();
    assert_eq!(closing.await.unwrap().unwrap().statement_total,BigDecimal::from(0));
    assert_eq!(purchasing.await.unwrap(),Err(TransactionError::Card(CardError::ClosedPeriod)));
    let counts:(i64,i64)=sqlx::query_as("SELECT (SELECT count(*) FROM financial_transaction WHERE account_id=$1),(SELECT count(*) FROM transaction_create_receipt WHERE key='late-race')")
        .bind(card).fetch_one(&pool).await.unwrap();assert_eq!(counts,(0,0));
}
```


### Stage 4.4 routed verification — exact test additions

These mock-backed routed checks verify typed statement serialization, draft nulls, exact money, source IDs, query/body validation, version conflicts, historical reads and OpenAPI security/error coverage. Actual financial persistence, idempotence and rollback remain covered by the database tests rather than the mock.

```diff
*** Begin Patch
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/credit_card.rs
@@
     }
     #[async_trait::async_trait]
     impl CardStore for Store {
+        async fn statements(&self,owner:i64,filter:StatementFilter)->Result<StatementPage,CardError> {
+            self.settings(owner,filter.account_id).await?;filter.validate()?;
+            let items=if filter.offset==0&&filter.currency_id.is_none_or(|c|c==2)&&filter.status.is_none_or(|s|s==StatementStatus::Draft) {
+                vec![self.statement(owner,81).await?]
+            } else { vec![] };
+            Ok(StatementPage {items,limit:filter.limit,offset:filter.offset,has_more:false})
+        }
+        async fn statement(&self,owner:i64,id:i64)->Result<Statement,CardError> {
+            self.settings(owner,7).await?;
+            if id!=81&&id!=82 { return Err(CardError::NotFound); }
+            let closed=id==82;
+            Ok(Statement {id,account_id:7,currency_id:2,currency_code:"MXN".into(),
+                period:BillingPeriod::containing("2025-02-15".parse().unwrap(),20,20)?,billing_timezone:"America/Mexico_City".into(),
+                status:if closed {StatementStatus::Closed}else{StatementStatus::Draft},version:3,
+                closed_at:closed.then(chrono::Utc::now),statement_total:3800.into(),allocated_payments:0.into(),
+                remaining_payment:closed.then(||3800.into()),payment_status:closed.then(||"unpaid".into()),is_overdue:closed,
+                item_count:1,can_close:!closed,calculated_at:chrono::Utc::now()})
+        }
+        async fn statement_items(&self,owner:i64,id:i64,limit:i64,offset:i64)->Result<StatementItemPage,CardError> {
+            let s=self.statement(owner,id).await?;
+            let items=if offset==0 {vec![StatementItem {id:(s.status==StatementStatus::Closed).then_some(901),statement_id:id,
+                purchase_transaction_id:101,installment_id:Some(600),installment_plan_id:Some(51),billed_amount:1000.into(),
+                purchase_amount:12000.into(),description:"Product".into(),installment_number:Some(1),installment_count:Some(12),
+                scheduled_billing_date:Some(s.period.closing_date)}]}else{vec![]};
+            Ok(StatementItemPage {statement_id:id,statement_version:s.version,items,limit,offset,has_more:false})
+        }
+        async fn close_statement(&self,owner:i64,id:i64,version:i64)->Result<Statement,CardError> {
+            let s=self.statement(owner,id).await?;
+            if s.status==StatementStatus::Closed {return Ok(s);}
+            if version!=s.version {return Err(CardError::StatementVersionConflict);}
+            self.statement(owner,82).await
+        }
+
         async fn installment_preview(
             &self,
             owner: i64,
@@
         }
         (status, json)
     }
+    #[tokio::test]
+    async fn statement_routes_preserve_draft_nulls_snapshots_versions_and_errors() {
+        let app=app();
+        let (status,v)=request(app.clone(),"GET","/v1/accounts/7/statements?status=draft&limit=1","").await;
+        assert_eq!(status,StatusCode::OK);assert_eq!(v["pagination"]["limit"],1);
+        assert_eq!(v["data"][0]["statement_total"],"3800");assert!(v["data"][0]["remaining_payment"].is_null());
+        assert!(v["data"][0]["payment_status"].is_null());assert_eq!(v["data"][0]["closing_date"],"2025-02-20");
+        for (sid,item_id) in [(81,serde_json::Value::Null),(82,serde_json::json!(901))] {
+            let (status,v)=request(app.clone(),"GET",&format!("/v1/statements/{sid}/items?limit=1"),"").await;
+            assert_eq!(status,StatusCode::OK);assert_eq!(v["statement_version"],3);assert_eq!(v["data"][0]["id"],item_id);
+            assert_eq!(v["data"][0]["billed_amount"],"1000");assert_eq!(v["data"][0]["purchase_amount"],"12000");
+            assert_eq!(v["data"][0]["purchase_transaction_id"],101);
+        }
+        let (status,v)=request(app.clone(),"GET","/v1/statements/82","").await;
+        assert_eq!(status,StatusCode::OK);assert_eq!(v["data"]["remaining_payment"],"3800");assert_eq!(v["data"]["status"],"closed");
+        let (status,v)=request(app.clone(),"POST","/v1/statements/81/close",r#"{"expected_version":2}"#).await;
+        assert_eq!(status,StatusCode::CONFLICT);assert_eq!(v["error"]["code"],"statement_version_conflict");
+        assert_eq!(request(app.clone(),"POST","/v1/statements/81/close",r#"{"expected_version":3}"#).await.0,StatusCode::OK);
+        assert_eq!(request(app.clone(),"POST","/v1/statements/82/close",r#"{"expected_version":1}"#).await.0,StatusCode::OK);
+        for path in ["/v1/accounts/7/statements?status=paid","/v1/accounts/7/statements?limit=101","/v1/accounts/7/statements?currency_id=0",
+            "/v1/accounts/7/statements?unknown=1","/v1/statements/81/items?limit=0","/v1/statements/81/items?offset=-1",
+            "/v1/statements/81/items?status=draft","/v1/statements/invalid"] {
+            assert_eq!(request(app.clone(),"GET",path,"").await.0,StatusCode::BAD_REQUEST,"{path}");
+        }
+        for body in [r#"{"expected_version":0}"#,r#"{}"#,r#"{"expected_version":3,"force":true}"#] {
+            assert_eq!(request(app.clone(),"POST","/v1/statements/81/close",body).await.0,StatusCode::BAD_REQUEST);
+        }
+        for path in ["/v1/accounts/99/statements","/v1/statements/99","/v1/statements/99/items"] {
+            assert_eq!(request(app.clone(),"GET",path,"").await.0,StatusCode::NOT_FOUND);
+        }
+        let (status,spec)=request(app.clone(),"GET","/openapi.json","").await;assert_eq!(status,StatusCode::OK);
+        for (path,method) in [("/v1/accounts/{accountId}/statements","get"),("/v1/statements/{statementId}","get"),
+            ("/v1/statements/{statementId}/items","get"),("/v1/statements/{statementId}/close","post")] {
+            let op=&spec["paths"][path][method];assert_eq!(op["security"],serde_json::json!([{"bearer_auth":[]}]));
+            for code in ["200","400","401","403","404","500"] {assert!(op["responses"][code].is_object(),"{path}: {code}");}
+        }
+        assert!(spec["paths"]["/v1/statements/{statementId}/close"]["post"]["responses"]["409"].is_object());
+    }
+
     #[tokio::test]
     async fn installment_preview_and_plan_reads_preserve_amounts_dates_and_pagination() {
         let app = app();
*** End Patch
```


### Stage 4.4 statement HTTP checkpoint — ready for implementation

Add the four inventoried statement operations and typed exact-money/date responses below. The item page carries its parent version; draft remaining/payment status remain null. Strict query/body validation and existing auth/profile/error middleware apply. Utoipa registers all four operations and contract counts become 26 paths/35 operations. This is the exact stage 4.4 code proposal; run HTTP tests after applying, then add routed statement coverage before declaring the stage verified.

```diff
*** Begin Patch
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/credit_card.rs
@@ -17,6 +17,10 @@
 
 pub(crate) fn routes() -> Router<Arc<AppState>> {
     Router::new()
+        .route("/v1/accounts/{accountId}/statements",get(statements))
+        .route("/v1/statements/{statementId}",get(statement))
+        .route("/v1/statements/{statementId}/items",get(statement_items))
+        .route("/v1/statements/{statementId}/close",post(close_statement))
         .route(
             "/v1/accounts/{accountId}/installment-preview",
             post(installment_preview),
@@ -606,6 +610,129 @@
             has_more: page.has_more,
         },
     }))
+}
+
+#[derive(Serialize, utoipa::ToSchema)]
+pub(crate) struct StatementResponse {
+    id:i64,account_id:i64,currency_id:i64,currency_code:String,
+    #[schema(format=Date)] period_start:String,
+    #[schema(format=Date)] period_end_exclusive:String,
+    #[schema(format=Date)] closing_date:String,
+    #[schema(format=Date)] due_date:String,
+    billing_timezone:String,status:String,version:i64,
+    #[schema(format=DateTime)] closed_at:Option<String>,
+    statement_total:String,allocated_payments:String,remaining_payment:Option<String>,
+    payment_status:Option<String>,is_overdue:bool,item_count:i64,can_close:bool,
+    #[schema(format=DateTime)] calculated_at:String,
+}
+impl From<Statement> for StatementResponse {
+    fn from(v:Statement)->Self {
+        Self { id:v.id,account_id:v.account_id,currency_id:v.currency_id,currency_code:v.currency_code,
+            period_start:v.period.period_start.to_string(),period_end_exclusive:v.period.period_end_exclusive.to_string(),
+            closing_date:v.period.closing_date.to_string(),due_date:v.period.due_date.to_string(),
+            billing_timezone:v.billing_timezone,status:v.status.as_str().into(),version:v.version,
+            closed_at:v.closed_at.map(|d|d.to_rfc3339()),statement_total:v.statement_total.normalized().to_plain_string(),
+            allocated_payments:v.allocated_payments.normalized().to_plain_string(),
+            remaining_payment:v.remaining_payment.map(|n|n.normalized().to_plain_string()),payment_status:v.payment_status,
+            is_overdue:v.is_overdue,item_count:v.item_count,can_close:v.can_close,calculated_at:v.calculated_at.to_rfc3339() }
+    }
+}
+#[derive(Serialize, utoipa::ToSchema)]
+pub(crate) struct StatementItemResponse {
+    id:Option<i64>,statement_id:i64,purchase_transaction_id:i64,installment_id:Option<i64>,installment_plan_id:Option<i64>,
+    billed_amount:String,purchase_amount:String,description:String,installment_number:Option<u16>,installment_count:Option<u16>,
+    #[schema(format=Date)] scheduled_billing_date:Option<String>,
+}
+impl From<StatementItem> for StatementItemResponse {
+    fn from(v:StatementItem)->Self { Self { id:v.id,statement_id:v.statement_id,purchase_transaction_id:v.purchase_transaction_id,
+        installment_id:v.installment_id,installment_plan_id:v.installment_plan_id,billed_amount:v.billed_amount.normalized().to_plain_string(),
+        purchase_amount:v.purchase_amount.normalized().to_plain_string(),description:v.description,installment_number:v.installment_number,
+        installment_count:v.installment_count,scheduled_billing_date:v.scheduled_billing_date.map(|d|d.to_string()) } }
+}
+#[derive(Serialize, utoipa::ToSchema)]
+pub(crate) struct StatementListEnvelope { data:Vec<StatementResponse>,pagination:CardPagination }
+#[derive(Serialize, utoipa::ToSchema)]
+pub(crate) struct StatementItemsEnvelope {
+    data:Vec<StatementItemResponse>,statement_id:i64,statement_version:i64,pagination:CardPagination,
+}
+#[derive(Deserialize)]
+#[serde(deny_unknown_fields)]
+pub(crate) struct StatementQuery { currency_id:Option<i64>,status:Option<String>,limit:Option<i64>,offset:Option<i64> }
+#[derive(Deserialize)]
+#[serde(deny_unknown_fields)]
+pub(crate) struct ItemsQuery { limit:Option<i64>,offset:Option<i64> }
+#[derive(Clone,Deserialize,utoipa::ToSchema)]
+#[serde(deny_unknown_fields)]
+pub(crate) struct CloseStatementRequest { expected_version:i64 }
+impl ValidateInput for CloseStatementRequest {
+    fn validate(&self)->Vec<FieldError> { if self.expected_version>0 {vec![]} else {invalid_fields()} }
+}
+
+#[utoipa::path(get,path="/v1/accounts/{accountId}/statements",tag="Credit cards",security(("bearer_auth"=[])),
+    params(("accountId"=i64,Path,description="Owned card ID"),("currency_id"=Option<i64>,Query,description="Currency filter"),
+    ("status"=Option<String>,Query,description="draft or closed"),("limit"=Option<i64>,Query,description="Default 50, max 100"),("offset"=Option<i64>,Query,description="Default 0")),
+    description="Statements ordered by period descending. Draft totals are estimates; draft payment status and remaining payment are null. GET never closes or creates statements.",
+    responses((status=200,description="Statement page",body=StatementListEnvelope),(status=400,description="validation_error",body=crate::error::ErrorEnvelope),
+    (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
+    (status=404,description="not_found",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
+pub(crate) async fn statements(
+    Extension(cards):Extension<Arc<dyn CardStore>>,Extension(id):Extension<RequestId>,Extension(profile):Extension<AuthenticatedProfile>,
+    Path(raw):Path<String>,query:Result<axum::extract::Query<StatementQuery>,axum::extract::rejection::QueryRejection>,
+)->Result<Json<StatementListEnvelope>,ApiError> {
+    let account_id=path_id(&raw,id.clone())?;
+    let axum::extract::Query(q)=query.map_err(|_|map_error(CardError::InvalidInput,id.clone()))?;
+    let filter=StatementFilter { account_id,currency_id:q.currency_id,status:q.status.as_deref().map(StatementStatus::parse).transpose().map_err(|e|map_error(e,id.clone()))?,
+        limit:q.limit.unwrap_or(50),offset:q.offset.unwrap_or(0) };
+    filter.validate().map_err(|e|map_error(e,id.clone()))?;
+    let page=cards.statements(profile.user.id,filter).await.map_err(|e|map_error(e,id))?;
+    Ok(Json(StatementListEnvelope { data:page.items.into_iter().map(Into::into).collect(),
+        pagination:CardPagination { limit:page.limit,offset:page.offset,has_more:page.has_more } }))
+}
+#[utoipa::path(get,path="/v1/statements/{statementId}",tag="Credit cards",security(("bearer_auth"=[])),
+    params(("statementId"=i64,Path,description="Owned statement ID")),
+    description="Read one tracked bill, including inactive/closed account history. Closed is distinct from paid. Monetary values are exact decimal strings; dates use the card timezone.",
+    responses((status=200,description="Statement",body=DataEnvelope<StatementResponse>),(status=400,description="validation_error",body=crate::error::ErrorEnvelope),
+    (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
+    (status=404,description="not_found",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
+pub(crate) async fn statement(
+    Extension(cards):Extension<Arc<dyn CardStore>>,Extension(id):Extension<RequestId>,Extension(profile):Extension<AuthenticatedProfile>,Path(raw):Path<String>,
+)->Result<Json<DataEnvelope<StatementResponse>>,ApiError> {
+    let sid=path_id(&raw,id.clone())?;
+    let result=cards.statement(profile.user.id,sid).await.map_err(|e|map_error(e,id))?;
+    Ok(Json(DataEnvelope { data:result.into() }))
+}
+#[utoipa::path(get,path="/v1/statements/{statementId}/items",tag="Credit cards",security(("bearer_auth"=[])),
+    params(("statementId"=i64,Path,description="Owned statement ID"),("limit"=Option<i64>,Query,description="Default 50, max 100"),("offset"=Option<i64>,Query,description="Default 0")),
+    description="Paginated bill breakdown. Draft item IDs are null, with stable purchase/installment source IDs. Closed item labels/amounts are snapshots. statement_version identifies the parent used for this page; refetch if versions differ across pages.",
+    responses((status=200,description="Item page",body=StatementItemsEnvelope),(status=400,description="validation_error",body=crate::error::ErrorEnvelope),
+    (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
+    (status=404,description="not_found",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
+pub(crate) async fn statement_items(
+    Extension(cards):Extension<Arc<dyn CardStore>>,Extension(id):Extension<RequestId>,Extension(profile):Extension<AuthenticatedProfile>,Path(raw):Path<String>,
+    query:Result<axum::extract::Query<ItemsQuery>,axum::extract::rejection::QueryRejection>,
+)->Result<Json<StatementItemsEnvelope>,ApiError> {
+    let sid=path_id(&raw,id.clone())?;
+    let axum::extract::Query(q)=query.map_err(|_|map_error(CardError::InvalidInput,id.clone()))?;
+    let (limit,offset)=(q.limit.unwrap_or(50),q.offset.unwrap_or(0));
+    if !(1..=100).contains(&limit)||offset<0 {return Err(map_error(CardError::InvalidInput,id));}
+    let page=cards.statement_items(profile.user.id,sid,limit,offset).await.map_err(|e|map_error(e,id))?;
+    Ok(Json(StatementItemsEnvelope { data:page.items.into_iter().map(Into::into).collect(),statement_id:page.statement_id,statement_version:page.statement_version,
+        pagination:CardPagination {limit:page.limit,offset:page.offset,has_more:page.has_more} }))
+}
+#[utoipa::path(post,path="/v1/statements/{statementId}/close",tag="Credit cards",security(("bearer_auth"=[])),
+    params(("statementId"=i64,Path,description="Owned statement ID")),request_body=CloseStatementRequest,
+    description="After the full local closing day, freeze eligible items and atomically create the immediate next draft. expected_version must match the reviewed draft. Retrying an already closed statement returns it even with an older version. Inactive card obligations can be closed.",
+    responses((status=200,description="Closed statement",body=DataEnvelope<StatementResponse>),(status=400,description="invalid_json or validation_error",body=crate::error::ErrorEnvelope),
+    (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
+    (status=404,description="not_found",body=crate::error::ErrorEnvelope),(status=409,description="statement_version_conflict, statement_not_ready or card_lifecycle_conflict",body=crate::error::ErrorEnvelope),
+    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
+pub(crate) async fn close_statement(
+    Extension(cards):Extension<Arc<dyn CardStore>>,Extension(id):Extension<RequestId>,Extension(profile):Extension<AuthenticatedProfile>,Path(raw):Path<String>,
+    ValidatedJson(body):ValidatedJson<CloseStatementRequest>,
+)->Result<Json<DataEnvelope<StatementResponse>>,ApiError> {
+    let sid=path_id(&raw,id.clone())?;
+    let result=cards.close_statement(profile.user.id,sid,body.expected_version).await.map_err(|e|map_error(e,id))?;
+    Ok(Json(DataEnvelope { data:result.into() }))
 }
 
 #[cfg(test)]
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/docs.rs
@@ -9,7 +9,7 @@
         title = "SpendSense API", version = "0.1.0",
         description = "All API responses carry a server-generated x-request-id header. JSON successes use data; errors use error with code, message, request_id, and optional fields. Unknown routes return 404 not_found; unsupported methods return 405 method_not_allowed. Profile GET/POST allow pending users; Category, reference-data, account, transaction, transfer and dashboard resources enforce 403 profile_required. The API never redirects to onboarding. Use an Auth0 RS256 access token, not an ID token."
     ),
-    paths(crate::credit_card::installment_preview,crate::credit_card::plan_detail,crate::credit_card::plan_list,crate::credit_card::settings,crate::credit_card::update_settings,crate::credit_card::credit_preview,crate::transfer::create,crate::transfer::detail,crate::transfer::update,crate::transfer::delete,crate::dashboard::summary,crate::transaction::list,crate::transaction::create,crate::transaction::detail,crate::transaction::update,crate::transaction::delete,crate::live, crate::ready, crate::profile::get_profile, crate::profile::complete_profile, crate::account::list, crate::account::create, crate::account::detail, crate::account::update, crate::account::deactivate, crate::account::reactivate, crate::account::close, crate::account::add_currency, crate::account::reactivate_currency, crate::account::make_primary, crate::account::deactivate_currency),
+    paths(crate::credit_card::statements,crate::credit_card::statement,crate::credit_card::statement_items,crate::credit_card::close_statement,crate::credit_card::installment_preview,crate::credit_card::plan_detail,crate::credit_card::plan_list,crate::credit_card::settings,crate::credit_card::update_settings,crate::credit_card::credit_preview,crate::transfer::create,crate::transfer::detail,crate::transfer::update,crate::transfer::delete,crate::dashboard::summary,crate::transaction::list,crate::transaction::create,crate::transaction::detail,crate::transaction::update,crate::transaction::delete,crate::live, crate::ready, crate::profile::get_profile, crate::profile::complete_profile, crate::account::list, crate::account::create, crate::account::detail, crate::account::update, crate::account::deactivate, crate::account::reactivate, crate::account::close, crate::account::add_currency, crate::account::reactivate_currency, crate::account::make_primary, crate::account::deactivate_currency),
     modifiers(&BearerSecurity),
     tags(
         (name = "Credit cards", description = "Card settings, recorded credit and nonblocking warnings"),
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/lib.rs
@@ -973,7 +973,7 @@
         let spec = json(response).await;
         assert_eq!(spec["openapi"], "3.1.0");
         assert_local_references(&spec, &spec);
-        assert_eq!(spec["paths"].as_object().unwrap().len(), 22);
+        assert_eq!(spec["paths"].as_object().unwrap().len(), 26);
         for (path, method, expected) in [
             (
                 "/v1/accounts/{accountId}/installment-preview",
@@ -1128,7 +1128,7 @@
                 .count()
             })
             .sum();
-        assert_eq!(operation_count, 31);
+        assert_eq!(operation_count, 35);
         let account_key = &spec["paths"]["/v1/accounts"]["post"]["parameters"][0];
         assert_eq!(account_key["name"], "Idempotency-Key");
         assert_eq!(account_key["in"], "header");
*** End Patch
```


### Stage 4 persistence verification checkpoint — ready for implementation

The already specified storage/lifecycle patch is followed by the exact tests below, within the existing stage 4 inventory. This checkpoint resolves no new financial behavior: it verifies the accepted mixed-bill, snapshot, local-date, version, lifecycle and retry rules. Statement HTTP and payment/reporting checkpoints remain unfinished. Run the statement, card and installment integration suites before recording this checkpoint as verified.

```rust
use bigdecimal::BigDecimal;
use chrono::{DateTime,Utc};
use spendsense_app::{
    account::{AccountChange,AccountError,AccountStatus,AccountStore,Accounts,CurrencySetup},
    credit_card::*,identity::{CompleteFields,Identity,IdentityStore},transaction::*,
    transfer::{TransferDraft,TransferStore},
};
use spendsense_postgres::Postgres;
use sqlx::PgPool;
use std::sync::Arc;
fn time(s:&str)->DateTime<Utc> { DateTime::parse_from_rfc3339(s).unwrap().to_utc() }
async fn fixture(pool:PgPool)->(Arc<Postgres>,i64,i64,i64) {
    let db=Arc::new(Postgres::from_pool(pool.clone()));db.migrate().await.unwrap();
    let identity=Identity { issuer:"https://statements.test/".into(),subject:"owner".into() };
    let u=db.provision(&identity,"owner@statements.test").await.unwrap();
    db.complete(&identity,&CompleteFields { username:"owner".into(),first_name:"Card".into(),last_name:"Owner".into() }).await.unwrap();
    let mut tx=pool.begin().await.unwrap();
    let card:i64=sqlx::query_scalar("INSERT INTO account(name,account_type_id,person_id) SELECT 'Historical test card',t.id,p.id FROM account_type t CROSS JOIN person p WHERE t.category='credit' AND p.user_id=$1 AND p.is_self RETURNING account.id")
        .bind(u.id).fetch_one(&mut *tx).await.unwrap();
    sqlx::query("INSERT INTO account_currency(account_id,currency_id,is_primary) VALUES($1,2,true)").bind(card).execute(&mut *tx).await.unwrap();
    // Historical origin is fixture-only; production HTTP always starts at actual creation.
    sqlx::query("INSERT INTO credit_card_settings(account_id,credit_limit,closing_day,due_days_after_close,billing_timezone,created_at) VALUES($1,20000,20,20,'America/Mexico_City','2025-01-10T18:00:00Z')")
        .bind(card).execute(&mut *tx).await.unwrap();
    tx.commit().await.unwrap();
    let category:i64=sqlx::query_scalar("SELECT id FROM category WHERE type='expense' AND is_system ORDER BY id LIMIT 1").fetch_one(&pool).await.unwrap();
    (db,u.id,card,category)
}
fn filter(card:i64,status:Option<StatementStatus>)->StatementFilter {
    StatementFilter { account_id:card,currency_id:Some(2),status,limit:100,offset:0 }
}
async fn draft(db:&Postgres,user:i64,card:i64)->Statement {
    db.statements(user,filter(card,Some(StatementStatus::Draft))).await.unwrap().items.into_iter().next().unwrap()
}
fn expense(card:i64,category:i64,amount:i64,date:&str,label:&str)->TransactionDraft {
    TransactionDraft { account_id:card,currency_id:2,kind:TransactionType::Expense,category_id:Some(category),
        adjustment_direction:None,amount:amount.into(),transaction_date:time(date),description:label.into(),notes:None }
}
async fn buy(db:&Arc<Postgres>,user:i64,key:&str,v:TransactionDraft,count:Option<u16>)->spendsense_app::transaction::Transaction {
    Transactions::new(db.clone()).create_with_plan(user,key,TransactionCreate { fields:v,
        installment_plan:count.map(|installment_count|PlanInput { installment_count,first_billing_date:None,expected_settings_version:1 }) }).await.unwrap()
}
async fn finish(db:&Postgres,user:i64,card:i64)->Statement {
    let s=draft(db,user,card).await;db.close_statement(user,s.id,s.version).await.unwrap()
}
async fn transfer(db:&Arc<Postgres>,user:i64,card:i64,amount:i64,key:&str) {
    let bank=Accounts::new(db.clone()).create(user,"Bank",None,1,&[CurrencySetup::zero(2,true)]).await.unwrap();
    db.create_transfer(user,key,TransferDraft { source_account_id:bank.id,source_currency_id:2,source_amount:amount.into(),
        destination_account_id:card,destination_currency_id:2,destination_amount:amount.into(),exchange_rate:1.into(),
        transfer_date:Utc::now(),description:None,notes:None }).await.unwrap();
}

#[sqlx::test(migrations=false)]
async fn bills_combine_regular_and_old_new_installments_without_double_expense(pool:PgPool) {
    let (db,u,card,c)=fixture(pool.clone()).await;
    let initial=draft(db.as_ref(),u,card).await;
    assert_eq!(initial.period.closing_date.to_string(),"2025-01-20");assert!(initial.can_close);
    let old=buy(&db,u,"old",expense(card,c,1800,"2024-12-26T12:00:00-06:00","Older product"),Some(6)).await;
    let first=finish(db.as_ref(),u,card).await;
    assert_eq!(first.statement_total,BigDecimal::from(300));assert_eq!(first.item_count,1);
    let product=buy(&db,u,"product",expense(card,c,12000,"2025-02-15T12:00:00-06:00","Product"),Some(12)).await;
    let groceries=buy(&db,u,"groceries",expense(card,c,2000,"2025-02-16T12:00:00-06:00","Groceries"),None).await;
    buy(&db,u,"restaurant",expense(card,c,500,"2025-02-17T12:00:00-06:00","Restaurant"),None).await;
    let estimate=draft(db.as_ref(),u,card).await;
    assert_eq!(estimate.statement_total,BigDecimal::from(3800));assert_eq!(estimate.item_count,4);
    assert_eq!(estimate.remaining_payment,None);assert_eq!(estimate.payment_status,None);
    let page=db.statement_items(u,estimate.id,2,0).await.unwrap();assert_eq!(page.items.len(),2);assert!(page.has_more);
    assert!(page.items.iter().all(|i|i.id.is_none()));assert_eq!(page.statement_version,estimate.version);
    let closed=db.close_statement(u,estimate.id,estimate.version).await.unwrap();
    assert_eq!(closed.statement_total,BigDecimal::from(3800));assert_eq!(closed.remaining_payment,Some(3800.into()));
    assert_eq!(closed.payment_status.as_deref(),Some("unpaid"));assert!(closed.is_overdue);
    let items=db.statement_items(u,closed.id,100,0).await.unwrap().items;
    assert_eq!(items.len(),4);assert!(items.iter().all(|i|i.id.is_some()));
    assert_eq!(items.iter().filter(|i|i.purchase_transaction_id==product.id).count(),1);
    assert_eq!(items.iter().find(|i|i.purchase_transaction_id==product.id).unwrap().billed_amount,BigDecimal::from(1000));
    assert_eq!(items.iter().find(|i|i.purchase_transaction_id==old.id).unwrap().installment_number,Some(2));
    Transactions::new(db.clone()).update(u,groceries.id,TransactionPatch { description:Some("New groceries label".into()),..Default::default() }).await.unwrap();
    let frozen=db.statement_items(u,closed.id,100,0).await.unwrap().items;
    assert_eq!(frozen.iter().find(|i|i.purchase_transaction_id==groceries.id).unwrap().description,"Groceries");
    assert_eq!(AccountStore::get(db.as_ref(),u,card).await.unwrap().unwrap().currencies[0].balance,BigDecimal::from(-16300));
    let entries:i64=sqlx::query_scalar("SELECT count(*) FROM financial_transaction WHERE account_id=$1").bind(card).fetch_one(&pool).await.unwrap();assert_eq!(entries,4);
    let replay=db.close_statement(u,closed.id,1).await.unwrap();assert_eq!(replay.version,closed.version);assert_eq!(replay.item_count,4);
    assert_eq!(draft(db.as_ref(),u,card).await.period.period_start,closed.period.period_end_exclusive);
}

#[sqlx::test(migrations=false)]
async fn local_midnight_boundary_and_closed_purchase_protection(pool:PgPool) {
    let (db,u,card,c)=fixture(pool.clone()).await;
    let a=buy(&db,u,"before",expense(card,c,10,"2025-01-20T23:59:59-06:00","Before local midnight"),None).await;
    buy(&db,u,"after",expense(card,c,20,"2025-01-21T00:00:00-06:00","After local midnight"),None).await;
    let closed=finish(db.as_ref(),u,card).await;assert_eq!(closed.statement_total,BigDecimal::from(10));
    assert_eq!(draft(db.as_ref(),u,card).await.statement_total,BigDecimal::from(20));
    let svc=Transactions::new(db.clone());
    assert_eq!(svc.update(u,a.id,TransactionPatch { amount:Some(11.into()),..Default::default() }).await,
        Err(TransactionError::Card(CardError::BilledPurchaseImmutable)));
    assert_eq!(svc.delete(u,a.id).await,Err(TransactionError::Card(CardError::BilledPurchaseImmutable)));
    assert_eq!(svc.create(u,"late",expense(card,c,1,"2025-01-18T12:00:00-06:00","Late entry")).await,
        Err(TransactionError::Card(CardError::ClosedPeriod)));
    assert_eq!(db.credit_preview(u,CreditPreviewInput { account_id:card,currency_id:2,amount:11.into(),transaction_id:Some(a.id) }).await,
        Err(CardError::BilledPurchaseImmutable));
    let error=sqlx::query("UPDATE financial_transaction SET amount=11 WHERE id=$1").bind(a.id).execute(&pool).await.unwrap_err();
    assert_eq!(error.as_database_error().and_then(|e|e.constraint()),Some("card_billed_purchase_immutable"));
    assert!(db.statement_items(u,closed.id,0,0).await.is_err());
}

#[sqlx::test(migrations=false)]
async fn closed_items_drive_plan_status_and_inactive_history(pool:PgPool) {
    let (db,u,card,c)=fixture(pool.clone()).await;
    let p=buy(&db,u,"two",expense(card,c,100,"2025-01-15T12:00:00-06:00","Two months"),Some(2)).await.installment_plan.unwrap();
    let first=finish(db.as_ref(),u,card).await;
    let details=db.get_plan(u,p.id).await.unwrap();assert_eq!(details.plan.status,PlanStatus::Active);
    assert_eq!(details.installments[0].billed_statement_id,Some(first.id));assert_eq!(details.installments[1].billed_statement_id,None);
    sqlx::query("UPDATE account SET status='inactive' WHERE id=$1").bind(card).execute(&pool).await.unwrap();
    let second=finish(db.as_ref(),u,card).await;
    let details=db.get_plan(u,p.id).await.unwrap();assert_eq!(details.plan.status,PlanStatus::FullyBilled);
    assert_eq!(details.installments[1].billed_statement_id,Some(second.id));
    let plans=db.list_plans(u,PlanFilter { account_id:card,currency_id:None,status:Some(PlanStatus::FullyBilled),limit:50,offset:0 }).await.unwrap();assert_eq!(plans.items.len(),1);
    let other=db.provision(&Identity { issuer:"https://statements.test/".into(),subject:"other".into() },"other@statements.test").await.unwrap();
    assert_eq!(db.statement(other.id,first.id).await,Err(CardError::NotFound));
    assert!(matches!(db.statement_items(other.id,first.id,50,0).await,Err(CardError::NotFound)));
    assert_eq!(db.close_statement(other.id,first.id,1).await,Err(CardError::NotFound));
    let mut f=filter(card,None);f.limit=1;let page=db.statements(u,f).await.unwrap();assert_eq!(page.items.len(),1);assert!(page.has_more);
}

#[sqlx::test(migrations=false)]
async fn versions_change_only_for_relevant_sources_and_future_obligations_block_close(pool:PgPool) {
    let (db,u,card,c)=fixture(pool.clone()).await;
    let before=draft(db.as_ref(),u,card).await;
    let p=buy(&db,u,"planned",expense(card,c,12000,"2025-01-15T12:00:00-06:00","Plan"),Some(12)).await;
    let changed=draft(db.as_ref(),u,card).await;assert!(changed.version>before.version);
    assert_eq!(db.close_statement(u,changed.id,before.version).await,Err(CardError::StatementVersionConflict));
    Transactions::new(db.clone()).update(u,p.id,TransactionPatch { notes:NullablePatch::Set(Some("Only notes".into())),..Default::default() }).await.unwrap();
    assert_eq!(draft(db.as_ref(),u,card).await.version,changed.version);
    transfer(&db,u,card,12000,"prepay").await;
    assert_eq!(draft(db.as_ref(),u,card).await.version,changed.version);
    assert_eq!(AccountStore::get(db.as_ref(),u,card).await.unwrap().unwrap().currencies[0].balance,BigDecimal::from(0));
    assert_eq!(db.change(u,card,AccountChange::SetStatus(AccountStatus::Closed)).await,Err(AccountError::CardObligations));
    let error=sqlx::query("UPDATE account SET status='closed' WHERE id=$1").bind(card).execute(&pool).await.unwrap_err();
    assert_eq!(error.as_database_error().and_then(|e|e.constraint()),Some("card_obligations"));
}

#[sqlx::test(migrations=false)]
async fn closing_is_concurrent_idempotent_and_rolls_back_if_next_draft_fails(pool:PgPool) {
    let (db,u,card,c)=fixture(pool.clone()).await;
    buy(&db,u,"regular",expense(card,c,100,"2025-01-15T12:00:00-06:00","Regular"),None).await;
    let pending=draft(db.as_ref(),u,card).await;
    sqlx::raw_sql("CREATE FUNCTION fail_next_draft() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.period_start>'2025-01-01'::date THEN RAISE EXCEPTION 'Injected next draft failure'; END IF; RETURN NEW; END $$; CREATE TRIGGER zz_fail_next BEFORE INSERT ON credit_card_statement FOR EACH ROW EXECUTE FUNCTION fail_next_draft();")
        .execute(&pool).await.unwrap();
    assert_eq!(db.close_statement(u,pending.id,pending.version).await,Err(CardError::Storage));
    let after=db.statement(u,pending.id).await.unwrap();assert_eq!(after.status,StatementStatus::Draft);assert_eq!(after.version,pending.version);
    let count:i64=sqlx::query_scalar("SELECT count(*) FROM credit_card_statement_item").fetch_one(&pool).await.unwrap();assert_eq!(count,0);
    sqlx::query("DROP TRIGGER zz_fail_next ON credit_card_statement").execute(&pool).await.unwrap();
    let (a,b)=tokio::join!(db.close_statement(u,pending.id,pending.version),db.close_statement(u,pending.id,pending.version));
    let a=a.unwrap();let b=b.unwrap();assert_eq!(a.version,b.version);assert_eq!(a.statement_total,b.statement_total);
    let counts:(i64,i64)=sqlx::query_as("SELECT (SELECT count(*) FROM credit_card_statement),(SELECT count(*) FROM credit_card_statement_item)")
        .fetch_one(&pool).await.unwrap();assert_eq!(counts,(2,1));
    for sql in ["UPDATE credit_card_statement SET due_date=due_date+1 WHERE status='closed'","DELETE FROM credit_card_statement_item","DELETE FROM credit_card_statement WHERE status='closed'"] {
        assert!(sqlx::query(sql).execute(&pool).await.is_err());
    }
}

#[sqlx::test(migrations=false)]
async fn current_period_cannot_close_early_and_draft_items_cannot_persist(pool:PgPool) {
    let (db,u,card,c)=fixture(pool.clone()).await;
    buy(&db,u,"purchase",expense(card,c,1,"2025-01-15T12:00:00-06:00","One"),None).await;
    let pending=draft(db.as_ref(),u,card).await;
    let error=sqlx::query("INSERT INTO credit_card_statement_item(statement_id,transaction_id,billed_amount,description_snapshot) SELECT $1,transaction_id,billed_amount,description FROM card_statement_sources($1)")
        .bind(pending.id).execute(&pool).await.unwrap_err();
    assert_eq!(error.as_database_error().and_then(|e|e.constraint()),Some("card_statement_integrity"));
    let error=sqlx::query("UPDATE credit_card_statement SET status='closed',closed_at=now() WHERE id=$1")
        .bind(pending.id).execute(&pool).await.unwrap_err();
    assert_eq!(error.as_database_error().and_then(|e|e.constraint()),Some("card_statement_integrity"));
    for _ in 0..48 {
        let s=draft(db.as_ref(),u,card).await;
        if !s.can_close {
            assert_eq!(db.close_statement(u,s.id,s.version).await,Err(CardError::StatementNotReady));return;
        }
        db.close_statement(u,s.id,s.version).await.unwrap();
    }
    panic!("did not reach current period within bounded historical fixture");
}
```


Stage 4 compatibility correction before coding: if the settings timezone is invalid, initial-statement generation returns without computing a period and leaves the existing deferred card_timezone guard to reject commit. This preserves the verified atomic/deferred configuration validation contract, rather than failing inside a setup INSERT before the current fixture can reach its commit check. Valid configurations still initialize a draft in the same transaction.

### Final Stage 4 storage and lifecycle patch — specified before coding

Add the exact statement/items schema, source projection, snapshot/period/source guards and application/storage interfaces below. Draft items are computed; only closing persists them. Parent-account locks serialize purchases, closing and lifecycle. Closure checks reviewed versions, local-date period completion, exact eligible membership, immutable snapshots and creation of the immediate next draft in the same transaction. Closed retries return the existing bill without duplicating items. Inactive cards may close bills; closed cards remain read-only. Date membership and close eligibility use actual instants converted to local dates, avoiding ambiguous inverse-midnight conversion.

Initial drafts are created by database triggers inside the existing configured-account transaction, regardless of settings/currency insert ordering. Existing locally tracked cards use their recorded settings creation date as origin; no external debt/purchases are invented. The account adapter gains future-obligation checks. Physical card ledger deletion is rejected (ordinary DELETE API uses tombstones), preserving FK history; planned and billed financial fields remain immutable while description/notes may change. Draft versions change for affected expense/schedule sources, not incoming-payment or notes-only changes.

Plan status and installment bill links now derive from actual closed statement items, replacing the earlier all-active transitional reads. Statement payment allocations are genuinely zero until stage 5 adds allocation storage; no payment feature is claimed by this patch. The public error mappings distinguish stale statements, early close, immutable billed sources and obligations. HTTP statement DTOs/routes/tests follow within this stage.

```diff
*** Begin Patch
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/migrations/20261115000001_installment_statements.sql
@@
 END $$;
 CREATE TRIGGER zz_card_purchase_source BEFORE INSERT OR UPDATE OR DELETE ON financial_transaction
     FOR EACH ROW EXECUTE FUNCTION guard_card_purchase_source();
+
+-- Statements hold local-date billing periods; only closed items are persisted.
+CREATE TABLE credit_card_statement (
+    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
+    account_id BIGINT NOT NULL,
+    currency_id BIGINT NOT NULL,
+    period_start DATE NOT NULL,
+    period_end_exclusive DATE NOT NULL,
+    closing_date DATE NOT NULL,
+    due_date DATE NOT NULL,
+    billing_timezone TEXT NOT NULL,
+    status TEXT NOT NULL DEFAULT 'draft' CHECK(status IN ('draft','closed')),
+    version BIGINT NOT NULL DEFAULT 1 CHECK(version>0),
+    closed_at TIMESTAMPTZ,
+    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
+    FOREIGN KEY(account_id,currency_id) REFERENCES account_currency(account_id,currency_id),
+    UNIQUE(account_id,currency_id,period_start),
+    CHECK(period_start<period_end_exclusive),
+    CHECK(closing_date=period_end_exclusive-1),
+    CHECK(due_date>closing_date),
+    CHECK((status='closed')=(closed_at IS NOT NULL))
+);
+CREATE UNIQUE INDEX card_one_draft ON credit_card_statement(account_id,currency_id) WHERE status='draft';
+CREATE INDEX card_statement_due ON credit_card_statement(account_id,currency_id,due_date,id);
+CREATE TABLE credit_card_statement_item (
+    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
+    statement_id BIGINT NOT NULL REFERENCES credit_card_statement(id),
+    transaction_id BIGINT UNIQUE REFERENCES financial_transaction(id),
+    installment_id BIGINT UNIQUE REFERENCES installment(id),
+    billed_amount NUMERIC(19,4) NOT NULL,
+    description_snapshot VARCHAR(300) NOT NULL,
+    installment_number SMALLINT,
+    installment_count SMALLINT,
+    CHECK((transaction_id IS NOT NULL)<>(installment_id IS NOT NULL)),
+    CHECK((installment_id IS NULL)=(installment_number IS NULL)),
+    CHECK((installment_id IS NULL)=(installment_count IS NULL))
+);
+CREATE INDEX card_statement_items ON credit_card_statement_item(statement_id,id);
+
+CREATE FUNCTION card_statement_sources(sid BIGINT) RETURNS TABLE(
+    transaction_id BIGINT,installment_id BIGINT,purchase_transaction_id BIGINT,plan_id BIGINT,
+    billed_amount NUMERIC,purchase_amount NUMERIC,description TEXT,
+    installment_number SMALLINT,installment_count SMALLINT,scheduled_billing_date DATE
+) LANGUAGE SQL STABLE AS $$
+    SELECT ft.id,NULL::bigint,ft.id,NULL::bigint,ft.amount,ft.amount,ft.description::text,
+        NULL::smallint,NULL::smallint,NULL::date
+    FROM credit_card_statement s JOIN financial_transaction ft ON ft.account_id=s.account_id AND ft.currency_id=s.currency_id
+    WHERE s.id=sid AND ft.type='expense' AND ft.deleted_at IS NULL
+        AND (ft.transaction_date AT TIME ZONE s.billing_timezone)::date>=s.period_start
+        AND (ft.transaction_date AT TIME ZONE s.billing_timezone)::date<s.period_end_exclusive
+        AND NOT EXISTS(SELECT 1 FROM installment_plan p WHERE p.purchase_transaction_id=ft.id)
+    UNION ALL
+    SELECT NULL::bigint,i.id,ft.id,p.id,i.principal_amount,ft.amount,ft.description::text,
+        i.installment_number,p.installment_count,i.scheduled_billing_date
+    FROM credit_card_statement s JOIN financial_transaction ft ON ft.account_id=s.account_id AND ft.currency_id=s.currency_id
+        JOIN installment_plan p ON p.purchase_transaction_id=ft.id JOIN installment i ON i.installment_plan_id=p.id
+    WHERE s.id=sid AND ft.deleted_at IS NULL AND i.scheduled_billing_date>=s.period_start AND i.scheduled_billing_date<s.period_end_exclusive;
+$$;
+
+CREATE FUNCTION guard_card_statement() RETURNS trigger LANGUAGE plpgsql AS $$
+DECLARE config credit_card_settings%ROWTYPE; last_end DATE; state TEXT;
+BEGIN
+    IF TG_OP='DELETE' THEN
+        RAISE EXCEPTION 'Statements are preserved' USING ERRCODE='23514',CONSTRAINT='card_statement_immutable';
+    END IF;
+    SELECT status INTO state FROM account WHERE id=NEW.account_id FOR UPDATE;
+    SELECT * INTO config FROM credit_card_settings WHERE account_id=NEW.account_id;
+    IF NOT FOUND THEN RAISE EXCEPTION 'Not a card' USING ERRCODE='23514',CONSTRAINT='card_statement_integrity'; END IF;
+    IF TG_OP='UPDATE' THEN
+        IF OLD.status='closed' AND NEW IS DISTINCT FROM OLD THEN
+            RAISE EXCEPTION 'Closed statements are immutable' USING ERRCODE='23514',CONSTRAINT='card_statement_immutable';
+        END IF;
+        IF ROW(NEW.id,NEW.account_id,NEW.currency_id,NEW.period_start,NEW.period_end_exclusive,NEW.closing_date,NEW.due_date,NEW.billing_timezone,NEW.created_at)
+            IS DISTINCT FROM ROW(OLD.id,OLD.account_id,OLD.currency_id,OLD.period_start,OLD.period_end_exclusive,OLD.closing_date,OLD.due_date,OLD.billing_timezone,OLD.created_at) THEN
+            RAISE EXCEPTION 'Statement period is immutable' USING ERRCODE='23514',CONSTRAINT='card_statement_immutable';
+        END IF;
+        IF OLD.status='draft' AND NEW.status='closed' THEN
+            IF state='closed' OR (clock_timestamp() AT TIME ZONE OLD.billing_timezone)::date<OLD.period_end_exclusive THEN
+                RAISE EXCEPTION 'Period cannot close yet' USING ERRCODE='23514',CONSTRAINT='card_statement_not_ready';
+            END IF;
+            NEW.version:=OLD.version+1;
+            NEW.closed_at:=clock_timestamp();
+        END IF;
+        RETURN NEW;
+    END IF;
+    IF NEW.status<>'draft' OR NEW.billing_timezone<>config.billing_timezone
+        OR NEW.closing_date<>card_period_close(NEW.period_start,config.closing_day)
+        OR NEW.period_start<>card_period_start(NEW.period_start,config.closing_day)
+        OR NEW.due_date<>NEW.closing_date+config.due_days_after_close
+        OR EXISTS(SELECT 1 FROM account_currency ac WHERE ac.account_id=NEW.account_id AND ac.currency_id<>NEW.currency_id)
+        OR EXISTS(SELECT 1 FROM credit_card_statement s WHERE s.account_id=NEW.account_id AND s.currency_id=NEW.currency_id
+            AND s.period_start<NEW.period_end_exclusive AND NEW.period_start<s.period_end_exclusive) THEN
+        RAISE EXCEPTION 'Invalid statement period' USING ERRCODE='23514',CONSTRAINT='card_statement_integrity';
+    END IF;
+    SELECT max(period_end_exclusive) INTO last_end FROM credit_card_statement WHERE account_id=NEW.account_id AND currency_id=NEW.currency_id;
+    IF (last_end IS NULL AND NEW.period_start<>card_period_start((config.created_at AT TIME ZONE config.billing_timezone)::date,config.closing_day))
+        OR (last_end IS NOT NULL AND (NEW.period_start<>last_end OR state='closed')) THEN
+        RAISE EXCEPTION 'Statements must advance without gaps' USING ERRCODE='23514',CONSTRAINT='card_statement_integrity';
+    END IF;
+    RETURN NEW;
+END $$;
+CREATE TRIGGER card_statement_write BEFORE INSERT OR UPDATE OR DELETE ON credit_card_statement
+    FOR EACH ROW EXECUTE FUNCTION guard_card_statement();
+
+CREATE FUNCTION card_initialize_statement(aid BIGINT) RETURNS void LANGUAGE plpgsql AS $$
+DECLARE config credit_card_settings%ROWTYPE; cid BIGINT; first_day DATE; close_day DATE;
+BEGIN
+    PERFORM 1 FROM account WHERE id=aid FOR UPDATE;
+    IF EXISTS(SELECT 1 FROM credit_card_statement WHERE account_id=aid) THEN RETURN; END IF;
+    SELECT * INTO config FROM credit_card_settings WHERE account_id=aid;
+    SELECT currency_id INTO cid FROM account_currency WHERE account_id=aid AND deleted_at IS NULL;
+    IF config.account_id IS NULL OR cid IS NULL THEN RETURN; END IF;
+    IF NOT EXISTS(SELECT 1 FROM pg_timezone_names WHERE name=config.billing_timezone) THEN
+        RAISE EXCEPTION 'Invalid billing timezone' USING ERRCODE='23514',CONSTRAINT='card_timezone';
+    END IF;
+    first_day:=card_period_start((config.created_at AT TIME ZONE config.billing_timezone)::date,config.closing_day);
+    close_day:=card_period_close(first_day,config.closing_day);
+    INSERT INTO credit_card_statement(account_id,currency_id,period_start,period_end_exclusive,closing_date,due_date,billing_timezone)
+        VALUES(aid,cid,first_day,close_day+1,close_day,close_day+config.due_days_after_close,config.billing_timezone);
+END $$;
+CREATE FUNCTION initialize_card_statement_trigger() RETURNS trigger LANGUAGE plpgsql AS $$
+BEGIN
+    PERFORM card_initialize_statement(NEW.account_id);
+    RETURN NEW;
+END $$;
+CREATE TRIGGER card_initial_statement AFTER INSERT ON credit_card_settings FOR EACH ROW EXECUTE FUNCTION initialize_card_statement_trigger();
+CREATE TRIGGER card_initial_statement_currency AFTER INSERT ON account_currency FOR EACH ROW EXECUTE FUNCTION initialize_card_statement_trigger();
+-- Preserve the explicitly recorded tracking origin for any cards already created locally.
+SELECT card_initialize_statement(account_id) FROM credit_card_settings ORDER BY account_id;
+
+CREATE FUNCTION guard_card_item() RETURNS trigger LANGUAGE plpgsql AS $$
+DECLARE sid BIGINT; state TEXT; source RECORD;
+BEGIN
+    sid:=COALESCE(NEW.statement_id,OLD.statement_id);
+    PERFORM 1 FROM account a JOIN credit_card_statement s ON s.account_id=a.id WHERE s.id=sid FOR UPDATE OF a;
+    SELECT status INTO state FROM credit_card_statement WHERE id=sid;
+    IF state IS DISTINCT FROM 'draft' OR TG_OP<>'INSERT' THEN
+        RAISE EXCEPTION 'Bill items can only be materialized when closing' USING ERRCODE='23514',CONSTRAINT='card_statement_immutable';
+    END IF;
+    IF NEW.transaction_id IS NOT NULL THEN
+        SELECT * INTO source FROM card_statement_sources(sid) v WHERE v.transaction_id=NEW.transaction_id AND v.installment_id IS NULL;
+    ELSE
+        SELECT * INTO source FROM card_statement_sources(sid) v WHERE v.installment_id=NEW.installment_id AND v.transaction_id IS NULL;
+    END IF;
+    IF NOT FOUND OR ROW(NEW.billed_amount,NEW.description_snapshot,NEW.installment_number,NEW.installment_count)
+        IS DISTINCT FROM ROW(source.billed_amount,source.description::varchar,source.installment_number,source.installment_count) THEN
+        RAISE EXCEPTION 'Item must match its eligible source' USING ERRCODE='23514',CONSTRAINT='card_statement_integrity';
+    END IF;
+    RETURN NEW;
+END $$;
+CREATE TRIGGER card_item_write BEFORE INSERT OR UPDATE OR DELETE ON credit_card_statement_item FOR EACH ROW EXECUTE FUNCTION guard_card_item();
+
+CREATE FUNCTION guard_card_complete_statement() RETURNS trigger LANGUAGE plpgsql AS $$
+DECLARE sid BIGINT; state TEXT;
+BEGIN
+    IF TG_TABLE_NAME='credit_card_statement' THEN sid:=NEW.id; ELSE sid:=NEW.statement_id; END IF;
+    SELECT status INTO state FROM credit_card_statement WHERE id=sid;
+    IF state='draft' THEN
+        IF EXISTS(SELECT 1 FROM credit_card_statement_item WHERE statement_id=sid) THEN
+            RAISE EXCEPTION 'Draft items are computed, not persisted' USING ERRCODE='23514',CONSTRAINT='card_statement_integrity';
+        END IF;
+        RETURN NULL;
+    END IF;
+    IF TG_TABLE_NAME='credit_card_statement_item' THEN RETURN NULL; END IF;
+    IF EXISTS(SELECT transaction_id,installment_id,billed_amount FROM card_statement_sources(sid)
+        EXCEPT SELECT transaction_id,installment_id,billed_amount FROM credit_card_statement_item WHERE statement_id=sid)
+        OR EXISTS(SELECT transaction_id,installment_id,billed_amount FROM credit_card_statement_item WHERE statement_id=sid
+        EXCEPT SELECT transaction_id,installment_id,billed_amount FROM card_statement_sources(sid)) THEN
+        RAISE EXCEPTION 'Closed bill must include every eligible source exactly once' USING ERRCODE='23514',CONSTRAINT='card_statement_integrity';
+    END IF;
+    IF NOT EXISTS(SELECT 1 FROM credit_card_statement next_s JOIN credit_card_statement s ON s.id=sid
+        WHERE next_s.account_id=s.account_id AND next_s.currency_id=s.currency_id AND next_s.period_start=s.period_end_exclusive) THEN
+        RAISE EXCEPTION 'Closing must create the next period' USING ERRCODE='23514',CONSTRAINT='card_statement_integrity';
+    END IF;
+    RETURN NULL;
+END $$;
+CREATE CONSTRAINT TRIGGER card_statement_complete AFTER INSERT OR UPDATE ON credit_card_statement
+    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION guard_card_complete_statement();
+CREATE CONSTRAINT TRIGGER card_item_complete AFTER INSERT ON credit_card_statement_item
+    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION guard_card_complete_statement();
+
+CREATE FUNCTION guard_card_billed_source() RETURNS trigger LANGUAGE plpgsql AS $$
+DECLARE config credit_card_settings%ROWTYPE; changed BOOLEAN:=true;
+BEGIN
+    IF TG_OP='DELETE' AND EXISTS(SELECT 1 FROM credit_card_settings WHERE account_id=OLD.account_id) THEN
+        RAISE EXCEPTION 'Card history uses tombstones, not physical deletion' USING ERRCODE='23514',CONSTRAINT='card_billed_purchase_immutable';
+    END IF;
+    IF TG_OP IN ('UPDATE','DELETE') AND EXISTS(SELECT 1 FROM credit_card_statement_item WHERE transaction_id=OLD.id) THEN
+        IF TG_OP='DELETE' OR ROW(NEW.account_id,NEW.currency_id,NEW.type,NEW.category_id,NEW.amount,NEW.adjustment_direction,NEW.transaction_date,NEW.deleted_at,NEW.is_opening_balance)
+            IS DISTINCT FROM ROW(OLD.account_id,OLD.currency_id,OLD.type,OLD.category_id,OLD.amount,OLD.adjustment_direction,OLD.transaction_date,OLD.deleted_at,OLD.is_opening_balance) THEN
+            RAISE EXCEPTION 'Billed source financial fields are immutable' USING ERRCODE='23514',CONSTRAINT='card_billed_purchase_immutable';
+        END IF;
+    END IF;
+    IF TG_OP='DELETE' THEN RETURN OLD; END IF;
+    IF TG_OP='UPDATE' THEN
+        changed:=ROW(NEW.account_id,NEW.currency_id,NEW.type,NEW.amount,NEW.transaction_date,NEW.deleted_at)
+            IS DISTINCT FROM ROW(OLD.account_id,OLD.currency_id,OLD.type,OLD.amount,OLD.transaction_date,OLD.deleted_at);
+    END IF;
+    IF NEW.type='expense' AND changed AND EXISTS(SELECT 1 FROM credit_card_statement s
+        WHERE s.account_id=NEW.account_id AND s.currency_id=NEW.currency_id AND s.status='closed'
+        AND (NEW.transaction_date AT TIME ZONE s.billing_timezone)::date>=s.period_start
+        AND (NEW.transaction_date AT TIME ZONE s.billing_timezone)::date<s.period_end_exclusive) THEN
+        RAISE EXCEPTION 'Purchase is in a closed period' USING ERRCODE='23514',CONSTRAINT='card_purchase_period';
+    END IF;
+    RETURN NEW;
+END $$;
+CREATE TRIGGER zzz_card_billed_source BEFORE INSERT OR UPDATE OR DELETE ON financial_transaction FOR EACH ROW EXECUTE FUNCTION guard_card_billed_source();
+CREATE FUNCTION guard_card_plan_billing() RETURNS trigger LANGUAGE plpgsql AS $$
+DECLARE aid BIGINT;
+BEGIN
+    SELECT account_id INTO aid FROM financial_transaction WHERE id=NEW.purchase_transaction_id;
+    PERFORM 1 FROM account WHERE id=aid FOR UPDATE;
+    IF EXISTS(SELECT 1 FROM credit_card_statement_item WHERE transaction_id=NEW.purchase_transaction_id) THEN
+        RAISE EXCEPTION 'A billed purchase cannot become a plan' USING ERRCODE='23514',CONSTRAINT='card_billed_purchase_immutable';
+    END IF;
+    IF EXISTS(SELECT 1 FROM credit_card_statement WHERE account_id=aid AND status='closed'
+        AND NEW.first_billing_date>=period_start AND NEW.first_billing_date<period_end_exclusive) THEN
+        RAISE EXCEPTION 'First installment belongs to a closed period' USING ERRCODE='23514',CONSTRAINT='card_purchase_period';
+    END IF;
+    RETURN NEW;
+END $$;
+CREATE TRIGGER zz_card_plan_billing BEFORE INSERT ON installment_plan FOR EACH ROW EXECUTE FUNCTION guard_card_plan_billing();
+
+CREATE FUNCTION invalidate_card_drafts() RETURNS trigger LANGUAGE plpgsql AS $$
+DECLARE old_aid BIGINT; new_aid BIGINT; old_cid BIGINT; new_cid BIGINT;
+    old_time TIMESTAMPTZ; new_time TIMESTAMPTZ; scheduled DATE; purchase_id BIGINT;
+BEGIN
+    IF TG_TABLE_NAME='financial_transaction' THEN
+        IF TG_OP='UPDATE' AND ROW(NEW.account_id,NEW.currency_id,NEW.type,NEW.amount,NEW.transaction_date,NEW.description,NEW.category_id,NEW.deleted_at)
+            IS NOT DISTINCT FROM ROW(OLD.account_id,OLD.currency_id,OLD.type,OLD.amount,OLD.transaction_date,OLD.description,OLD.category_id,OLD.deleted_at) THEN RETURN NULL; END IF;
+        IF TG_OP<>'INSERT' AND OLD.type='expense' THEN old_aid:=OLD.account_id; old_cid:=OLD.currency_id; old_time:=OLD.transaction_date; purchase_id:=OLD.id; END IF;
+        IF TG_OP<>'DELETE' AND NEW.type='expense' THEN new_aid:=NEW.account_id; new_cid:=NEW.currency_id; new_time:=NEW.transaction_date; purchase_id:=NEW.id; END IF;
+    ELSIF TG_TABLE_NAME='installment_plan' THEN
+        SELECT account_id,currency_id,transaction_date,id INTO new_aid,new_cid,new_time,purchase_id FROM financial_transaction WHERE id=NEW.purchase_transaction_id;
+    ELSE
+        scheduled:=NEW.scheduled_billing_date;
+        SELECT ft.account_id,ft.currency_id,ft.id INTO new_aid,new_cid,purchase_id FROM installment_plan p JOIN financial_transaction ft ON ft.id=p.purchase_transaction_id WHERE p.id=NEW.installment_plan_id;
+    END IF;
+    UPDATE credit_card_statement s SET version=version+1 WHERE s.status='draft' AND (
+        (s.account_id=old_aid AND s.currency_id=old_cid AND (old_time AT TIME ZONE s.billing_timezone)::date>=s.period_start AND (old_time AT TIME ZONE s.billing_timezone)::date<s.period_end_exclusive)
+        OR (s.account_id=new_aid AND s.currency_id=new_cid AND ((new_time AT TIME ZONE s.billing_timezone)::date>=s.period_start AND (new_time AT TIME ZONE s.billing_timezone)::date<s.period_end_exclusive
+            OR scheduled>=s.period_start AND scheduled<s.period_end_exclusive))
+        OR (s.account_id=COALESCE(new_aid,old_aid) AND s.currency_id=COALESCE(new_cid,old_cid) AND EXISTS(
+            SELECT 1 FROM installment_plan p JOIN installment i ON i.installment_plan_id=p.id WHERE p.purchase_transaction_id=purchase_id
+                AND i.scheduled_billing_date>=s.period_start AND i.scheduled_billing_date<s.period_end_exclusive))
+    );
+    RETURN NULL;
+END $$;
+CREATE TRIGGER card_draft_transaction AFTER INSERT OR UPDATE OR DELETE ON financial_transaction FOR EACH ROW EXECUTE FUNCTION invalidate_card_drafts();
+CREATE TRIGGER card_draft_plan AFTER INSERT ON installment_plan FOR EACH ROW EXECUTE FUNCTION invalidate_card_drafts();
+CREATE TRIGGER card_draft_installment AFTER INSERT ON installment FOR EACH ROW EXECUTE FUNCTION invalidate_card_drafts();
+
+CREATE FUNCTION card_has_obligations(aid BIGINT) RETURNS BOOLEAN LANGUAGE SQL STABLE AS $$
+    SELECT EXISTS(SELECT 1 FROM account_currency ac WHERE ac.account_id=aid AND
+        COALESCE((SELECT SUM(CASE WHEN ft.type='transfer_in' THEN ft.amount ELSE -ft.amount END)
+            FROM financial_transaction ft WHERE ft.account_id=aid AND ft.currency_id=ac.currency_id AND ft.deleted_at IS NULL),0)<>0)
+    OR EXISTS(SELECT 1 FROM installment i JOIN installment_plan p ON p.id=i.installment_plan_id
+        JOIN financial_transaction ft ON ft.id=p.purchase_transaction_id WHERE ft.account_id=aid
+        AND NOT EXISTS(SELECT 1 FROM credit_card_statement_item bi JOIN credit_card_statement s ON s.id=bi.statement_id AND s.status='closed' WHERE bi.installment_id=i.id))
+    OR EXISTS(SELECT 1 FROM financial_transaction ft WHERE ft.account_id=aid AND ft.type='expense' AND ft.deleted_at IS NULL
+        AND NOT EXISTS(SELECT 1 FROM installment_plan p WHERE p.purchase_transaction_id=ft.id)
+        AND NOT EXISTS(SELECT 1 FROM credit_card_statement_item bi JOIN credit_card_statement s ON s.id=bi.statement_id AND s.status='closed' WHERE bi.transaction_id=ft.id))
+    OR EXISTS(SELECT 1 FROM credit_card_statement s WHERE s.account_id=aid AND s.status='closed'
+        AND COALESCE((SELECT SUM(billed_amount) FROM credit_card_statement_item WHERE statement_id=s.id),0)>0);
+$$;
+CREATE FUNCTION guard_card_closure() RETURNS trigger LANGUAGE plpgsql AS $$
+BEGIN
+    IF EXISTS(SELECT 1 FROM credit_card_settings WHERE account_id=OLD.id) THEN
+        IF OLD.status='closed' AND NEW.status<>OLD.status THEN
+            RAISE EXCEPTION 'Closed cards are terminal' USING ERRCODE='23514',CONSTRAINT='card_obligations';
+        END IF;
+        IF NEW.status='closed' AND OLD.status<>'closed' AND card_has_obligations(OLD.id) THEN
+            RAISE EXCEPTION 'Card obligations remain' USING ERRCODE='23514',CONSTRAINT='card_obligations';
+        END IF;
+    END IF;
+    RETURN NEW;
+END $$;
+CREATE TRIGGER card_close_obligations BEFORE UPDATE OF status ON account FOR EACH ROW EXECUTE FUNCTION guard_card_closure();
+CREATE FUNCTION guard_card_tracking_origin() RETURNS trigger LANGUAGE plpgsql AS $$
+BEGIN
+    IF NEW.created_at IS DISTINCT FROM OLD.created_at THEN
+        RAISE EXCEPTION 'Card tracking origin is immutable' USING ERRCODE='23514',CONSTRAINT='card_calendar_immutable';
+    END IF;
+    RETURN NEW;
+END $$;
+CREATE TRIGGER card_tracking_origin BEFORE UPDATE ON credit_card_settings FOR EACH ROW EXECUTE FUNCTION guard_card_tracking_origin();
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-app/src/credit_card.rs
@@
     AllocationConflict,
     LifecycleConflict,
     Storage,
+    StatementVersionConflict,
+    StatementNotReady,
+    BilledPurchaseImmutable,
+    OutstandingObligations,
 }
 
 #[derive(Clone, Debug, PartialEq, Eq)]
@@
 
 #[async_trait::async_trait]
 pub trait CardStore: Send + Sync {
+    async fn statements(&self,_owner:i64,_filter:StatementFilter)->Result<StatementPage,CardError> { Err(CardError::Storage) }
+    async fn statement(&self,_owner:i64,_id:i64)->Result<Statement,CardError> { Err(CardError::Storage) }
+    async fn statement_items(&self,_owner:i64,_id:i64,_limit:i64,_offset:i64)->Result<StatementItemPage,CardError> { Err(CardError::Storage) }
+    async fn close_statement(&self,_owner:i64,_id:i64,_expected_version:i64)->Result<Statement,CardError> { Err(CardError::Storage) }
+
     async fn installment_preview(
         &self,
         _owner: i64,
@@
     pub limit: i64,
     pub offset: i64,
     pub has_more: bool,
+}
+
+
+#[derive(Clone,Copy,Debug,PartialEq,Eq)]
+pub enum StatementStatus { Draft,Closed }
+impl StatementStatus {
+    pub fn as_str(self)->&'static str { match self { Self::Draft=>"draft",Self::Closed=>"closed" } }
+    pub fn parse(value:&str)->Result<Self,CardError> { match value { "draft"=>Ok(Self::Draft),"closed"=>Ok(Self::Closed),_=>Err(CardError::InvalidInput) } }
+}
+#[derive(Clone,Debug,PartialEq,Eq)]
+pub struct Statement {
+    pub id:i64,pub account_id:i64,pub currency_id:i64,pub currency_code:String,
+    pub period:BillingPeriod,pub billing_timezone:String,pub status:StatementStatus,pub version:i64,
+    pub closed_at:Option<chrono::DateTime<chrono::Utc>>,pub statement_total:BigDecimal,
+    pub allocated_payments:BigDecimal,pub remaining_payment:Option<BigDecimal>,pub payment_status:Option<String>,
+    pub is_overdue:bool,pub item_count:i64,pub can_close:bool,pub calculated_at:chrono::DateTime<chrono::Utc>,
+}
+#[derive(Clone,Debug)]
+pub struct StatementFilter {
+    pub account_id:i64,pub currency_id:Option<i64>,pub status:Option<StatementStatus>,pub limit:i64,pub offset:i64,
+}
+impl StatementFilter {
+    pub fn validate(&self)->Result<(),CardError> {
+        if self.account_id<=0 || self.currency_id.is_some_and(|id|id<=0) || !(1..=100).contains(&self.limit) || self.offset<0 {
+            return Err(CardError::InvalidInput);
+        }
+        Ok(())
+    }
+}
+#[derive(Clone,Debug)]
+pub struct StatementPage { pub items:Vec<Statement>,pub limit:i64,pub offset:i64,pub has_more:bool }
+#[derive(Clone,Debug,PartialEq,Eq)]
+pub struct StatementItem {
+    pub id:Option<i64>,pub statement_id:i64,pub purchase_transaction_id:i64,
+    pub installment_id:Option<i64>,pub installment_plan_id:Option<i64>,
+    pub billed_amount:BigDecimal,pub purchase_amount:BigDecimal,pub description:String,
+    pub installment_number:Option<u16>,pub installment_count:Option<u16>,pub scheduled_billing_date:Option<NaiveDate>,
+}
+#[derive(Clone,Debug)]
+pub struct StatementItemPage {
+    pub statement_id:i64,pub statement_version:i64,pub items:Vec<StatementItem>,
+    pub limit:i64,pub offset:i64,pub has_more:bool,
 }
 
 #[cfg(test)]
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-app/src/account.rs
@@
     NonzeroBalance,
     CardConfiguration,
     CardImmutable,
+    CardObligations,
     IdempotencyConflict,
 }
 #[async_trait]
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/src/credit_card.rs
@@
 
 pub(crate) fn storage(e: sqlx::Error) -> CardError {
     match e.as_database_error().and_then(|e| e.constraint()) {
+        Some("card_statement_not_ready") => CardError::StatementNotReady,
+        Some("card_statement_immutable") => CardError::LifecycleConflict,
+        Some("card_statement_integrity") => CardError::InvalidInput,
+        Some("card_billed_purchase_immutable") => CardError::BilledPurchaseImmutable,
+        Some("card_purchase_period") => CardError::ClosedPeriod,
+        Some("card_obligations") => CardError::OutstandingObligations,
         Some("card_timezone" | "card_configuration" | "card_currency_precision") => {
             CardError::InvalidInput
         }
@@
 
 #[async_trait]
 impl CardStore for Postgres {
+    async fn statements(&self,owner:i64,filter:StatementFilter)->Result<StatementPage,CardError> {
+        filter.validate()?;
+        let mut tx=self.pool.begin().await.map_err(storage)?;
+        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY").execute(&mut *tx).await.map_err(storage)?;
+        read_settings(&mut tx,owner,filter.account_id).await?;
+        let rows:Vec<StatementRow>=sqlx::query_as(&format!("SELECT {STATEMENT_FIELDS} {STATEMENT_SCOPE} AND s.account_id=$2
+            AND ($3::bigint IS NULL OR s.currency_id=$3) AND ($4::text IS NULL OR s.status=$4)
+            ORDER BY s.period_start DESC,s.id DESC LIMIT $5 OFFSET $6"))
+            .bind(owner).bind(filter.account_id).bind(filter.currency_id).bind(filter.status.map(StatementStatus::as_str))
+            .bind(filter.limit+1).bind(filter.offset).fetch_all(&mut *tx).await.map_err(storage)?;
+        let mut items=rows.into_iter().map(StatementRow::model).collect::<Result<Vec<_>,_>>()?;
+        let has_more=items.len()>filter.limit as usize;items.truncate(filter.limit as usize);
+        tx.commit().await.map_err(storage)?;
+        Ok(StatementPage { items,limit:filter.limit,offset:filter.offset,has_more })
+    }
+    async fn statement(&self,owner:i64,id:i64)->Result<Statement,CardError> {
+        if id<=0 { return Err(CardError::InvalidInput); }
+        let mut tx=self.pool.begin().await.map_err(storage)?;
+        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY").execute(&mut *tx).await.map_err(storage)?;
+        let result=read_statement(&mut tx,owner,id).await?;
+        tx.commit().await.map_err(storage)?;Ok(result)
+    }
+    async fn statement_items(&self,owner:i64,id:i64,limit:i64,offset:i64)->Result<StatementItemPage,CardError> {
+        if id<=0 || !(1..=100).contains(&limit) || offset<0 { return Err(CardError::InvalidInput); }
+        let mut tx=self.pool.begin().await.map_err(storage)?;
+        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY").execute(&mut *tx).await.map_err(storage)?;
+        let statement=read_statement(&mut tx,owner,id).await?;
+        let query=if statement.status==StatementStatus::Draft {
+            "SELECT NULL::bigint AS id,$1::bigint AS statement_id,v.* FROM card_statement_sources($1) v
+                ORDER BY purchase_transaction_id,installment_id NULLS FIRST LIMIT $2 OFFSET $3"
+        } else {
+            "SELECT bi.id,bi.statement_id,ft.id AS purchase_transaction_id,bi.installment_id,ip.id AS plan_id,
+                bi.billed_amount,ft.amount AS purchase_amount,bi.description_snapshot::text AS description,
+                bi.installment_number,bi.installment_count,i.scheduled_billing_date
+             FROM credit_card_statement_item bi LEFT JOIN installment i ON i.id=bi.installment_id
+             LEFT JOIN installment_plan ip ON ip.id=i.installment_plan_id
+             JOIN financial_transaction ft ON ft.id=COALESCE(bi.transaction_id,ip.purchase_transaction_id)
+             WHERE bi.statement_id=$1 ORDER BY ft.id,bi.installment_id NULLS FIRST LIMIT $2 OFFSET $3"
+        };
+        let rows:Vec<StatementItemRow>=sqlx::query_as(query).bind(id).bind(limit+1).bind(offset).fetch_all(&mut *tx).await.map_err(storage)?;
+        let mut items=rows.into_iter().map(StatementItemRow::model).collect::<Result<Vec<_>,_>>()?;
+        let has_more=items.len()>limit as usize;items.truncate(limit as usize);
+        tx.commit().await.map_err(storage)?;
+        Ok(StatementItemPage { statement_id:id,statement_version:statement.version,items,limit,offset,has_more })
+    }
+    async fn close_statement(&self,owner:i64,id:i64,expected_version:i64)->Result<Statement,CardError> {
+        if id<=0 || expected_version<=0 { return Err(CardError::InvalidInput); }
+        let mut tx=self.pool.begin().await.map_err(storage)?;
+        let account:Option<i64>=sqlx::query_scalar(&format!("SELECT s.account_id {STATEMENT_SCOPE} AND s.id=$2"))
+            .bind(owner).bind(id).fetch_optional(&mut *tx).await.map_err(storage)?;
+        let account=account.ok_or(CardError::NotFound)?;
+        let state:Option<String>=sqlx::query_scalar("SELECT a.status FROM account a JOIN person p ON p.id=a.person_id
+            WHERE a.id=$2 AND p.user_id=$1 AND a.deleted_at IS NULL AND p.deleted_at IS NULL FOR UPDATE OF a")
+            .bind(owner).bind(account).fetch_optional(&mut *tx).await.map_err(storage)?;
+        let state=state.ok_or(CardError::NotFound)?;
+        sqlx::query("SELECT id FROM credit_card_statement WHERE id=$1 FOR UPDATE").bind(id).execute(&mut *tx).await.map_err(storage)?;
+        let current=read_statement(&mut tx,owner,id).await?;
+        if current.status==StatementStatus::Closed { tx.commit().await.map_err(storage)?;return Ok(current); }
+        if state=="closed" { return Err(CardError::LifecycleConflict); }
+        if current.version!=expected_version { return Err(CardError::StatementVersionConflict); }
+        if !current.can_close { return Err(CardError::StatementNotReady); }
+        sqlx::query("INSERT INTO credit_card_statement_item(statement_id,transaction_id,installment_id,billed_amount,description_snapshot,installment_number,installment_count)
+            SELECT $1,transaction_id,installment_id,billed_amount,description,installment_number,installment_count FROM card_statement_sources($1)")
+            .bind(id).execute(&mut *tx).await.map_err(storage)?;
+        sqlx::query("UPDATE credit_card_statement SET status='closed',closed_at=clock_timestamp() WHERE id=$1")
+            .bind(id).execute(&mut *tx).await.map_err(storage)?;
+        let settings=read_settings(&mut tx,owner,account).await?;
+        let next=BillingPeriod::containing(current.period.period_end_exclusive,settings.closing_day,settings.due_days_after_close)?;
+        sqlx::query("INSERT INTO credit_card_statement(account_id,currency_id,period_start,period_end_exclusive,closing_date,due_date,billing_timezone) VALUES($1,$2,$3,$4,$5,$6,$7)")
+            .bind(account).bind(current.currency_id).bind(next.period_start).bind(next.period_end_exclusive).bind(next.closing_date)
+            .bind(next.due_date).bind(current.billing_timezone).execute(&mut *tx).await.map_err(storage)?;
+        let result=read_statement(&mut tx,owner,id).await?;
+        tx.commit().await.map_err(storage)?;Ok(result)
+    }
+
     async fn installment_preview(
         &self,
         owner: i64,
@@
         if future || local_date < tracked_start {
             return Err(CardError::ClosedPeriod);
         }
+        let closed:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM credit_card_statement WHERE account_id=$1 AND currency_id=$2 AND status='closed' AND $3::date>=period_start AND $3::date<period_end_exclusive)")
+            .bind(input.account_id).bind(input.currency_id).bind(local_date).fetch_one(&mut *tx).await.map_err(storage)?;
+        if closed { return Err(CardError::ClosedPeriod); }
         let period = BillingPeriod::containing(
             local_date,
             settings.closing_day,
@@
                 .map_err(storage)?;
         let plan = decode_plan_row(row.ok_or(CardError::NotFound)?)?;
         let settings = read_settings(&mut tx, owner, plan.account_id).await?;
-        let rows:Vec<(i64,i16,BigDecimal,chrono::NaiveDate)>=sqlx::query_as("SELECT id,installment_number,principal_amount,scheduled_billing_date FROM installment WHERE installment_plan_id=$1 ORDER BY installment_number")
+        let rows:Vec<(i64,i16,BigDecimal,chrono::NaiveDate,Option<i64>)>=sqlx::query_as("SELECT i.id,i.installment_number,i.principal_amount,i.scheduled_billing_date,(SELECT bi.statement_id FROM credit_card_statement_item bi JOIN credit_card_statement bs ON bs.id=bi.statement_id AND bs.status='closed' WHERE bi.installment_id=i.id) FROM installment i WHERE i.installment_plan_id=$1 ORDER BY i.installment_number")
             .bind(id).fetch_all(&mut *tx).await.map_err(storage)?;
         let installments = rows
             .into_iter()
-            .map(|(id, n, principal_amount, scheduled_billing_date)| {
+            .map(|(id, n, principal_amount, scheduled_billing_date, billed)| {
                 Ok(InstallmentRecord {
                     id,
                     fields: InstallmentDraft {
@@
                         principal_amount,
                         scheduled_billing_date,
                     },
-                    billed_statement_id: None,
+                    billed_statement_id: billed,
                 })
             })
             .collect::<Result<Vec<_>, CardError>>()?;
@@
             .map_err(storage)?;
         read_settings(&mut tx, owner, filter.account_id).await?;
         let rows:Vec<PlanRow>=sqlx::query_as(&format!("SELECT {PLAN_FIELDS} {PLAN_SCOPE} AND ft.account_id=$2
-            AND ($3::bigint IS NULL OR ft.currency_id=$3) AND ($4::text IS NULL OR $4='active') ORDER BY ip.id DESC LIMIT $5 OFFSET $6"))
+            AND ($3::bigint IS NULL OR ft.currency_id=$3) AND ($4::text IS NULL OR ($4='fully_billed')=billing.fully_billed) ORDER BY ip.id DESC LIMIT $5 OFFSET $6"))
             .bind(owner).bind(filter.account_id).bind(filter.currency_id).bind(filter.status.map(PlanStatus::as_str))
             .bind(filter.limit+1).bind(filter.offset).fetch_all(&mut *tx).await.map_err(storage)?;
         let mut items = rows
@@
         spendsense_app::transaction::validate_amount(&input.amount, places)
             .map_err(|_| CardError::InvalidInput)?;
         let old_amount = if let Some(id) = input.transaction_id {
-            let (amount,planned):(BigDecimal,bool)=sqlx::query_as("SELECT ft.amount,EXISTS(SELECT 1 FROM installment_plan p WHERE p.purchase_transaction_id=ft.id) FROM financial_transaction ft WHERE ft.id=$1 AND ft.account_id=$2 AND ft.currency_id=$3 AND ft.type='expense' AND NOT ft.is_opening_balance AND ft.deleted_at IS NULL")
+            let (amount,planned,billed):(BigDecimal,bool,bool)=sqlx::query_as("SELECT ft.amount,EXISTS(SELECT 1 FROM installment_plan p WHERE p.purchase_transaction_id=ft.id),EXISTS(SELECT 1 FROM credit_card_statement_item bi WHERE bi.transaction_id=ft.id) FROM financial_transaction ft WHERE ft.id=$1 AND ft.account_id=$2 AND ft.currency_id=$3 AND ft.type='expense' AND NOT ft.is_opening_balance AND ft.deleted_at IS NULL")
                 .bind(id).bind(input.account_id).bind(input.currency_id).fetch_optional(&mut *tx).await.map_err(storage)?
                 .ok_or(CardError::NotFound)?;
-            if planned {
-                return Err(CardError::ImmutablePurchase);
-            }
+            if planned { return Err(CardError::ImmutablePurchase); }
+            if billed { return Err(CardError::BilledPurchaseImmutable); }
             amount
         } else {
             BigDecimal::from(0)
@@
     String,
     i16,
     chrono::NaiveDate,
+    bool,
 );
-const PLAN_FIELDS: &str = "ip.id,ft.id,ft.account_id,ft.currency_id,c.code,ft.amount,ft.description,ip.installment_count,ip.first_billing_date";
+const PLAN_FIELDS: &str = "ip.id,ft.id,ft.account_id,ft.currency_id,c.code,ft.amount,ft.description,ip.installment_count,ip.first_billing_date,billing.fully_billed";
 const PLAN_SCOPE:&str="FROM installment_plan ip JOIN financial_transaction ft ON ft.id=ip.purchase_transaction_id
     JOIN account a ON a.id=ft.account_id JOIN person p ON p.id=a.person_id JOIN currency c ON c.id=ft.currency_id
+    JOIN LATERAL (SELECT NOT EXISTS(SELECT 1 FROM installment i WHERE i.installment_plan_id=ip.id AND NOT EXISTS(
+        SELECT 1 FROM credit_card_statement_item bi JOIN credit_card_statement bs ON bs.id=bi.statement_id AND bs.status='closed' WHERE bi.installment_id=i.id)) AS fully_billed) billing ON true
     WHERE p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL AND ft.deleted_at IS NULL";
 fn decode_plan_row(r: PlanRow) -> Result<PlanListItem, CardError> {
     Ok(PlanListItem {
@@
         currency_code: r.4,
         purchase_amount: r.5,
         description: r.6,
-        status: PlanStatus::Active,
+        status: if r.9 { PlanStatus::FullyBilled } else { PlanStatus::Active },
     })
 }
+
+#[derive(sqlx::FromRow)]
+struct StatementRow {
+    id:i64,account_id:i64,currency_id:i64,currency_code:String,
+    period_start:chrono::NaiveDate,period_end_exclusive:chrono::NaiveDate,closing_date:chrono::NaiveDate,due_date:chrono::NaiveDate,
+    billing_timezone:String,status:String,version:i64,closed_at:Option<chrono::DateTime<chrono::Utc>>,
+    statement_total:BigDecimal,item_count:i64,local_today:chrono::NaiveDate,account_status:String,calculated_at:chrono::DateTime<chrono::Utc>,
+}
+impl StatementRow {
+    fn model(self)->Result<Statement,CardError> {
+        let status=StatementStatus::parse(&self.status).map_err(|_|CardError::Storage)?;
+        let period=BillingPeriod { period_start:self.period_start,period_end_exclusive:self.period_end_exclusive,
+            closing_date:self.closing_date,due_date:self.due_date };
+        let remaining_payment=(status==StatementStatus::Closed).then(||self.statement_total.clone().max(0.into()));
+        let payment_status=remaining_payment.as_ref().map(|r|if r==&BigDecimal::from(0) { "paid".into() } else { "unpaid".into() });
+        let is_overdue=remaining_payment.as_ref().is_some_and(|r|period.is_overdue(self.local_today,r));
+        Ok(Statement { id:self.id,account_id:self.account_id,currency_id:self.currency_id,currency_code:self.currency_code,
+            can_close:status==StatementStatus::Draft && self.account_status!="closed" && self.local_today>=period.period_end_exclusive,
+            period,billing_timezone:self.billing_timezone,status,version:self.version,closed_at:self.closed_at,
+            statement_total:self.statement_total,allocated_payments:0.into(),remaining_payment,payment_status,is_overdue,
+            item_count:self.item_count,calculated_at:self.calculated_at })
+    }
+}
+const STATEMENT_FIELDS:&str="s.*,c.code AS currency_code,a.status AS account_status,
+    (clock_timestamp() AT TIME ZONE s.billing_timezone)::date AS local_today,clock_timestamp() AS calculated_at,
+    CASE WHEN s.status='closed' THEN COALESCE((SELECT SUM(billed_amount) FROM credit_card_statement_item WHERE statement_id=s.id),0)
+        ELSE COALESCE((SELECT SUM(billed_amount) FROM card_statement_sources(s.id)),0) END AS statement_total,
+    CASE WHEN s.status='closed' THEN (SELECT count(*) FROM credit_card_statement_item WHERE statement_id=s.id)
+        ELSE (SELECT count(*) FROM card_statement_sources(s.id)) END AS item_count";
+const STATEMENT_SCOPE:&str="FROM credit_card_statement s JOIN account a ON a.id=s.account_id JOIN person p ON p.id=a.person_id
+    JOIN currency c ON c.id=s.currency_id WHERE p.user_id=$1 AND a.deleted_at IS NULL AND p.deleted_at IS NULL";
+pub(crate) async fn read_statement(tx:&mut Transaction<'_,Pg>,owner:i64,id:i64)->Result<Statement,CardError> {
+    let row:Option<StatementRow>=sqlx::query_as(&format!("SELECT {STATEMENT_FIELDS} {STATEMENT_SCOPE} AND s.id=$2"))
+        .bind(owner).bind(id).fetch_optional(&mut **tx).await.map_err(storage)?;
+    row.ok_or(CardError::NotFound)?.model()
+}
+#[derive(sqlx::FromRow)]
+struct StatementItemRow {
+    id:Option<i64>,statement_id:i64,purchase_transaction_id:i64,installment_id:Option<i64>,plan_id:Option<i64>,
+    billed_amount:BigDecimal,purchase_amount:BigDecimal,description:String,
+    installment_number:Option<i16>,installment_count:Option<i16>,scheduled_billing_date:Option<chrono::NaiveDate>,
+}
+impl StatementItemRow {
+    fn model(self)->Result<StatementItem,CardError> {
+        Ok(StatementItem { id:self.id,statement_id:self.statement_id,purchase_transaction_id:self.purchase_transaction_id,
+            installment_id:self.installment_id,installment_plan_id:self.plan_id,billed_amount:self.billed_amount,
+            purchase_amount:self.purchase_amount,description:self.description,
+            installment_number:self.installment_number.map(u16::try_from).transpose().map_err(|_|CardError::Storage)?,
+            installment_count:self.installment_count.map(u16::try_from).transpose().map_err(|_|CardError::Storage)?,
+            scheduled_billing_date:self.scheduled_billing_date })
+    }
+}
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/src/account.rs
@@
             "card_single_currency" | "card_calendar_immutable" | "card_account_type_immutable",
         ) => AccountError::CardImmutable,
         Some("card_settings_immutable") => AccountError::Closed,
+        Some("card_obligations") => AccountError::CardObligations,
         _ => AccountError::Storage,
     }
 }
@@
             && current.currencies.iter().any(|c| !c.balance.is_zero())
         {
             return Err(AccountError::NonzeroBalance);
+        }
+        if current.category=="credit" && status==AccountStatus::Closed {
+            let remaining:bool=sqlx::query_scalar("SELECT card_has_obligations($1)").bind(id)
+                .fetch_one(&mut *tx).await.map_err(storage)?;
+            if remaining { return Err(AccountError::CardObligations); }
         }
         sqlx::query(
             "UPDATE account SET name=$2,alias=$3,account_type_id=$4,status=$5,
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/src/transaction.rs
@@
 }
 pub(crate) fn storage(e: sqlx::Error) -> TransactionError {
     match e.as_database_error().and_then(|e| e.constraint()) {
+        Some("card_billed_purchase_immutable") => TransactionError::Card(spendsense_app::credit_card::CardError::BilledPurchaseImmutable),
         Some("card_purchase_period") => {
             TransactionError::Card(spendsense_app::credit_card::CardError::ClosedPeriod)
         }
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/account.rs
@@
             "idempotency_conflict",
             "Key was already used with different account content",
         ),
+        AccountError::CardObligations => (StatusCode::CONFLICT,"card_obligations","Resolve debt, unbilled charges and unpaid statements before closing the card"),
         AccountError::CardImmutable => (
             StatusCode::CONFLICT,
             "card_configuration_immutable",
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/credit_card.rs
@@
 }
 pub(crate) fn map_error(e: CardError, id: RequestId) -> ApiError {
     let (status, code, message) = match e {
+        CardError::StatementVersionConflict => (StatusCode::CONFLICT,"statement_version_conflict","Statement changed; refresh and review before closing"),
+        CardError::StatementNotReady => (StatusCode::CONFLICT,"statement_not_ready","The billing period has not ended"),
+        CardError::BilledPurchaseImmutable => (StatusCode::CONFLICT,"billed_purchase_immutable","Billed financial fields cannot be changed"),
+        CardError::OutstandingObligations => (StatusCode::CONFLICT,"card_obligations","Card obligations remain"),
         CardError::Storage => return ApiError::internal(id),
         CardError::InvalidInput => return ApiError::validation(id, invalid_fields()),
         CardError::NotFound => (StatusCode::NOT_FOUND, "not_found", "Resource not found"),
*** End Patch
```


Latest Stage 3 checkpoint (2026-11-15): optional financed purchase creation, exact immutable schedule storage, historical operation metadata replay, plan-aware transaction/dashboard reads, installment preview and plan detail/list are implemented. The full workspace suite passed 96 tests (20 app, 36 HTTP, 40 DB) before final focused guard/calendar additions; the final eight installment DB tests now pass, including active-card insertion, 100/3 persisted rounding and SQL/Rust calendar equivalence across connection timezones. Workspace all-target Clippy, formatting and whitespace checks pass. Next: stage 4 statement tables, membership, atomic closure/next draft, closed-source protections, real billed plan status/links, and full card closure obligations. Stage 5 payments/allocations and stage 6 summary/forecast/frontend fixtures remain active scope. No app database migration, deployment or frontend implementation has occurred.

Stage 3 calendar correction before coding: PostgreSQL evidence shows date_trunc('month', DATE '1994-12-31') under Pacific/Kiritimati yields 1995-01-01 through implicit timestamptz conversion, while explicit timestamp-without-timezone gives 1994-12-01. Cast the helper's local DATE to timestamp explicitly, preserving intended immutable date-only semantics. Add a SQL-vs-Rust period test across UTC, Mexico City and Kiritimati, including date-line, leap and closing boundaries. This implements the agreed timezone-independent behavior within the inventoried migration/test paths.

Stage 3 rounding cross-layer check before coding: extend the existing SQL-integrity test with a successful app-created 100/3 plan and assert saved amounts 33.34,33.33,33.33. This confirms the Rust distribution and deferred PostgreSQL validator agree on a non-even division, supplementing their rejection cases.

Stage 3 verification (2026-11-15): atomic financed creation, exact guarded schedules, original receipt metadata, plan-aware history/dashboard, optional plan POST input, saved credit warnings, read-only schedule preview and owner-scoped plan detail/list are implemented. Full workspace passed 96 tests (20 app + 36 HTTP + 40 PostgreSQL) before the final direct-SQL active-card guard; target the seven installment tests after that guard. Warnings-denied workspace Clippy passes. Plan status/billed_statement_id remains unbilled/active until stage 4 adds statements and derives those fields from closed bill items; payment operations and full closure/capability rules remain outstanding.

Stage 3 knowledge deviation: create per-operation GET plan detail/list and POST schedule-preview pages alongside the inventoried shared card rules; update existing transaction endpoint pages to reflect the verified additive contract. This is documentation-only and does not expand application scope.

Stage 3 direct-SQL lifecycle completion before coding: guard_card_plan_write must read and lock the source parent state and require active, matching ordinary financing creation. Add an immediate insertion-failure test for an inactive card with an otherwise valid unplanned expense, so the failure cannot be attributed only to a later incomplete-schedule commit check. This is the existing active-write invariant, not a new endpoint or scope.

Stage 3 financial-edit error ordering before coding: immediately after merging a planned source patch, compare its complete financial fields with the original while permitting description/notes differences. Return Card(ImmutablePurchase) before position/category validation on a forbidden change; apply the same early check before deleting a planned source. The database guard remains authoritative for direct SQL. Extend the existing planned-source test with a changed currency to prove the action remains an immutability conflict rather than a misleading missing-position error. This completes the already agreed planned-purchase protection, not a new restriction.

### Final Stage 3 read/HTTP verification patch — specified before coding

Add real PostgreSQL read-only preview/plan-detail/list ownership and pagination coverage, including preview-to-created schedule equivalence and inactive history. Extend the card HTTP mock only for the new operations and exercise exact amounts, derived due dates, null preview IDs, saved installment IDs, pagination and invalid/stale inputs. Extend the transaction routed test to prove financed create carries its plan command and full price, including nonblocking saved over-limit warnings. Update the documented success example with additive response fields and verify new routes remain authenticated with expected OpenAPI statuses.

```diff
*** Begin Patch
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/tests/installments.rs
@@
     assert!(replay.credit_impact.is_none());
     assert!(replay.warnings.is_empty());
 }
+
+#[sqlx::test(migrations=false)]
+async fn previews_are_read_only_and_plan_reads_are_paged_and_owner_scoped(pool:PgPool) {
+    use spendsense_app::credit_card::{InstallmentPreviewInput,PlanFilter,PlanStatus};
+    let (db,user,card,category)=fixture(pool.clone()).await;
+    let command=purchase(card,category,"12000");
+    let preview_input=InstallmentPreviewInput { account_id:card,currency_id:2,amount:command.fields.amount.clone(),
+        transaction_date:command.fields.transaction_date,plan:command.installment_plan.clone().unwrap() };
+    let preview=db.installment_preview(user,preview_input.clone()).await.unwrap();
+    assert_eq!(preview.installments.len(),12);
+    assert_eq!(preview.credit_impact.projected_available_credit,Some(8000.into()));
+    assert_eq!(counts(&pool).await,(0,0,0,0));
+    let mut stale=preview_input;stale.plan.expected_settings_version=2;
+    assert_eq!(db.installment_preview(user,stale).await,Err(CardError::VersionConflict));
+    let created=Transactions::new(db.clone()).create_with_plan(user,"previewed",command).await.unwrap();
+    let summary=created.installment_plan.unwrap();
+    let details=db.get_plan(user,summary.id).await.unwrap();
+    assert_eq!(details.plan.purchase_amount,BigDecimal::from(12000));assert_eq!(details.plan.summary,summary);
+    assert_eq!(details.installments.len(),12);
+    for (actual,expected) in details.installments.iter().zip(preview.installments) {
+        assert!(actual.id>0);assert_eq!(actual.fields,expected);assert_eq!(actual.billed_statement_id,None);
+    }
+    let filter=|offset|PlanFilter { account_id:card,currency_id:Some(2),status:Some(PlanStatus::Active),limit:1,offset };
+    let page=db.list_plans(user,filter(0)).await.unwrap();assert_eq!(page.items.len(),1);assert!(!page.has_more);
+    assert!(db.list_plans(user,filter(1)).await.unwrap().items.is_empty());
+    let other=db.provision(&Identity { issuer:"https://installments.test/".into(),subject:"other".into() },"other@installments.test").await.unwrap();
+    assert_eq!(db.get_plan(other.id,summary.id).await,Err(CardError::NotFound));
+    assert!(matches!(db.list_plans(other.id,filter(0)).await,Err(CardError::NotFound)));
+    sqlx::query("UPDATE account SET status='inactive' WHERE id=$1").bind(card).execute(&pool).await.unwrap();
+    assert!(db.get_plan(user,summary.id).await.is_ok());assert_eq!(db.list_plans(user,filter(0)).await.unwrap().items.len(),1);
+}
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/credit_card.rs
@@
     }
     #[async_trait::async_trait]
     impl CardStore for Store {
+        async fn installment_preview(&self,owner:i64,input:InstallmentPreviewInput)->Result<InstallmentPreview,CardError> {
+            let settings=self.settings(owner,input.account_id).await?;
+            let date=input.transaction_date.date_naive();
+            let period=BillingPeriod::containing(date,settings.closing_day,settings.due_days_after_close)?;
+            let installments=build_schedule(&input.amount,2,&input.plan,&settings,date,&period)?;
+            let balance=bigdecimal::BigDecimal::from(-19500);
+            let impact=credit_impact(settings.credit_limit.as_ref(),&balance,&(&balance-&input.amount));
+            Ok(InstallmentPreview { account_id:input.account_id,currency_id:input.currency_id,currency_code:"MXN".into(),
+                purchase_amount:input.amount,settings,installments,credit_impact:impact })
+        }
+        async fn get_plan(&self,owner:i64,id:i64)->Result<PlanDetails,CardError> {
+            if id!=51 { return Err(CardError::NotFound); }
+            let settings=self.settings(owner,7).await?;
+            let date="2026-11-15".parse().unwrap();
+            let period=BillingPeriod::containing(date,settings.closing_day,settings.due_days_after_close)?;
+            let summary=PlanSummary { id,installment_count:12,first_billing_date:period.closing_date };
+            let drafts=build_schedule(&12000.into(),2,&PlanInput { installment_count:12,first_billing_date:Some(period.closing_date),
+                expected_settings_version:settings.version },&settings,date,&period)?;
+            Ok(PlanDetails { plan:PlanListItem { summary,purchase_transaction_id:101,account_id:7,currency_id:2,
+                currency_code:"MXN".into(),purchase_amount:12000.into(),description:"Product".into(),status:PlanStatus::Active },
+                settings,installments:drafts.into_iter().enumerate().map(|(n,fields)|InstallmentRecord { id:600+n as i64,
+                    fields,billed_statement_id:None }).collect() })
+        }
+        async fn list_plans(&self,owner:i64,filter:PlanFilter)->Result<PlanPage,CardError> {
+            filter.validate()?;self.settings(owner,filter.account_id).await?;
+            let plan=self.get_plan(owner,51).await?.plan;
+            let items=if filter.offset==0 && filter.currency_id.is_none_or(|id|id==2)
+                && filter.status!=Some(PlanStatus::FullyBilled) { vec![plan] } else { vec![] };
+            Ok(PlanPage { items,limit:filter.limit,offset:filter.offset,has_more:false })
+        }
+
         async fn settings(&self, owner: i64, account: i64) -> Result<CardSettings, CardError> {
             assert_eq!(owner, 42);
             if account != 7 {
@@
             assert_eq!(json["error"]["request_id"], request_id);
         }
         (status, json)
+    }
+    #[tokio::test]
+    async fn installment_preview_and_plan_reads_preserve_amounts_dates_and_pagination() {
+        let app=app();
+        let body=r#"{"currency_id":2,"amount":"12000.00","transaction_date":"2026-11-15T12:00:00-06:00","installment_count":12,"expected_settings_version":1}"#;
+        let (status,v)=request(app.clone(),"POST","/v1/accounts/7/installment-preview",body).await;
+        assert_eq!(status,StatusCode::OK);assert_eq!(v["data"]["purchase_amount"],"12000");
+        assert_eq!(v["data"]["installments"].as_array().unwrap().len(),12);
+        assert_eq!(v["data"]["installments"][0]["principal_amount"],"1000");
+        assert!(v["data"]["installments"][0]["id"].is_null());
+        assert_eq!(v["data"]["installments"][0]["due_date"],"2026-12-10");
+        assert_eq!(v["data"]["credit_impact"]["projected_over_limit_amount"],"11500");
+        assert_eq!(v["data"]["warnings"][0]["blocking"],false);
+        let (status,v)=request(app.clone(),"GET","/v1/installment-plans/51","").await;
+        assert_eq!(status,StatusCode::OK);assert_eq!(v["data"]["purchase_transaction_id"],101);
+        assert_eq!(v["data"]["purchase_amount"],"12000");assert_eq!(v["data"]["installments"][0]["id"],600);
+        let (status,v)=request(app.clone(),"GET","/v1/accounts/7/installment-plans?limit=1","").await;
+        assert_eq!(status,StatusCode::OK);assert_eq!(v["data"].as_array().unwrap().len(),1);
+        assert_eq!(v["pagination"]["limit"],1);assert_eq!(v["pagination"]["has_more"],false);
+        let (status,v)=request(app.clone(),"GET","/v1/accounts/7/installment-plans?offset=1","").await;
+        assert_eq!(status,StatusCode::OK);assert_eq!(v["data"],serde_json::json!([]));
+        for query in ["limit=0","limit=101","offset=-1","status=paid","currency_id=0","unknown=1"] {
+            assert_eq!(request(app.clone(),"GET",&format!("/v1/accounts/7/installment-plans?{query}"),"").await.0,StatusCode::BAD_REQUEST);
+        }
+        assert_eq!(request(app.clone(),"GET","/v1/installment-plans/99","").await.0,StatusCode::NOT_FOUND);
+        assert_eq!(request(app.clone(),"POST","/v1/accounts/7/installment-preview",&body.replace(":12,",":121,")).await.0,StatusCode::BAD_REQUEST);
+        assert_eq!(request(app,"POST","/v1/accounts/7/installment-preview",&body.replace("\"expected_settings_version\":1","\"expected_settings_version\":2")).await.0,StatusCode::CONFLICT);
     }
     #[tokio::test]
     async fn card_routes_read_clear_and_warn_without_blocking() {
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/transaction.rs
@@
     }))
 }
 
-#[utoipa::path(post,path="/v1/transactions",tag="Transactions",security(("bearer_auth"=[])),params(("Idempotency-Key"=String,Header,description="Required 1-128 ASCII letters/digits or -_.:; reuse for retries of the same create")),request_body(content=CreateTransaction,example=json!({"account_id":1,"currency_id":1,"type":"income","category_id":1,"amount":"1250.00","transaction_date":"2026-11-12T10:00:00-06:00","description":"Salary"})),responses((status=201,description="Created or original creation snapshot replayed. Keys retained indefinitely per user; normalized amounts and UTC instants compare equally.",body=DataEnvelope<TransactionResponse>,example=json!({"data":{"id":7,"account_id":1,"currency_id":1,"type":"income","category_id":1,"adjustment_direction":null,"amount":"1250","transaction_date":"2026-11-12T16:00:00+00:00","description":"Salary","notes":null,"is_opening_balance":false,"created_at":"2026-11-12T16:00:00+00:00","updated_at":"2026-11-12T16:00:00+00:00"}})),(status=400,description="Invalid input or unavailable category",body=crate::error::ErrorEnvelope),(status=401,description="Bearer access token required",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=500,description="Internal error",body=crate::error::ErrorEnvelope),(status=404,description="Missing or foreign resource",body=crate::error::ErrorEnvelope),(status=409,description="Lifecycle, opening, idempotency or concurrent-change conflict",body=crate::error::ErrorEnvelope)))]
+#[utoipa::path(post,path="/v1/transactions",tag="Transactions",security(("bearer_auth"=[])),params(("Idempotency-Key"=String,Header,description="Required 1-128 ASCII letters/digits or -_.:; reuse for retries of the same create")),request_body(content=CreateTransaction,example=json!({"account_id":1,"currency_id":1,"type":"income","category_id":1,"amount":"1250.00","transaction_date":"2026-11-12T10:00:00-06:00","description":"Salary"})),responses((status=201,description="Created or original creation snapshot replayed. Keys retained indefinitely per user; normalized amounts and UTC instants compare equally.",body=DataEnvelope<TransactionResponse>,example=json!({"data":{"id":7,"transfer_id":null,"installment_plan":null,"credit_impact":null,"warnings":[],"account_id":1,"currency_id":1,"type":"income","category_id":1,"adjustment_direction":null,"amount":"1250","transaction_date":"2026-11-12T16:00:00+00:00","description":"Salary","notes":null,"is_opening_balance":false,"created_at":"2026-11-12T16:00:00+00:00","updated_at":"2026-11-12T16:00:00+00:00"}})),(status=400,description="Invalid input or unavailable category",body=crate::error::ErrorEnvelope),(status=401,description="Bearer access token required",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=500,description="Internal error",body=crate::error::ErrorEnvelope),(status=404,description="Missing or foreign resource",body=crate::error::ErrorEnvelope),(status=409,description="Lifecycle, opening, idempotency or concurrent-change conflict",body=crate::error::ErrorEnvelope)))]
 pub(crate) async fn create(
     State(state): State<Arc<AppState>>,
     Extension(id): Extension<RequestId>,
@@
     }
     #[async_trait]
     impl TransactionStore for Store {
+        async fn create_with_plan(&self,u:i64,key:&str,command:TransactionCreate)->Result<Transaction,TransactionError> {
+            if let Some(plan)=command.installment_plan {
+                assert_eq!((u,key),(42,"test-key"));
+                if plan.expected_settings_version!=1 { return Err(TransactionError::Card(spendsense_app::credit_card::CardError::VersionConflict)); }
+                let mut v=row();v.fields=command.fields;
+                let period=spendsense_app::credit_card::BillingPeriod::containing(v.fields.transaction_date.date_naive(),20,20).unwrap();
+                v.installment_plan=Some(spendsense_app::credit_card::PlanSummary { id:51,installment_count:plan.installment_count,
+                    first_billing_date:plan.first_billing_date.unwrap_or(period.closing_date) });
+                let impact=spendsense_app::credit_card::credit_impact(Some(&20000.into()),&0.into(),&(-&v.fields.amount));
+                if impact.warns() { v.warnings.push(spendsense_app::credit_card::CardWarning::CreditLimitExceeded); }
+                v.credit_impact=Some(impact);Ok(v)
+            } else { self.create(u,key,command.fields).await }
+        }
+
         async fn list(
             &self,
             u: i64,
@@
         (status, json)
     }
     const CREATE: &str = r#"{"account_id":1,"currency_id":1,"type":"income","category_id":1,"amount":"10.00","transaction_date":"2026-11-12T10:00:00-06:00","description":" Income "}"#;
+    #[tokio::test]
+    async fn financed_create_preserves_full_price_and_returns_schedule_identity() {
+        let body=r#"{"account_id":1,"currency_id":1,"type":"expense","category_id":1,"amount":"12000.00","transaction_date":"2026-11-15T12:00:00-06:00","description":"Product","installment_plan":{"installment_count":12,"expected_settings_version":1}}"#;
+        let (status,v)=request("POST","/v1/transactions",body,true).await;
+        assert_eq!(status,StatusCode::CREATED);assert_eq!(v["data"]["amount"],"12000");
+        assert_eq!(v["data"]["installment_plan"]["id"],51);assert_eq!(v["data"]["installment_plan"]["installment_count"],12);
+        assert_eq!(v["data"]["credit_impact"]["projected_available_credit"],"8000");
+        let (status,v)=request("POST","/v1/transactions",&body.replace("12000.00","21000.00"),true).await;
+        assert_eq!(status,StatusCode::CREATED);assert_eq!(v["data"]["warnings"][0]["code"],"credit_limit_exceeded");
+        assert_eq!(v["data"]["warnings"][0]["blocking"],false);
+        for invalid in [body.replace(":12,",":121,"),body.replace("\"expense\"","\"income\""),body.replace("\"expected_settings_version\":1","\"expected_settings_version\":0")] {
+            assert_eq!(request("POST","/v1/transactions",&invalid,true).await.0,StatusCode::BAD_REQUEST);
+        }
+    }
     #[tokio::test]
     async fn routed_contract() {
         let (s, j) = request("POST", "/v1/transactions", CREATE, true).await;
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/lib.rs
@@
             ("GET", "/v1/accounts/7/credit-card-settings"),
             ("PATCH", "/v1/accounts/7/credit-card-settings"),
             ("POST", "/v1/accounts/7/credit-impact-preview"),
+            ("POST", "/v1/accounts/7/installment-preview"),
+            ("GET", "/v1/accounts/7/installment-plans"),
+            ("GET", "/v1/installment-plans/51"),
         ] {
             let response = app
                 .clone()
@@
         assert_local_references(&spec, &spec);
         assert_eq!(spec["paths"].as_object().unwrap().len(), 22);
         for (path, method, expected) in [
+            ("/v1/accounts/{accountId}/installment-preview","post",vec!["200","400","401","403","404","409","500"]),
+            ("/v1/accounts/{accountId}/installment-plans","get",vec!["200","400","401","403","404","500"]),
+            ("/v1/installment-plans/{planId}","get",vec!["200","400","401","403","404","500"]),
             (
                 "/v1/accounts/{accountId}/credit-card-settings",
                 "get",
*** End Patch
```


### Final Stage 3.4 installment preview and plan read patch — specified before coding

Add the three inventoried card operations with typed application ports/results, exact currency/date/version input, repeatable-read PostgreSQL queries and bounded owner-scoped plan pagination. Preview reads saved settings/current balance and returns exact scheduled principal plus date-only closing/due dates and full-purchase credit impact without writes. Plan detail/list preserves closed/inactive history and exposes principal schedules independently of expenses. All newly created plans are active/unbilled at this stage because statement closure is not yet implemented; stage 4 must derive fully_billed and billed_statement_id from closed items before feature completion.

The core now checks each scheduled date can produce a valid billing/due period as well as a valid monthly date, preventing an accepted schedule from later overflowing its due-date representation. The lint-only numeric comparison correction in the test is behavior-preserving. Existing mock ports default to Storage for the new operations until their tests explicitly implement them; the production adapter overrides all methods.

```diff
*** Begin Patch
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-app/src/credit_card.rs
@@
         .into_iter()
         .enumerate()
         .map(|(index, principal_amount)| {
+            let scheduled_billing_date=monthly_date(first,index as u32)?;
+            BillingPeriod::containing(scheduled_billing_date,settings.closing_day,settings.due_days_after_close)?;
             Ok(InstallmentDraft {
                 installment_number: index as u16 + 1,
                 principal_amount,
-                scheduled_billing_date: monthly_date(first, index as u32)?,
+                scheduled_billing_date,
             })
         })
         .collect()
@@
 
 #[async_trait::async_trait]
 pub trait CardStore: Send + Sync {
+    async fn installment_preview(&self,_owner:i64,_input:InstallmentPreviewInput)->Result<InstallmentPreview,CardError> {
+        Err(CardError::Storage)
+    }
+    async fn get_plan(&self,_owner:i64,_id:i64)->Result<PlanDetails,CardError> {
+        Err(CardError::Storage)
+    }
+    async fn list_plans(&self,_owner:i64,_filter:PlanFilter)->Result<PlanPage,CardError> {
+        Err(CardError::Storage)
+    }
+
     async fn settings(&self, owner: i64, account: i64) -> Result<CardSettings, CardError>;
     async fn update_settings(
         &self,
@@
         "credit_limit_exceeded"
     }
 }
+
+
+#[derive(Clone,Debug)]
+pub struct InstallmentPreviewInput {
+    pub account_id:i64,pub currency_id:i64,pub amount:BigDecimal,
+    pub transaction_date:chrono::DateTime<chrono::Utc>,pub plan:PlanInput,
+}
+#[derive(Clone,Debug,PartialEq,Eq)]
+pub struct InstallmentPreview {
+    pub account_id:i64,pub currency_id:i64,pub currency_code:String,pub purchase_amount:BigDecimal,
+    pub settings:CardSettings,pub installments:Vec<InstallmentDraft>,pub credit_impact:CreditImpact,
+}
+#[derive(Clone,Copy,Debug,PartialEq,Eq)]
+pub enum PlanStatus { Active,FullyBilled }
+impl PlanStatus {
+    pub fn as_str(self)->&'static str { match self { Self::Active=>"active",Self::FullyBilled=>"fully_billed" } }
+    pub fn parse(v:&str)->Result<Self,CardError> { match v { "active"=>Ok(Self::Active),"fully_billed"=>Ok(Self::FullyBilled),_=>Err(CardError::InvalidInput) } }
+}
+#[derive(Clone,Debug,PartialEq,Eq)]
+pub struct PlanListItem {
+    pub summary:PlanSummary,pub purchase_transaction_id:i64,pub account_id:i64,pub currency_id:i64,
+    pub currency_code:String,pub purchase_amount:BigDecimal,pub description:String,pub status:PlanStatus,
+}
+#[derive(Clone,Debug,PartialEq,Eq)]
+pub struct InstallmentRecord {
+    pub id:i64,pub fields:InstallmentDraft,pub billed_statement_id:Option<i64>,
+}
+#[derive(Clone,Debug,PartialEq,Eq)]
+pub struct PlanDetails {
+    pub plan:PlanListItem,pub settings:CardSettings,pub installments:Vec<InstallmentRecord>,
+}
+#[derive(Clone,Debug)]
+pub struct PlanFilter {
+    pub account_id:i64,pub currency_id:Option<i64>,pub status:Option<PlanStatus>,pub limit:i64,pub offset:i64,
+}
+impl PlanFilter {
+    pub fn validate(&self)->Result<(),CardError> {
+        if self.account_id<=0 || self.currency_id.is_some_and(|id|id<=0) || !(1..=100).contains(&self.limit) || self.offset<0 {
+            return Err(CardError::InvalidInput);
+        }
+        Ok(())
+    }
+}
+#[derive(Clone,Debug)]
+pub struct PlanPage { pub items:Vec<PlanListItem>,pub limit:i64,pub offset:i64,pub has_more:bool }
 
 #[cfg(test)]
 mod tests {
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/src/credit_card.rs
@@
 
 #[async_trait]
 impl CardStore for Postgres {
+    async fn installment_preview(&self,owner:i64,input:InstallmentPreviewInput)->Result<InstallmentPreview,CardError> {
+        if input.account_id<=0 || input.currency_id<=0 { return Err(CardError::InvalidInput); }
+        let mut tx=self.pool.begin().await.map_err(storage)?;
+        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY").execute(&mut *tx).await.map_err(storage)?;
+        let settings=read_settings(&mut tx,owner,input.account_id).await?;
+        let row:Option<(String,i16,bool,BigDecimal,chrono::NaiveDate,chrono::NaiveDate,bool)>=sqlx::query_as(
+            "SELECT c.code,c.decimal_places,(a.status='active' AND p.status='active' AND p.is_self AND ac.status='active'),
+                COALESCE((SELECT SUM(CASE WHEN ft.type='transfer_in' THEN ft.amount ELSE -ft.amount END)
+                    FROM financial_transaction ft WHERE ft.account_id=a.id AND ft.currency_id=c.id AND ft.deleted_at IS NULL),0),
+                ($4::timestamptz AT TIME ZONE cc.billing_timezone)::date,
+                card_period_start((cc.created_at AT TIME ZONE cc.billing_timezone)::date,cc.closing_day),
+                $4::timestamptz>clock_timestamp()
+            FROM account a JOIN person p ON p.id=a.person_id JOIN credit_card_settings cc ON cc.account_id=a.id
+            JOIN account_currency ac ON ac.account_id=a.id JOIN currency c ON c.id=ac.currency_id
+            WHERE a.id=$2 AND p.user_id=$1 AND ac.currency_id=$3 AND a.deleted_at IS NULL AND p.deleted_at IS NULL AND ac.deleted_at IS NULL")
+            .bind(owner).bind(input.account_id).bind(input.currency_id).bind(input.transaction_date)
+            .fetch_optional(&mut *tx).await.map_err(storage)?;
+        let (currency_code,places,writable,balance,local_date,tracked_start,future)=row.ok_or(CardError::NotFound)?;
+        if !writable { return Err(CardError::LifecycleConflict); }
+        if future || local_date<tracked_start { return Err(CardError::ClosedPeriod); }
+        let period=BillingPeriod::containing(local_date,settings.closing_day,settings.due_days_after_close)?;
+        let installments=build_schedule(&input.amount,places,&input.plan,&settings,local_date,&period)?;
+        let credit_impact=credit_impact(settings.credit_limit.as_ref(),&balance,&(&balance-&input.amount));
+        tx.commit().await.map_err(storage)?;
+        Ok(InstallmentPreview { account_id:input.account_id,currency_id:input.currency_id,currency_code,
+            purchase_amount:input.amount,settings,installments,credit_impact })
+    }
+    async fn get_plan(&self,owner:i64,id:i64)->Result<PlanDetails,CardError> {
+        if id<=0 { return Err(CardError::InvalidInput); }
+        let mut tx=self.pool.begin().await.map_err(storage)?;
+        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY").execute(&mut *tx).await.map_err(storage)?;
+        let row:Option<PlanRow>=sqlx::query_as(&format!("SELECT {PLAN_FIELDS} {PLAN_SCOPE} AND ip.id=$2"))
+            .bind(owner).bind(id).fetch_optional(&mut *tx).await.map_err(storage)?;
+        let plan=decode_plan_row(row.ok_or(CardError::NotFound)?)?;
+        let settings=read_settings(&mut tx,owner,plan.account_id).await?;
+        let rows:Vec<(i64,i16,BigDecimal,chrono::NaiveDate)>=sqlx::query_as("SELECT id,installment_number,principal_amount,scheduled_billing_date FROM installment WHERE installment_plan_id=$1 ORDER BY installment_number")
+            .bind(id).fetch_all(&mut *tx).await.map_err(storage)?;
+        let installments=rows.into_iter().map(|(id,n,principal_amount,scheduled_billing_date)| {
+            Ok(InstallmentRecord { id,fields:InstallmentDraft { installment_number:n.try_into().map_err(|_|CardError::Storage)?,
+                principal_amount,scheduled_billing_date },billed_statement_id:None })
+        }).collect::<Result<Vec<_>,CardError>>()?;
+        tx.commit().await.map_err(storage)?;
+        Ok(PlanDetails { plan,settings,installments })
+    }
+    async fn list_plans(&self,owner:i64,filter:PlanFilter)->Result<PlanPage,CardError> {
+        filter.validate()?;
+        let mut tx=self.pool.begin().await.map_err(storage)?;
+        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY").execute(&mut *tx).await.map_err(storage)?;
+        read_settings(&mut tx,owner,filter.account_id).await?;
+        let rows:Vec<PlanRow>=sqlx::query_as(&format!("SELECT {PLAN_FIELDS} {PLAN_SCOPE} AND ft.account_id=$2
+            AND ($3::bigint IS NULL OR ft.currency_id=$3) AND ($4::text IS NULL OR $4='active') ORDER BY ip.id DESC LIMIT $5 OFFSET $6"))
+            .bind(owner).bind(filter.account_id).bind(filter.currency_id).bind(filter.status.map(PlanStatus::as_str))
+            .bind(filter.limit+1).bind(filter.offset).fetch_all(&mut *tx).await.map_err(storage)?;
+        let mut items=rows.into_iter().map(decode_plan_row).collect::<Result<Vec<_>,_>>()?;
+        let has_more=items.len()>filter.limit as usize;items.truncate(filter.limit as usize);
+        tx.commit().await.map_err(storage)?;
+        Ok(PlanPage { items,limit:filter.limit,offset:filter.offset,has_more })
+    }
+
     async fn settings(&self, owner: i64, account: i64) -> Result<CardSettings, CardError> {
         let mut tx = self.pool.begin().await.map_err(storage)?;
         read_settings(&mut tx, owner, account).await
@@
         })
     }
 }
+
+type PlanRow=(i64,i64,i64,i64,String,BigDecimal,String,i16,chrono::NaiveDate);
+const PLAN_FIELDS:&str="ip.id,ft.id,ft.account_id,ft.currency_id,c.code,ft.amount,ft.description,ip.installment_count,ip.first_billing_date";
+const PLAN_SCOPE:&str="FROM installment_plan ip JOIN financial_transaction ft ON ft.id=ip.purchase_transaction_id
+    JOIN account a ON a.id=ft.account_id JOIN person p ON p.id=a.person_id JOIN currency c ON c.id=ft.currency_id
+    WHERE p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL AND ft.deleted_at IS NULL";
+fn decode_plan_row(r:PlanRow)->Result<PlanListItem,CardError> {
+    Ok(PlanListItem { summary:PlanSummary { id:r.0,installment_count:r.7.try_into().map_err(|_|CardError::Storage)?,first_billing_date:r.8 },
+        purchase_transaction_id:r.1,account_id:r.2,currency_id:r.3,currency_code:r.4,purchase_amount:r.5,
+        description:r.6,status:PlanStatus::Active })
+}
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/credit_card.rs
@@
 
 pub(crate) fn routes() -> Router<Arc<AppState>> {
     Router::new()
+        .route("/v1/accounts/{accountId}/installment-preview",post(installment_preview))
+        .route("/v1/installment-plans/{planId}",get(plan_detail))
+        .route("/v1/accounts/{accountId}/installment-plans",get(plan_list))
         .route(
             "/v1/accounts/{accountId}/credit-card-settings",
             get(settings).patch(update_settings),
@@
             first_billing_date: v.first_billing_date.to_string(),
         }
     }
+}
+
+
+#[derive(Clone,Deserialize,utoipa::ToSchema)]
+#[serde(deny_unknown_fields)]
+pub(crate) struct InstallmentPreviewRequest {
+    currency_id:i64,amount:String,transaction_date:String,installment_count:u16,
+    #[schema(format=Date)]
+    first_billing_date:Option<String>,expected_settings_version:i64,
+}
+impl InstallmentPreviewRequest {
+    fn input(&self,account_id:i64)->Result<InstallmentPreviewInput,CardError> {
+        if self.currency_id<=0 { return Err(CardError::InvalidInput); }
+        let amount=parse_money(&self.amount).map_err(|_|CardError::InvalidInput)?;
+        spendsense_app::transaction::validate_amount(&amount,4).map_err(|_|CardError::InvalidInput)?;
+        let plan=InstallmentPlanInput { installment_count:self.installment_count,
+            first_billing_date:self.first_billing_date.clone(),expected_settings_version:self.expected_settings_version }.input()?;
+        Ok(InstallmentPreviewInput { account_id,currency_id:self.currency_id,amount,
+            transaction_date:crate::transaction::date(&self.transaction_date).map_err(|_|CardError::InvalidInput)?,plan })
+    }
+}
+impl ValidateInput for InstallmentPreviewRequest {
+    fn validate(&self)->Vec<FieldError> { if self.input(1).is_ok() { vec![] } else { invalid_fields() } }
+}
+#[derive(Serialize,utoipa::ToSchema)]
+pub(crate) struct InstallmentResponse {
+    id:Option<i64>,installment_number:u16,principal_amount:String,
+    #[schema(format=Date)]
+    scheduled_billing_date:String,
+    #[schema(format=Date)]
+    closing_date:String,
+    #[schema(format=Date)]
+    due_date:String,
+    billed_statement_id:Option<i64>,
+}
+fn installment_response(id:Option<i64>,v:InstallmentDraft,settings:&CardSettings,billed:Option<i64>)->Result<InstallmentResponse,CardError> {
+    let period=BillingPeriod::containing(v.scheduled_billing_date,settings.closing_day,settings.due_days_after_close)?;
+    Ok(InstallmentResponse { id,installment_number:v.installment_number,
+        principal_amount:v.principal_amount.normalized().to_plain_string(),
+        scheduled_billing_date:v.scheduled_billing_date.to_string(),closing_date:period.closing_date.to_string(),
+        due_date:period.due_date.to_string(),billed_statement_id:billed })
+}
+#[derive(Serialize,utoipa::ToSchema)]
+pub(crate) struct InstallmentPreviewResponse {
+    account_id:i64,currency_id:i64,currency_code:String,purchase_amount:String,settings_version:i64,
+    installments:Vec<InstallmentResponse>,credit_impact:CreditImpactResponse,warnings:Vec<WarningResponse>,
+}
+impl InstallmentPreviewResponse {
+    fn from_core(v:InstallmentPreview)->Result<Self,CardError> {
+        let installments=v.installments.into_iter().map(|i|installment_response(None,i,&v.settings,None)).collect::<Result<Vec<_>,_>>()?;
+        Ok(Self { account_id:v.account_id,currency_id:v.currency_id,currency_code:v.currency_code,
+            purchase_amount:v.purchase_amount.normalized().to_plain_string(),settings_version:v.settings.version,
+            warnings:warnings(&v.credit_impact),credit_impact:v.credit_impact.into(),installments })
+    }
+}
+#[derive(Serialize,utoipa::ToSchema)]
+pub(crate) struct PlanListResponse {
+    id:i64,purchase_transaction_id:i64,account_id:i64,currency_id:i64,currency_code:String,
+    purchase_amount:String,description:String,status:String,installment_count:u16,
+    #[schema(format=Date)]
+    first_billing_date:String,
+}
+impl From<PlanListItem> for PlanListResponse {
+    fn from(v:PlanListItem)->Self { Self { id:v.summary.id,purchase_transaction_id:v.purchase_transaction_id,
+        account_id:v.account_id,currency_id:v.currency_id,currency_code:v.currency_code,purchase_amount:v.purchase_amount.normalized().to_plain_string(),
+        description:v.description,status:v.status.as_str().into(),installment_count:v.summary.installment_count,
+        first_billing_date:v.summary.first_billing_date.to_string() } }
+}
+#[derive(Serialize,utoipa::ToSchema)]
+pub(crate) struct PlanDetailsResponse {
+    #[serde(flatten)]
+    plan:PlanListResponse,
+    installments:Vec<InstallmentResponse>,
+}
+impl PlanDetailsResponse {
+    fn from_core(v:PlanDetails)->Result<Self,CardError> {
+        let installments=v.installments.into_iter().map(|i|installment_response(Some(i.id),i.fields,&v.settings,i.billed_statement_id))
+            .collect::<Result<Vec<_>,_>>()?;
+        Ok(Self { plan:v.plan.into(),installments })
+    }
+}
+#[derive(Deserialize)]
+#[serde(deny_unknown_fields)]
+pub(crate) struct PlanQuery { currency_id:Option<i64>,status:Option<String>,limit:Option<i64>,offset:Option<i64> }
+impl PlanQuery {
+    fn filter(self,account_id:i64)->Result<PlanFilter,CardError> {
+        let result=PlanFilter { account_id,currency_id:self.currency_id,status:self.status.as_deref().map(PlanStatus::parse).transpose()?,
+            limit:self.limit.unwrap_or(50),offset:self.offset.unwrap_or(0) };
+        result.validate()?;Ok(result)
+    }
+}
+#[derive(Serialize,utoipa::ToSchema)]
+pub(crate) struct CardPagination { limit:i64,offset:i64,has_more:bool }
+#[derive(Serialize,utoipa::ToSchema)]
+pub(crate) struct PlanListEnvelope { data:Vec<PlanListResponse>,pagination:CardPagination }
+
+#[utoipa::path(post,path="/v1/accounts/{accountId}/installment-preview",tag="Credit cards",security(("bearer_auth"=[])),
+    params(("accountId"=i64,Path,description="Owned active credit card ID")),request_body=InstallmentPreviewRequest,
+    description="Read-only exact monthly schedule and full-purchase credit impact. Returns expected settings version and date-only closing/due dates. Does not reserve credit or create ledger rows.",
+    responses((status=200,description="Schedule preview",body=DataEnvelope<InstallmentPreviewResponse>),
+    (status=400,description="invalid_json or validation_error",body=crate::error::ErrorEnvelope),(status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
+    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=404,description="not_found",body=crate::error::ErrorEnvelope),
+    (status=409,description="settings_version_conflict, closed_period or card_lifecycle_conflict",body=crate::error::ErrorEnvelope),
+    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
+pub(crate) async fn installment_preview(Extension(cards):Extension<Arc<dyn CardStore>>,Extension(id):Extension<RequestId>,
+    Extension(profile):Extension<AuthenticatedProfile>,Path(raw):Path<String>,ValidatedJson(body):ValidatedJson<InstallmentPreviewRequest>)
+    ->Result<Json<DataEnvelope<InstallmentPreviewResponse>>,ApiError>
+{
+    let account=path_id(&raw,id.clone())?;
+    let input=body.input(account).map_err(|e|map_error(e,id.clone()))?;
+    let result=cards.installment_preview(profile.user.id,input).await.map_err(|e|map_error(e,id.clone()))?;
+    Ok(Json(DataEnvelope { data:InstallmentPreviewResponse::from_core(result).map_err(|e|map_error(e,id))? }))
+}
+#[utoipa::path(get,path="/v1/installment-plans/{planId}",tag="Credit cards",security(("bearer_auth"=[])),
+    params(("planId"=i64,Path,description="Owned installment plan ID")),
+    description="Read purchase identity, full amount and schedule. Historical inactive/closed account data remains visible. Fully billed is distinct from paid.",
+    responses((status=200,description="Plan and schedule",body=DataEnvelope<PlanDetailsResponse>),
+    (status=400,description="validation_error",body=crate::error::ErrorEnvelope),(status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
+    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=404,description="not_found",body=crate::error::ErrorEnvelope),
+    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
+pub(crate) async fn plan_detail(Extension(cards):Extension<Arc<dyn CardStore>>,Extension(id):Extension<RequestId>,
+    Extension(profile):Extension<AuthenticatedProfile>,Path(raw):Path<String>)->Result<Json<DataEnvelope<PlanDetailsResponse>>,ApiError>
+{
+    let plan=path_id(&raw,id.clone())?;
+    let result=cards.get_plan(profile.user.id,plan).await.map_err(|e|map_error(e,id.clone()))?;
+    Ok(Json(DataEnvelope { data:PlanDetailsResponse::from_core(result).map_err(|_|ApiError::internal(id))? }))
+}
+#[utoipa::path(get,path="/v1/accounts/{accountId}/installment-plans",tag="Credit cards",security(("bearer_auth"=[])),
+    params(("accountId"=i64,Path,description="Owned card ID"),("currency_id"=Option<i64>,Query,description="Currency filter"),
+    ("status"=Option<String>,Query,description="active or fully_billed"),("limit"=Option<i64>,Query,description="Default 50, max 100"),("offset"=Option<i64>,Query,description="Default 0")),
+    description="Plans ordered by ID descending. Status describes billing, never payment. Backend pagination is independent of schedule rows.",
+    responses((status=200,description="Plan page",body=PlanListEnvelope),
+    (status=400,description="validation_error",body=crate::error::ErrorEnvelope),(status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
+    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=404,description="not_found",body=crate::error::ErrorEnvelope),
+    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
+pub(crate) async fn plan_list(Extension(cards):Extension<Arc<dyn CardStore>>,Extension(id):Extension<RequestId>,
+    Extension(profile):Extension<AuthenticatedProfile>,Path(raw):Path<String>,
+    query:Result<axum::extract::Query<PlanQuery>,axum::extract::rejection::QueryRejection>)->Result<Json<PlanListEnvelope>,ApiError>
+{
+    let account=path_id(&raw,id.clone())?;
+    let axum::extract::Query(q)=query.map_err(|_|map_error(CardError::InvalidInput,id.clone()))?;
+    let filter=q.filter(account).map_err(|e|map_error(e,id.clone()))?;
+    let page=cards.list_plans(profile.user.id,filter).await.map_err(|e|map_error(e,id))?;
+    Ok(Json(PlanListEnvelope { data:page.items.into_iter().map(Into::into).collect(),
+        pagination:CardPagination { limit:page.limit,offset:page.offset,has_more:page.has_more } }))
 }
 
 #[cfg(test)]
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/docs.rs
@@
         title = "SpendSense API", version = "0.1.0",
         description = "All API responses carry a server-generated x-request-id header. JSON successes use data; errors use error with code, message, request_id, and optional fields. Unknown routes return 404 not_found; unsupported methods return 405 method_not_allowed. Profile GET/POST allow pending users; Category, reference-data, account, transaction, transfer and dashboard resources enforce 403 profile_required. The API never redirects to onboarding. Use an Auth0 RS256 access token, not an ID token."
     ),
-    paths(crate::credit_card::settings,crate::credit_card::update_settings,crate::credit_card::credit_preview,crate::transfer::create,crate::transfer::detail,crate::transfer::update,crate::transfer::delete,crate::dashboard::summary,crate::transaction::list,crate::transaction::create,crate::transaction::detail,crate::transaction::update,crate::transaction::delete,crate::live, crate::ready, crate::profile::get_profile, crate::profile::complete_profile, crate::account::list, crate::account::create, crate::account::detail, crate::account::update, crate::account::deactivate, crate::account::reactivate, crate::account::close, crate::account::add_currency, crate::account::reactivate_currency, crate::account::make_primary, crate::account::deactivate_currency),
+    paths(crate::credit_card::installment_preview,crate::credit_card::plan_detail,crate::credit_card::plan_list,crate::credit_card::settings,crate::credit_card::update_settings,crate::credit_card::credit_preview,crate::transfer::create,crate::transfer::detail,crate::transfer::update,crate::transfer::delete,crate::dashboard::summary,crate::transaction::list,crate::transaction::create,crate::transaction::detail,crate::transaction::update,crate::transaction::delete,crate::live, crate::ready, crate::profile::get_profile, crate::profile::complete_profile, crate::account::list, crate::account::create, crate::account::detail, crate::account::update, crate::account::deactivate, crate::account::reactivate, crate::account::close, crate::account::add_currency, crate::account::reactivate_currency, crate::account::make_primary, crate::account::deactivate_currency),
     modifiers(&BearerSecurity),
     tags(
         (name = "Credit cards", description = "Card settings, recorded credit and nonblocking warnings"),
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/lib.rs
@@
         let spec = json(response).await;
         assert_eq!(spec["openapi"], "3.1.0");
         assert_local_references(&spec, &spec);
-        assert_eq!(spec["paths"].as_object().unwrap().len(), 19);
+        assert_eq!(spec["paths"].as_object().unwrap().len(), 22);
         for (path, method, expected) in [
             (
                 "/v1/accounts/{accountId}/credit-card-settings",
@@
                 .count()
             })
             .sum();
-        assert_eq!(operation_count, 28);
+        assert_eq!(operation_count, 31);
         let account_key = &spec["paths"]["/v1/accounts"]["post"]["parameters"][0];
         assert_eq!(account_key["name"], "Idempotency-Key");
         assert_eq!(account_key["in"], "header");
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/tests/installments.rs
@@
         .fetch_all(&pool).await.unwrap();
     assert_eq!(parts[0].0, 1);
     assert_eq!(parts[11].0, 12);
-    assert!(parts.iter().all(|p| p.1 == BigDecimal::from(1000)));
+    assert!(parts.iter().all(|p| p.1 == 1000));
     assert_eq!(
         AccountStore::get(db.as_ref(), user, card)
             .await
*** End Patch
```


### Final Stage 3.5 persistence test file — specified before coding

Create the inventoried installments.rs tests below. They prove full expense recognition and plan-aware history/dashboard reads, exact original-result replay after metadata/limit edits, concurrent retry uniqueness, a failure at the last installment rolling back every record, immutable financial fields, version/date/account eligibility, direct-SQL schedule conservation and earliest remainder allocation, plus additive defaults on legacy-style metadata. These are tests of financial outcomes and transaction boundaries rather than implementation-mirroring checks.

```rust
use bigdecimal::BigDecimal;
use chrono::{Duration,Utc};
use spendsense_app::{
    account::{AccountCreateOptions,AccountStore,Accounts,CurrencySetup},
    credit_card::{CardError,CardSettings,CardStore,CardWarning,CreditPreviewInput,PlanInput},
    dashboard::DashboardStore,
    identity::{CompleteFields,Identity,IdentityStore},
    transaction::*,
};
use spendsense_postgres::Postgres;
use sqlx::PgPool;
use std::sync::Arc;

async fn fixture(pool:PgPool)->(Arc<Postgres>,i64,i64,i64) {
    let db=Arc::new(Postgres::from_pool(pool.clone()));db.migrate().await.unwrap();
    let identity=Identity { issuer:"https://installments.test/".into(),subject:"owner".into() };
    let user=db.provision(&identity,"owner@installments.test").await.unwrap();
    db.complete(&identity,&CompleteFields { username:"owner".into(),first_name:"Card".into(),last_name:"Owner".into() }).await.unwrap();
    let kind:i64=sqlx::query_scalar("SELECT id FROM account_type WHERE category='credit' LIMIT 1").fetch_one(&pool).await.unwrap();
    let card=Accounts::new(db.clone()).create_configured(user.id,"Card",None,kind,&[CurrencySetup::zero(2,true)],AccountCreateOptions {
        key:Some("card".into()),card_settings:Some(CardSettings { credit_limit:Some(20000.into()),closing_day:31,
            due_days_after_close:20,billing_timezone:"America/Mexico_City".into(),version:1 }),
    }).await.unwrap();
    let category:i64=sqlx::query_scalar("SELECT id FROM category WHERE type='expense' AND is_system ORDER BY id LIMIT 1")
        .fetch_one(&pool).await.unwrap();
    (db,user.id,card.id,category)
}
fn purchase(account:i64,category:i64,amount:&str)->TransactionCreate {
    TransactionCreate { fields:TransactionDraft {
        account_id:account,currency_id:2,kind:TransactionType::Expense,category_id:Some(category),adjustment_direction:None,
        amount:amount.parse().unwrap(),transaction_date:Utc::now(),description:"Product".into(),notes:None,
    },installment_plan:Some(PlanInput { installment_count:12,first_billing_date:None,expected_settings_version:1 }) }
}
async fn counts(pool:&PgPool)->(i64,i64,i64,i64) {
    sqlx::query_as("SELECT (SELECT count(*) FROM financial_transaction),(SELECT count(*) FROM installment_plan),
        (SELECT count(*) FROM installment),(SELECT count(*) FROM transaction_create_receipt)")
        .fetch_one(pool).await.unwrap()
}

#[sqlx::test(migrations=false)]
async fn full_expense_schedule_and_original_metadata_reconcile(pool:PgPool) {
    let (db,user,card,category)=fixture(pool.clone()).await;let svc=Transactions::new(db.clone());
    let command=purchase(card,category,"12000.00");
    let created=svc.create_with_plan(user,"purchase",command.clone()).await.unwrap();
    let summary=created.installment_plan.clone().unwrap();assert_eq!(summary.installment_count,12);
    assert_eq!(created.fields.amount,BigDecimal::from(12000));
    assert_eq!(created.credit_impact.as_ref().unwrap().projected_available_credit,Some(8000.into()));
    assert!(created.warnings.is_empty());assert_eq!(counts(&pool).await,(1,1,12,1));
    let parts:Vec<(i16,BigDecimal,chrono::NaiveDate)>=sqlx::query_as("SELECT installment_number,principal_amount,scheduled_billing_date FROM installment ORDER BY installment_number")
        .fetch_all(&pool).await.unwrap();
    assert_eq!(parts[0].0,1);assert_eq!(parts[11].0,12);assert!(parts.iter().all(|p|p.1==BigDecimal::from(1000)));
    assert_eq!(db.get(user,card).await.unwrap().unwrap().currencies[0].balance,BigDecimal::from(-12000));
    let dashboard=db.dashboard(user,TransactionFilter::default()).await.unwrap();
    assert_eq!(dashboard.totals[0].expenses,BigDecimal::from(12000));
    assert_eq!(dashboard.recent_transactions[0].installment_plan,Some(summary.clone()));
    assert_eq!(svc.get(user,created.id).await.unwrap().installment_plan,Some(summary.clone()));
    assert_eq!(svc.list(user,TransactionFilter::default()).await.unwrap().items[0].installment_plan,Some(summary));
    svc.update(user,created.id,TransactionPatch { description:Some("Updated label".into()),..Default::default() }).await.unwrap();
    sqlx::query("UPDATE credit_card_settings SET credit_limit=100 WHERE account_id=$1").bind(card).execute(&pool).await.unwrap();
    let replay=svc.create_with_plan(user,"purchase",command.clone()).await.unwrap();assert_eq!(replay,created);
    let mut changed=command;changed.installment_plan.as_mut().unwrap().installment_count=6;
    assert_eq!(svc.create_with_plan(user,"purchase",changed).await,Err(TransactionError::IdempotencyConflict));
    assert_eq!(counts(&pool).await,(1,1,12,1));
}

#[sqlx::test(migrations=false)]
async fn over_limit_is_nonblocking_and_concurrent_retry_creates_one_schedule(pool:PgPool) {
    let (db,user,card,category)=fixture(pool.clone()).await;let svc=Transactions::new(db.clone());
    let command=purchase(card,category,"21000");
    let (a,b)=tokio::join!(svc.create_with_plan(user,"same",command.clone()),svc.create_with_plan(user,"same",command));
    let a=a.unwrap();assert_eq!(a,b.unwrap());
    assert_eq!(a.warnings,vec![CardWarning::CreditLimitExceeded]);
    assert_eq!(a.credit_impact.unwrap().projected_over_limit_amount,Some(1000.into()));
    assert_eq!(counts(&pool).await,(1,1,12,1));
}

#[sqlx::test(migrations=false)]
async fn failed_last_installment_rolls_back_purchase_plan_and_receipt(pool:PgPool) {
    let (db,user,card,category)=fixture(pool.clone()).await;let svc=Transactions::new(db.clone());
    sqlx::raw_sql("CREATE FUNCTION fail_last_installment() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.installment_number=12 THEN RAISE EXCEPTION 'Injected last installment failure'; END IF; RETURN NEW; END $$; CREATE TRIGGER aa_fail_last BEFORE INSERT ON installment FOR EACH ROW EXECUTE FUNCTION fail_last_installment();")
        .execute(&pool).await.unwrap();
    let command=purchase(card,category,"12000");
    assert_eq!(svc.create_with_plan(user,"retry-after-failure",command.clone()).await,Err(TransactionError::Storage));
    assert_eq!(counts(&pool).await,(0,0,0,0));
    sqlx::query("DROP TRIGGER aa_fail_last ON installment").execute(&pool).await.unwrap();
    svc.create_with_plan(user,"retry-after-failure",command).await.unwrap();
    assert_eq!(counts(&pool).await,(1,1,12,1));
}

#[sqlx::test(migrations=false)]
async fn planned_financial_fields_are_immutable_but_labels_can_change(pool:PgPool) {
    let (db,user,card,category)=fixture(pool.clone()).await;let svc=Transactions::new(db.clone());
    let created=svc.create_with_plan(user,"planned",purchase(card,category,"12000")).await.unwrap();
    let immutable=TransactionError::Card(CardError::ImmutablePurchase);
    assert_eq!(svc.update(user,created.id,TransactionPatch { amount:Some(13000.into()),..Default::default() }).await,Err(immutable.clone()));
    assert_eq!(svc.delete(user,created.id).await,Err(immutable));
    assert_eq!(db.credit_preview(user,CreditPreviewInput { account_id:card,currency_id:2,amount:13000.into(),transaction_id:Some(created.id) }).await,
        Err(CardError::ImmutablePurchase));
    let updated=svc.update(user,created.id,TransactionPatch { description:Some("Correct label".into()),notes:NullablePatch::Set(Some("Note".into())),..Default::default() }).await.unwrap();
    assert_eq!(updated.fields.description,"Correct label");assert_eq!(updated.installment_plan,created.installment_plan);
    for sql in ["UPDATE installment_plan SET installment_count=6","DELETE FROM installment","UPDATE financial_transaction SET amount=13000"] {
        let e=sqlx::query(sql).execute(&pool).await.unwrap_err();
        assert_eq!(e.as_database_error().and_then(|e|e.constraint()),Some("card_planned_purchase_immutable"));
    }
}

#[sqlx::test(migrations=false)]
async fn invalid_financing_and_dates_never_leave_partial_records(pool:PgPool) {
    let (db,user,card,category)=fixture(pool.clone()).await;let svc=Transactions::new(db.clone());
    let mut stale=purchase(card,category,"12000");stale.installment_plan.as_mut().unwrap().expected_settings_version=2;
    assert_eq!(svc.create_with_plan(user,"stale",stale).await,Err(TransactionError::Card(CardError::VersionConflict)));
    let mut small=purchase(card,category,"0.01");small.installment_plan.as_mut().unwrap().installment_count=2;
    assert!(svc.create_with_plan(user,"small",small).await.is_err());
    let mut old=purchase(card,category,"12000");old.fields.transaction_date=Utc::now()-Duration::days(400);
    assert_eq!(svc.create_with_plan(user,"old",old).await,Err(TransactionError::Card(CardError::ClosedPeriod)));
    let mut future=purchase(card,category,"12000");future.fields.transaction_date=Utc::now()+Duration::days(1);
    assert_eq!(svc.create_with_plan(user,"future",future).await,Err(TransactionError::Card(CardError::ClosedPeriod)));
    let cash=Accounts::new(db.clone()).create(user,"Cash",None,1,&[CurrencySetup::zero(2,true)]).await.unwrap();
    assert_eq!(svc.create_with_plan(user,"not-card",purchase(cash.id,category,"12000")).await,Err(TransactionError::InvalidInput));
    assert_eq!(counts(&pool).await,(0,0,0,0));
}

#[sqlx::test(migrations=false)]
async fn database_rejects_incomplete_or_nonconserving_schedules(pool:PgPool) {
    let (db,user,card,category)=fixture(pool.clone()).await;
    let command=purchase(card,category,"100");
    for amounts in [vec!["33.34"],vec!["33.33","33.33","33.33"],vec!["33.33","33.34","33.33"]] {
        let mut tx=pool.begin().await.unwrap();
        let id:i64=sqlx::query_scalar("INSERT INTO financial_transaction(account_id,currency_id,type,category_id,amount,transaction_date,description) VALUES($1,2,'expense',$2,100,$3,'Invalid schedule') RETURNING id")
            .bind(card).bind(category).bind(command.fields.transaction_date).fetch_one(&mut *tx).await.unwrap();
        let date:chrono::NaiveDate=sqlx::query_scalar("SELECT (clock_timestamp() AT TIME ZONE 'America/Mexico_City')::date").fetch_one(&mut *tx).await.unwrap();
        let plan:i64=sqlx::query_scalar("INSERT INTO installment_plan(purchase_transaction_id,installment_count,first_billing_date) VALUES($1,3,$2) RETURNING id")
            .bind(id).bind(date).fetch_one(&mut *tx).await.unwrap();
        for (n,amount) in amounts.into_iter().enumerate() {
            let scheduled=spendsense_app::credit_card::monthly_date(date,n as u32).unwrap();
            sqlx::query("INSERT INTO installment(installment_plan_id,installment_number,principal_amount,scheduled_billing_date) VALUES($1,$2,$3,$4)")
                .bind(plan).bind(n as i16+1).bind(amount.parse::<BigDecimal>().unwrap()).bind(scheduled).execute(&mut *tx).await.unwrap();
        }
        let error=tx.commit().await.unwrap_err();
        assert_eq!(error.as_database_error().and_then(|e|e.constraint()),Some("card_installment_integrity"));
    }
    assert_eq!(counts(&pool).await,(0,0,0,0));
    let normal=Transactions::new(db.clone()).create(user,"normal",command.fields.clone()).await.unwrap();
    assert!(normal.installment_plan.is_none());
    // A pre-feature receipt has no response metadata and must still replay with additive defaults.
    sqlx::query("UPDATE transaction_create_receipt SET response_metadata='{}' WHERE user_id=$1 AND key='normal'")
        .bind(user).execute(&pool).await.unwrap();
    let replay=Transactions::new(db).create(user,"normal",command.fields).await.unwrap();
    assert!(replay.installment_plan.is_none());assert!(replay.credit_impact.is_none());assert!(replay.warnings.is_empty());
}
```


### Final Stage 3.1–3.4 installment persistence patch — specified before coding

This exact patch adds the purchase command and optional plan/operation metadata, full principal schedule schema/guards, normalized plan intent and original response metadata receipts, single-transaction creation, financial immutability of planned sources, card-date limits and plan-aware live history. Existing ordinary create calls remain wrappers and legacy receipt JSON remains comparable when no plan is supplied. Returned credit impact/warnings describe the original create operation and are restored from the saved snapshot on replay. Allowed expense edits compute their operation impact under account locks. Planned-expense previews are rejected rather than implying those financial edits are allowed.

The plan summary is projected by an indexed correlated JSON subquery inside the existing history/detail/dashboard SQL statement, rather than a separate batch query: this keeps one database round trip per page and preserves consistent source snapshots across consumers. No new dependency or public path is introduced by this internal projection choice. Plan detail/list/preview HTTP operations are still to follow in this stage; this patch connects optional financing on existing POST transactions only. Statements and payment allocation remain later stages. The new migration is built in the worktree before release; no application database has been migrated.

The database checks exact count, principal conservation, minor-unit remainder distribution, anchored monthly dates and immutability at commit, so partial schedules cannot survive. Settings version and tracked dates are checked under parent account locks; exceeded credit limits remain successful warnings.

```diff
*** Begin Patch
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-app/src/credit_card.rs
@@
         owner: i64,
         input: CreditPreviewInput,
     ) -> Result<CreditPreview, CardError>;
+}
+
+
+#[derive(Clone, Debug, PartialEq, Eq)]
+pub struct PlanSummary {
+    pub id: i64,
+    pub installment_count: u16,
+    pub first_billing_date: NaiveDate,
+}
+
+#[derive(Clone, Debug, PartialEq, Eq)]
+pub enum CardWarning { CreditLimitExceeded }
+impl CardWarning {
+    pub fn as_str(&self) -> &'static str { "credit_limit_exceeded" }
 }
 
 #[cfg(test)]
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-app/src/transaction.rs
@@
     pub description: String,
     pub notes: Option<String>,
 }
+#[derive(Clone, Debug)]
+pub struct TransactionCreate {
+    pub fields: TransactionDraft,
+    pub installment_plan: Option<crate::credit_card::PlanInput>,
+}
 #[derive(Clone, Debug, PartialEq, Eq)]
 pub struct Transaction {
     pub id: i64,
     pub transfer_id: Option<i64>,
+    pub installment_plan: Option<crate::credit_card::PlanSummary>,
+    pub credit_impact: Option<crate::credit_card::CreditImpact>,
+    pub warnings: Vec<crate::credit_card::CardWarning>,
     pub fields: TransactionDraft,
     pub is_opening_balance: bool,
     pub created_at: DateTime<Utc>,
@@
     IdempotencyConflict,
     ConcurrentChange,
     TransferImmutable,
+    Card(crate::credit_card::CardError),
 }
 #[async_trait]
 pub trait TransactionStore: Send + Sync {
@@
         key: &str,
         draft: TransactionDraft,
     ) -> Result<Transaction, TransactionError>;
+    async fn create_with_plan(&self, owner:i64, key:&str, command:TransactionCreate)
+        ->Result<Transaction,TransactionError> {
+        if command.installment_plan.is_some() { return Err(TransactionError::InvalidInput); }
+        self.create(owner,key,command.fields).await
+    }
     async fn update(
         &self,
         owner: i64,
@@
     ) -> Result<Transaction, TransactionError> {
         validate_key(key)?;
         self.store.create(owner, key, normalize_draft(v)?).await
+    }
+    pub async fn create_with_plan(&self,owner:i64,key:&str,command:TransactionCreate)
+        ->Result<Transaction,TransactionError> {
+        validate_key(key)?;
+        let fields=normalize_draft(command.fields)?;
+        if let Some(plan)=&command.installment_plan {
+            if fields.kind!=TransactionType::Expense || !(2..=120).contains(&plan.installment_count)
+                || plan.expected_settings_version<=0 { return Err(TransactionError::InvalidInput); }
+        }
+        self.store.create_with_plan(owner,key,TransactionCreate { fields,installment_plan:command.installment_plan }).await
     }
     pub async fn update(
         &self,
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/src/transaction.rs
@@
     DateTime<Utc>,
     DateTime<Utc>,
     Option<i64>,
+    Option<serde_json::Value>,
 );
-pub(crate) const FIELDS: &str = "ft.id,ft.account_id,ft.currency_id,ft.type,ft.category_id,ft.adjustment_direction,ft.amount,ft.transaction_date,ft.description,ft.notes,ft.is_opening_balance,ft.created_at,ft.updated_at,ft.transfer_id";
+pub(crate) const FIELDS: &str = "ft.id,ft.account_id,ft.currency_id,ft.type,ft.category_id,ft.adjustment_direction,ft.amount,ft.transaction_date,ft.description,ft.notes,ft.is_opening_balance,ft.created_at,ft.updated_at,ft.transfer_id,(SELECT jsonb_build_array(cp.id,cp.installment_count,cp.first_billing_date) FROM installment_plan cp WHERE cp.purchase_transaction_id=ft.id)";
 pub(crate) const OWNED: &str = "FROM financial_transaction ft JOIN account a ON a.id=ft.account_id JOIN person p ON p.id=a.person_id WHERE p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL";
 pub(crate) fn decode(r: Row) -> Result<Transaction, TransactionError> {
     Ok(Transaction {
         id: r.0,
         transfer_id: r.13,
+        installment_plan: decode_plan(r.14)?,credit_impact:None,warnings:vec![],
         fields: TransactionDraft {
             account_id: r.1,
             currency_id: r.2,
@@
 }
 pub(crate) fn storage(e: sqlx::Error) -> TransactionError {
     match e.as_database_error().and_then(|e| e.constraint()) {
+        Some("card_purchase_period") => TransactionError::Card(spendsense_app::credit_card::CardError::ClosedPeriod),
+        Some("card_planned_purchase_immutable") => TransactionError::Card(spendsense_app::credit_card::CardError::ImmutablePurchase),
+        Some("card_installment_integrity" | "card_movement_type") => TransactionError::InvalidInput,
         Some("transfer_integrity" | "transfer_immutable") => TransactionError::TransferImmutable,
         Some("transfer_rate" | "transfer_shape") => TransactionError::InvalidInput,
         Some("transaction_opening_immutable") => TransactionError::OpeningImmutable,
@@
     Ok(())
 }
 // All nullable inputs are explicit JSON null; normalized money/time compare semantically.
-const REQUEST: &str = "jsonb_build_object('account_id',$3::bigint,'currency_id',$4::bigint,'type',$5::text,'category_id',$6::bigint,'adjustment_direction',$7::text,'amount',$8::text,'transaction_date',$9::text,'description',$10::text,'notes',$11::text)";
+const REQUEST: &str = "jsonb_build_object('account_id',$3::bigint,'currency_id',$4::bigint,'type',$5::text,'category_id',$6::bigint,'adjustment_direction',$7::text,'amount',$8::text,'transaction_date',$9::text,'description',$10::text,'notes',$11::text) || CASE WHEN $12::jsonb IS NULL THEN '{}'::jsonb ELSE jsonb_build_object('installment_plan',$12::jsonb) END";
 async fn reserve(
     tx: &mut Tx<'_, Pg>,
     owner: i64,
     key: &str,
     v: &TransactionDraft,
+    plan: Option<&spendsense_app::credit_card::PlanInput>,
 ) -> Result<Option<Transaction>, TransactionError> {
+    let plan_json=plan.map(|p|serde_json::json!({"installment_count":p.installment_count,
+        "first_billing_date":p.first_billing_date,"expected_settings_version":p.expected_settings_version}));
     let amount = v.amount.normalized().to_plain_string();
     let date = v.transaction_date.to_rfc3339();
     let inserted=sqlx::query(&format!("INSERT INTO transaction_create_receipt(user_id,key,request) VALUES($1,$2,{REQUEST}) ON CONFLICT(user_id,key) DO NOTHING"))
-        .bind(owner).bind(key).bind(v.account_id).bind(v.currency_id).bind(v.kind.as_str()).bind(v.category_id).bind(v.adjustment_direction.map(AdjustmentDirection::as_str)).bind(&amount).bind(&date).bind(&v.description).bind(&v.notes)
+        .bind(owner).bind(key).bind(v.account_id).bind(v.currency_id).bind(v.kind.as_str()).bind(v.category_id).bind(v.adjustment_direction.map(AdjustmentDirection::as_str)).bind(&amount).bind(&date).bind(&v.description).bind(&v.notes).bind(&plan_json)
         .execute(&mut **tx).await.map_err(storage)?.rows_affected();
     if inserted == 1 {
         return Ok(None);
@@
     .bind(date)
     .bind(&v.description)
     .bind(&v.notes)
+    .bind(&plan_json)
     .fetch_one(&mut **tx)
     .await
     .map_err(storage)?;
@@
     }
     let r:Row=sqlx::query_as(&format!("SELECT {FIELDS} FROM transaction_create_receipt r CROSS JOIN LATERAL jsonb_populate_record(NULL::financial_transaction,r.snapshot) ft WHERE r.user_id=$1 AND r.key=$2"))
         .bind(owner).bind(key).fetch_one(&mut **tx).await.map_err(storage)?;
-    Ok(Some(decode(r)?))
+    let metadata:serde_json::Value=sqlx::query_scalar("SELECT response_metadata FROM transaction_create_receipt WHERE user_id=$1 AND key=$2")
+        .bind(owner).bind(key).fetch_one(&mut **tx).await.map_err(storage)?;
+    let mut result=decode(r)?;
+    restore_metadata(&mut result,metadata)?;
+    Ok(Some(result))
 }
 #[async_trait]
 impl TransactionStore for Postgres {
@@
         key: &str,
         v: TransactionDraft,
     ) -> Result<Transaction, TransactionError> {
+        self.create_with_plan(owner,key,TransactionCreate { fields:v,installment_plan:None }).await
+    }
+    async fn create_with_plan(&self,owner:i64,key:&str,command:TransactionCreate)->Result<Transaction,TransactionError> {
         validate_key(key)?;
-        let v = normalize_draft(v)?;
-        let mut tx = self.pool.begin().await.map_err(storage)?;
-        if let Some(replay) = reserve(&mut tx, owner, key, &v).await? {
-            tx.commit().await.map_err(storage)?;
-            return Ok(replay);
-        }
-        lock_accounts(&mut tx, owner, &[v.account_id]).await?;
-        position(&mut tx, &v).await?;
-        category(&mut tx, owner, &v, None).await?;
+        let v=normalize_draft(command.fields)?;
+        let plan=command.installment_plan;
+        if plan.is_some() && v.kind!=TransactionType::Expense { return Err(TransactionError::InvalidInput); }
+        let mut tx=self.pool.begin().await.map_err(storage)?;
+        if let Some(replay)=reserve(&mut tx,owner,key,&v,plan.as_ref()).await? {
+            tx.commit().await.map_err(storage)?;return Ok(replay);
+        }
+        lock_accounts(&mut tx,owner,&[v.account_id]).await?;
+        position(&mut tx,&v).await?;
+        category(&mut tx,owner,&v,None).await?;
+        let is_card:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM credit_card_settings WHERE account_id=$1)")
+            .bind(v.account_id).fetch_one(&mut *tx).await.map_err(storage)?;
+        if plan.is_some() && !is_card { return Err(TransactionError::InvalidInput); }
+        let mut schedule=Vec::new();
+        let mut impact=None;
+        if is_card {
+            if v.kind!=TransactionType::Expense { return Err(TransactionError::InvalidInput); }
+            let settings=crate::credit_card::read_settings(&mut tx,owner,v.account_id).await.map_err(TransactionError::Card)?;
+            let (balance,places,local_date,tracked_start):(BigDecimal,i16,chrono::NaiveDate,chrono::NaiveDate)=sqlx::query_as(
+                "SELECT COALESCE((SELECT SUM(CASE WHEN ft.type IN ('income','transfer_in') OR
+                    (ft.type='adjustment' AND ft.adjustment_direction='increase') THEN ft.amount ELSE -ft.amount END)
+                    FROM financial_transaction ft WHERE ft.account_id=cc.account_id AND ft.currency_id=$2 AND ft.deleted_at IS NULL),0),
+                    c.decimal_places,($3::timestamptz AT TIME ZONE cc.billing_timezone)::date,
+                    card_period_start((cc.created_at AT TIME ZONE cc.billing_timezone)::date,cc.closing_day)
+                FROM credit_card_settings cc JOIN currency c ON c.id=$2 WHERE cc.account_id=$1")
+                .bind(v.account_id).bind(v.currency_id).bind(v.transaction_date).fetch_one(&mut *tx).await.map_err(storage)?;
+            if local_date<tracked_start { return Err(TransactionError::Card(spendsense_app::credit_card::CardError::ClosedPeriod)); }
+            if let Some(input)=&plan {
+                let period=spendsense_app::credit_card::BillingPeriod::containing(local_date,settings.closing_day,settings.due_days_after_close)
+                    .map_err(TransactionError::Card)?;
+                schedule=spendsense_app::credit_card::build_schedule(&v.amount,places,input,&settings,local_date,&period)
+                    .map_err(TransactionError::Card)?;
+            }
+            impact=Some(spendsense_app::credit_card::credit_impact(settings.credit_limit.as_ref(),&balance,&(&balance-&v.amount)));
+        }
         let r:Row=sqlx::query_as(&format!("INSERT INTO financial_transaction AS ft(account_id,currency_id,type,category_id,adjustment_direction,amount,transaction_date,description,notes) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9) RETURNING {FIELDS}"))
             .bind(v.account_id).bind(v.currency_id).bind(v.kind.as_str()).bind(v.category_id).bind(v.adjustment_direction.map(AdjustmentDirection::as_str)).bind(&v.amount).bind(v.transaction_date).bind(&v.description).bind(&v.notes)
             .fetch_one(&mut *tx).await.map_err(storage)?;
-        sqlx::query("UPDATE transaction_create_receipt r SET transaction_id=ft.id,snapshot=to_jsonb(ft) FROM financial_transaction ft WHERE r.user_id=$1 AND r.key=$2 AND ft.id=$3")
-            .bind(owner).bind(key).bind(r.0).execute(&mut *tx).await.map_err(storage)?;
-        let result = decode(r)?;
+        let mut result=decode(r)?;
+        if let Some(input)=&plan {
+            let first=schedule.first().ok_or(TransactionError::InvalidInput)?.scheduled_billing_date;
+            let id:i64=sqlx::query_scalar("INSERT INTO installment_plan(purchase_transaction_id,installment_count,first_billing_date) VALUES($1,$2,$3) RETURNING id")
+                .bind(result.id).bind(i16::try_from(input.installment_count).map_err(|_|TransactionError::InvalidInput)?)
+                .bind(first).fetch_one(&mut *tx).await.map_err(storage)?;
+            for row in schedule {
+                sqlx::query("INSERT INTO installment(installment_plan_id,installment_number,principal_amount,scheduled_billing_date) VALUES($1,$2,$3,$4)")
+                    .bind(id).bind(i16::try_from(row.installment_number).map_err(|_|TransactionError::InvalidInput)?)
+                    .bind(row.principal_amount).bind(row.scheduled_billing_date).execute(&mut *tx).await.map_err(storage)?;
+            }
+            result.installment_plan=Some(spendsense_app::credit_card::PlanSummary { id,installment_count:input.installment_count,first_billing_date:first });
+        }
+        result.credit_impact=impact;
+        if result.credit_impact.as_ref().is_some_and(|v|v.warns()) {
+            result.warnings.push(spendsense_app::credit_card::CardWarning::CreditLimitExceeded);
+        }
+        sqlx::query("UPDATE transaction_create_receipt r SET transaction_id=ft.id,snapshot=to_jsonb(ft),response_metadata=$4 FROM financial_transaction ft WHERE r.user_id=$1 AND r.key=$2 AND ft.id=$3")
+            .bind(owner).bind(key).bind(result.id).bind(response_metadata(&result)).execute(&mut *tx).await.map_err(storage)?;
         tx.commit().await.map_err(storage)?;
         Ok(result)
     }
+
     async fn update(
         &self,
         owner: i64,
@@
                 tx.commit().await.map_err(storage)?;
                 return Ok(current);
             }
+            let impact=expense_impact(&mut tx,&next,Some(&current.fields)).await?;
             let r:Row=sqlx::query_as(&format!("UPDATE financial_transaction ft SET account_id=$2,currency_id=$3,type=$4,category_id=$5,adjustment_direction=$6,amount=$7,transaction_date=$8,description=$9,notes=$10,updated_at=now() WHERE ft.id=$1 RETURNING {FIELDS}"))
                 .bind(id).bind(next.account_id).bind(next.currency_id).bind(next.kind.as_str()).bind(next.category_id).bind(next.adjustment_direction.map(AdjustmentDirection::as_str)).bind(next.amount).bind(next.transaction_date).bind(next.description).bind(next.notes)
                 .fetch_one(&mut *tx).await.map_err(storage)?;
-            let result = decode(r)?;
+            let mut result = decode(r)?;
+            set_impact(&mut result,impact);
             tx.commit().await.map_err(storage)?;
             return Ok(result);
         }
@@
         Err(TransactionError::ConcurrentChange)
     }
 }
+
+pub(crate) fn decode_plan(value: Option<serde_json::Value>) -> Result<Option<spendsense_app::credit_card::PlanSummary>, TransactionError> {
+    value.map(|v| {
+        let (id,installment_count,first_billing_date):(i64,u16,chrono::NaiveDate)=serde_json::from_value(v).map_err(|_|TransactionError::Storage)?;
+        Ok(spendsense_app::credit_card::PlanSummary { id,installment_count,first_billing_date })
+    }).transpose()
+}
+fn response_metadata(v:&Transaction)->serde_json::Value {
+    let plan=v.installment_plan.as_ref().map(|p|(p.id,p.installment_count,p.first_billing_date));
+    let impact=v.credit_impact.as_ref().map(|c|(
+        c.credit_limit.as_ref().map(|v|v.normalized().to_plain_string()),
+        c.current_balance.normalized().to_plain_string(),c.projected_balance.normalized().to_plain_string(),
+        c.available_credit.as_ref().map(|v|v.normalized().to_plain_string()),
+        c.projected_available_credit.as_ref().map(|v|v.normalized().to_plain_string()),
+        c.projected_over_limit_amount.as_ref().map(|v|v.normalized().to_plain_string()),
+    ));
+    serde_json::json!({"installment_plan":plan,"credit_impact":impact,"warnings":v.warnings.iter().map(|w|w.as_str()).collect::<Vec<_>>()})
+}
+fn restore_metadata(v:&mut Transaction,metadata:serde_json::Value)->Result<(),TransactionError> {
+    v.installment_plan=decode_plan(metadata.get("installment_plan").filter(|x|!x.is_null()).cloned())?;
+    type Snapshot=(Option<String>,String,String,Option<String>,Option<String>,Option<String>);
+    let parse=|value:String|value.parse::<BigDecimal>().map_err(|_|TransactionError::Storage);
+    v.credit_impact=metadata.get("credit_impact").filter(|x|!x.is_null()).map(|x| {
+        let (limit,current,projected,available,projected_available,excess):Snapshot=serde_json::from_value(x.clone()).map_err(|_|TransactionError::Storage)?;
+        Ok::<_,TransactionError>(spendsense_app::credit_card::CreditImpact {
+            credit_limit:limit.map(&parse).transpose()?,current_balance:parse(current)?,projected_balance:parse(projected)?,
+            available_credit:available.map(&parse).transpose()?,projected_available_credit:projected_available.map(&parse).transpose()?,
+            projected_over_limit_amount:excess.map(&parse).transpose()?,
+        })
+    }).transpose()?;
+    let warnings:Vec<String>=metadata.get("warnings").map(|x|serde_json::from_value(x.clone())).transpose()
+        .map_err(|_|TransactionError::Storage)?.unwrap_or_default();
+    v.warnings=warnings.into_iter().map(|w|match w.as_str() {
+        "credit_limit_exceeded"=>Ok(spendsense_app::credit_card::CardWarning::CreditLimitExceeded),
+        _=>Err(TransactionError::Storage),
+    }).collect::<Result<_,_>>()?;
+    Ok(())
+}
+
+async fn expense_impact(
+    tx:&mut Tx<'_,Pg>, next:&TransactionDraft, previous:Option<&TransactionDraft>,
+)->Result<Option<spendsense_app::credit_card::CreditImpact>,TransactionError> {
+    if next.kind!=TransactionType::Expense { return Ok(None); }
+    let row:Option<(Option<BigDecimal>,BigDecimal)>=sqlx::query_as("SELECT cc.credit_limit,
+        COALESCE((SELECT SUM(CASE WHEN ft.type IN ('income','transfer_in') OR (ft.type='adjustment' AND ft.adjustment_direction='increase') THEN ft.amount ELSE -ft.amount END)
+        FROM financial_transaction ft WHERE ft.account_id=cc.account_id AND ft.currency_id=$2 AND ft.deleted_at IS NULL),0)
+        FROM credit_card_settings cc WHERE cc.account_id=$1")
+        .bind(next.account_id).bind(next.currency_id).fetch_optional(&mut **tx).await.map_err(storage)?;
+    Ok(row.map(|(limit,balance)| {
+        let old=previous.filter(|p|p.account_id==next.account_id && p.currency_id==next.currency_id && p.kind==TransactionType::Expense)
+            .map(|p|p.amount.clone()).unwrap_or_else(||BigDecimal::from(0));
+        let projected=&balance+old-&next.amount;
+        spendsense_app::credit_card::credit_impact(limit.as_ref(),&balance,&projected)
+    }))
+}
+fn set_impact(v:&mut Transaction,impact:Option<spendsense_app::credit_card::CreditImpact>) {
+    v.credit_impact=impact;
+    v.warnings=if v.credit_impact.as_ref().is_some_and(|v|v.warns()) {
+        vec![spendsense_app::credit_card::CardWarning::CreditLimitExceeded]
+    } else { vec![] };
+}
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/transaction.rs
@@
     transaction_date: String,
     description: String,
     notes: Option<String>,
+    installment_plan: Option<crate::credit_card::InstallmentPlanInput>,
 }
 pub(crate) fn date(s: &str) -> Result<DateTime<Utc>, TransactionError> {
     DateTime::parse_from_rfc3339(s)
@@
 }
 impl ValidateInput for CreateTransaction {
     fn validate(&self) -> Vec<FieldError> {
-        if self.draft().is_ok() {
+        if self.draft().is_ok() && self.installment_plan.as_ref().is_none_or(|p|
+            self.kind=="expense" && p.input().is_ok()) {
             vec![]
         } else {
             fields()
@@
 #[derive(Serialize, utoipa::ToSchema)]
 pub(crate) struct TransactionResponse {
     id: i64,
+    #[schema(required=true)]
+    installment_plan: Option<crate::credit_card::PlanSummaryResponse>,
+    #[schema(required=true)]
+    credit_impact: Option<crate::credit_card::CreditImpactResponse>,
+    warnings: Vec<crate::credit_card::WarningResponse>,
     #[schema(required = true)]
     transfer_id: Option<i64>,
     account_id: i64,
@@
         let v = t.fields;
         Self {
             id: t.id,
+            installment_plan:t.installment_plan.map(Into::into),
+            credit_impact:t.credit_impact.map(Into::into),
+            warnings:t.warnings.into_iter().map(|w|crate::credit_card::WarningResponse { code:w.as_str(),blocking:false }).collect(),
             transfer_id: t.transfer_id,
             account_id: v.account_id,
             currency_id: v.currency_id,
@@
 pub(crate) fn map_error(e: TransactionError, id: RequestId) -> ApiError {
     tracing::warn!(error = ?e, "financial request failed");
     let (status, code, message) = match e {
+        TransactionError::Card(e) => return crate::credit_card::map_error(e,id),
         TransactionError::InvalidInput => return invalid(id),
         TransactionError::Storage => return ApiError::internal(id),
         TransactionError::NotFound => (
@@
 ) -> Result<(StatusCode, Json<DataEnvelope<TransactionResponse>>), ApiError> {
     let k = key(&headers, id.clone())?;
     let v = body.draft().map_err(|e| map_error(e, id.clone()))?;
+    let installment_plan=body.installment_plan.as_ref().map(|p|p.input()).transpose()
+        .map_err(|e|crate::credit_card::map_error(e,id.clone()))?;
     let t = service(&state)
-        .create(profile.user.id, k, v)
+        .create_with_plan(profile.user.id, k, TransactionCreate { fields:v,installment_plan })
         .await
         .map_err(|e| map_error(e, id))?;
     Ok((StatusCode::CREATED, Json(DataEnvelope { data: t.into() })))
@@
             transaction_date: "2026-11-12T16:00:00Z".into(),
             description: "Income".into(),
             notes: None,
+            installment_plan:None,
         }
         .draft()
         .unwrap();
         Transaction {
             transfer_id: None,
+            installment_plan:None,credit_impact:None,warnings:vec![],
             id: 7,
             fields: d,
             is_opening_balance: false,
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/credit_card.rs
@@
     }))
 }
 
+
+#[derive(Clone,Deserialize,utoipa::ToSchema)]
+#[serde(deny_unknown_fields)]
+pub(crate) struct InstallmentPlanInput {
+    pub installment_count:u16,
+    #[schema(format=Date)]
+    pub first_billing_date:Option<String>,
+    pub expected_settings_version:i64,
+}
+impl InstallmentPlanInput {
+    pub(crate) fn input(&self)->Result<PlanInput,CardError> {
+        if !(2..=120).contains(&self.installment_count) || self.expected_settings_version<=0 {
+            return Err(CardError::InvalidInput);
+        }
+        let first_billing_date=self.first_billing_date.as_deref().map(|v| {
+            let date=v.parse::<chrono::NaiveDate>().map_err(|_|CardError::InvalidInput)?;
+            if date.to_string()!=v { return Err(CardError::InvalidInput); }
+            Ok(date)
+        }).transpose()?;
+        Ok(PlanInput { installment_count:self.installment_count,first_billing_date,
+            expected_settings_version:self.expected_settings_version })
+    }
+}
+#[derive(Serialize,utoipa::ToSchema)]
+pub(crate) struct PlanSummaryResponse {
+    pub id:i64,
+    pub installment_count:u16,
+    #[schema(format=Date)]
+    pub first_billing_date:String,
+}
+impl From<PlanSummary> for PlanSummaryResponse {
+    fn from(v:PlanSummary)->Self { Self { id:v.id,installment_count:v.installment_count,
+        first_billing_date:v.first_billing_date.to_string() } }
+}
+
 #[cfg(test)]
 mod tests {
     use super::*;
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/src/credit_card.rs
@@
         spendsense_app::transaction::validate_amount(&input.amount, places)
             .map_err(|_| CardError::InvalidInput)?;
         let old_amount = if let Some(id) = input.transaction_id {
-            sqlx::query_scalar::<_,BigDecimal>("SELECT amount FROM financial_transaction WHERE id=$1 AND account_id=$2 AND currency_id=$3 AND type='expense' AND NOT is_opening_balance AND deleted_at IS NULL")
+            let (amount,planned):(BigDecimal,bool)=sqlx::query_as("SELECT ft.amount,EXISTS(SELECT 1 FROM installment_plan p WHERE p.purchase_transaction_id=ft.id) FROM financial_transaction ft WHERE ft.id=$1 AND ft.account_id=$2 AND ft.currency_id=$3 AND ft.type='expense' AND NOT ft.is_opening_balance AND ft.deleted_at IS NULL")
                 .bind(id).bind(input.account_id).bind(input.currency_id).fetch_optional(&mut *tx).await.map_err(storage)?
-                .ok_or(CardError::NotFound)?
-        } else {
-            BigDecimal::from(0)
-        };
+                .ok_or(CardError::NotFound)?;
+            if planned { return Err(CardError::ImmutablePurchase); }
+            amount
+        } else { BigDecimal::from(0) };
         let projected = &balance + old_amount - &input.amount;
         let credit_impact = credit_impact(settings.credit_limit.as_ref(), &balance, &projected);
         tx.commit().await.map_err(storage)?;
*** Add File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/migrations/20261115000001_installment_statements.sql
+-- Purchases remain single ledger expenses. Installments only schedule principal.
+CREATE TABLE installment_plan (
+    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
+    purchase_transaction_id BIGINT NOT NULL UNIQUE REFERENCES financial_transaction(id),
+    installment_count SMALLINT NOT NULL CHECK(installment_count BETWEEN 2 AND 120),
+    first_billing_date DATE NOT NULL,
+    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
+);
+CREATE TABLE installment (
+    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
+    installment_plan_id BIGINT NOT NULL REFERENCES installment_plan(id),
+    installment_number SMALLINT NOT NULL CHECK(installment_number BETWEEN 1 AND 120),
+    principal_amount NUMERIC(19,4) NOT NULL CHECK(principal_amount>0 AND principal_amount<1000000000000000),
+    scheduled_billing_date DATE NOT NULL,
+    UNIQUE(installment_plan_id,installment_number)
+);
+CREATE INDEX installment_billing_date_idx ON installment(scheduled_billing_date,id);
+ALTER TABLE transaction_create_receipt ADD COLUMN response_metadata JSONB NOT NULL DEFAULT '{}'::jsonb
+    CHECK(jsonb_typeof(response_metadata)='object');
+
+CREATE FUNCTION card_period_close(d DATE,cut SMALLINT) RETURNS DATE LANGUAGE SQL IMMUTABLE STRICT AS $$
+    WITH m AS (SELECT date_trunc('month',d)::date first),
+    c AS (SELECT first,(first+least(cut::int,extract(day FROM first+interval '1 month - 1 day')::int)-1)::date close FROM m),
+    n AS (SELECT (first+interval '1 month')::date first FROM c)
+    SELECT CASE WHEN d<=c.close THEN c.close ELSE
+        (n.first+least(cut::int,extract(day FROM n.first+interval '1 month - 1 day')::int)-1)::date END
+    FROM c CROSS JOIN n;
+$$;
+CREATE FUNCTION card_period_start(d DATE,cut SMALLINT) RETURNS DATE LANGUAGE SQL IMMUTABLE STRICT AS $$
+    SELECT card_period_close((card_period_close(d,cut)-interval '1 month')::date,cut)+1;
+$$;
+
+CREATE FUNCTION guard_card_plan_write() RETURNS trigger LANGUAGE plpgsql AS $$
+DECLARE aid BIGINT; purchase financial_transaction%ROWTYPE; config credit_card_settings%ROWTYPE;
+BEGIN
+    IF TG_OP<>'INSERT' THEN
+        RAISE EXCEPTION 'Plans are immutable' USING ERRCODE='23514',CONSTRAINT='card_planned_purchase_immutable';
+    END IF;
+    SELECT account_id INTO aid FROM financial_transaction WHERE id=NEW.purchase_transaction_id;
+    PERFORM 1 FROM account WHERE id=aid FOR UPDATE;
+    SELECT * INTO purchase FROM financial_transaction WHERE id=NEW.purchase_transaction_id;
+    SELECT * INTO config FROM credit_card_settings WHERE account_id=aid;
+    IF NOT FOUND OR purchase.type<>'expense' OR purchase.deleted_at IS NOT NULL OR purchase.is_opening_balance
+        OR NEW.first_billing_date<(purchase.transaction_date AT TIME ZONE config.billing_timezone)::date THEN
+        RAISE EXCEPTION 'Invalid installment purchase' USING ERRCODE='23514',CONSTRAINT='card_installment_integrity';
+    END IF;
+    RETURN NEW;
+END $$;
+CREATE TRIGGER card_plan_write BEFORE INSERT OR UPDATE OR DELETE ON installment_plan
+    FOR EACH ROW EXECUTE FUNCTION guard_card_plan_write();
+
+CREATE FUNCTION guard_card_installment_write() RETURNS trigger LANGUAGE plpgsql AS $$
+DECLARE total SMALLINT; places SMALLINT; aid BIGINT;
+BEGIN
+    IF TG_OP<>'INSERT' THEN
+        RAISE EXCEPTION 'Schedules are immutable' USING ERRCODE='23514',CONSTRAINT='card_planned_purchase_immutable';
+    END IF;
+    SELECT ft.account_id INTO aid FROM installment_plan p JOIN financial_transaction ft ON ft.id=p.purchase_transaction_id
+        WHERE p.id=NEW.installment_plan_id;
+    PERFORM 1 FROM account WHERE id=aid FOR UPDATE;
+    SELECT p.installment_count,c.decimal_places INTO total,places FROM installment_plan p
+        JOIN financial_transaction ft ON ft.id=p.purchase_transaction_id JOIN currency c ON c.id=ft.currency_id
+        WHERE p.id=NEW.installment_plan_id;
+    IF total IS NULL OR NEW.installment_number>total OR NEW.principal_amount<>trunc(NEW.principal_amount,places) THEN
+        RAISE EXCEPTION 'Invalid installment amount or sequence' USING ERRCODE='23514',CONSTRAINT='card_installment_integrity';
+    END IF;
+    RETURN NEW;
+END $$;
+CREATE TRIGGER card_installment_write BEFORE INSERT OR UPDATE OR DELETE ON installment
+    FOR EACH ROW EXECUTE FUNCTION guard_card_installment_write();
+
+CREATE FUNCTION guard_card_complete_schedule() RETURNS trigger LANGUAGE plpgsql AS $$
+DECLARE pid BIGINT; p installment_plan%ROWTYPE; purchase financial_transaction%ROWTYPE;
+    n BIGINT; total NUMERIC; first_number SMALLINT; last_number SMALLINT; places SMALLINT;
+BEGIN
+    IF TG_TABLE_NAME='installment_plan' THEN pid:=NEW.id; ELSE pid:=NEW.installment_plan_id; END IF;
+    SELECT * INTO p FROM installment_plan WHERE id=pid;
+    SELECT * INTO purchase FROM financial_transaction WHERE id=p.purchase_transaction_id;
+    PERFORM 1 FROM account WHERE id=purchase.account_id FOR UPDATE;
+    SELECT decimal_places INTO places FROM currency WHERE id=purchase.currency_id;
+    SELECT count(*),sum(principal_amount),min(installment_number),max(installment_number)
+        INTO n,total,first_number,last_number FROM installment WHERE installment_plan_id=pid;
+    IF n<>p.installment_count OR total IS DISTINCT FROM purchase.amount OR first_number<>1 OR last_number<>p.installment_count
+        OR EXISTS(SELECT 1 FROM installment i WHERE i.installment_plan_id=pid
+            AND (i.scheduled_billing_date<>(p.first_billing_date+((i.installment_number-1)||' months')::interval)::date
+                OR i.principal_amount<>trunc(purchase.amount/p.installment_count,places)+
+                    CASE WHEN i.installment_number<=((purchase.amount-trunc(purchase.amount/p.installment_count,places)*p.installment_count)*power(10::numeric,places))
+                        THEN 1/power(10::numeric,places) ELSE 0 END)) THEN
+        RAISE EXCEPTION 'Schedule must exactly reconcile principal, count and anchored dates'
+            USING ERRCODE='23514',CONSTRAINT='card_installment_integrity';
+    END IF;
+    RETURN NULL;
+END $$;
+CREATE CONSTRAINT TRIGGER card_plan_complete AFTER INSERT ON installment_plan
+    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION guard_card_complete_schedule();
+CREATE CONSTRAINT TRIGGER card_installment_complete AFTER INSERT ON installment
+    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION guard_card_complete_schedule();
+
+CREATE FUNCTION guard_card_purchase_source() RETURNS trigger LANGUAGE plpgsql AS $$
+DECLARE config credit_card_settings%ROWTYPE; local_date DATE;
+BEGIN
+    IF TG_OP IN ('UPDATE','DELETE') AND EXISTS(SELECT 1 FROM installment_plan WHERE purchase_transaction_id=OLD.id) THEN
+        IF TG_OP='DELETE' THEN
+            RAISE EXCEPTION 'Planned purchases cannot be deleted' USING ERRCODE='23514',CONSTRAINT='card_planned_purchase_immutable';
+        END IF;
+        IF ROW(NEW.account_id,NEW.currency_id,NEW.type,NEW.category_id,NEW.adjustment_direction,NEW.amount,
+            NEW.transaction_date,NEW.deleted_at,NEW.is_opening_balance)
+            IS DISTINCT FROM ROW(OLD.account_id,OLD.currency_id,OLD.type,OLD.category_id,OLD.adjustment_direction,OLD.amount,
+            OLD.transaction_date,OLD.deleted_at,OLD.is_opening_balance) THEN
+            RAISE EXCEPTION 'Planned purchase financial fields are immutable' USING ERRCODE='23514',CONSTRAINT='card_planned_purchase_immutable';
+        END IF;
+    END IF;
+    IF TG_OP='DELETE' THEN RETURN OLD; END IF;
+    IF NEW.type='expense' THEN
+        SELECT * INTO config FROM credit_card_settings WHERE account_id=NEW.account_id;
+        IF FOUND THEN
+            local_date:=(NEW.transaction_date AT TIME ZONE config.billing_timezone)::date;
+            IF NEW.transaction_date>clock_timestamp() OR
+                local_date<card_period_start((config.created_at AT TIME ZONE config.billing_timezone)::date,config.closing_day) THEN
+                RAISE EXCEPTION 'Purchase is outside tracked dates' USING ERRCODE='23514',CONSTRAINT='card_purchase_period';
+            END IF;
+        END IF;
+    END IF;
+    RETURN NEW;
+END $$;
+CREATE TRIGGER zz_card_purchase_source BEFORE INSERT OR UPDATE OR DELETE ON financial_transaction
+    FOR EACH ROW EXECUTE FUNCTION guard_card_purchase_source();
*** End Patch
```


Final Stage 2 OpenAPI detail before coding: add an optional Idempotency-Key header parameter to account POST (conditionally required for cards) and assert its documented presence/optionality in the existing schema contract test. The account handler already implements this header. This is a documentation-contract completion inside the inventoried HTTP files, not a new route or behavior.

Stage 2 settings/API verification (2026-11-15): CardStore settings read/update/credit-preview adapter, optional account settings DTO, required card-create key, protected routes, main composition and OpenAPI are implemented. Targeted checks pass: 34 HTTP tests, eight card PostgreSQL tests and seven existing account PostgreSQL tests; workspace all-target Clippy with warnings denied passes. The earlier 82-test result remains a historical full-suite baseline. Stage 3 installment persistence is next. No application database migration or deployment was performed.

### Final Stage 2.5 API/settings verification patch — specified before coding

Add routed card create/read/limit-clear/credit-warning validation tests, update the existing OpenAPI operation count to include the three new operations, and assert those operation response/security contracts. The composed protected router test supplies a card adapter and checks that all card routes reject missing bearer tokens. Add PostgreSQL tests for actual owned read/update/preview, exact currency validation, edit replacement rather than double subtraction, read-only preview, no-op/stale versions, null limit, inactive reads and concurrent expected-version updates. These tests supplement rather than replace existing non-card regressions.

```diff
*** Begin Patch
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/tests/credit_cards.rs
@@
         .fetch_one(&pool).await.unwrap();
     assert_eq!(counts, (1, 1, 1));
 }
+
+#[sqlx::test(migrations = false)]
+async fn settings_and_credit_preview_are_owned_exact_and_read_only(pool: PgPool) {
+    use spendsense_app::{credit_card::*, transaction::NullablePatch};
+    let db=Arc::new(Postgres::from_pool(pool.clone()));
+    db.migrate().await.unwrap();
+    let user=owner(&db).await;
+    let mut tx=pool.begin().await.unwrap();
+    let card=insert_card(&mut tx,user,Some("America/Mexico_City")).await;
+    tx.commit().await.unwrap();
+    let expense: i64=sqlx::query_scalar("INSERT INTO financial_transaction(account_id,currency_id,type,category_id,amount,transaction_date,description) SELECT $1,2,'expense',id,19500,now(),'Purchase' FROM category WHERE type='expense' AND is_system ORDER BY id LIMIT 1 RETURNING financial_transaction.id")
+        .bind(card).fetch_one(&pool).await.unwrap();
+    let preview=|amount:i64,transaction_id| CreditPreviewInput { account_id:card,currency_id:2,
+        amount:BigDecimal::from(amount),transaction_id };
+    let v=db.credit_preview(user,preview(1000,None)).await.unwrap();
+    assert_eq!(v.currency_code,"MXN");
+    assert_eq!(v.credit_impact.projected_over_limit_amount,Some(BigDecimal::from(500)));
+    assert!(v.credit_impact.warns());
+    let edit=db.credit_preview(user,preview(20000,Some(expense))).await.unwrap();
+    assert_eq!(edit.credit_impact.projected_balance,BigDecimal::from(-20000));
+    assert!(!edit.credit_impact.warns());
+    let before=db.settings(user,card).await.unwrap();
+    let reduced=db.update_settings(user,card,SettingsChange { expected_version:before.version,
+        credit_limit:NullablePatch::Set(Some(BigDecimal::from(100))) }).await.unwrap();
+    assert_eq!(reduced.version,2);
+    assert_eq!(db.get(user,card).await.unwrap().unwrap().currencies[0].balance,BigDecimal::from(-19500));
+    assert_eq!(db.update_settings(user,card,SettingsChange { expected_version:1,
+        credit_limit:NullablePatch::Set(None) }).await,Err(CardError::VersionConflict));
+    let same=db.update_settings(user,card,SettingsChange { expected_version:2,
+        credit_limit:NullablePatch::Set(Some(BigDecimal::from(100))) }).await.unwrap();
+    assert_eq!(same.version,2);
+    assert_eq!(db.update_settings(user,card,SettingsChange { expected_version:2,
+        credit_limit:NullablePatch::Set(Some("1.001".parse().unwrap())) }).await,Err(CardError::InvalidInput));
+    let cleared=db.update_settings(user,card,SettingsChange { expected_version:2,
+        credit_limit:NullablePatch::Set(None) }).await.unwrap();
+    assert_eq!(cleared.credit_limit,None);
+    assert_eq!(cleared.version,3);
+    let no_limit=db.credit_preview(user,preview(1000,None)).await.unwrap();
+    assert_eq!(no_limit.credit_impact.projected_available_credit,None);
+    assert!(!no_limit.credit_impact.warns());
+    let other=db.provision(&Identity { issuer:"https://cards.test/".into(),subject:"foreign".into() },"foreign@cards.test").await.unwrap();
+    assert_eq!(db.settings(other.id,card).await,Err(CardError::NotFound));
+    assert_eq!(db.credit_preview(other.id,preview(1,None)).await,Err(CardError::NotFound));
+    assert_eq!(db.update_settings(other.id,card,SettingsChange { expected_version:3,
+        credit_limit:NullablePatch::Set(None) }).await,Err(CardError::NotFound));
+    let count:i64=sqlx::query_scalar("SELECT count(*) FROM financial_transaction WHERE account_id=$1")
+        .bind(card).fetch_one(&pool).await.unwrap();
+    assert_eq!(count,1);
+    sqlx::query("UPDATE account SET status='inactive' WHERE id=$1").bind(card).execute(&pool).await.unwrap();
+    assert!(db.settings(user,card).await.is_ok());
+    assert_eq!(db.credit_preview(user,preview(1,None)).await,Err(CardError::LifecycleConflict));
+}
+
+#[sqlx::test(migrations = false)]
+async fn concurrent_settings_updates_use_expected_version(pool: PgPool) {
+    use spendsense_app::{credit_card::*,transaction::NullablePatch};
+    let db=Arc::new(Postgres::from_pool(pool.clone()));
+    db.migrate().await.unwrap();let user=owner(&db).await;
+    let mut tx=pool.begin().await.unwrap();
+    let card=insert_card(&mut tx,user,Some("America/Mexico_City")).await;
+    tx.commit().await.unwrap();
+    let (a,b)=tokio::join!(
+        db.update_settings(user,card,SettingsChange { expected_version:1,credit_limit:NullablePatch::Set(Some(BigDecimal::from(100))) }),
+        db.update_settings(user,card,SettingsChange { expected_version:1,credit_limit:NullablePatch::Set(Some(BigDecimal::from(200))) }),
+    );
+    assert_eq!(usize::from(a.is_ok())+usize::from(b.is_ok()),1);
+    let failure=if a.is_err() { a.unwrap_err() } else { b.unwrap_err() };
+    assert_eq!(failure,CardError::VersionConflict);
+    assert_eq!(db.settings(user,card).await.unwrap().version,2);
+}
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/credit_card.rs
@@
         data: result.into(),
     }))
 }
+
+#[cfg(test)]
+mod tests {
+    use super::*;
+    use axum::{body::Body,http::Request};
+    use http_body_util::BodyExt;
+    use spendsense_app::{DatabaseHealth,HealthError,Readiness,identity::{Identity,User}};
+    use std::sync::Mutex;
+    use tower::ServiceExt;
+    struct Store(Mutex<CardSettings>);
+    fn initial()->CardSettings { CardSettings {
+        credit_limit:Some(20000.into()),closing_day:20,due_days_after_close:20,
+        billing_timezone:"America/Mexico_City".into(),version:1,
+    } }
+    #[async_trait::async_trait]
+    impl DatabaseHealth for Store {
+        async fn check(&self)->Result<(),HealthError> { Ok(()) }
+    }
+    #[async_trait::async_trait]
+    impl CardStore for Store {
+        async fn settings(&self,owner:i64,account:i64)->Result<CardSettings,CardError> {
+            assert_eq!(owner,42);if account!=7 { return Err(CardError::NotFound); }
+            Ok(self.0.lock().unwrap().clone())
+        }
+        async fn update_settings(&self,owner:i64,account:i64,change:SettingsChange)->Result<CardSettings,CardError> {
+            let mut v=self.settings(owner,account).await?;
+            if change.expected_version!=v.version { return Err(CardError::VersionConflict); }
+            if let NullablePatch::Set(limit)=change.credit_limit { v.credit_limit=limit; }
+            v.validate(2)?;v.version+=1;*self.0.lock().unwrap()=v.clone();Ok(v)
+        }
+        async fn credit_preview(&self,owner:i64,input:CreditPreviewInput)->Result<CreditPreview,CardError> {
+            let v=self.settings(owner,input.account_id).await?;
+            spendsense_app::transaction::validate_amount(&input.amount,2).map_err(|_|CardError::InvalidInput)?;
+            let balance=bigdecimal::BigDecimal::from(-19500);
+            let projected=&balance-&input.amount;
+            Ok(CreditPreview { account_id:input.account_id,currency_id:input.currency_id,currency_code:"MXN".into(),
+                credit_impact:credit_impact(v.credit_limit.as_ref(),&balance,&projected) })
+        }
+    }
+    fn app()->Router {
+        let store=Arc::new(Store(Mutex::new(initial())));
+        let state=Arc::new(AppState { readiness:Arc::new(Readiness::new(store.clone())),profiles:None,oidc:None,
+            categories:None,reference_data:None,accounts:None,transactions:None,transfers:None,dashboard:None });
+        let cards:Arc<dyn CardStore>=store;
+        let profile=AuthenticatedProfile { identity:Identity { issuer:"https://cards.test/".into(),subject:"owner".into() },
+            user:User { id:42,email:"owner@cards.test".into(),username:Some("owner".into()),
+                first_name:Some("Card".into()),last_name:Some("Owner".into()) } };
+        crate::build_router(state,routes().layer(Extension(cards)).layer(Extension(profile)))
+    }
+    async fn request(app:Router,method:&str,path:&str,body:&str)->(StatusCode,serde_json::Value) {
+        let response=app.oneshot(Request::builder().method(method).uri(path).header("content-type","application/json")
+            .body(Body::from(body.to_owned())).unwrap()).await.unwrap();
+        let status=response.status();let request_id=response.headers()["x-request-id"].to_str().unwrap().to_owned();
+        let json:serde_json::Value=serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes()).unwrap();
+        if !status.is_success() { assert_eq!(json["error"]["request_id"],request_id); }
+        (status,json)
+    }
+    #[tokio::test]
+    async fn card_routes_read_clear_and_warn_without_blocking() {
+        let app=app();
+        let (status,v)=request(app.clone(),"GET","/v1/accounts/7/credit-card-settings","").await;
+        assert_eq!(status,StatusCode::OK);assert_eq!(v["data"]["credit_limit"],"20000");
+        let (status,v)=request(app.clone(),"POST","/v1/accounts/7/credit-impact-preview",r#"{"currency_id":2,"amount":"1000.00"}"#).await;
+        assert_eq!(status,StatusCode::OK);assert_eq!(v["data"]["credit_impact"]["projected_over_limit_amount"],"500");
+        assert_eq!(v["data"]["warnings"][0]["code"],"credit_limit_exceeded");assert_eq!(v["data"]["warnings"][0]["blocking"],false);
+        let (status,v)=request(app.clone(),"PATCH","/v1/accounts/7/credit-card-settings",r#"{"expected_version":1,"credit_limit":null}"#).await;
+        assert_eq!(status,StatusCode::OK);assert!(v["data"]["credit_limit"].is_null());
+        let (status,v)=request(app,"POST","/v1/accounts/7/credit-impact-preview",r#"{"currency_id":2,"amount":"1000"}"#).await;
+        assert_eq!(status,StatusCode::OK);assert_eq!(v["data"]["warnings"],serde_json::json!([]));
+        assert!(v["data"]["credit_impact"]["projected_available_credit"].is_null());
+    }
+    #[tokio::test]
+    async fn card_routes_reject_invalid_inputs_and_preserve_error_envelopes() {
+        let app=app();
+        for (method,path,body,expected) in [
+            ("PATCH","/v1/accounts/7/credit-card-settings",r#"{"expected_version":1}"#,400),
+            ("PATCH","/v1/accounts/7/credit-card-settings",r#"{"expected_version":1,"credit_limit":"-1"}"#,400),
+            ("PATCH","/v1/accounts/7/credit-card-settings",r#"{"expected_version":1,"credit_limit":100}"#,400),
+            ("PATCH","/v1/accounts/7/credit-card-settings",r#"{"expected_version":1,"closing_day":21}"#,400),
+            ("PATCH","/v1/accounts/7/credit-card-settings",r#"{"expected_version":2,"credit_limit":null}"#,409),
+            ("POST","/v1/accounts/7/credit-impact-preview",r#"{"currency_id":2,"amount":"1.001"}"#,400),
+            ("POST","/v1/accounts/7/credit-impact-preview",r#"{"currency_id":2,"amount":"0"}"#,400),
+            ("GET","/v1/accounts/99/credit-card-settings","",404),
+            ("GET","/v1/accounts/0/credit-card-settings","",400),
+        ] {
+            let (status,v)=request(app.clone(),method,path,body).await;
+            assert_eq!(status.as_u16(),expected,"{path} {body}");assert!(v["error"]["code"].is_string());
+        }
+    }
+}
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/account.rs
@@
             a.alias = alias.map(Into::into);
             Ok(a)
         }
+        async fn create_configured(&self,user:i64,name:&str,alias:Option<&str>,type_id:i64,
+            currencies:&[CurrencySetup],options:AccountCreateOptions)->Result<Account,AccountError> {
+            if let Some(settings)=options.card_settings {
+                assert_eq!((user,type_id),(42,10));assert!(options.key.is_some());
+                let mut a=row();a.name=name.into();a.alias=alias.map(Into::into);
+                a.account_type_id=10;a.account_type_name="Credit Card".into();a.category="credit".into();
+                a.credit_card_settings=Some(settings);Ok(a)
+            } else { self.create(user,name,alias,type_id,currencies).await }
+        }
         async fn change(
             &self,
             user: i64,
@@
         };
         crate::build_router(state, routes().layer(Extension(profile)))
     }
-    async fn request(method: &str, uri: &str, body: &str) -> (StatusCode, serde_json::Value) {
-        let response: Response = app()
-            .oneshot(
-                Request::builder()
-                    .method(method)
-                    .uri(uri)
-                    .header("content-type", "application/json")
-                    .body(Body::from(body.to_owned()))
-                    .unwrap(),
-            )
-            .await
-            .unwrap();
+    async fn request(method:&str,uri:&str,body:&str)->(StatusCode,serde_json::Value) {
+        request_with_key(method,uri,body,None).await
+    }
+    async fn request_with_key(method:&str,uri:&str,body:&str,key:Option<&str>)->(StatusCode,serde_json::Value) {
+        let mut builder=Request::builder().method(method).uri(uri).header("content-type","application/json");
+        if let Some(key)=key { builder=builder.header("idempotency-key",key); }
+        let response:Response=app().oneshot(builder.body(Body::from(body.to_owned())).unwrap()).await.unwrap();
         let status = response.status();
         let id = response.headers()["x-request-id"]
             .to_str()
@@
             assert!(!json.to_string().contains("sqlx"));
         }
         (status, json)
+    }
+    #[tokio::test]
+    async fn configured_card_create_requires_key_and_returns_settings() {
+        let body=r#"{"name":" Travel ","account_type_id":10,"currencies":[{"currency_id":1,"is_primary":true}],"credit_card_settings":{"credit_limit":"20000.00","closing_day":20,"due_days_after_close":20,"billing_timezone":"America/Mexico_City"}}"#;
+        let (status,_) =request("POST","/v1/accounts",body).await;
+        assert_eq!(status,StatusCode::BAD_REQUEST);
+        let (status,v)=request_with_key("POST","/v1/accounts",body,Some("card-create-1")).await;
+        assert_eq!(status,StatusCode::CREATED);assert_eq!(v["data"]["name"],"Travel");
+        assert_eq!(v["data"]["category"],"credit");
+        assert_eq!(v["data"]["credit_card_settings"]["credit_limit"],"20000");
+        assert_eq!(v["data"]["credit_card_settings"]["version"],1);
+        let invalid=body.replace("20000.00","-1");
+        assert_eq!(request_with_key("POST","/v1/accounts",&invalid,Some("bad")).await.0,StatusCode::BAD_REQUEST);
     }
     #[tokio::test]
     async fn contract_successes_and_alias_semantics() {
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/lib.rs
@@
         }
     }
 
+    #[async_trait]
+    impl spendsense_app::credit_card::CardStore for UnusedTransactions {
+        async fn settings(&self,_:i64,_:i64)->Result<spendsense_app::credit_card::CardSettings,spendsense_app::credit_card::CardError> { unreachable!() }
+        async fn update_settings(&self,_:i64,_:i64,_:spendsense_app::credit_card::SettingsChange)->Result<spendsense_app::credit_card::CardSettings,spendsense_app::credit_card::CardError> { unreachable!() }
+        async fn credit_preview(&self,_:i64,_:spendsense_app::credit_card::CreditPreviewInput)->Result<spendsense_app::credit_card::CreditPreview,spendsense_app::credit_card::CardError> { unreachable!() }
+    }
     struct TestIdentities;
 
     struct TestReferenceData;
@@
 
     #[tokio::test]
     async fn profile_routes_require_bearer_access_token() {
-        let app = router_with_services(
+        let app = router_with_card_services(
             Arc::new(Readiness::new(Arc::new(TestDatabase(true)))),
             Arc::new(UserProfiles::new(Arc::new(TestIdentities))),
             Arc::new(crate::oidc::test_stub()),
@@
             Arc::new(Transactions::new(Arc::new(UnusedTransactions))),
             Some(Arc::new(UnusedTransactions)),
             Some(Arc::new(UnusedTransactions)),
-        );
+            Some(Arc::new(UnusedTransactions)),
+        );
+        for (method,path) in [("GET","/v1/accounts/7/credit-card-settings"),("PATCH","/v1/accounts/7/credit-card-settings"),("POST","/v1/accounts/7/credit-impact-preview")] {
+            let response=app.clone().oneshot(Request::builder().method(method).uri(path).body(Body::empty()).unwrap()).await.unwrap();
+            assert_eq!(response.status(),StatusCode::UNAUTHORIZED);
+        }
         let missing = app
             .clone()
             .oneshot(
@@
         assert_local_references(&spec, &spec);
         assert_eq!(spec["paths"].as_object().unwrap().len(), 19);
         for (path, method, expected) in [
+            ("/v1/accounts/{accountId}/credit-card-settings","get",vec!["200","400","401","403","404","500"]),
+            ("/v1/accounts/{accountId}/credit-card-settings","patch",vec!["200","400","401","403","404","409","500"]),
+            ("/v1/accounts/{accountId}/credit-impact-preview","post",vec!["200","400","401","403","404","409","500"]),
             (
                 "/v1/transactions",
                 "get",
@@
                 .count()
             })
             .sum();
-        assert_eq!(operation_count, 25);
+        assert_eq!(operation_count, 28);
         for (path, method, statuses) in [
             (
                 "/v1/accounts",
*** End Patch
```


### Final Stage 2.4 settings/preview adapter and HTTP patch — specified before coding

This concrete patch completes the planned application CardStore port, PostgreSQL settings read/update and consistent credit preview, HTTP card creation/settings/preview DTOs and handlers, and OpenAPI registration. The existing router constructors remain available; main supplies the card adapter to the new constructor. The adapter is injected as a standard Axum Extension on the protected card routes rather than a new AppState field: this equivalent internal injection preserves existing AppState test literals and avoids unrelated fixture-file changes. All routes remain in the existing authentication/completed-profile group. No public route or financial rule changes from the stage design.

PATCH supports limit set/clear and optimistic settings versions. Preview substitutes the old expense amount on edit, validates the actual currency precision and writable ownership state, and returns a successful nonblocking warning when needed. It does not reserve or move money. Planned/billed source protection will extend the preview once stage 3/4 persistence exists.

```diff
*** Begin Patch
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-app/src/credit_card.rs
@@
             })
         })
         .collect()
+}
+
+
+#[derive(Clone, Debug)]
+pub struct SettingsChange {
+    pub expected_version: i64,
+    pub credit_limit: crate::transaction::NullablePatch<BigDecimal>,
+}
+
+#[derive(Clone, Debug)]
+pub struct CreditPreviewInput {
+    pub account_id: i64,
+    pub currency_id: i64,
+    pub amount: BigDecimal,
+    pub transaction_id: Option<i64>,
+}
+
+#[derive(Clone, Debug, PartialEq, Eq)]
+pub struct CreditPreview {
+    pub account_id: i64,
+    pub currency_id: i64,
+    pub currency_code: String,
+    pub credit_impact: CreditImpact,
+}
+
+#[async_trait::async_trait]
+pub trait CardStore: Send + Sync {
+    async fn settings(&self, owner: i64, account: i64) -> Result<CardSettings, CardError>;
+    async fn update_settings(&self, owner: i64, account: i64, change: SettingsChange)
+        -> Result<CardSettings, CardError>;
+    async fn credit_preview(&self, owner: i64, input: CreditPreviewInput)
+        -> Result<CreditPreview, CardError>;
 }
 
 #[cfg(test)]
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/src/lib.rs
@@
+mod credit_card;
 mod account;
 mod category;
 mod dashboard;
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/account.rs
@@
 use axum::{
     Extension, Json, Router,
     extract::{Path, Query, State, rejection::QueryRejection},
-    http::StatusCode,
+    http::{HeaderMap, StatusCode},
     routing::{get, post},
 };
 use chrono::{DateTime, Utc};
 use serde::{Deserialize, Serialize};
 use spendsense_app::account::{
-    Account, AccountError, AccountFilter, AccountStatus, Accounts, AliasPatch, CurrencyChange,
+    Account, AccountCreateOptions, AccountError, AccountFilter, AccountStatus, Accounts, AliasPatch, CurrencyChange,
     CurrencySetup, normalize_alias, normalize_text, parse_money, validate_currencies,
 };
 use std::sync::Arc;
@@
     name: String,
     alias: Option<String>,
     account_type_id: i64,
+    credit_card_settings: Option<crate::credit_card::CardSettingsInput>,
 }
 #[derive(Deserialize, utoipa::ToSchema)]
 #[serde(deny_unknown_fields)]
@@
     account_type_name: String,
     category: String,
     status: String,
+    #[schema(required = true)]
+    credit_card_settings: Option<crate::credit_card::CardSettingsResponse>,
 }
 impl From<Account> for AccountResponse {
     fn from(a: Account) -> Self {
@@
                         .to_plain_string(),
                 })
                 .collect(),
+            credit_card_settings: a.credit_card_settings.map(Into::into),
             id: a.id,
             name: a.name,
             alias: a.alias,
@@
             .collect::<Result<Vec<_>, _>>();
         if setup.and_then(|v| validate_currencies(&v)).is_err() {
             errors.push(field("currencies", "Provide distinct currencies, exactly one primary, valid decimal amounts and RFC3339 timestamps"));
+        }
+        if self.credit_card_settings.as_ref().is_some_and(|v| v.settings().is_err()) {
+            errors.push(field("credit_card_settings", "Invalid limit or billing settings"));
         }
         errors
     }
@@
 }
 #[utoipa::path(get,path="/v1/accounts",tag="Accounts",security(("bearer_auth"=[])),
     description="Owned accounts with active/inactive currency positions and exact independent balances. Includes all statuses. Currency filter matches active positions; returns all positions. Ordered by name then ID.",
-    params(("currency_id"=Option<i64>,Query,description="Active account currency ID"),("category"=Option<String>,Query,description="transactional or savings"),("account_type_id"=Option<i64>,Query,description="Positive account type ID"),("status"=Option<String>,Query,description="active, inactive or closed")),
+    params(("currency_id"=Option<i64>,Query,description="Active account currency ID"),("category"=Option<String>,Query,description="transactional, savings or credit"),("account_type_id"=Option<i64>,Query,description="Positive account type ID"),("status"=Option<String>,Query,description="active, inactive or closed")),
     responses((status=200,description="Owned accounts",body=DataEnvelope<Vec<AccountResponse>>),
         (status=400,description="validation_error",body=crate::error::ErrorEnvelope),
         (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
@@
     let Query(q) = query.map_err(|_| invalid("query", id.clone()))?;
     if q.category
         .as_deref()
-        .is_some_and(|s| !matches!(s, "transactional" | "savings"))
+        .is_some_and(|s| !matches!(s, "transactional" | "savings" | "credit"))
     {
         return Err(invalid("category", id));
     }
@@
     }))
 }
 #[utoipa::path(post,path="/v1/accounts",tag="Accounts",security(("bearer_auth"=[])),request_body(content=CreateAccount,example=json!({"name":"Wallet","account_type_id":1,"currencies":[{"currency_id":1,"is_primary":true,"opening_balance":"1500.00"},{"currency_id":2,"opening_balance":"-25.00","opening_balance_at":"2026-11-12T12:00:00Z"}]})),
-    description="Create an active account atomically with required currencies, exactly one primary, and optional opening balances as decimal strings. Nonzero openings create auditable adjustments. Dates accept RFC3339 offsets and default to server UTC. Obtain type/currency IDs from reference data. Owner/status fields are rejected.",
+    description="Create an active account atomically with required currencies, exactly one primary, and optional opening balances as decimal strings. Nonzero openings create auditable adjustments. Dates accept RFC3339 offsets and default to server UTC. Obtain type/currency IDs from reference data. Owner/status fields are rejected. Credit cards require credit_card_settings, exactly one zero-opening currency, and Idempotency-Key; identical retries replay the original account result.",
     responses((status=201,description="Account created",body=DataEnvelope<AccountResponse>),
         (status=400,description="invalid_json, validation_error, currency_unavailable or account_type_unavailable",body=crate::error::ErrorEnvelope),
         (status=401,description="unauthorized",body=crate::error::ErrorEnvelope),(status=403,description="profile_required",body=crate::error::ErrorEnvelope),
-        (status=409,description="self_person_required",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
+        (status=409,description="self_person_required or idempotency_conflict",body=crate::error::ErrorEnvelope),(status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
 pub(crate) async fn create(
     State(state): State<Arc<AppState>>,
     Extension(id): Extension<RequestId>,
     Extension(profile): Extension<AuthenticatedProfile>,
+    headers: HeaderMap,
     ValidatedJson(input): ValidatedJson<CreateAccount>,
 ) -> Result<(StatusCode, Json<DataEnvelope<AccountResponse>>), ApiError> {
+    let key = headers.get("idempotency-key").map(|_| crate::transaction::key(&headers,id.clone()).map(str::to_owned)).transpose()?;
+    let settings = input.credit_card_settings.as_ref().map(|s| s.settings()).transpose()
+        .map_err(|e| crate::credit_card::map_error(e,id.clone()))?;
     let a = service(&state)
-        .create(
+        .create_configured(
             profile.user.id,
             &input.name,
             input.alias.as_deref(),
@@
                 .map(CurrencyInput::setup)
                 .collect::<Result<Vec<_>, _>>()
                 .map_err(|e| map_error(e, id.clone()))?,
+            AccountCreateOptions { key,card_settings:settings },
         )
         .await
         .map_err(|e| map_error(e, id))?;
@@
         assert_eq!(s, StatusCode::CREATED);
         assert_eq!(
             j["data"],
-            serde_json::json!({"id":7,"name":"Wallet","alias":"Cash","account_type_id":9,"account_type_name":"Savings","category":"savings","status":"active","currencies":[]})
+            serde_json::json!({"id":7,"name":"Wallet","alias":"Cash","account_type_id":9,"account_type_name":"Savings","category":"savings","status":"active","currencies":[],"credit_card_settings":null})
         );
         let (s, j) = request("GET", "/v1/accounts/7", "").await;
         assert_eq!(s, StatusCode::OK);
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/lib.rs
@@
+mod credit_card;
 mod dashboard;
 mod transaction;
 mod transfer;
@@
     transactions: Arc<Transactions>,
     transfers: Option<Arc<dyn spendsense_app::transfer::TransferStore>>,
     dashboard: Option<Arc<dyn spendsense_app::dashboard::DashboardStore>>,
+) -> Router {
+    router_with_card_services(readiness, profiles, oidc, categories, reference_data,
+        accounts, transactions, transfers, dashboard, None)
+}
+
+#[allow(clippy::too_many_arguments)]
+pub fn router_with_card_services(
+    readiness: Arc<Readiness>,
+    profiles: Arc<UserProfiles>,
+    oidc: Arc<Oidc>,
+    categories: Arc<Categories>,
+    reference_data: Arc<ReferenceData>,
+    accounts: Arc<Accounts>,
+    transactions: Arc<Transactions>,
+    transfers: Option<Arc<dyn spendsense_app::transfer::TransferStore>>,
+    dashboard: Option<Arc<dyn spendsense_app::dashboard::DashboardStore>>,
+    cards: Option<Arc<dyn spendsense_app::credit_card::CardStore>>,
 ) -> Router {
     let state = Arc::new(AppState {
         readiness,
@@
     }
     if state.dashboard.is_some() {
         protected = protected.merge(dashboard::routes());
+    }
+    if let Some(cards) = cards {
+        protected = protected.merge(credit_card::routes().layer(axum::Extension(cards)));
     }
     let protected = protected.route_layer(middleware::from_fn_with_state(
         state.clone(),
@@
         let spec = json(response).await;
         assert_eq!(spec["openapi"], "3.1.0");
         assert_local_references(&spec, &spec);
-        assert_eq!(spec["paths"].as_object().unwrap().len(), 17);
+        assert_eq!(spec["paths"].as_object().unwrap().len(), 19);
         for (path, method, expected) in [
             (
                 "/v1/transactions",
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/main.rs
@@
 use spendsense_http::{
     config::{Config, Environment},
     oidc::Oidc,
-    router_with_services,
+    router_with_card_services,
 };
 use spendsense_postgres::Postgres;
 use std::{error::Error, io, sync::Arc};
@@
     let readiness = Arc::new(Readiness::new(database.clone()));
     let listener = tokio::net::TcpListener::bind(config.bind).await?;
     tracing::info!(environment = ?config.environment, address = %listener.local_addr()?, "service started");
-    let mut app = router_with_services(
+    let mut app = router_with_card_services(
         readiness,
         profiles,
         oidc,
@@
         reference_data,
         accounts,
         transactions,
+        Some(database.clone()),
         Some(database.clone()),
         Some(database.clone()),
     );
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/docs.rs
@@
         title = "SpendSense API", version = "0.1.0",
         description = "All API responses carry a server-generated x-request-id header. JSON successes use data; errors use error with code, message, request_id, and optional fields. Unknown routes return 404 not_found; unsupported methods return 405 method_not_allowed. Profile GET/POST allow pending users; Category, reference-data, account, transaction, transfer and dashboard resources enforce 403 profile_required. The API never redirects to onboarding. Use an Auth0 RS256 access token, not an ID token."
     ),
-    paths(crate::transfer::create,crate::transfer::detail,crate::transfer::update,crate::transfer::delete,crate::dashboard::summary,crate::transaction::list,crate::transaction::create,crate::transaction::detail,crate::transaction::update,crate::transaction::delete,crate::live, crate::ready, crate::profile::get_profile, crate::profile::complete_profile, crate::account::list, crate::account::create, crate::account::detail, crate::account::update, crate::account::deactivate, crate::account::reactivate, crate::account::close, crate::account::add_currency, crate::account::reactivate_currency, crate::account::make_primary, crate::account::deactivate_currency),
+    paths(crate::credit_card::settings,crate::credit_card::update_settings,crate::credit_card::credit_preview,crate::transfer::create,crate::transfer::detail,crate::transfer::update,crate::transfer::delete,crate::dashboard::summary,crate::transaction::list,crate::transaction::create,crate::transaction::detail,crate::transaction::update,crate::transaction::delete,crate::live, crate::ready, crate::profile::get_profile, crate::profile::complete_profile, crate::account::list, crate::account::create, crate::account::detail, crate::account::update, crate::account::deactivate, crate::account::reactivate, crate::account::close, crate::account::add_currency, crate::account::reactivate_currency, crate::account::make_primary, crate::account::deactivate_currency),
     modifiers(&BearerSecurity),
     tags(
+        (name = "Credit cards", description = "Card settings, recorded credit and nonblocking warnings"),
         (name = "Transfers", description = "Atomic caller-owned money movements"),
         (name = "Dashboard", description = "Currency-separated balances and UTC period summaries"),
         (name = "Transactions", description = "Caller-owned income, expenses and adjustments"),
*** Add File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/src/credit_card.rs
+use crate::Postgres;
+use async_trait::async_trait;
+use spendsense_app::{credit_card::*, transaction::NullablePatch};
+use sqlx::{Postgres as Pg, Transaction};
+use bigdecimal::BigDecimal;
+
+pub(crate) fn storage(e: sqlx::Error) -> CardError {
+    match e.as_database_error().and_then(|e| e.constraint()) {
+        Some("card_timezone" | "card_configuration" | "card_currency_precision") => CardError::InvalidInput,
+        Some("card_settings_immutable" | "card_calendar_immutable") => CardError::LifecycleConflict,
+        _ => CardError::Storage,
+    }
+}
+
+pub(crate) async fn read_settings(
+    tx: &mut Transaction<'_, Pg>, owner: i64, account: i64,
+) -> Result<CardSettings, CardError> {
+    if account <= 0 { return Err(CardError::InvalidInput); }
+    let row: Option<(Option<BigDecimal>, i16, i16, String, i64)> = sqlx::query_as(
+        "SELECT cc.credit_limit,cc.closing_day,cc.due_days_after_close,cc.billing_timezone,cc.version
+        FROM credit_card_settings cc JOIN account a ON a.id=cc.account_id
+        JOIN person p ON p.id=a.person_id
+        WHERE cc.account_id=$2 AND p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL")
+        .bind(owner).bind(account).fetch_optional(&mut **tx).await.map_err(storage)?;
+    let (credit_limit, day, due, billing_timezone, version) = row.ok_or(CardError::NotFound)?;
+    Ok(CardSettings { credit_limit,
+        closing_day: day.try_into().map_err(|_| CardError::Storage)?,
+        due_days_after_close: due.try_into().map_err(|_| CardError::Storage)?,
+        billing_timezone, version })
+}
+
+#[async_trait]
+impl CardStore for Postgres {
+    async fn settings(&self, owner: i64, account: i64) -> Result<CardSettings, CardError> {
+        let mut tx = self.pool.begin().await.map_err(storage)?;
+        read_settings(&mut tx,owner,account).await
+    }
+
+    async fn update_settings(&self, owner: i64, account: i64, change: SettingsChange)
+        -> Result<CardSettings, CardError>
+    {
+        if account<=0 || change.expected_version<=0 || matches!(change.credit_limit,NullablePatch::Keep) {
+            return Err(CardError::InvalidInput);
+        }
+        let mut tx = self.pool.begin().await.map_err(storage)?;
+        let state: Option<String> = sqlx::query_scalar("SELECT a.status FROM account a JOIN person p ON p.id=a.person_id
+            WHERE a.id=$2 AND p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL FOR UPDATE OF a")
+            .bind(owner).bind(account).fetch_optional(&mut *tx).await.map_err(storage)?;
+        let state=state.ok_or(CardError::NotFound)?;
+        let mut settings=read_settings(&mut tx,owner,account).await?;
+        if state=="closed" { return Err(CardError::LifecycleConflict); }
+        if settings.version!=change.expected_version { return Err(CardError::VersionConflict); }
+        let places: i16=sqlx::query_scalar("SELECT c.decimal_places FROM account_currency ac JOIN currency c ON c.id=ac.currency_id WHERE ac.account_id=$1 AND ac.deleted_at IS NULL")
+            .bind(account).fetch_one(&mut *tx).await.map_err(storage)?;
+        if let NullablePatch::Set(limit)=change.credit_limit { settings.credit_limit=limit; }
+        settings.validate(places)?;
+        sqlx::query("UPDATE credit_card_settings SET credit_limit=$2 WHERE account_id=$1")
+            .bind(account).bind(&settings.credit_limit).execute(&mut *tx).await.map_err(storage)?;
+        let result=read_settings(&mut tx,owner,account).await?;
+        tx.commit().await.map_err(storage)?;
+        Ok(result)
+    }
+
+    async fn credit_preview(&self, owner: i64, input: CreditPreviewInput)
+        -> Result<CreditPreview, CardError>
+    {
+        if input.account_id<=0 || input.currency_id<=0 || input.transaction_id.is_some_and(|id| id<=0) {
+            return Err(CardError::InvalidInput);
+        }
+        let mut tx=self.pool.begin().await.map_err(storage)?;
+        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
+            .execute(&mut *tx).await.map_err(storage)?;
+        let settings=read_settings(&mut tx,owner,input.account_id).await?;
+        let row: Option<(String,i16,bool,BigDecimal)>=sqlx::query_as("SELECT c.code,c.decimal_places,
+            (a.status='active' AND p.status='active' AND p.is_self AND ac.status='active'),
+            COALESCE((SELECT SUM(CASE WHEN ft.type IN ('income','transfer_in') OR
+                (ft.type='adjustment' AND ft.adjustment_direction='increase') THEN ft.amount ELSE -ft.amount END)
+                FROM financial_transaction ft WHERE ft.account_id=a.id AND ft.currency_id=c.id AND ft.deleted_at IS NULL),0)
+            FROM account a JOIN person p ON p.id=a.person_id JOIN account_currency ac ON ac.account_id=a.id
+            JOIN currency c ON c.id=ac.currency_id
+            WHERE a.id=$2 AND p.user_id=$1 AND ac.currency_id=$3 AND a.deleted_at IS NULL AND p.deleted_at IS NULL AND ac.deleted_at IS NULL")
+            .bind(owner).bind(input.account_id).bind(input.currency_id).fetch_optional(&mut *tx).await.map_err(storage)?;
+        let (currency_code,places,writable,balance)=row.ok_or(CardError::NotFound)?;
+        if !writable { return Err(CardError::LifecycleConflict); }
+        spendsense_app::transaction::validate_amount(&input.amount,places).map_err(|_| CardError::InvalidInput)?;
+        let old_amount=if let Some(id)=input.transaction_id {
+            sqlx::query_scalar::<_,BigDecimal>("SELECT amount FROM financial_transaction WHERE id=$1 AND account_id=$2 AND currency_id=$3 AND type='expense' AND NOT is_opening_balance AND deleted_at IS NULL")
+                .bind(id).bind(input.account_id).bind(input.currency_id).fetch_optional(&mut *tx).await.map_err(storage)?
+                .ok_or(CardError::NotFound)?
+        } else { BigDecimal::from(0) };
+        let projected=&balance+old_amount-&input.amount;
+        let credit_impact=credit_impact(settings.credit_limit.as_ref(),&balance,&projected);
+        tx.commit().await.map_err(storage)?;
+        Ok(CreditPreview { account_id:input.account_id,currency_id:input.currency_id,currency_code,credit_impact })
+    }
+}
*** Add File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/credit_card.rs
+use crate::{AppState, auth::AuthenticatedProfile, error::{ApiError,DataEnvelope,FieldError,RequestId},
+    transaction::{Input,path_id}, validation::{ValidateInput,ValidatedJson}};
+use axum::{Extension,Json,Router,extract::Path,http::StatusCode,routing::{get,post}};
+use serde::{Deserialize,Serialize};
+use spendsense_app::{account::parse_money,credit_card::*,transaction::NullablePatch};
+use std::sync::Arc;
+
+pub(crate) fn routes() -> Router<Arc<AppState>> {
+    Router::new()
+        .route("/v1/accounts/{accountId}/credit-card-settings",get(settings).patch(update_settings))
+        .route("/v1/accounts/{accountId}/credit-impact-preview",post(credit_preview))
+}
+
+#[derive(Clone,Deserialize,utoipa::ToSchema)]
+#[serde(deny_unknown_fields)]
+pub(crate) struct CardSettingsInput {
+    pub credit_limit: Option<String>,
+    pub closing_day: u8,
+    pub due_days_after_close: u16,
+    pub billing_timezone: String,
+}
+impl CardSettingsInput {
+    pub(crate) fn settings(&self)->Result<CardSettings,CardError> {
+        let result=CardSettings {
+            credit_limit:self.credit_limit.as_deref().map(parse_money).transpose().map_err(|_|CardError::InvalidInput)?,
+            closing_day:self.closing_day,due_days_after_close:self.due_days_after_close,
+            billing_timezone:self.billing_timezone.clone(),version:1,
+        };
+        result.validate(4)?;
+        Ok(result)
+    }
+}
+#[derive(Serialize,utoipa::ToSchema)]
+pub(crate) struct CardSettingsResponse {
+    pub credit_limit:Option<String>,
+    pub closing_day:u8,
+    pub due_days_after_close:u16,
+    pub billing_timezone:String,
+    pub version:i64,
+}
+impl From<CardSettings> for CardSettingsResponse {
+    fn from(v:CardSettings)->Self { Self {
+        credit_limit:v.credit_limit.map(|n|n.normalized().to_plain_string()),
+        closing_day:v.closing_day,due_days_after_close:v.due_days_after_close,
+        billing_timezone:v.billing_timezone,version:v.version,
+    } }
+}
+#[derive(Clone,Deserialize,utoipa::ToSchema)]
+#[serde(deny_unknown_fields)]
+pub(crate) struct SettingsPatch {
+    expected_version:i64,
+    #[serde(default)]
+    #[schema(value_type=Option<String>,required=false)]
+    credit_limit:Input<Option<String>>,
+}
+impl SettingsPatch {
+    fn change(self)->Result<SettingsChange,CardError> {
+        if self.expected_version<=0 { return Err(CardError::InvalidInput); }
+        let credit_limit=match self.credit_limit.nullable() {
+            NullablePatch::Keep=>return Err(CardError::InvalidInput),
+            NullablePatch::Set(v)=>NullablePatch::Set(v.as_deref().map(parse_money).transpose().map_err(|_|CardError::InvalidInput)?),
+        };
+        Ok(SettingsChange { expected_version:self.expected_version,credit_limit })
+    }
+}
+impl ValidateInput for SettingsPatch {
+    fn validate(&self)->Vec<FieldError> {
+        if self.clone().change().is_ok() { vec![] } else { invalid_fields() }
+    }
+}
+#[derive(Clone,Deserialize,utoipa::ToSchema)]
+#[serde(deny_unknown_fields)]
+pub(crate) struct PreviewInput {
+    currency_id:i64,
+    amount:String,
+    transaction_id:Option<i64>,
+}
+impl PreviewInput {
+    fn input(&self,account_id:i64)->Result<CreditPreviewInput,CardError> {
+        let amount=parse_money(&self.amount).map_err(|_|CardError::InvalidInput)?;
+        spendsense_app::transaction::validate_amount(&amount,4).map_err(|_|CardError::InvalidInput)?;
+        if self.currency_id<=0 || self.transaction_id.is_some_and(|id|id<=0) { return Err(CardError::InvalidInput); }
+        Ok(CreditPreviewInput { account_id,currency_id:self.currency_id,amount,transaction_id:self.transaction_id })
+    }
+}
+impl ValidateInput for PreviewInput {
+    fn validate(&self)->Vec<FieldError> {
+        if self.input(1).is_ok() { vec![] } else { invalid_fields() }
+    }
+}
+fn invalid_fields()->Vec<FieldError> {
+    vec![FieldError { field:"input".into(),message:"Invalid card fields, amount or expected version".into() }]
+}
+#[derive(Serialize,utoipa::ToSchema)]
+pub(crate) struct CreditImpactResponse {
+    pub credit_limit:Option<String>,
+    pub current_balance:String,
+    pub projected_balance:String,
+    pub available_credit:Option<String>,
+    pub projected_available_credit:Option<String>,
+    pub projected_over_limit_amount:Option<String>,
+}
+impl From<CreditImpact> for CreditImpactResponse {
+    fn from(v:CreditImpact)->Self { Self {
+        credit_limit:v.credit_limit.map(|n|n.normalized().to_plain_string()),
+        current_balance:v.current_balance.normalized().to_plain_string(),
+        projected_balance:v.projected_balance.normalized().to_plain_string(),
+        available_credit:v.available_credit.map(|n|n.normalized().to_plain_string()),
+        projected_available_credit:v.projected_available_credit.map(|n|n.normalized().to_plain_string()),
+        projected_over_limit_amount:v.projected_over_limit_amount.map(|n|n.normalized().to_plain_string()),
+    } }
+}
+#[derive(Serialize,utoipa::ToSchema)]
+pub(crate) struct WarningResponse { pub code:&'static str, pub blocking:bool }
+pub(crate) fn warnings(impact:&CreditImpact)->Vec<WarningResponse> {
+    if impact.warns() { vec![WarningResponse { code:"credit_limit_exceeded",blocking:false }] } else { vec![] }
+}
+#[derive(Serialize,utoipa::ToSchema)]
+pub(crate) struct PreviewResponse {
+    account_id:i64,currency_id:i64,currency_code:String,
+    credit_impact:CreditImpactResponse,warnings:Vec<WarningResponse>,
+}
+impl From<CreditPreview> for PreviewResponse {
+    fn from(v:CreditPreview)->Self { Self {
+        warnings:warnings(&v.credit_impact),account_id:v.account_id,currency_id:v.currency_id,
+        currency_code:v.currency_code,credit_impact:v.credit_impact.into(),
+    } }
+}
+pub(crate) fn map_error(e:CardError,id:RequestId)->ApiError {
+    let (status,code,message)=match e {
+        CardError::Storage=>return ApiError::internal(id),
+        CardError::InvalidInput=>return ApiError::validation(id,invalid_fields()),
+        CardError::NotFound=>(StatusCode::NOT_FOUND,"not_found","Resource not found"),
+        CardError::VersionConflict=>(StatusCode::CONFLICT,"settings_version_conflict","Settings changed; refresh and review"),
+        CardError::ClosedPeriod=>(StatusCode::CONFLICT,"closed_period","The billing period is closed or untracked"),
+        CardError::ImmutablePurchase=>(StatusCode::CONFLICT,"installment_purchase_immutable","The purchase cannot be changed"),
+        CardError::AllocationConflict=>(StatusCode::CONFLICT,"payment_allocation_conflict","Payment allocation is no longer available"),
+        CardError::LifecycleConflict=>(StatusCode::CONFLICT,"card_lifecycle_conflict","The card is not writable"),
+    };
+    ApiError::new(status,code,message,id)
+}
+#[utoipa::path(get,path="/v1/accounts/{accountId}/credit-card-settings",tag="Credit cards",security(("bearer_auth"=[])),
+    params(("accountId"=i64,Path,description="Owned credit card account ID")),
+    description="Read preserved card settings. Missing, foreign and non-card accounts return the same 404.",
+    responses((status=200,description="Card settings",body=DataEnvelope<CardSettingsResponse>),
+    (status=400,description="validation_error",body=crate::error::ErrorEnvelope),(status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
+    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=404,description="not_found",body=crate::error::ErrorEnvelope),
+    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
+pub(crate) async fn settings(Extension(cards):Extension<Arc<dyn CardStore>>,Extension(id):Extension<RequestId>,
+    Extension(profile):Extension<AuthenticatedProfile>,Path(raw):Path<String>)
+    ->Result<Json<DataEnvelope<CardSettingsResponse>>,ApiError>
+{
+    let account=path_id(&raw,id.clone())?;
+    let result=cards.settings(profile.user.id,account).await.map_err(|e|map_error(e,id))?;
+    Ok(Json(DataEnvelope { data:result.into() }))
+}
+#[utoipa::path(patch,path="/v1/accounts/{accountId}/credit-card-settings",tag="Credit cards",security(("bearer_auth"=[])),
+    params(("accountId"=i64,Path,description="Owned credit card account ID")),request_body=SettingsPatch,
+    description="Change or clear credit_limit using expected_version. Null clears; omission is invalid. Limit reductions below debt are allowed. Calendar changes are unsupported. No-op preserves version.",
+    responses((status=200,description="Updated settings",body=DataEnvelope<CardSettingsResponse>),
+    (status=400,description="invalid_json or validation_error",body=crate::error::ErrorEnvelope),(status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
+    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=404,description="not_found",body=crate::error::ErrorEnvelope),
+    (status=409,description="settings_version_conflict or card_lifecycle_conflict",body=crate::error::ErrorEnvelope),
+    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
+pub(crate) async fn update_settings(Extension(cards):Extension<Arc<dyn CardStore>>,Extension(id):Extension<RequestId>,
+    Extension(profile):Extension<AuthenticatedProfile>,Path(raw):Path<String>,ValidatedJson(input):ValidatedJson<SettingsPatch>)
+    ->Result<Json<DataEnvelope<CardSettingsResponse>>,ApiError>
+{
+    let account=path_id(&raw,id.clone())?;
+    let change=input.change().map_err(|e|map_error(e,id.clone()))?;
+    let result=cards.update_settings(profile.user.id,account,change).await.map_err(|e|map_error(e,id))?;
+    Ok(Json(DataEnvelope { data:result.into() }))
+}
+#[utoipa::path(post,path="/v1/accounts/{accountId}/credit-impact-preview",tag="Credit cards",security(("bearer_auth"=[])),
+    params(("accountId"=i64,Path,description="Owned credit card account ID")),request_body=PreviewInput,
+    description="Read-only preview of a full expense against recorded credit. Optional transaction_id replaces an existing eligible expense amount. No credit is reserved. Over-limit warnings are successful, nonblocking responses.",
+    responses((status=200,description="Preview with nonblocking warnings",body=DataEnvelope<PreviewResponse>),
+    (status=400,description="invalid_json or validation_error",body=crate::error::ErrorEnvelope),(status=401,description="unauthorized",body=crate::error::ErrorEnvelope),
+    (status=403,description="profile_required",body=crate::error::ErrorEnvelope),(status=404,description="not_found",body=crate::error::ErrorEnvelope),
+    (status=409,description="card_lifecycle_conflict",body=crate::error::ErrorEnvelope),
+    (status=500,description="internal_error",body=crate::error::ErrorEnvelope)))]
+pub(crate) async fn credit_preview(Extension(cards):Extension<Arc<dyn CardStore>>,Extension(id):Extension<RequestId>,
+    Extension(profile):Extension<AuthenticatedProfile>,Path(raw):Path<String>,ValidatedJson(input):ValidatedJson<PreviewInput>)
+    ->Result<Json<DataEnvelope<PreviewResponse>>,ApiError>
+{
+    let account=path_id(&raw,id.clone())?;
+    let input=input.input(account).map_err(|e|map_error(e,id.clone()))?;
+    let result=cards.credit_preview(profile.user.id,input).await.map_err(|e|map_error(e,id))?;
+    Ok(Json(DataEnvelope { data:result.into() }))
+}
*** End Patch
```


Latest verification on 2026-11-15 after configured creation and legacy-fixture corrections: `cargo test --workspace --locked` passed 82 tests using SQLx-isolated PostgreSQL databases; `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all -- --check` and `git diff --check` passed. Stage 2 remains incomplete until settings/preview ports, HTTP DTOs/routes and OpenAPI are connected; stages 3–7 remain outstanding. Resume with stage 2.4 and the planned settings adapter, preserving the in-progress schema/receipt codecs and all preexisting documentation edits.

### Stage 2 migration-fixture compatibility correction — specified before coding

The first configured-create test run found that the legacy-upgrade fixture invoked the new account projection before the settings table existed. Fix the inventoried old-schema fixtures, not production behavior: construct old account/position/opening rows using historical SQL, then run the new migration and use the current adapter after upgrade. This preserves the upgrade acceptance criterion and also updates the existing transaction-upgrade test that uses the same fixture pattern.

```diff
*** Begin Patch
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/tests/credit_cards.rs
@@
     previous.run(&pool).await.unwrap();
     let db = Arc::new(Postgres::from_pool(pool.clone()));
     let user = owner(&db).await;
-    let account = Accounts::new(db.clone())
-        .create(
-            user,
-            "Legacy",
-            None,
-            1,
-            &[CurrencySetup {
-                currency_id: 2,
-                is_primary: true,
-                opening_balance: BigDecimal::from(123),
-                opening_balance_at: None,
-            }],
-        )
-        .await
-        .unwrap();
+    // Build the old-schema fixture using only columns that existed then.
+    let mut tx = pool.begin().await.unwrap();
+    let account: i64 = sqlx::query_scalar("INSERT INTO account(name,account_type_id,person_id) SELECT 'Legacy',1,id FROM person WHERE user_id=$1 AND is_self RETURNING account.id")
+        .bind(user).fetch_one(&mut *tx).await.unwrap();
+    sqlx::query("INSERT INTO account_currency(account_id,currency_id,is_primary) VALUES($1,2,true)")
+        .bind(account).execute(&mut *tx).await.unwrap();
+    sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,adjustment_direction,amount,transaction_date,description,is_opening_balance) VALUES($1,2,'adjustment','increase',123,now(),'Opening balance',true)")
+        .bind(account).execute(&mut *tx).await.unwrap();
+    tx.commit().await.unwrap();
     let before: String = sqlx::query_scalar(
         "SELECT row_to_json(ft)::text FROM financial_transaction ft WHERE account_id=$1",
     )
-    .bind(account.id)
+    .bind(account)
     .fetch_one(&pool)
     .await
     .unwrap();
     sqlx::query("INSERT INTO transaction_create_receipt(user_id,key,request,transaction_id,snapshot) SELECT $1,'legacy','{}',id,to_jsonb(ft) FROM financial_transaction ft WHERE account_id=$2")
-        .bind(user).bind(account.id).execute(&pool).await.unwrap();
+        .bind(user).bind(account).execute(&pool).await.unwrap();
     let receipt: String = sqlx::query_scalar(
         "SELECT snapshot::text FROM transaction_create_receipt WHERE user_id=$1 AND key='legacy'",
     )
@@
     let after: String = sqlx::query_scalar(
         "SELECT row_to_json(ft)::text FROM financial_transaction ft WHERE account_id=$1",
     )
-    .bind(account.id)
+    .bind(account)
     .fetch_one(&pool)
     .await
     .unwrap();
@@
     assert_eq!(before, after);
     assert_eq!(receipt, after_receipt);
     assert_eq!(
-        db.get(user, account.id).await.unwrap().unwrap().currencies[0].balance,
+        db.get(user, account).await.unwrap().unwrap().currencies[0].balance,
         BigDecimal::from(123)
     );
 }
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/tests/transactions.rs
@@
     previous.run(&pool).await.unwrap();
     let db = Arc::new(Postgres::from_pool(pool.clone()));
     let u = owner(&db, "legacy").await;
-    let a = account(&db, u, "Legacy").await;
+    // Do not run the current account adapter against a pre-feature schema.
+    let mut tx = pool.begin().await.unwrap();
+    let a: i64 = sqlx::query_scalar("INSERT INTO account(name,account_type_id,person_id) SELECT 'Legacy',1,id FROM person WHERE user_id=$1 AND is_self RETURNING account.id")
+        .bind(u).fetch_one(&mut *tx).await.unwrap();
+    sqlx::query("INSERT INTO account_currency(account_id,currency_id,is_primary) VALUES($1,1,true),($1,2,false)")
+        .bind(a).execute(&mut *tx).await.unwrap();
+    sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,adjustment_direction,amount,transaction_date,description,is_opening_balance) VALUES($1,1,'adjustment','increase',100,now(),'Opening balance',true)")
+        .bind(a).execute(&mut *tx).await.unwrap();
+    tx.commit().await.unwrap();
     let before:(i64,BigDecimal,DateTime<Utc>,bool)=sqlx::query_as("SELECT id,amount,transaction_date,is_opening_balance FROM financial_transaction WHERE account_id=$1").bind(a).fetch_one(&pool).await.unwrap();
     all.run(&pool).await.unwrap();
     all.run(&pool).await.unwrap();
*** End Patch
```


### Stage 2.5 configured-create retry tests — specified before coding

Append these tests to the existing inventoried `credit_cards.rs`. They verify original response replay after settings/metadata changes, failed-create rollback, owner isolation and concurrent identical requests. Two requests with the same key must commit one card, one settings row and one completed receipt.

```rust

fn configured_options(key: &str) -> spendsense_app::account::AccountCreateOptions {
    spendsense_app::account::AccountCreateOptions {
        key: Some(key.into()),
        card_settings: Some(spendsense_app::credit_card::CardSettings {
            credit_limit: Some(BigDecimal::from(20000)), closing_day: 20,
            due_days_after_close: 20, billing_timezone: "America/Mexico_City".into(), version: 1,
        }),
    }
}

#[sqlx::test(migrations = false)]
async fn configured_create_replays_original_settings_and_rolls_back_failed_intents(pool: PgPool) {
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    let user = owner(&db).await;
    let kind: i64 = sqlx::query_scalar("SELECT id FROM account_type WHERE category='credit' LIMIT 1")
        .fetch_one(&pool).await.unwrap();
    let svc = Accounts::new(db.clone());
    let positions = [CurrencySetup::zero(2, true)];
    let created = svc.create_configured(user,"  Travel  ",None,kind,&positions,configured_options("original")).await.unwrap();
    assert_eq!(created.name,"Travel");
    assert_eq!(created.credit_card_settings.as_ref().unwrap().version,1);
    svc.update(user,created.id,Some("Updated name"),spendsense_app::account::AliasPatch::Keep,None).await.unwrap();
    sqlx::query("UPDATE credit_card_settings SET credit_limit=100 WHERE account_id=$1")
        .bind(created.id).execute(&pool).await.unwrap();
    let replay = svc.create_configured(user,"Travel",None,kind,&positions,configured_options("original")).await.unwrap();
    assert_eq!(replay,created);
    let live = db.get(user,created.id).await.unwrap().unwrap();
    assert_eq!(live.name,"Updated name");
    assert_eq!(live.credit_card_settings.unwrap().credit_limit,Some(BigDecimal::from(100)));
    assert_eq!(svc.create_configured(user,"Different",None,kind,&positions,configured_options("original")).await,
        Err(spendsense_app::account::AccountError::IdempotencyConflict));
    let mut invalid = configured_options("invalid-zone");
    invalid.card_settings.as_mut().unwrap().billing_timezone="Not/A_Zone".into();
    assert_eq!(svc.create_configured(user,"Invalid",None,kind,&positions,invalid).await,
        Err(spendsense_app::account::AccountError::CardConfiguration));
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM account_create_receipt WHERE user_id=$1")
        .bind(user).fetch_one(&pool).await.unwrap();
    assert_eq!(count,1);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM account")
        .fetch_one(&pool).await.unwrap();
    assert_eq!(count,1);
    assert_eq!(svc.create(user,"Missing settings",None,kind,&positions).await,
        Err(spendsense_app::account::AccountError::CardConfiguration));
    let foreign = db.provision(&Identity { issuer:"https://cards.test/".into(),subject:"other".into() },
        "other@cards.test").await.unwrap();
    assert_eq!(db.get(foreign.id,created.id).await.unwrap(),None);
}

#[sqlx::test(migrations = false)]
async fn concurrent_configured_create_commits_one_card_and_snapshot(pool: PgPool) {
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    db.migrate().await.unwrap();
    let user = owner(&db).await;
    let kind: i64 = sqlx::query_scalar("SELECT id FROM account_type WHERE category='credit' LIMIT 1")
        .fetch_one(&pool).await.unwrap();
    let svc = Accounts::new(db.clone());
    let positions = [CurrencySetup::zero(2,true)];
    let (first,second) = tokio::join!(
        svc.create_configured(user,"Concurrent",None,kind,&positions,configured_options("same-key")),
        svc.create_configured(user,"Concurrent",None,kind,&positions,configured_options("same-key")),
    );
    assert_eq!(first.unwrap(),second.unwrap());
    let counts: (i64,i64,i64) = sqlx::query_as("SELECT (SELECT count(*) FROM account),(SELECT count(*) FROM credit_card_settings),(SELECT count(*) FROM account_create_receipt)")
        .fetch_one(&pool).await.unwrap();
    assert_eq!(counts,(1,1,1));
}
```


### Final Stage 2.2–2.3 configured account creation patch — specified before coding

This focused patch adds the concrete configured-create command, a backward-compatible default for non-card mocks/callers, saved settings in account projections, normalized keyed intent, original snapshot codecs and atomic settings/position/receipt creation. Replays bypass live metadata. The HTTP file changes here only keep existing mocks and exhaustive error matching compatible; exposing card DTOs/routes follows in stage 2.4. Card closure gains a balance check here; statement/schedule/allocation checks follow when those tables exist.

```diff
*** Begin Patch
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-app/src/account.rs
@@
     pub account_type_name: String,
     pub category: String,
     pub status: AccountStatus,
+    pub credit_card_settings: Option<crate::credit_card::CardSettings>,
+}
+#[derive(Clone, Debug, Default)]
+pub struct AccountCreateOptions {
+    pub key: Option<String>,
+    pub card_settings: Option<crate::credit_card::CardSettings>,
 }
 #[derive(Clone, Debug, Default)]
 pub struct AccountFilter {
@@
     PrimaryCurrency,
     LastCurrency,
     NonzeroBalance,
+    CardConfiguration,
+    CardImmutable,
+    IdempotencyConflict,
 }
 #[async_trait]
 pub trait AccountStore: Send + Sync {
@@
         account_type_id: i64,
         currencies: &[CurrencySetup],
     ) -> Result<Account, AccountError>;
+    async fn create_configured(
+        &self,
+        user_id: i64,
+        name: &str,
+        alias: Option<&str>,
+        account_type_id: i64,
+        currencies: &[CurrencySetup],
+        options: AccountCreateOptions,
+    ) -> Result<Account, AccountError> {
+        if options.card_settings.is_some() || options.key.is_some() {
+            return Err(AccountError::Storage);
+        }
+        self.create(user_id, name, alias, account_type_id, currencies).await
+    }
     async fn change(
         &self,
         user_id: i64,
@@
             || f.account_type_id.is_some_and(|id| id <= 0)
             || f.category
                 .as_deref()
-                .is_some_and(|c| !matches!(c, "transactional" | "savings"))
+                .is_some_and(|c| !matches!(c, "transactional" | "savings" | "credit"))
         {
             return Err(AccountError::InvalidInput);
         }
@@
         type_id: i64,
         currencies: &[CurrencySetup],
     ) -> Result<Account, AccountError> {
+        self.create_configured(user, name, alias, type_id, currencies,
+            AccountCreateOptions::default()).await
+    }
+    pub async fn create_configured(
+        &self,
+        user: i64,
+        name: &str,
+        alias: Option<&str>,
+        type_id: i64,
+        currencies: &[CurrencySetup],
+        options: AccountCreateOptions,
+    ) -> Result<Account, AccountError> {
         if type_id <= 0 {
             return Err(AccountError::InvalidInput);
         }
         validate_currencies(currencies)?;
         let name = normalize_text(name, 150)?;
         let alias = normalize_alias(alias)?;
-        self.store
-            .create(user, &name, alias.as_deref(), type_id, currencies)
-            .await
+        if let Some(key) = options.key.as_deref() {
+            crate::transaction::validate_key(key).map_err(|_| AccountError::InvalidInput)?;
+        }
+        if let Some(settings) = &options.card_settings {
+            settings.validate(4).map_err(|_| AccountError::CardConfiguration)?;
+            if options.key.is_none() || settings.version != 1 || currencies.len() != 1
+                || !currencies[0].opening_balance.is_zero() {
+                return Err(AccountError::CardConfiguration);
+            }
+        }
+        self.store.create_configured(user, &name, alias.as_deref(), type_id,
+            currencies, options).await
     }
     pub async fn currency(
         &self,
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-postgres/src/account.rs
@@
 use chrono::Utc;
 use spendsense_app::account::{
     Account, AccountChange, AccountCurrency, AccountError, AccountFilter, AccountStatus,
-    AccountStore, AliasPatch, CurrencyChange, CurrencySetup, validate_money,
+    AccountStore, AccountCreateOptions, AliasPatch, CurrencyChange, CurrencySetup, validate_money,
 };
 use sqlx::{Postgres as Pg, Transaction};
 
@@
     Vec<String>,
     Vec<bool>,
     Vec<BigDecimal>,
+    Option<BigDecimal>,
+    Option<i16>,
+    Option<i16>,
+    Option<String>,
+    Option<i64>,
 );
 const SELECT: &str =
     "SELECT a.id,a.person_id,a.name,a.alias,a.account_type_id,t.name,t.category,a.status,
     COALESCE(pos.ids,'{}'),COALESCE(pos.codes,'{}'),COALESCE(pos.names,'{}'),
-    COALESCE(pos.places,'{}'),COALESCE(pos.statuses,'{}'),COALESCE(pos.primaries,'{}'),COALESCE(pos.balances,'{}')
+    COALESCE(pos.places,'{}'),COALESCE(pos.statuses,'{}'),COALESCE(pos.primaries,'{}'),COALESCE(pos.balances,'{}'),
+    cc.credit_limit,cc.closing_day,cc.due_days_after_close,cc.billing_timezone,cc.version
  FROM account a JOIN person p ON p.id=a.person_id JOIN account_type t ON t.id=a.account_type_id
+ LEFT JOIN credit_card_settings cc ON cc.account_id=a.id
  LEFT JOIN LATERAL (
     SELECT array_agg(x.currency_id ORDER BY x.currency_id) ids,
         array_agg(x.code::text ORDER BY x.currency_id) codes,
@@
         WHERE ac.account_id=a.id AND ac.deleted_at IS NULL) x
  ) pos ON true
  WHERE p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL";
-fn storage(_: sqlx::Error) -> AccountError {
-    AccountError::Storage
+fn storage(e: sqlx::Error) -> AccountError {
+    match e.as_database_error().and_then(|e| e.constraint()) {
+        Some("card_configuration" | "card_currency_precision" | "card_timezone") => AccountError::CardConfiguration,
+        Some("card_single_currency" | "card_calendar_immutable" | "card_account_type_immutable") => AccountError::CardImmutable,
+        Some("card_settings_immutable") => AccountError::Closed,
+        _ => AccountError::Storage,
+    }
 }
 fn decode(r: Row) -> Result<Account, AccountError> {
     let currencies =
@@
             })
             .collect();
     Ok(Account {
+        credit_card_settings: match (r.16,r.17,r.18,r.19) {
+            (Some(day),Some(due),Some(zone),Some(version)) => Some(spendsense_app::credit_card::CardSettings {
+                credit_limit: r.15,
+                closing_day: day.try_into().map_err(|_| AccountError::Storage)?,
+                due_days_after_close: due.try_into().map_err(|_| AccountError::Storage)?,
+                billing_timezone: zone, version,
+            }),
+            (None,None,None,None) => None,
+            _ => return Err(AccountError::Storage),
+        },
         currencies,
         id: r.0,
         person_id: r.1,
@@
         status: AccountStatus::parse(&r.7).map_err(|_| AccountError::Storage)?,
     })
 }
-async fn check_type(tx: &mut Transaction<'_, Pg>, id: i64) -> Result<(), AccountError> {
-    sqlx::query_scalar::<_, i64>(
-        "SELECT id FROM account_type WHERE id=$1 AND deleted_at IS NULL
-        AND category IN ('transactional','savings') FOR SHARE",
-    )
-    .bind(id)
-    .fetch_optional(&mut **tx)
-    .await
-    .map_err(storage)?
-    .ok_or(AccountError::InvalidType)?;
-    Ok(())
+async fn check_type(tx: &mut Transaction<'_, Pg>, id: i64) -> Result<String, AccountError> {
+    sqlx::query_scalar::<_, String>(
+        "SELECT category FROM account_type WHERE id=$1 AND deleted_at IS NULL
+        AND category IN ('transactional','savings','credit') FOR SHARE",
+    ).bind(id).fetch_optional(&mut **tx).await.map_err(storage)?
+        .ok_or(AccountError::InvalidType)
 }
 async fn read_tx(
     tx: &mut Transaction<'_, Pg>,
@@
         type_id: i64,
         currencies: &[CurrencySetup],
     ) -> Result<Account, AccountError> {
+        self.create_configured(user,name,alias,type_id,currencies,AccountCreateOptions::default()).await
+    }
+    async fn create_configured(
+        &self, user: i64, name: &str, alias: Option<&str>, type_id: i64,
+        currencies: &[CurrencySetup], options: AccountCreateOptions,
+    ) -> Result<Account, AccountError> {
         let mut tx = self.pool.begin().await.map_err(storage)?;
+        if let Some(key) = options.key.as_deref() {
+            spendsense_app::transaction::validate_key(key).map_err(|_| AccountError::InvalidInput)?;
+            let mut positions: Vec<_> = currencies.iter().map(|c| (
+                c.currency_id,c.is_primary,c.opening_balance.normalized().to_plain_string(),
+                c.opening_balance_at.map(|v| v.to_rfc3339())
+            )).collect();
+            positions.sort_by_key(|c| c.0);
+            let request = serde_json::json!({"name":name,"alias":alias,"account_type_id":type_id,
+                "currencies":positions,"card_settings":options.card_settings.as_ref().map(settings_snapshot)});
+            let inserted = sqlx::query("INSERT INTO account_create_receipt(user_id,key,request) VALUES($1,$2,$3) ON CONFLICT DO NOTHING")
+                .bind(user).bind(key).bind(&request).execute(&mut *tx).await.map_err(storage)?.rows_affected();
+            if inserted == 0 {
+                let (saved_request,snapshot): (serde_json::Value,serde_json::Value) = sqlx::query_as(
+                    "SELECT request,snapshot FROM account_create_receipt WHERE user_id=$1 AND key=$2")
+                    .bind(user).bind(key).fetch_one(&mut *tx).await.map_err(storage)?;
+                if saved_request != request { return Err(AccountError::IdempotencyConflict); }
+                let result = decode_account_snapshot(snapshot)?;
+                tx.commit().await.map_err(storage)?;
+                return Ok(result);
+            }
+        }
         let person: i64 = sqlx::query_scalar(
             "SELECT id FROM person WHERE user_id=$1 AND is_self
             AND status='active' AND deleted_at IS NULL FOR SHARE",
@@
         .await
         .map_err(storage)?
         .ok_or(AccountError::SelfPersonRequired)?;
-        check_type(&mut tx, type_id).await?;
+        let category = check_type(&mut tx, type_id).await?;
+        if (category == "credit") != options.card_settings.is_some() {
+            return Err(AccountError::CardConfiguration);
+        }
+        if let Some(settings) = &options.card_settings {
+            if options.key.is_none() || settings.version != 1 || currencies.len() != 1
+                || !currencies[0].opening_balance.is_zero() {
+                return Err(AccountError::CardConfiguration);
+            }
+            let places: i16 = sqlx::query_scalar("SELECT decimal_places FROM currency WHERE id=$1 AND deleted_at IS NULL FOR SHARE")
+                .bind(currencies[0].currency_id).fetch_optional(&mut *tx).await.map_err(storage)?
+                .ok_or(AccountError::InvalidCurrency)?;
+            settings.validate(places).map_err(|_| AccountError::CardConfiguration)?;
+        }
         let id: i64 = sqlx::query_scalar(
             "INSERT INTO account(name,alias,account_type_id,person_id)
             VALUES($1,$2,$3,$4) RETURNING id",
@@
         for currency in currencies {
             insert_currency(&mut tx, id, currency, now).await?;
         }
+        if let Some(settings) = &options.card_settings {
+            sqlx::query("INSERT INTO credit_card_settings(account_id,credit_limit,closing_day,due_days_after_close,billing_timezone) VALUES($1,$2,$3,$4,$5)")
+                .bind(id).bind(&settings.credit_limit).bind(i16::from(settings.closing_day))
+                .bind(i16::try_from(settings.due_days_after_close).map_err(|_| AccountError::CardConfiguration)?)
+                .bind(&settings.billing_timezone).execute(&mut *tx).await.map_err(storage)?;
+        }
         let account = read_tx(&mut tx, user, id).await?;
+        if let Some(key) = options.key.as_deref() {
+            sqlx::query("UPDATE account_create_receipt SET account_id=$3,snapshot=$4 WHERE user_id=$1 AND key=$2")
+                .bind(user).bind(key).bind(id).bind(account_snapshot(&account)?)
+                .execute(&mut *tx).await.map_err(storage)?;
+        }
         tx.commit().await.map_err(storage)?;
         Ok(account)
     }
@@
             }
         }
         if let AccountChange::Currency(change) = change {
+            if current.category == "credit" && matches!(change, CurrencyChange::Add(_)) {
+                return Err(AccountError::CardImmutable);
+            }
             change_currency(&mut tx, &current, change).await?;
             let result = read_tx(&mut tx, user, id).await?;
             tx.commit().await.map_err(storage)?;
@@
             ),
         };
         if type_id != current.account_type_id {
-            check_type(&mut tx, type_id).await?;
+            let next_category = check_type(&mut tx, type_id).await?;
+            if current.category == "credit" || next_category == "credit" {
+                return Err(AccountError::CardImmutable);
+            }
+        }
+        if current.category == "credit" && status == AccountStatus::Closed
+            && current.currencies.iter().any(|c| !c.balance.is_zero()) {
+            return Err(AccountError::NonzeroBalance);
         }
         sqlx::query(
             "UPDATE account SET name=$2,alias=$3,account_type_id=$4,status=$5,
@@
         .map_err(storage)?;
     Ok(())
 }
+
+// Snapshot tuples use decimal strings, keeping original create results independent of live state.
+type SettingsSnapshot = (Option<String>,u8,u16,String,i64);
+type CurrencySnapshot = (i64,String,String,i16,String,bool,String);
+type AccountSnapshot = (i64,i64,String,Option<String>,i64,String,String,String,Vec<CurrencySnapshot>,Option<SettingsSnapshot>);
+fn settings_snapshot(s: &spendsense_app::credit_card::CardSettings) -> SettingsSnapshot {
+    (s.credit_limit.as_ref().map(|v| v.normalized().to_plain_string()),s.closing_day,
+        s.due_days_after_close,s.billing_timezone.clone(),s.version)
+}
+fn account_snapshot(a: &Account) -> Result<serde_json::Value,AccountError> {
+    let positions: Vec<CurrencySnapshot> = a.currencies.iter().map(|c| (
+        c.currency_id,c.code.clone(),c.name.clone(),c.decimal_places,c.status.clone(),
+        c.is_primary,c.balance.normalized().to_plain_string(),
+    )).collect();
+    serde_json::to_value((a.id,a.person_id,&a.name,&a.alias,a.account_type_id,
+        &a.account_type_name,&a.category,a.status.as_str(),positions,
+        a.credit_card_settings.as_ref().map(settings_snapshot))).map_err(|_| AccountError::Storage)
+}
+fn decode_account_snapshot(value: serde_json::Value) -> Result<Account,AccountError> {
+    let (id,person_id,name,alias,account_type_id,account_type_name,category,status,positions,settings): AccountSnapshot =
+        serde_json::from_value(value).map_err(|_| AccountError::Storage)?;
+    let currencies = positions.into_iter().map(|(currency_id,code,name,decimal_places,status,is_primary,balance)| {
+        Ok(AccountCurrency { currency_id,code,name,decimal_places,status,is_primary,
+            balance: spendsense_app::account::parse_money(&balance).map_err(|_| AccountError::Storage)? })
+    }).collect::<Result<Vec<_>,AccountError>>()?;
+    let credit_card_settings = settings.map(|(limit,closing_day,due_days_after_close,billing_timezone,version)| {
+        Ok(spendsense_app::credit_card::CardSettings { credit_limit: limit
+            .map(|v| spendsense_app::account::parse_money(&v).map_err(|_| AccountError::Storage)).transpose()?,
+            closing_day,due_days_after_close,billing_timezone,version })
+    }).transpose()?;
+    Ok(Account { id,person_id,name,alias,account_type_id,account_type_name,category,
+        status: AccountStatus::parse(&status).map_err(|_| AccountError::Storage)?,
+        currencies,credit_card_settings })
+}
*** Update File: /Users/essau/Documents/Dev/SpendSenseApi/crates/spendsense-http/src/account.rs
@@
 fn map_error(e: AccountError, id: RequestId) -> ApiError {
     let (status, code, message) = match e {
         AccountError::Storage => return ApiError::internal(id),
-        AccountError::InvalidInput => return invalid("input", id),
+        AccountError::InvalidInput | AccountError::CardConfiguration => return invalid("input", id),
+        AccountError::IdempotencyConflict => (StatusCode::CONFLICT, "idempotency_conflict", "Key was already used with different account content"),
+        AccountError::CardImmutable => (StatusCode::CONFLICT, "card_configuration_immutable", "Card type and currency cannot be changed"),
         AccountError::NotFound => (StatusCode::NOT_FOUND, "not_found", "Resource not found"),
         AccountError::SelfPersonRequired => (
             StatusCode::CONFLICT,
@@
             account_type_id: 9,
             account_type_name: "Savings".into(),
             category: "savings".into(),
+            credit_card_settings: None,
             status: AccountStatus::Active,
             currencies: vec![],
         }
*** End Patch
```


### Final Stage 2.5 foundation tests — specified before implementation

This first group of database tests in the already-inventoried `credit_cards.rs` verifies deferred configuration checks, currency identity, valid settings, informational limits, receipt completion and an upgrade preserving populated legacy data. Account API retry/concurrency tests will be added when its adapter is connected. Baseline non-card behavior must continue to pass unchanged.

```rust
use bigdecimal::BigDecimal;
use spendsense_app::{
    account::{AccountStore, Accounts, CurrencySetup},
    identity::{CompleteFields, Identity, IdentityStore},
};
use spendsense_postgres::Postgres;
use sqlx::{PgPool, Postgres as Pg, Transaction};
use std::sync::Arc;

async fn owner(db: &Postgres) -> i64 {
    let identity = Identity { issuer: "https://cards.test/".into(), subject: "owner".into() };
    let user = db.provision(&identity, "owner@cards.test").await.unwrap();
    db.complete(&identity, &CompleteFields {
        username: "cardowner".into(), first_name: "Card".into(), last_name: "Owner".into(),
    }).await.unwrap();
    user.id
}

async fn insert_card(tx: &mut Transaction<'_, Pg>, user: i64, timezone: Option<&str>) -> i64 {
    let id: i64 = sqlx::query_scalar("INSERT INTO account(name,account_type_id,person_id) SELECT 'Card',t.id,p.id FROM account_type t CROSS JOIN person p WHERE t.category='credit' AND p.user_id=$1 AND p.is_self RETURNING account.id")
        .bind(user).fetch_one(&mut **tx).await.unwrap();
    sqlx::query("INSERT INTO account_currency(account_id,currency_id,is_primary) VALUES($1,2,true)")
        .bind(id).execute(&mut **tx).await.unwrap();
    if let Some(timezone) = timezone {
        sqlx::query("INSERT INTO credit_card_settings(account_id,credit_limit,closing_day,due_days_after_close,billing_timezone) VALUES($1,20000,20,20,$2)")
            .bind(id).bind(timezone).execute(&mut **tx).await.unwrap();
    }
    id
}

fn constraint(error: &sqlx::Error) -> Option<&str> {
    error.as_database_error().and_then(|e| e.constraint())
}

#[sqlx::test(migrations = false)]
async fn card_configuration_is_atomic_and_rejects_missing_or_invalid_settings(pool: PgPool) {
    let db = Postgres::from_pool(pool.clone());
    db.migrate().await.unwrap();
    let user = owner(&db).await;
    for (timezone, expected) in [(None, "card_configuration"), (Some("Not/A_Zone"), "card_timezone")] {
        let mut tx = pool.begin().await.unwrap();
        insert_card(&mut tx, user, timezone).await;
        assert_eq!(constraint(&tx.commit().await.unwrap_err()), Some(expected));
    }
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM account").fetch_one(&pool).await.unwrap();
    assert_eq!(count, 0);
    let mut tx = pool.begin().await.unwrap();
    let card = insert_card(&mut tx, user, Some("America/Mexico_City")).await;
    tx.commit().await.unwrap();
    assert_eq!(db.get(user, card).await.unwrap().unwrap().category, "credit");
    let error = sqlx::query("UPDATE credit_card_settings SET credit_limit=1.001 WHERE account_id=$1")
        .bind(card).execute(&pool).await.unwrap_err();
    assert_eq!(constraint(&error), Some("card_currency_precision"));
    let stored: BigDecimal = sqlx::query_scalar("SELECT credit_limit FROM credit_card_settings WHERE account_id=$1")
        .bind(card).fetch_one(&pool).await.unwrap();
    assert_eq!(stored, BigDecimal::from(20000));
}

#[sqlx::test(migrations = false)]
async fn card_limits_are_informational_and_identity_is_preserved(pool: PgPool) {
    let db = Postgres::from_pool(pool.clone());
    db.migrate().await.unwrap();
    let user = owner(&db).await;
    let mut tx = pool.begin().await.unwrap();
    let card = insert_card(&mut tx, user, Some("America/Mexico_City")).await;
    tx.commit().await.unwrap();
    sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,category_id,amount,transaction_date,description) SELECT $1,2,'expense',id,20500,now(),'Over limit' FROM category WHERE type='expense' AND is_system ORDER BY id LIMIT 1")
        .bind(card).execute(&pool).await.unwrap();
    let version: i64 = sqlx::query_scalar("UPDATE credit_card_settings SET credit_limit=19000 WHERE account_id=$1 RETURNING version")
        .bind(card).fetch_one(&pool).await.unwrap();
    assert_eq!(version, 2);
    let account = db.get(user, card).await.unwrap().unwrap();
    assert_eq!(account.currencies[0].balance, BigDecimal::from(-20500));
    let same_version: i64 = sqlx::query_scalar("UPDATE credit_card_settings SET credit_limit=19000 WHERE account_id=$1 RETURNING version")
        .bind(card).fetch_one(&pool).await.unwrap();
    assert_eq!(same_version, version);
    let cleared: Option<BigDecimal> = sqlx::query_scalar("UPDATE credit_card_settings SET credit_limit=NULL WHERE account_id=$1 RETURNING credit_limit")
        .bind(card).fetch_one(&pool).await.unwrap();
    assert_eq!(cleared, None);
    for (sql, expected) in [
        ("UPDATE credit_card_settings SET closing_day=21 WHERE account_id=$1", "card_calendar_immutable"),
        ("DELETE FROM credit_card_settings WHERE account_id=$1", "card_settings_immutable"),
        ("INSERT INTO account_currency(account_id,currency_id) VALUES($1,3)", "card_single_currency"),
        ("UPDATE account SET account_type_id=(SELECT id FROM account_type WHERE category='savings' LIMIT 1) WHERE id=$1", "card_account_type_immutable"),
    ] {
        let error = sqlx::query(sql).bind(card).execute(&pool).await.unwrap_err();
        assert_eq!(constraint(&error), Some(expected));
    }
    for kind in ["income", "adjustment"] {
        let (category, direction) = if kind == "income" { (Some(1_i64), None) } else { (None, Some("increase")) };
        let error = sqlx::query("INSERT INTO financial_transaction(account_id,currency_id,type,category_id,adjustment_direction,amount,transaction_date,description) VALUES($1,2,$2,$3,$4,1,now(),'Unsupported')")
            .bind(card).bind(kind).bind(category).bind(direction).execute(&pool).await.unwrap_err();
        assert_eq!(constraint(&error), Some("card_movement_type"));
    }
    sqlx::query("UPDATE financial_transaction SET deleted_at=now() WHERE account_id=$1").bind(card).execute(&pool).await.unwrap();
    sqlx::query("UPDATE account SET status='closed' WHERE id=$1").bind(card).execute(&pool).await.unwrap();
    let error = sqlx::query("UPDATE credit_card_settings SET credit_limit=25000 WHERE account_id=$1")
        .bind(card).execute(&pool).await.unwrap_err();
    assert_eq!(constraint(&error), Some("card_settings_immutable"));
}

#[sqlx::test(migrations = false)]
async fn incomplete_account_receipts_cannot_commit(pool: PgPool) {
    let db = Postgres::from_pool(pool.clone());
    db.migrate().await.unwrap();
    let user = owner(&db).await;
    let error = sqlx::query("INSERT INTO account_create_receipt(user_id,key,request) VALUES($1,'unfinished','{}')")
        .bind(user).execute(&pool).await.unwrap_err();
    assert_eq!(constraint(&error), Some("account_receipt_incomplete"));
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM account_create_receipt").fetch_one(&pool).await.unwrap();
    assert_eq!(count, 0);
}

#[sqlx::test(migrations = false)]
async fn credit_foundation_preserves_populated_ledger_and_legacy_receipts(pool: PgPool) {
    let all = sqlx::migrate!("./migrations");
    let previous = sqlx::migrate::Migrator {
        migrations: std::borrow::Cow::Owned(all.iter().filter(|m| m.version<20261115000000).cloned().collect()),
        ..sqlx::migrate::Migrator::DEFAULT
    };
    previous.run(&pool).await.unwrap();
    let db = Arc::new(Postgres::from_pool(pool.clone()));
    let user = owner(&db).await;
    let account = Accounts::new(db.clone()).create(user,"Legacy",None,1,&[CurrencySetup {
        currency_id: 2, is_primary: true, opening_balance: BigDecimal::from(123), opening_balance_at: None,
    }]).await.unwrap();
    let before: String = sqlx::query_scalar("SELECT row_to_json(ft)::text FROM financial_transaction ft WHERE account_id=$1")
        .bind(account.id).fetch_one(&pool).await.unwrap();
    sqlx::query("INSERT INTO transaction_create_receipt(user_id,key,request,transaction_id,snapshot) SELECT $1,'legacy','{}',id,to_jsonb(ft) FROM financial_transaction ft WHERE account_id=$2")
        .bind(user).bind(account.id).execute(&pool).await.unwrap();
    let receipt: String = sqlx::query_scalar("SELECT snapshot::text FROM transaction_create_receipt WHERE user_id=$1 AND key='legacy'")
        .bind(user).fetch_one(&pool).await.unwrap();
    all.run(&pool).await.unwrap();
    all.run(&pool).await.unwrap();
    let after: String = sqlx::query_scalar("SELECT row_to_json(ft)::text FROM financial_transaction ft WHERE account_id=$1")
        .bind(account.id).fetch_one(&pool).await.unwrap();
    let after_receipt: String = sqlx::query_scalar("SELECT snapshot::text FROM transaction_create_receipt WHERE user_id=$1 AND key='legacy'")
        .bind(user).fetch_one(&pool).await.unwrap();
    assert_eq!(before, after);
    assert_eq!(receipt, after_receipt);
    assert_eq!(db.get(user, account.id).await.unwrap().unwrap().currencies[0].balance, BigDecimal::from(123));
}
```


### Final Stage 2.1 foundation migration — specified before implementation

This exact SQL supersedes the partial stage 2.1 sketch. It adds only the planned foundation tables and guards. Credit-limit excess is deliberately not a constraint. Configuration checks are deferred so account, settings and position can be created atomically. BEFORE guards preserve card identity and prohibit unsupported movements; existing non-card behavior passes through. Complete account/HTTP/receipt-codec work remains outstanding in stage 2.

```sql
-- Forward-only card foundation. Existing financial history is preserved.
INSERT INTO account_category(code) VALUES ('credit');
INSERT INTO account_type(name,category) VALUES ('Credit Card','credit');

CREATE TABLE credit_card_settings (
    account_id BIGINT PRIMARY KEY REFERENCES account(id),
    credit_limit NUMERIC(19,4),
    closing_day SMALLINT NOT NULL CHECK(closing_day BETWEEN 1 AND 31),
    due_days_after_close SMALLINT NOT NULL CHECK(due_days_after_close BETWEEN 1 AND 90),
    billing_timezone TEXT NOT NULL,
    version BIGINT NOT NULL DEFAULT 1 CHECK(version>0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK(credit_limit IS NULL OR (credit_limit>0 AND credit_limit<1000000000000000))
);

CREATE TABLE account_create_receipt (
    user_id BIGINT NOT NULL REFERENCES app_user(id),
    key VARCHAR(128) NOT NULL CHECK(key ~ '^[A-Za-z0-9_.:-]+$'),
    request JSONB NOT NULL,
    account_id BIGINT REFERENCES account(id),
    snapshot JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY(user_id,key),
    CHECK((account_id IS NULL)=(snapshot IS NULL))
);
CREATE FUNCTION guard_card_account_receipt() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS(SELECT 1 FROM account_create_receipt WHERE user_id=NEW.user_id AND key=NEW.key
        AND (account_id IS NULL OR snapshot IS NULL)) THEN
        RAISE EXCEPTION 'Incomplete account receipt' USING ERRCODE='23514',CONSTRAINT='account_receipt_incomplete';
    END IF;
    RETURN NULL;
END $$;
CREATE CONSTRAINT TRIGGER card_account_receipt_complete
    AFTER INSERT OR UPDATE ON account_create_receipt DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW EXECUTE FUNCTION guard_card_account_receipt();

-- Check the final configuration, allowing atomic account/position/settings creation.
CREATE FUNCTION guard_credit_card_configuration() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE aid BIGINT; kind TEXT; config credit_card_settings%ROWTYPE; places SMALLINT; positions BIGINT;
BEGIN
    IF TG_TABLE_NAME='account' THEN aid:=COALESCE(NEW.id,OLD.id);
    ELSE aid:=COALESCE(NEW.account_id,OLD.account_id); END IF;
    SELECT t.category INTO kind FROM account a JOIN account_type t ON t.id=a.account_type_id
        WHERE a.id=aid FOR UPDATE OF a;
    IF NOT FOUND THEN RETURN NULL; END IF;
    SELECT * INTO config FROM credit_card_settings WHERE account_id=aid;
    IF kind<>'credit' THEN
        IF FOUND THEN
            RAISE EXCEPTION 'Card settings require a credit account' USING ERRCODE='23514',CONSTRAINT='card_configuration';
        END IF;
        RETURN NULL;
    END IF;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'Credit accounts require settings' USING ERRCODE='23514',CONSTRAINT='card_configuration';
    END IF;
    SELECT count(*) INTO positions FROM account_currency WHERE account_id=aid;
    IF positions<>1 THEN
        RAISE EXCEPTION 'Credit accounts require exactly one currency' USING ERRCODE='23514',CONSTRAINT='card_single_currency';
    END IF;
    SELECT c.decimal_places INTO places FROM account_currency ac JOIN currency c ON c.id=ac.currency_id
        WHERE ac.account_id=aid AND ac.status='active' AND ac.deleted_at IS NULL;
    IF places IS NULL OR (config.credit_limit IS NOT NULL AND config.credit_limit<>trunc(config.credit_limit,places)) THEN
        RAISE EXCEPTION 'Invalid card currency or limit precision' USING ERRCODE='23514',CONSTRAINT='card_currency_precision';
    END IF;
    IF NOT EXISTS(SELECT 1 FROM pg_timezone_names WHERE name=config.billing_timezone) THEN
        RAISE EXCEPTION 'Invalid billing timezone' USING ERRCODE='23514',CONSTRAINT='card_timezone';
    END IF;
    RETURN NULL;
END $$;
CREATE CONSTRAINT TRIGGER card_account_configuration AFTER INSERT OR UPDATE ON account
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION guard_credit_card_configuration();
CREATE CONSTRAINT TRIGGER card_settings_configuration AFTER INSERT OR UPDATE OR DELETE ON credit_card_settings
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION guard_credit_card_configuration();
CREATE CONSTRAINT TRIGGER card_currency_configuration AFTER INSERT OR UPDATE OR DELETE ON account_currency
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION guard_credit_card_configuration();

CREATE FUNCTION guard_credit_card_settings_write() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE state TEXT;
BEGIN
    SELECT status INTO state FROM account WHERE id=COALESCE(NEW.account_id,OLD.account_id) FOR UPDATE;
    IF TG_OP='DELETE' OR state='closed' THEN
        RAISE EXCEPTION 'Card settings are preserved and closed accounts are read only' USING ERRCODE='23514',CONSTRAINT='card_settings_immutable';
    END IF;
    IF TG_OP='UPDATE' THEN
        IF NEW.account_id<>OLD.account_id OR NEW.closing_day<>OLD.closing_day
            OR NEW.due_days_after_close<>OLD.due_days_after_close OR NEW.billing_timezone<>OLD.billing_timezone THEN
            RAISE EXCEPTION 'Billing calendar changes require an effective date design' USING ERRCODE='23514',CONSTRAINT='card_calendar_immutable';
        END IF;
        IF NEW.credit_limit IS DISTINCT FROM OLD.credit_limit THEN
            NEW.version:=OLD.version+1;
            NEW.updated_at:=now();
        ELSE
            NEW.version:=OLD.version;
            NEW.updated_at:=OLD.updated_at;
        END IF;
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER credit_card_settings_write BEFORE INSERT OR UPDATE OR DELETE ON credit_card_settings
    FOR EACH ROW EXECUTE FUNCTION guard_credit_card_settings_write();

CREATE FUNCTION guard_credit_card_currency_identity() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE aid BIGINT; kind TEXT;
BEGIN
    aid:=COALESCE(NEW.account_id,OLD.account_id);
    SELECT t.category INTO kind FROM account a JOIN account_type t ON t.id=a.account_type_id
        WHERE a.id=aid FOR UPDATE OF a;
    IF kind='credit' THEN
        IF TG_OP='DELETE' OR (TG_OP='UPDATE' AND (NEW.account_id<>OLD.account_id OR NEW.currency_id<>OLD.currency_id))
            OR (TG_OP='INSERT' AND EXISTS(SELECT 1 FROM account_currency WHERE account_id=aid)) THEN
            RAISE EXCEPTION 'Credit card currency is immutable' USING ERRCODE='23514',CONSTRAINT='card_single_currency';
        END IF;
    END IF;
    IF TG_OP='UPDATE' AND NEW.account_id<>OLD.account_id AND EXISTS(
        SELECT 1 FROM account a JOIN account_type t ON t.id=a.account_type_id WHERE a.id=OLD.account_id AND t.category='credit') THEN
        RAISE EXCEPTION 'Credit card currency is immutable' USING ERRCODE='23514',CONSTRAINT='card_single_currency';
    END IF;
    IF TG_OP='DELETE' THEN RETURN OLD; END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER zz_credit_card_currency_identity BEFORE INSERT OR UPDATE OR DELETE ON account_currency
    FOR EACH ROW EXECUTE FUNCTION guard_credit_card_currency_identity();

CREATE FUNCTION guard_credit_card_account_type() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.account_type_id<>OLD.account_type_id AND EXISTS(
        SELECT 1 FROM account_type WHERE id IN (NEW.account_type_id,OLD.account_type_id) AND category='credit') THEN
        RAISE EXCEPTION 'Converting account types requires reconciliation' USING ERRCODE='23514',CONSTRAINT='card_account_type_immutable';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER credit_card_account_type BEFORE UPDATE OF account_type_id ON account
    FOR EACH ROW EXECUTE FUNCTION guard_credit_card_account_type();
CREATE FUNCTION guard_credit_type_category() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.category<>OLD.category AND (NEW.category='credit' OR OLD.category='credit')
        AND EXISTS(SELECT 1 FROM account WHERE account_type_id=OLD.id) THEN
        RAISE EXCEPTION 'Referenced account type cannot change credit semantics' USING ERRCODE='23514',CONSTRAINT='card_account_type_immutable';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER credit_type_category BEFORE UPDATE OF category ON account_type
    FOR EACH ROW EXECUTE FUNCTION guard_credit_type_category();

CREATE FUNCTION guard_credit_card_movement_type() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS(SELECT 1 FROM account a JOIN account_type t ON t.id=a.account_type_id
        WHERE a.id=NEW.account_id AND t.category='credit')
        AND (NEW.type NOT IN ('expense','transfer_in') OR NEW.is_opening_balance) THEN
        RAISE EXCEPTION 'Only purchases and incoming payments are supported on cards'
            USING ERRCODE='23514',CONSTRAINT='card_movement_type';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER zz_credit_card_movement_type BEFORE INSERT OR UPDATE ON financial_transaction
    FOR EACH ROW EXECUTE FUNCTION guard_credit_card_movement_type();
```


Feature implementation began on 2026-11-15. Stage 1 calculations, Stage 2.1 foundation migration, configured account application/storage creation, exact original-result receipt codecs, settings projections, compatibility error/mocks and six card integration tests are implemented. The full workspace suite passes: 20 app + 31 HTTP + 31 PostgreSQL integration tests (82 total, no doc-test cases). Workspace all-target Clippy with warnings denied passed before the final legacy-fixture-only correction; formatting/diff checks are repeated below. An old-schema upgrade fixture failed after the new projection was added, so both inventoried legacy fixtures now build historical rows using old-schema SQL and invoke the current adapter only after migration; they pass. SQLx's tuple limit required the documented nullable JSON settings projection, with unchanged public behavior. Initial sandboxed DB access failed before connecting; approved escalation succeeded against isolated SQLx databases. Settings read/update/preview ports and HTTP creation/routes still remain, as does all installment/statement/payment persistence. The Stage 1 end-to-end edit-replacement/HTTP acceptance portions remain unchecked until adapter integration exists. Remaining stages are active work, not complete; no deployment or application database migration has been performed.

## Implementation kickoff — 2026-11-15

The user requested implementation and explicitly accepted the billing-day/timezone/calendar-offset rules, current-period first installment, immutable closed statements, deferred calendar changes with mutable credit limits, manual closed-statement allocation, visible unallocated prepayments, and rejection of unsupported card income/adjustments/outgoing transfers and purchases backdated into closed periods.

These answers resolve the financial defaults in D2 and D5–D7. Remaining numeric/technical defaults are selected within the authorized design: 2–120 installments, 1–90 calendar days after close, forecast windows up to 24 months, category `credit`, and keyed card creation. No broader currency/refund/import scope is added.

Implementation decisions:

- Track from the current local billing period at card creation; reject earlier purchases and future purchase instants. Close periods in sequence, creating only the immediate successor draft.
- Compute local date periods in Rust. Stage 2 validates IANA identifiers in PostgreSQL; explicit date-to-instant conversion uses PostgreSQL timezone rules. Do not infer browser timezone.
- Draft items are computed and have null item IDs plus stable source IDs; persist items only at closure. Source changes invalidate affected draft versions; closed snapshots remain fixed.
- Existing-transfer allocation follows transfer → sorted accounts → statement order; closing never locks an existing transfer.
- Successful retries return saved original results including response metadata, not recalculated current warnings.
- Block category edits for planned/billed purchases. Allow limit reductions below debt. Card income, adjustments and outgoing transfers are unsupported in this release, including through ordinary endpoints.

Baseline checks: `cargo test -p spendsense-app --locked` passed 11 tests; `cargo test -p spendsense-http --lib --locked` passed 31 tests. The existing PostgreSQL 16 container is running and healthy. Docker-socket access required sandbox escalation and succeeded. No database data was changed by these checks.

The exact Stage 1 source below supersedes its earlier sketches and incomplete type/calendar gate. Later stage code-finalization gates still apply before editing their files. New persistence ports will be specified with their consuming stage rather than adding unfinished interfaces now. `CardSettings::validate` checks structural values/currency precision; IANA identifier existence is an adapter concern in stage 2.

### Final Stage 1 source — `crates/spendsense-app/src/credit_card.rs`

```rust
//! Exact card schedule and credit calculations, independent of HTTP and storage.
use bigdecimal::{BigDecimal, Zero};
use chrono::{Datelike, Days, Months, NaiveDate};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CardError {
    InvalidInput,
    NotFound,
    VersionConflict,
    ClosedPeriod,
    ImmutablePurchase,
    AllocationConflict,
    LifecycleConflict,
    Storage,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardSettings {
    pub credit_limit: Option<BigDecimal>,
    pub closing_day: u8,
    pub due_days_after_close: u16,
    pub billing_timezone: String,
    pub version: i64,
}

impl CardSettings {
    pub fn validate(&self, places: i16) -> Result<(), CardError> {
        validate_calendar(self.closing_day, self.due_days_after_close)?;
        if !(0..=4).contains(&places)
            || self.version <= 0
            || self.billing_timezone.is_empty()
            || self.billing_timezone.len() > 100
            || !self.billing_timezone.bytes().all(|b| {
                b.is_ascii_alphanumeric() || b"/_+-".contains(&b)
            })
        {
            return Err(CardError::InvalidInput);
        }
        if let Some(limit) = &self.credit_limit {
            crate::transaction::validate_amount(limit, places)
                .map_err(|_| CardError::InvalidInput)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreditImpact {
    pub credit_limit: Option<BigDecimal>,
    pub current_balance: BigDecimal,
    pub projected_balance: BigDecimal,
    pub available_credit: Option<BigDecimal>,
    pub projected_available_credit: Option<BigDecimal>,
    pub projected_over_limit_amount: Option<BigDecimal>,
}

impl CreditImpact {
    pub fn warns(&self) -> bool {
        self.projected_over_limit_amount.as_ref()
            .is_some_and(|v| v > &BigDecimal::zero())
    }
}

pub fn credit_impact(
    limit: Option<&BigDecimal>, current: &BigDecimal, projected: &BigDecimal,
) -> CreditImpact {
    let available = |balance: &BigDecimal| {
        limit.map(|v| (v + balance).max(BigDecimal::zero()))
    };
    CreditImpact {
        credit_limit: limit.cloned(),
        current_balance: current.clone(),
        projected_balance: projected.clone(),
        available_credit: available(current),
        projected_available_credit: available(projected),
        projected_over_limit_amount:
            limit.map(|v| (-projected - v).max(BigDecimal::zero())),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanInput {
    pub installment_count: u16,
    pub first_billing_date: Option<NaiveDate>,
    pub expected_settings_version: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallmentDraft {
    pub installment_number: u16,
    pub principal_amount: BigDecimal,
    pub scheduled_billing_date: NaiveDate,
}

pub fn split_principal(
    total: &BigDecimal, count: u16, places: i16,
) -> Result<Vec<BigDecimal>, CardError> {
    if !(2..=120).contains(&count) || !(0..=4).contains(&places) {
        return Err(CardError::InvalidInput);
    }
    crate::transaction::validate_amount(total, places)
        .map_err(|_| CardError::InvalidInput)?;
    let unit = BigDecimal::new(1.into(), i64::from(places));
    let base = (total / BigDecimal::from(count)).with_scale(i64::from(places));
    if base < unit {
        return Err(CardError::InvalidInput);
    }
    let mut remainder = total - &base * BigDecimal::from(count);
    let mut values = vec![base; usize::from(count)];
    for value in &mut values {
        if remainder >= unit {
            *value += &unit;
            remainder -= &unit;
        }
    }
    if !remainder.is_zero() {
        return Err(CardError::InvalidInput);
    }
    Ok(values)
}

pub fn monthly_date(anchor: NaiveDate, offset: u32) -> Result<NaiveDate, CardError> {
    anchor.checked_add_months(Months::new(offset)).ok_or(CardError::InvalidInput)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BillingPeriod {
    pub period_start: NaiveDate,
    pub period_end_exclusive: NaiveDate,
    pub closing_date: NaiveDate,
    pub due_date: NaiveDate,
}

fn validate_calendar(closing_day: u8, due_days: u16) -> Result<(), CardError> {
    if !(1..=31).contains(&closing_day) || !(1..=90).contains(&due_days) {
        return Err(CardError::InvalidInput);
    }
    Ok(())
}

fn closing_in_month(month: NaiveDate, day: u8) -> Result<NaiveDate, CardError> {
    (1..=u32::from(day)).rev()
        .find_map(|d| NaiveDate::from_ymd_opt(month.year(), month.month(), d))
        .ok_or(CardError::InvalidInput)
}

impl BillingPeriod {
    /// The adapter supplies the date in the validated card timezone.
    pub fn containing(
        local_date: NaiveDate, closing_day: u8, due_days: u16,
    ) -> Result<Self, CardError> {
        validate_calendar(closing_day, due_days)?;
        let mut month = local_date.with_day(1).ok_or(CardError::InvalidInput)?;
        let mut closing_date = closing_in_month(month, closing_day)?;
        if local_date > closing_date {
            month = monthly_date(month, 1)?;
            closing_date = closing_in_month(month, closing_day)?;
        }
        let previous_month = month.checked_sub_months(Months::new(1))
            .ok_or(CardError::InvalidInput)?;
        let previous_close = closing_in_month(previous_month, closing_day)?;
        Ok(Self {
            period_start: previous_close.checked_add_days(Days::new(1))
                .ok_or(CardError::InvalidInput)?,
            period_end_exclusive: closing_date.checked_add_days(Days::new(1))
                .ok_or(CardError::InvalidInput)?,
            closing_date,
            due_date: closing_date.checked_add_days(Days::new(u64::from(due_days)))
                .ok_or(CardError::InvalidInput)?,
        })
    }

    pub fn contains(&self, date: NaiveDate) -> bool {
        self.period_start <= date && date < self.period_end_exclusive
    }

    pub fn is_overdue(&self, local_today: NaiveDate, remaining: &BigDecimal) -> bool {
        local_today > self.due_date && remaining > &BigDecimal::zero()
    }
}

pub fn build_schedule(
    total: &BigDecimal,
    places: i16,
    input: &PlanInput,
    settings: &CardSettings,
    purchase_local_date: NaiveDate,
    open_period: &BillingPeriod,
) -> Result<Vec<InstallmentDraft>, CardError> {
    settings.validate(places)?;
    if input.expected_settings_version != settings.version {
        return Err(CardError::VersionConflict);
    }
    if !open_period.contains(purchase_local_date) {
        return Err(CardError::ClosedPeriod);
    }
    let first = input.first_billing_date.unwrap_or(open_period.closing_date);
    if first < purchase_local_date || first < open_period.period_start {
        return Err(CardError::InvalidInput);
    }
    let amounts = split_principal(total, input.installment_count, places)?;
    amounts.into_iter().enumerate().map(|(index, principal_amount)| {
        Ok(InstallmentDraft {
            installment_number: index as u16 + 1,
            principal_amount,
            scheduled_billing_date: monthly_date(first, index as u32)?,
        })
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(s: &str) -> NaiveDate { s.parse().unwrap() }
    fn money(s: &str) -> BigDecimal { s.parse().unwrap() }
    fn settings() -> CardSettings {
        CardSettings {
            credit_limit: Some(money("20000")), closing_day: 20,
            due_days_after_close: 20,
            billing_timezone: "America/Mexico_City".into(), version: 1,
        }
    }

    #[test]
    fn schedule_counts_full_purchase_and_defaults_to_current_close() {
        let period = BillingPeriod::containing(date("2026-11-13"), 20, 20).unwrap();
        let input = PlanInput { installment_count: 12, first_billing_date: None,
            expected_settings_version: 1 };
        let rows = build_schedule(&money("12000"), 2, &input, &settings(),
            date("2026-11-13"), &period).unwrap();
        assert_eq!(rows.len(), 12);
        assert!(rows.iter().all(|r| r.principal_amount == money("1000")));
        assert_eq!(rows[0].scheduled_billing_date, date("2026-11-20"));
        assert_eq!(rows[11].scheduled_billing_date, date("2027-10-20"));
        assert_eq!(rows[11].installment_number, 12);
    }

    #[test]
    fn thirds_and_all_precisions_conserve_money() {
        assert_eq!(split_principal(&money("100"), 3, 2).unwrap(),
            vec![money("33.34"), money("33.33"), money("33.33")]);
        for places in 0..=4 {
            let unit = BigDecimal::new(1.into(), i64::from(places));
            for count in 2..=120 {
                let total = &unit * BigDecimal::from(count * 3 + 1);
                let parts = split_principal(&total, count, places).unwrap();
                assert!(parts.iter().all(|p| p >= &unit));
                assert!(parts.windows(2).all(|w| w[0] >= w[1]));
                assert!(parts.iter().all(|p| p - &parts[parts.len()-1] <= unit));
                assert_eq!(parts.into_iter().sum::<BigDecimal>(), total);
            }
        }
    }

    #[test]
    fn rejects_invalid_amount_count_and_precision() {
        for (amount, count, places) in [
            ("0", 12, 2), ("-1", 12, 2), ("0.01", 2, 2),
            ("1.001", 2, 2), ("100", 1, 2), ("100", 121, 2),
            ("100", 2, -1), ("100", 2, 5), ("1000000000000000", 2, 2),
        ] {
            assert_eq!(split_principal(&money(amount), count, places),
                Err(CardError::InvalidInput));
        }
    }

    #[test]
    fn original_anchor_survives_short_months_and_leap_years() {
        let anchor = date("2027-01-31");
        assert_eq!(monthly_date(anchor, 1).unwrap(), date("2027-02-28"));
        assert_eq!(monthly_date(anchor, 2).unwrap(), date("2027-03-31"));
        assert_eq!(monthly_date(date("2028-01-31"), 1).unwrap(), date("2028-02-29"));
        assert!(monthly_date(NaiveDate::MAX, 1).is_err());
    }

    #[test]
    fn billing_periods_include_close_day_and_cross_years() {
        let p = BillingPeriod::containing(date("2026-11-20"), 20, 20).unwrap();
        assert_eq!(p.period_start, date("2026-10-21"));
        assert_eq!(p.period_end_exclusive, date("2026-11-21"));
        assert_eq!(p.due_date, date("2026-12-10"));
        assert!(p.contains(date("2026-11-20")));
        assert!(!p.contains(date("2026-11-21")));
        let next = BillingPeriod::containing(date("2026-11-21"), 20, 20).unwrap();
        assert_eq!(next.period_start, p.period_end_exclusive);
        let feb = BillingPeriod::containing(date("2028-02-29"), 31, 20).unwrap();
        assert_eq!(feb.closing_date, date("2028-02-29"));
        assert_eq!(feb.period_start, date("2028-02-01"));
        let year = BillingPeriod::containing(date("2026-12-25"), 20, 20).unwrap();
        assert_eq!(year.closing_date, date("2027-01-20"));
        for (day, due) in [(0,20), (32,20), (20,0), (20,91)] {
            assert!(BillingPeriod::containing(date("2026-11-13"), day, due).is_err());
        }
    }

    #[test]
    fn overdue_requires_positive_remainder_after_due_date() {
        let p = BillingPeriod::containing(date("2026-11-13"), 20, 20).unwrap();
        assert!(!p.is_overdue(date("2026-12-10"), &money("1")));
        assert!(p.is_overdue(date("2026-12-11"), &money("1")));
        assert!(!p.is_overdue(date("2026-12-11"), &money("0")));
    }

    #[test]
    fn limits_warn_without_rejecting_and_payments_restore_credit() {
        for (before, after, available, excess, warning) in [
            ("0", "-12000", "8000", "0", false),
            ("-12000", "-11000", "9000", "0", false),
            ("-19500", "-20500", "0", "500", true),
            ("-20500", "-21000", "0", "1000", true),
            ("-19000", "-20000", "0", "0", false),
            ("500", "500", "20500", "0", false),
        ] {
            let impact = credit_impact(Some(&money("20000")), &money(before), &money(after));
            assert_eq!(impact.projected_available_credit, Some(money(available)));
            assert_eq!(impact.projected_over_limit_amount, Some(money(excess)));
            assert_eq!(impact.warns(), warning);
        }
        let no_limit = credit_impact(None, &money("0"), &money("-999999"));
        assert_eq!(no_limit.projected_available_credit, None);
        assert_eq!(no_limit.projected_over_limit_amount, None);
        assert!(!no_limit.warns());
    }

    #[test]
    fn settings_validate_currency_precision_but_not_debt() {
        let mut v = settings();
        assert_eq!(v.validate(2), Ok(()));
        v.credit_limit = None;
        assert_eq!(v.validate(2), Ok(()));
        for limit in ["0", "-1", "1.001"] {
            v.credit_limit = Some(money(limit));
            assert_eq!(v.validate(2), Err(CardError::InvalidInput));
        }
        v.credit_limit = Some(money("100"));
        v.billing_timezone = " UTC ".into();
        assert!(v.validate(2).is_err());
    }

    #[test]
    fn schedule_validates_versions_period_and_allows_delay() {
        let p = BillingPeriod::containing(date("2026-11-13"), 20, 20).unwrap();
        let mut input = PlanInput { installment_count: 3,
            first_billing_date: Some(date("2026-12-20")), expected_settings_version: 1 };
        let rows = build_schedule(&money("100"), 2, &input, &settings(),
            date("2026-11-13"), &p).unwrap();
        assert_eq!(rows[0].scheduled_billing_date, date("2026-12-20"));
        input.expected_settings_version = 2;
        assert_eq!(build_schedule(&money("100"), 2, &input, &settings(),
            date("2026-11-13"), &p), Err(CardError::VersionConflict));
        input.expected_settings_version = 1;
        input.first_billing_date = Some(date("2026-11-12"));
        assert_eq!(build_schedule(&money("100"), 2, &input, &settings(),
            date("2026-11-13"), &p), Err(CardError::InvalidInput));
        assert_eq!(build_schedule(&money("100"), 2, &input, &settings(),
            date("2026-10-20"), &p), Err(CardError::ClosedPeriod));
    }
}
```

`Result` expresses invalid settings/dates explicitly rather than panicking. Billing periods contain local dates only; storage resolves the card timezone before invoking them. The bounded schedule distributes exact minor-unit remainders without floating point and preserves its original monthly anchor. Optional credit limits return null calculations when absent, and exceeding a configured limit produces a warning flag rather than an error. Tests cover financial conservation across all accepted counts/precisions and actual billing boundaries.
