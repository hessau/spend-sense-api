# Category rules

Last verified: 2026-10-03

System categories are visible to all authenticated users with complete profiles and immutable through public category routes. Personal categories are visible and writable only by their owner. HTTP derives the owner from the authenticated local user; clients cannot choose `user_id`, `is_system`, or status in create/PATCH bodies. Invisible or missing resources produce the same 404; visible system mutations produce 403.

Names are trimmed with Rust's Unicode whitespace trimming, contain 1–100 Unicode scalar values, and contain no remaining control characters. Active personal names are unique per owner and income/expense type using PostgreSQL `lower(btrim(name))`. Inactive duplicates, different users/types, and personal names matching a system name are allowed. Case matching follows database collation, without accent folding or Unicode normalization.

PATCH accepts name, type, or both. Omitted/null fields retain their values; an empty effective update is invalid. A single SQL UPDATE checks the resulting name/type combination, so a duplicate active name rejects both changes atomically. Inactive personal categories can also be updated. Owner, ID and origin cannot change.

Deactivation retains the row and ID, sets `inactive`, and makes the category unavailable to compatibility resolution for new transactions. Reactivation sets `active` subject to active-name uniqueness. Repeated transitions are idempotent and no-op updates preserve `updated_at`. No category route physically deletes a row or sets `deleted_at`. GET includes inactive categories unless filtered.

`Categories::compatible` accepts a caller-visible active category of an explicit expected income/expense type. It rejects hidden/missing, inactive and mismatched categories. It does not infer transaction direction or handle transfer/adjustment category requirements.

Transactions do not exist yet. BE-09 must implement transaction-write integration, consistency/locking, foreign keys, counts and historical-reference tests. Before transaction writes ship, BE-09 must guard actual category type changes on historically referenced rows, including soft-deleted transactions, under a locking strategy shared with transaction writes. This future guard is not implemented in BE-06. Current responses intentionally omit associated-transaction counts.

Sources: [application model/use cases](../../../../crates/spendsense-app/src/category.rs), [owner-scoped PostgreSQL adapter](../../../../crates/spendsense-postgres/src/category.rs), [HTTP contracts/tests](../../../../crates/spendsense-http/src/category.rs), [real database tests](../../../../crates/spendsense-postgres/tests/categories.rs), [category storage](../../data/tables/category.md).

Verification: application boundary tests, routed HTTP tests and real PostgreSQL integration tests passed. Bearer rejection is tested on all five routes; pending-profile behavior is checked through the existing gate predicate and router composition. No live Auth0 tenant or deployed environment was tested.
