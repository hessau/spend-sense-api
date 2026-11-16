# Implementation plans

Plans created with the [planning skill](../skills/planning/SKILL.md) are listed here. Each entry should link to the plan, show its status, and give a one-line purpose.

- [Credit cards, installments, statements, and payment tracking](credit-card-installments.md) — **Complete (backend and contract handoff)**; settings/limits, full-price installments, immutable bills, payments/allocations, actual-obligation summary and due-month forecast. Verified 2026-11-15 with 126 backend tests, Clippy/formatting, 20 checked fixtures and 45-scenario evidence mapping. Frontend/deployed integration remains external.

- [BE-07: Account management](be-07-account-management.md) — **Complete (metadata/lifecycle increment)**; self-Person ownership, transactional/savings/type/status filters, seven protected operations and terminal closure. Verified 2026-11-09 with 32 unit tests, six database tests, formatting and Clippy. Currencies/balances remain BE-08/09 dependencies; live Auth0/new Scalar browser checks are unverified.

- [Generated API documentation with Utoipa and Scalar](api-documentation.md) — **Complete**; generated HTTP schemas, explicit endpoint/error contracts, public Scalar UI, and verification. Live Auth0 browser testing remains unverified.

- [Automatic account provisioning and linked Person creation](automatic-account-provisioning.md) — **In progress**; first-request local account creation, per-request completion gate, existing POST profile completion, and one linked self Person. The API returns JSON and leaves navigation to the frontend.

- [BE-06: Category management](be-06-category-management.md) — **Complete**; shared seeds, owner-scoped personal categories, name and type edits, lifecycle, active-name uniqueness, compatibility resolver, and verification. Transaction integration remains a BE-09 dependency.
- [BE-04 authenticated reference data](be-04-reference-data.md) — **Complete**; migration-managed MXN/USD/EUR and two account types behind the existing completed-profile guard, without taking on BE-03 ownership enforcement. Live Auth0 request verification remains open.

- [BE-08: Account currencies and opening balances](be-08-account-currencies-opening-balances.md) — **Complete**; required currency setup, primary/lifecycle invariants, atomic opening adjustments and exact balances. Verified 2026-11-12 with 34 unit tests, nine PostgreSQL integration tests, formatting and Clippy.

- [BE-09: Income, expense, and adjustment transactions](be-09-transactions.md) — **Complete**; five protected CRUD/history operations, exact signed ledger effects, durable create receipts and category history protection. Verified 2026-11-13: 39 unit tests, 20 PostgreSQL integration tests, formatting and all-target Clippy. Live Auth0/frontend deployment remains unverified.
