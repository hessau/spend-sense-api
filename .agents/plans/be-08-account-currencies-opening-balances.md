# BE-08: Account currencies and opening balances

Status: Complete
Date: 2026-11-12
Baseline: f8400c5, clean working tree. User authorized implementation of the chat plan.

## Agreed contract

Require currencies on account creation, with exactly one active primary. Decimal strings and optional RFC3339 opening timestamps (default server UTC). Each nonzero first opening creates one signed adjustment; reactivation never creates a second. Additions start active/non-primary. Switch primary before deactivation; deactivation requires zero balance. Closed accounts are read-only. Existing metadata-only accounts cause migration failure; no automatic reset/backfill. Transaction CRUD remains BE-09 and transfers BE-10.

## Stages and change inventory

- [x] Stage 1: exact decimals and database invariants. Cargo.toml, Cargo.lock, all three crate Cargo.toml files; new migrations 20261112000000_account_currency.sql and 20261112000001_opening_balance.sql.
- [x] Stage 2: typed setups/positions/changes and atomic persistence. crates/spendsense-app/src/account.rs and crates/spendsense-postgres/src/account.rs.
- [x] Stage 3: HTTP inputs/projections, four protected currency routes and OpenAPI. crates/spendsense-http/src/account.rs, docs.rs, lib.rs and auth.rs (including existing mocks/tests).
- [x] Stage 4: database tests in crates/spendsense-postgres/tests/accounts.rs, application/routed tests in the existing modules, make test, formatting and Clippy.
- [x] Knowledge refresh: README.md, spendsense-product-requirements.md, entity-relationship-diagram.mmd; .agents/knowledge/domains/accounts/rules.md, data/tables/account.md, new data/tables/account-currency.md and financial-transaction.md, all seven existing account endpoint pages and four new currency endpoint pages, api/documentation-coverage.md, architecture/components/rust-workspace.md and backend-workstream-status.md; knowledge/INDEX.md; plans/INDEX.md.

## Implementation details

AccountStore creation accepts a CurrencySetup slice; Account carries a Vec<AccountCurrency>. AccountChange includes Currency(CurrencyChange). The PostgreSQL adapter locks the owner-scoped parent before changes, projects metadata/currencies/balances together using one SQL statement, and inserts account/positions/openings in one transaction. BigDecimal preserves exact arithmetic; Result propagates validation/conflict/storage failures without leaking SQL details. SQL triggers lock parent accounts before position changes; deferred constraints validate both old/new parents on moves. Ledger insert checks active pair, nonclosed parent and precision. NUMERIC(19,4) protects transaction range; sums remain unrestricted NUMERIC.

## Acceptance and verification

- [x] Required/duplicate/primary selection and exact decimal/timestamp validation.
- [x] Positive/negative/zero openings, independent balances and soft-delete exclusion.
- [x] Rollback, foreign/missing isolation, retired reference data and closed accounts.
- [x] Idempotent lifecycle, primary/last/nonzero deactivation guards and history preservation.
- [x] Concurrent additions/switches/deactivation/closure and direct SQL invariants.
- [x] Generated OpenAPI includes 15 operations and new contracts.
- [x] All knowledge pages cite source/tests and are reachable from the index.

## Implementation notes

### Deviations

| Date | Stage and step | Planned code | Actual code | Reason | Verification |
| --- | --- | --- | --- | --- | --- |
| 2026-11-12 | 2, projection | One statement for metadata/currencies/balances | Ordered lateral array aggregates decoded into typed positions | Preserves a single snapshot without adding JSON dependencies | Integration tests verify complete projections and independent balances |
| 2026-11-12 | 2, mutation locking | Lock parent then read state | Separate owner-scoped lock statement followed by full projection | Ensures a fresh statement snapshot after waiting for another writer | Concurrent currency/metadata/closure integration cases passed |
| 2026-11-12 | All | Chat plan describes behavior, not full patches | Compiler-required signature/mock updates and Rust formatting within listed modules | Required to carry the new currency setup slice and projection | Workspace tests, format and Clippy passed |

### Verification results

2026-11-12: `make test` passed 34 unit tests (8 application, 26 HTTP) and nine PostgreSQL integration tests. `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked --offline -- -D warnings`, and `git diff --check` passed. Knowledge links and new-page index reachability were verified. Local Docker/PostgreSQL tests use isolated SQLx databases; application data was not reset. No live Auth0 or new Scalar browser verification was performed.

## Final exact change inventory

