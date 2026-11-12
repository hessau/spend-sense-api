# Account storage

Last verified: 2026-11-09

The [account migration](../../../../crates/spendsense-postgres/migrations/20261003000001_account.sql) creates account_status (active/inactive/closed) and account. Account stores a generated BIGINT ID, name VARCHAR(150) with nonblank check, nullable alias VARCHAR(50), required account_type_id and person_id foreign keys, status default active, created_at/updated_at and nullable deleted_at. Separate indexes support Person/type traversal. Foreign keys prevent deleting referenced Persons/types. There is no balance column, currency table or account-name uniqueness constraint here.

The [adapter](../../../../crates/spendsense-postgres/src/account.rs) scopes reads through account.person_id -> person.user_id and excludes deleted accounts/Persons. Retired account types and closed accounts remain readable. Creation share-locks the active self Person and selectable type, inserts the account and reads its projection before committing. Errors roll back. Metadata/status changes lock the caller-owned account FOR UPDATE before merging fields and checking terminal closure; type changes share-lock the new type. No-op updates preserve updated_at and no public mutation sets deleted_at.

BE-08 must extend the creation transaction for currency invariants/opening adjustments and handle existing metadata-only accounts. BE-09 must implement ledger/history relations and atomic status checks for transaction writes; current tests cannot prove preservation of nonexistent transaction records.

Sources: [application](../../../../crates/spendsense-app/src/account.rs), [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs), [account rules](../../domains/accounts/rules.md). Verification results are recorded in the [plan](../../../plans/be-07-account-management.md).
