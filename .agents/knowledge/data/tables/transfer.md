# Transfer storage

Last verified: 2026-11-13

transfer stores user ownership, source/destination account-currency foreign keys, positive
NUMERIC(19,4) amounts, NUMERIC(20,10) rate, timestamp, optional description/notes, linked movement
IDs and audit timestamps. Account IDs differ. transfer(user_id,id) supports owner traversal.

financial_transaction.transfer_id is required exactly for transfer_in/transfer_out. A partial
unique index permits one movement per transfer/direction. Deferred triggers require two movements
matching ownership, positions, amounts, dates, description/notes and deletion timestamps, and
rounded rate reconciliation. A link guard prevents reassignment. Transfer-only WHEN clauses avoid
queueing deferred checks for ordinary/opening rows. Existing write guards retain lifecycle and
precision checks. PostgreSQL numeric coercion precedes triggers; application input validation
remains the precision boundary.

transfer_create_receipt stores (user_id,key), normalized JSON request and original transfer-row
snapshot. A deferred trigger rejects unfinished receipts. The forward migration preserves history.

Sources: [migration](../../../../crates/spendsense-postgres/migrations/20261113000000_transfers.sql),
[adapter](../../../../crates/spendsense-postgres/src/transfer.rs),
[tests](../../../../crates/spendsense-postgres/tests/transfers_reporting.rs),
[rules](../../domains/transfers/rules.md).