| Path | Code area |
| --- | --- |
| `.agents/knowledge/INDEX.md` | Plan, verified knowledge, product/API documentation or ERD |
| `.agents/knowledge/api/documentation-coverage.md` | Plan, verified knowledge, product/API documentation or ERD |
| `.agents/knowledge/api/endpoints/get__v1__accounts.md` | Plan, verified knowledge, product/API documentation or ERD |
| `.agents/knowledge/api/endpoints/get__v1__accounts__param-accountid.md` | Plan, verified knowledge, product/API documentation or ERD |
| `.agents/knowledge/api/endpoints/patch__v1__accounts__param-accountid.md` | Plan, verified knowledge, product/API documentation or ERD |
| `.agents/knowledge/api/endpoints/patch__v1__accounts__param-accountid__currencies__param-currencyid.md` | Plan, verified knowledge, product/API documentation or ERD |
| `.agents/knowledge/api/endpoints/post__v1__accounts.md` | Plan, verified knowledge, product/API documentation or ERD |
| `.agents/knowledge/api/endpoints/post__v1__accounts__param-accountid__close.md` | Plan, verified knowledge, product/API documentation or ERD |
| `.agents/knowledge/api/endpoints/post__v1__accounts__param-accountid__currencies.md` | Plan, verified knowledge, product/API documentation or ERD |
| `.agents/knowledge/api/endpoints/post__v1__accounts__param-accountid__currencies__param-currencyid__deactivate.md` | Plan, verified knowledge, product/API documentation or ERD |
| `.agents/knowledge/api/endpoints/post__v1__accounts__param-accountid__currencies__param-currencyid__make-primary.md` | Plan, verified knowledge, product/API documentation or ERD |
| `.agents/knowledge/api/endpoints/post__v1__accounts__param-accountid__deactivate.md` | Plan, verified knowledge, product/API documentation or ERD |
| `.agents/knowledge/api/endpoints/post__v1__accounts__param-accountid__reactivate.md` | Plan, verified knowledge, product/API documentation or ERD |
| `.agents/knowledge/architecture/components/backend-workstream-status.md` | Plan, verified knowledge, product/API documentation or ERD |
| `.agents/knowledge/architecture/components/rust-workspace.md` | Plan, verified knowledge, product/API documentation or ERD |
| `.agents/knowledge/data/tables/account-currency.md` | Plan, verified knowledge, product/API documentation or ERD |
| `.agents/knowledge/data/tables/account.md` | Plan, verified knowledge, product/API documentation or ERD |
| `.agents/knowledge/data/tables/financial-transaction.md` | Plan, verified knowledge, product/API documentation or ERD |
| `.agents/knowledge/domains/accounts/rules.md` | Plan, verified knowledge, product/API documentation or ERD |
| `.agents/plans/INDEX.md` | Plan, verified knowledge, product/API documentation or ERD |
| `.agents/plans/be-08-account-currencies-opening-balances.md` | Plan, verified knowledge, product/API documentation or ERD |
| `Cargo.lock` | Planned decimal/time dependencies and SQLx features |
| `Cargo.toml` | Planned decimal/time dependencies and SQLx features |
| `README.md` | Plan, verified knowledge, product/API documentation or ERD |
| `crates/spendsense-app/Cargo.toml` | Planned decimal/time dependencies and SQLx features |
| `crates/spendsense-app/src/account.rs` | Account currency domain/storage/HTTP, contract and regression tests |
| `crates/spendsense-http/Cargo.toml` | Planned decimal/time dependencies and SQLx features |
| `crates/spendsense-http/src/account.rs` | Account currency domain/storage/HTTP, contract and regression tests |
| `crates/spendsense-http/src/auth.rs` | Account currency domain/storage/HTTP, contract and regression tests |
| `crates/spendsense-http/src/docs.rs` | Account currency domain/storage/HTTP, contract and regression tests |
| `crates/spendsense-http/src/lib.rs` | Account currency domain/storage/HTTP, contract and regression tests |
| `crates/spendsense-postgres/Cargo.toml` | Planned decimal/time dependencies and SQLx features |
| `crates/spendsense-postgres/migrations/20261112000000_account_currency.sql` | New account-currency invariants / opening ledger migration |
| `crates/spendsense-postgres/migrations/20261112000001_opening_balance.sql` | New account-currency invariants / opening ledger migration |
| `crates/spendsense-postgres/src/account.rs` | Account currency domain/storage/HTTP, contract and regression tests |
| `crates/spendsense-postgres/tests/accounts.rs` | Account currency domain/storage/HTTP, contract and regression tests |
| `entity-relationship-diagram.mmd` | Plan, verified knowledge, product/API documentation or ERD |
| `spendsense-product-requirements.md` | Plan, verified knowledge, product/API documentation or ERD |

All implementation changes remain within the agreed account/currency/opening-balance boundary. Transaction CRUD/history remains BE-09 and transfers BE-10. No additional implementation is implicitly authorized by this inventory.
