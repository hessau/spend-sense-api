# Category storage

Last verified: 2026-10-03

The category SQLx migration adds `category_type` (`income`, `expense`), `category_status` (`active`, `inactive`), and `category`. The category table has an identity BIGINT ID, nullable `user_id` referencing `app_user`, name (VARCHAR 100 with a nonblank check), type/status foreign keys, `is_system`, creation/update timestamps, and nullable `deleted_at`.

`category_owner_origin` requires `is_system = (user_id IS NULL)`. Personal rows always have an owner; system rows have none. `category_user_id_idx` supports owner lookups. Two partial unique indexes separately enforce active nondeleted personal names per `(user_id, type, lower(btrim(name)))` and active nondeleted system names per `(type, lower(btrim(name)))`. This handles null owners explicitly and permits inactive duplicates. A personal name clashing with an active system name cannot be an index, because a system row has no owner and must clash with every user's rows; the adapter checks it on create, rename, type change and reactivation.

The initial active system seeds are:

| Type | Names |
| --- | --- |
| Income | Salary, Freelance, Investments, Other income |
| Expense | Housing, Food, Transportation, Utilities, Healthcare, Entertainment, Other expense |

SQLx records the migration version; repeated `Postgres::migrate()` calls do not repeat the seed INSERT. Additional shared system categories require a new reviewed migration. Public POST creates personal categories only.

Adapter reads filter `deleted_at IS NULL` and system-or-caller visibility. Writes scope both ID and owner and exclude system rows. Name/type updates run in one statement; the unique index arbitrates concurrent create/update/reactivate collisions. Status changes retain ID/owner/type/origin. No management query deletes rows or sets `deleted_at`; no-op updates retain `updated_at`.

Sources: [migration](../../../../crates/spendsense-postgres/migrations/20261003000000_category.sql), [adapter](../../../../crates/spendsense-postgres/src/category.rs), [database test](../../../../crates/spendsense-postgres/tests/categories.rs), [domain rules](../../domains/categories/rules.md). The real PostgreSQL test verifies exact seeds, migration rerun, owner/origin/type/status constraints, lifecycle, owner isolation, partial-update rollback and concurrent uniqueness. Transaction foreign keys and history-reference enforcement remain BE-09 work.
