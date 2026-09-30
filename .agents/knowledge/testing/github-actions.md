# GitHub Actions checks

Last verified: 2026-09-30

The [backend workflow](../../../.github/workflows/backend.yml) is the only file currently under `.github/`. GitHub Actions reads it on pushes and pull requests. Its Ubuntu job starts PostgreSQL 16, sets `DATABASE_URL` to the test database, and runs `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, and `cargo test --workspace --locked`.

The workflow is for automated repository checks; the application does not read `.github/` at runtime. Local equivalents are documented in the [README](../../../README.md), with `make test` handling local PostgreSQL setup through the [Makefile](../../../Makefile). Removing the workflow would remove these configured GitHub checks, but would not prevent local builds or tests.

At verification time, `.github/` was untracked in the local Git checkout. The repository contents alone do not establish whether this workflow has run on GitHub or is required by any branch protection rule.
