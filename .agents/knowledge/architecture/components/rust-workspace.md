# Rust workspace and crates

Last verified: 2026-09-30

The root [`Cargo.toml`](../../../../Cargo.toml) declares a Cargo workspace with three members under `crates/`. Each member has its own `Cargo.toml` and is a Rust package (commonly called a crate). The root also centralizes the edition, minimum Rust version, license, and shared dependency versions.

- [`spendsense-app`](../../../../crates/spendsense-app/Cargo.toml) holds application ports and use cases without an HTTP or database framework dependency.
- [`spendsense-postgres`](../../../../crates/spendsense-postgres/Cargo.toml) implements the PostgreSQL adapter and owns migrations; it depends on `spendsense-app`.
- [`spendsense-http`](../../../../crates/spendsense-http/Cargo.toml) contains the HTTP adapter and executable entry point; it depends on both other crates.

The folder name `crates/` is an organizational convention here. Cargo uses the paths in the root workspace `members` list and the `path` dependencies in the member manifests; it does not require that directory to be named `crates`. The separate packages make the dependency direction explicit. The [README architecture section](../../../../README.md) describes the intended boundaries.

Within `spendsense-http`, the [source tree](../../../../crates/spendsense-http/src/) is flat: `auth.rs`, `config.rs`, `error.rs`, `lib.rs`, `main.rs`, `oidc.rs`, `profile.rs`, and `validation.rs` sit directly under `src/`. These modules separate technical responsibilities, while `profile.rs` is the only route file organized around a product feature. The [central router](../../../../crates/spendsense-http/src/lib.rs) registers the profile and health routes directly. Thus the workspace has crate-level dependency boundaries, but the HTTP crate is not currently organized into feature folders or feature-owned routers, DTOs, and tests.

## Current runtime path

The [HTTP executable](../../../../crates/spendsense-http/src/main.rs) reads environment configuration, connects to PostgreSQL, runs SQLx migrations, discovers the OIDC provider and its signing keys, wires the PostgreSQL adapter into `Readiness` and `UserProfiles`, and starts Axum. Startup fails if the database or OIDC setup fails. The [router](../../../../crates/spendsense-http/src/lib.rs) exposes public liveness and database readiness checks and a protected profile route. It also assigns a request ID and records HTTP traces. In local mode only, `main` adds a small [profile test page](../../../../dev/profile-test.html) and its public Auth0 configuration endpoint.

For a protected request, [authentication middleware](../../../../crates/spendsense-http/src/auth.rs) validates the Bearer access token through the [OIDC component](../../../../crates/spendsense-http/src/oidc.rs), resolves the issuer and subject to a local user, and provisions an unknown identity from UserInfo. It blocks an incomplete profile from other protected paths. The [profile handlers](../../../../crates/spendsense-http/src/profile.rs) pass completion to the application [`UserProfiles` use case](../../../../crates/spendsense-app/src/identity.rs). The [PostgreSQL adapter](../../../../crates/spendsense-postgres/src/lib.rs) implements the application `IdentityStore` and `DatabaseHealth` ports; profile completion and self Person creation share a database transaction. See the [sign-in flow](../../flows/sign-in-and-profile.md) for the detailed behavior.

The current database schema is created by [four migrations](../../../../crates/spendsense-postgres/migrations/): a baseline, identity tables (`app_user` and `user_identity`), pending-profile fields, and `person` plus `person_status`. The [router](../../../../crates/spendsense-http/src/lib.rs) currently registers no finance resource endpoints. The [backend status page](backend-workstream-status.md) distinguishes this implemented scope from later MVP requirements.
