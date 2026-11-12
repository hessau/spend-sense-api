# Financial transaction foundation

Last verified: 2026-11-12

financial_transaction currently supports adjustment entries only. Each has a positive NUMERIC(19,4) amount, required increase/decrease direction, composite account-currency foreign key, transaction_date, required description, optional notes, opening marker and audit timestamps. Lookup tables constrain type/direction. Category/transfer relationships and other types await BE-09/10.

A unique index on opening-marked pairs includes deleted rows, preventing repeated openings. Nonzero first-time openings create an entry; zero does not. A BEFORE INSERT trigger locks the parent account, rejects closed/deleted accounts and inactive/deleted pairs, and checks stored amount precision against Currency.decimal_places. Application validation rejects excess fractional digits and out-of-range values before NUMERIC casts can round them. Direct SQL values cast to NUMERIC(19,4) undergo PostgreSQL typmod coercion before row triggers; arbitrary raw SQL inputs are not an application validation boundary.

Balances sum increase amounts minus decrease amounts, excluding deleted entries, with zero for empty positions and unrestricted NUMERIC aggregation. No mutable balance cache exists. Public transaction/history CRUD remains pending BE-09. Future transaction writers must share the parent-lock protocol and extend the direction query with any new transaction types.

Sources: [application](../../../../crates/spendsense-app/src/account.rs), [HTTP and routed tests](../../../../crates/spendsense-http/src/account.rs), [adapter](../../../../crates/spendsense-postgres/src/account.rs), [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs). Migration: [opening ledger](../../../../crates/spendsense-postgres/migrations/20261112000001_opening_balance.sql).
