# API response documentation coverage

Last verified: 2026-11-13

Public Scalar/OpenAPI covers 25 operations across 17 paths: health, profiles, accounts,
account currencies, transactions, transfers and dashboard. Category and shared reference-data
operations retain their existing README contracts but are excluded from generated OpenAPI.

New transfer schemas include decimal-string amounts/rates, required Idempotency-Key,
merge-patch fields, linked movement IDs and atomic mutation errors. History filters include
transfer_in/transfer_out and responses expose nullable transfer_id. Dashboard documents
UTC boundaries, filters, lifetime balances, historical period data and per-currency totals.
All protected operations declare bearer security.

Tests check operation/path counts, security, response codes, strict inputs, required currencies,
string balances, schema references, transfer/dashboard HTTP extraction and serialization,
and authentication/profile gates. Full workspace tests pass (42 unit/HTTP, 25 PostgreSQL),
with formatting and Clippy warnings denied. Live Auth0/Scalar browser integration is unverified.

Sources: [aggregation](../../../crates/spendsense-http/src/docs.rs),
[HTTP contracts](../../../crates/spendsense-http/src/lib.rs),
[transfers](../../../crates/spendsense-http/src/transfer.rs),
[dashboard](../../../crates/spendsense-http/src/dashboard.rs).
