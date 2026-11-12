# Account-currency storage

Last verified: 2026-11-12

account_currency uses composite primary key (account_id,currency_id), account/currency foreign keys, active/inactive status lookup, primary flag and audit timestamps. No public operation sets deleted_at or deletes a pair. A check rejects inactive/deleted primaries; a partial unique index allows at most one active primary.

A BEFORE trigger locks old/new parent accounts in ID order for position inserts/updates/deletes. Deferred constraint triggers on accounts and pairs require at least one active currency and exactly one primary at commit, including both parents when moving a pair. This permits account creation and two-step primary switches in one transaction. Direct SQL violations are integration-tested.

Sources: [application](../../../../crates/spendsense-app/src/account.rs), [HTTP and routed tests](../../../../crates/spendsense-http/src/account.rs), [adapter](../../../../crates/spendsense-postgres/src/account.rs), [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs). Migration: [account currencies](../../../../crates/spendsense-postgres/migrations/20261112000000_account_currency.sql).
