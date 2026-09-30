# Backend workstream status against the MVP requirements

Last verified: 2026-09-30

The implemented backend reaches **BE-02** in [section 14.1 of the product requirements](../../../../spendsense-product-requirements.md). This is a code coverage assessment, not verification of a deployed Auth0 tenant or all deployment environments.

| Requirement | Current code |
| --- | --- |
| BE-01: Application foundation | Implemented: the [HTTP composition root](../../../../crates/spendsense-http/src/main.rs) loads environment configuration, connects to PostgreSQL, runs migrations, initializes OIDC, and starts the server. The [router](../../../../crates/spendsense-http/src/lib.rs) has liveness/readiness routes, request IDs, tracing, and JSON success/error envelopes. [Validation](../../../../crates/spendsense-http/src/validation.rs) and [CI](../../../../.github/workflows/backend.yml) are present. |
| BE-02: OIDC integration and local profiles | Implemented in the backend: [OIDC validation](../../../../crates/spendsense-http/src/oidc.rs) checks JWT signature, issuer, audience, expiration, and subject; [auth middleware](../../../../crates/spendsense-http/src/auth.rs) resolves identities and obtains UserInfo email only for unknown identities; [profile routes](../../../../crates/spendsense-http/src/profile.rs) return and complete the local profile. The [PostgreSQL adapter](../../../../crates/spendsense-postgres/src/lib.rs) atomically provisions users and identities and creates one self Person on profile completion. See the [sign-in flow](../../flows/sign-in-and-profile.md) for details. |
| BE-03: Authorization and ownership enforcement | Not implemented as a milestone. The auth middleware derives the active local user and has a pending-profile gate, but the [router](../../../../crates/spendsense-http/src/lib.rs) registers no people, account, transaction, or transfer resource routes on which to enforce ownership. The required cross-user resource tests are absent. |
| BE-04 onward | No complete finance milestone is implemented. BE-05 has a partial prerequisite: the [Person migration](../../../../crates/spendsense-postgres/migrations/20260929000001_person.sql) and profile completion create the linked self Person, but there are no people management routes. Identity and Person constraints provide only an early subset of BE-12. |

The repository includes a [local profile test page](../../../../dev/profile-test.html), but no frontend application or FE-01 through FE-14 deliverables. The external Auth0 API/SPA registration described in the [setup instructions](../../../../README.md) cannot be confirmed from repository code.

Verification on 2026-09-30: `cargo test --workspace --locked` passed 20 unit tests and one PostgreSQL integration test. The [integration test](../../../../crates/spendsense-postgres/tests/database.rs) exercises migrations, identity concurrency, case-insensitive uniqueness, profile completion, self Person creation, and inactive identities. It does not exercise a live Auth0 tenant or every deployment environment.
