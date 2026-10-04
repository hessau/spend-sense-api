# GET /openapi.json

Last verified: 2026-10-03

Public in every environment; no token or request body. The handler makes no database query. Returns `200 application/json` with OpenAPI 3.1 metadata, four health/profile operations, generated HTTP schemas and profile Bearer security, with `x-request-id` from shared middleware. It serves a copy of the same specification embedded by Scalar, excluding docs/development routes and future finance endpoints. Unsupported methods use the shared 405 fallback. Normal service startup dependencies still apply.

See the [documentation module](../../../../crates/spendsense-http/src/docs.rs), [router/contract tests](../../../../crates/spendsense-http/src/lib.rs), and [coverage and limits](../documentation-coverage.md). Tests confirmed public access, content type, request ID, operation/error inventory, references, optional input/error fields, nullable output fields, profile envelopes and authentication metadata. All 18 HTTP tests passed; live Auth0 verification remains unavailable.
