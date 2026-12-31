# Transfer and reporting rules

Last verified: 2026-11-15

Transfers require two different account-currency positions of owned active accounts, both active, and an active self Person. The two sides may be one account when the currencies differ: an exchange inside the account (since 2027-01-02; before, the accounts had to differ).
Both positive amounts and rate are explicit exact decimals. Rate means destination units per
source unit, positive and below 10^10, at most ten decimal places. Destination amount must equal
source times rate, rounded half up to destination precision. Same-currency amounts match with
rate 1. Negative balances are permitted. Each create, edit and soft deletion commits both linked
movements atomically. Edits lock the transfer then sorted old/new parent accounts. Ordinary
transaction APIs expose transfer_id but reject creation/mutation of transfer movements.

Per-user transfer receipts have their own key namespace. Identical retries replay the original
create snapshot after edit/deletion; different content conflicts. Failed creates retain no receipt.
PATCH merges fields; null clears only description/notes. Account/currency lifecycle restrictions
apply to old and new positions, including deletion. Missing/foreign transfers return 404.

Incoming card transfers affect debt/credit immediately. Manual allocation to closed statements changes no ledger amounts. Once allocated, transfer and linked movement edits/deletion are rejected with 409 payment_allocation_conflict. Existing-transfer allocation follows transfer → sorted accounts → statement locks; closing never acquires existing-transfer locks. A shared transaction-owned insertion helper lets combined payment create the transfer and allocation atomically, while ordinary creation retains its own receipt scope. See [card rules](../credit-cards/rules.md) and [payment integration tests](../../../../crates/spendsense-postgres/tests/statement_payments.rs), including both observed allocation/mutation race orders.

Dashboard account/currency filters affect all components. UTC RFC3339 boundaries use inclusive
from/exclusive to for period totals, category spending and ten recent rows. Active-position
balances use lifetime history. Period data includes closed/inactive historical records. Transfers,
adjustments and deleted rows never contribute to income/expenses. All sums stay separate by
currency; one repeatable-read snapshot keeps components consistent. Categories expose caller-scoped
live transaction counts, including inactive/closed accounts.

Sources: [wire contract](../../../../README.md#transfers),
[application](../../../../crates/spendsense-app/src/transfer.rs),
[adapter](../../../../crates/spendsense-postgres/src/transfer.rs),
[dashboard](../../../../crates/spendsense-postgres/src/dashboard.rs),
[tests](../../../../crates/spendsense-postgres/tests/transfers_reporting.rs).

Tests cover two-user isolation, second-movement create/update/delete rollback, concurrent retries,
reconciliation, precision, historical filters and constraints. Live Auth0/frontend deployment is unverified.

Final card integration verification: 126 backend tests pass through make test; transfer behavior and original receipts survive populated-schema upgrades. Frontend/deployed acceptance remains external.
