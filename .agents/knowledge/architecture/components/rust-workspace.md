# Rust workspace and crates

Last verified: 2026-10-03

The root [`Cargo.toml`](../../../../Cargo.toml) declares a Cargo workspace with three members under `crates/`. Each member has its own `Cargo.toml` and is a Rust package (commonly called a crate). The root also centralizes the edition, minimum Rust version, license, and shared dependency versions.

- [`spendsense-app`](../../../../crates/spendsense-app/Cargo.toml) holds application ports and use cases without an HTTP or database framework dependency.
- [`spendsense-postgres`](../../../../crates/spendsense-postgres/Cargo.toml) implements the PostgreSQL adapter and owns migrations; it depends on `spendsense-app`.
- [`spendsense-http`](../../../../crates/spendsense-http/Cargo.toml) contains the HTTP adapter and executable entry point; it depends on both other crates.

The folder name `crates/` is an organizational convention here. Cargo uses the paths in the root workspace `members` list and the `path` dependencies in the member manifests; it does not require that directory to be named `crates`. The separate packages make the dependency direction explicit. The [README architecture section](../../../../README.md) describes the intended boundaries.

Within `spendsense-http`, the source tree remains flat. [profile.rs](../../../../crates/spendsense-http/src/profile.rs) and [category.rs](../../../../crates/spendsense-http/src/category.rs) organize handlers around product features; category owns its DTOs, feature router and routed tests. The [central router](../../../../crates/spendsense-http/src/lib.rs) registers profile/health routes and merges the category router before installing shared authentication. There are no feature folders.

The application [category module](../../../../crates/spendsense-app/src/category.rs) defines `CategoryStore`, domain types and `Categories` use cases. The PostgreSQL [category module](../../../../crates/spendsense-postgres/src/category.rs) implements that port without introducing a database dependency into the application crate.

## Current runtime path

The [HTTP executable](../../../../crates/spendsense-http/src/main.rs) reads environment configuration, connects to PostgreSQL, runs SQLx migrations, discovers the OIDC provider and its signing keys, wires the PostgreSQL adapter into `Readiness`, `UserProfiles` and `Categories`, and starts Axum. Startup fails if the database or OIDC setup fails. The [router](../../../../crates/spendsense-http/src/lib.rs) exposes public liveness and database readiness checks public Scalar/OpenAPI documentation, and protected profile/category/reference-data routes. It also assigns a request ID and records HTTP traces. In local mode only, `main` adds a small [profile test page](../../../../dev/profile-test.html) and its public Auth0 configuration endpoint.

For a protected request, [authentication middleware](../../../../crates/spendsense-http/src/auth.rs) validates the Bearer access token through the [OIDC component](../../../../crates/spendsense-http/src/oidc.rs), resolves the issuer and subject to a local user, and provisions an unknown identity from UserInfo. It blocks an incomplete profile from other protected paths. The [profile handlers](../../../../crates/spendsense-http/src/profile.rs) pass completion to the application [`UserProfiles` use case](../../../../crates/spendsense-app/src/identity.rs). The [PostgreSQL adapter](../../../../crates/spendsense-postgres/src/lib.rs) implements the application `IdentityStore`, `CategoryStore` and `DatabaseHealth` ports; profile completion and self Person creation share a database transaction. See the [sign-in flow](../../flows/sign-in-and-profile.md) for the detailed behavior.

The schema is created by [six migrations](../../../../crates/spendsense-postgres/migrations/): baseline, identity, pending profile, Person, shared reference data, and [categories](../../../../crates/spendsense-postgres/migrations/20261003000000_category.sql). The category migration adds `category`, `category_type` and `category_status` with shared seeds and active-name constraints. The router now exposes category management and currency/account-type reference data; accounts/transactions remain absent. See [backend status](backend-workstream-status.md) and [category storage](../../data/tables/category.md).
