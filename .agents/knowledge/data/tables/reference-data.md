# Shared reference tables

Last verified: 2026-09-30

The [reference-data migration](../../../../crates/spendsense-postgres/migrations/20260930000000_reference_data.sql) creates `currency`, `account_category`, and `account_type`. None has `user_id`: the rows are deployment-managed shared choices. This does not make their API routes public; the [protected router](../../../../crates/spendsense-http/src/lib.rs) and [auth middleware](../../../../crates/spendsense-http/src/auth.rs) require a completed authenticated profile.

`currency.code` is unique and three uppercase letters, `decimal_places` is 0–4, and names are nonblank. MXN, USD, and EUR start at 2. `account_category.code` initially contains `transactional` and `savings`; `account_type.category` references it, and `(category,name)` is unique. Initial types are Transactional and Savings. The [adapter queries](../../../../crates/spendsense-postgres/src/lib.rs) omit rows with `deleted_at` set. Deployment migrations make later changes and should retire referenced rows rather than delete them. [Integration tests](../../../../crates/spendsense-postgres/tests/reference_data.rs) verify seeds, constraints, reruns, and filtering.
