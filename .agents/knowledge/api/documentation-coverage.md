# API response documentation coverage

Last verified: 2026-11-09

The API serves [Scalar](endpoints/get__docs.md) and a generated [OpenAPI document](endpoints/get__openapi.json.md). It covers health live/ready GET, profile GET/POST and seven account operations with schemas derived from HTTP DTOs, Bearer security on protected operations and explicit errors. See [router and contract tests](../../../crates/spendsense-http/src/lib.rs), [profile annotations](../../../crates/spendsense-http/src/profile.rs), [account annotations](../../../crates/spendsense-http/src/account.rs), [error schemas](../../../crates/spendsense-http/src/error.rs), and [aggregation](../../../crates/spendsense-http/src/docs.rs).

Utoipa 5.5.0 and utoipa-scalar 0.3.0 are resolved in the lockfile. Registration and middleware errors require explicit maintenance. Development pages, documentation infrastructure and the currently implemented reference-data/category endpoints are excluded. Shared 404/405 and request-ID rules appear in the introduction; `profile_required` applies to guarded category/reference-data resources, while the profile route remains available to pending users. Scalar assets load from a CDN.

All 18 HTTP tests and 4 application tests passed; formatting and workspace Clippy passed. Contract tests check operation/status inventory, references, security, unknown fields, optional inputs, present nullable output fields, optional error fields and GET/POST envelope differences. Browser verification used the shared health/docs router with a temporary mock health adapter: Scalar rendered the operations, pending/complete examples and request fields, exposed Bearer input, and successfully sent same-origin health requests without console warnings/errors.

This browser check used mocked readiness rather than live PostgreSQL. After starting the installed Docker Desktop, `make test` passed all 23 tests, including the PostgreSQL integration test. This checkout has no local `.env` or disposable access token, so live Auth0 verification remains unavailable.

Integration into main at `bcea7cf` preserves newer GET `/v1/currencies` and GET `/v1/account-types` routes. These two operations are not included in this specification; this increment documents the four operations agreed in the original plan. The documentation access test supplies the main router’s required reference-data dependency.

Main-checkout integration verification passed all 26 workspace tests, formatting and Clippy using its own target directory.

BE-06 integration preserves the same four documented health/profile operations. Five category-management routes are implemented but not included in this specification. The public documentation test supplies category and reference-data services; the combined workspace passed 28 unit tests and three PostgreSQL integration tests, formatting and Clippy.

BE-07 extends generated documentation with seven bearer-protected account operations across five paths: collection GET/POST, detail GET/PATCH, and deactivate/reactivate/close POST. The combined specification has 11 operations across eight paths; original health/profile contracts are preserved. Account DTOs document strict inputs, nullable alias, terminal closure, type filtering and metadata-only scope. Currency/category reference-data routes remain excluded. Sources: [annotations](../../../crates/spendsense-http/src/account.rs), [aggregation](../../../crates/spendsense-http/src/docs.rs), [contract tests](../../../crates/spendsense-http/src/lib.rs). Verification results and limits: [plan](../../plans/be-07-account-management.md). Earlier coverage counts in this page describe prior increments.
