# Implementation plans

Plans created with the [planning skill](../skills/planning/SKILL.md) are listed here. Each entry should link to the plan, show its status, and give a one-line purpose.

- [Generated API documentation with Utoipa and Scalar](api-documentation.md) — **Complete**; generated HTTP schemas, explicit endpoint/error contracts, public Scalar UI, and verification. Live Auth0 browser testing remains unverified.

- [Automatic account provisioning and linked Person creation](automatic-account-provisioning.md) — **In progress**; first-request local account creation, per-request completion gate, existing POST profile completion, and one linked self Person. The API returns JSON and leaves navigation to the frontend.

- [BE-06: Category management](be-06-category-management.md) — **Complete**; shared seeds, owner-scoped personal categories, name and type edits, lifecycle, active-name uniqueness, compatibility resolver, and verification. Transaction integration remains a BE-09 dependency.
- [BE-04 authenticated reference data](be-04-reference-data.md) — **Complete**; migration-managed MXN/USD/EUR and two account types behind the existing completed-profile guard, without taking on BE-03 ownership enforcement. Live Auth0 request verification remains open.
