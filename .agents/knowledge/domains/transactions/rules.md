# Transaction rules

Last verified: 2026-11-13

Income adds, expense subtracts, adjustments use increase/decrease direction. Amounts are positive exact decimals below 10^15 and must respect the selected currency precision. Negative balances are allowed. Income/expense require caller-visible compatible categories; adjustments are uncategorized and require direction, other types forbid direction. Description is trimmed 1–300 Unicode scalar values without controls. Notes allow newlines, reject NUL and are limited to 4,000 scalar values.

Ownership is derived through financial_transaction → account → Person → user. Ordinary writes require active self Person/account and active old/new currency positions. Closed accounts are read-only. Reads preserve inactive/closed history and retired reference metadata. Newly assigned categories must be active; unchanged inactive categories may be retained on same-type edits. Category type changes reject references from any transaction, including tombstones. Opening rows are visible and immutable; corrections use new adjustments. BE-08 opening/configuration creation retains its nonclosed inactive-account exception.

PATCH merges under locks and validates resulting fields; null clears category/direction/notes, omission keeps values. Required fields reject null. Moves across owned active positions are atomic. Effective no-op retains updated_at. DELETE sets tombstone once; repeated owned deletion succeeds even after lifecycle changes, foreign/missing rows remain 404. No balance cache/reversal row exists. All balance inputs exclude deleted_at. Dashboard reports exclude transfers and adjustments from income/expense totals; see [transfer/report rules](../transfers/rules.md).

Writes lock old/new parent accounts in ascending order before ledger rows. If discovery is stale after a concurrent move, rollback and retry up to three times, then 409 concurrent_change. Category SHARE locks serialize selection with category edits; category adapter locks before its separate historical-reference query. The direct-SQL category guard's post-wait behavior is database-tested.

POST requires a per-user create Idempotency-Key (1–128 ASCII letters/digits or -_.:). Receipt reservation, movement and original row snapshot commit together; unfinished receipt commits fail. Normalized decimal scale, UTC instant and description compare semantically. Retry returns original 201 snapshot even after PATCH/DELETE, with fresh request headers. Different content returns 409; failures release key reservations. Receipts have no TTL. PATCH is last committed edit without version preconditions.

UTC instants use RFC3339 offsets. Filters combine date/type/account/currency/category; from inclusive, to exclusive; default page limit 50/max100, offset0; order transaction_date/id descending or ascending. Offset pages shift under concurrent changes. Reporting boundaries use UTC; clients send explicit RFC3339 offsets.

Database reconciliation, isolation, retries, migrations and lock races passed. Full workspace verification passed: 42 unit/HTTP tests, 25 PostgreSQL integration tests, formatting and all-target Clippy with warnings denied. No live Auth0/frontend/deployment verification.

Sources: [application](../../../../crates/spendsense-app/src/transaction.rs), [PostgreSQL](../../../../crates/spendsense-postgres/src/transaction.rs), [HTTP](../../../../crates/spendsense-http/src/transaction.rs), [database tests](../../../../crates/spendsense-postgres/tests/transactions.rs).
