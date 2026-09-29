# Environment configuration

Last verified: 2026-09-29

The current API reads all of its application settings from the process environment. It does not load `.env` itself; the [local run instructions](../../../README.md) tell the operator to source it. The [Makefile](../../../Makefile) sources `.env` for `make test` if it exists.

## API startup

[`Config::from_env`](../../../crates/spendsense-http/src/config.rs) requires `DATABASE_URL`, `OIDC_ISSUER`, and `OIDC_AUDIENCE`. The database URL must begin with `postgres://` or `postgresql://`. The issuer must be an HTTPS URL ending in `/`, and the audience must be nonempty. At startup, [`main`](../../../crates/spendsense-http/src/main.rs) connects to PostgreSQL, runs migrations, and fetches OIDC discovery metadata and signing keys. Valid strings alone do not ensure successful startup; both services must be reachable and configured consistently.

The same config code defaults `APP_ENV=local`, `HTTP_BIND=127.0.0.1:3000`, `DATABASE_MAX_CONNECTIONS=10`, and `DATABASE_CONNECT_TIMEOUT_SECS=5`. It accepts `APP_ENV` values `local`, `test`, `staging`, and `production`. The numeric database settings must be positive. [`main`](../../../crates/spendsense-http/src/main.rs) reads `RUST_LOG` through `EnvFilter` and supplies a default tracing filter when it is absent or invalid.

`AUTH0_CLIENT_ID` is optional. When `APP_ENV=local`, [`main`](../../../crates/spendsense-http/src/main.rs) exposes it through `/dev/auth-config.json` to the [local profile test page](../../../dev/profile-test.html); an empty value prevents that page from starting its Auth0 sign-in flow. This value is a public SPA client ID, not a client secret. The API's access-token verification uses the issuer and audience, without a client secret.

## Local tests and deployment

[`TEST_DATABASE_URL`](../../../Makefile) is used by `make test`, which assigns it to `DATABASE_URL` for the Cargo test process. The Makefile has a default test URL. The [SQLx integration test](../../../crates/spendsense-postgres/tests/database.rs) uses `DATABASE_URL` to create a temporary database. Direct `cargo test` uses whatever `DATABASE_URL` is already in the process environment; it does not read `TEST_DATABASE_URL` itself. [CI](../../../.github/workflows/backend.yml) supplies `DATABASE_URL` directly and does not start the API binary.

The [`.env.example`](../../../.env.example) lists all variables explicitly read by the current API, logging setup, and local Makefile test command. [Docker Compose](../../../compose.yaml) provides fixed `POSTGRES_DB`, `POSTGRES_USER`, and `POSTGRES_PASSWORD` values for its PostgreSQL container; those are container settings, not additional API settings. Auth0 also needs an API identifier and, for the local page, a SPA with matching callback URL and web origin; see the [Auth0 setup instructions](../../../README.md). Those provider-side settings are not environment variables in this repository.
