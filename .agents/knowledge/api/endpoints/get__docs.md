# GET /docs

Last verified: 2026-10-03

Public in every environment; no token or request body. The handler makes no database query. Returns `200 text/html` containing Scalar and the generated specification, with `x-request-id` from shared middleware. Browser assets load from a CDN. Profile requests still require a Bearer access token obtained outside this UI; no OAuth flow or real token is embedded. Unsupported methods use the shared 405 fallback. Normal service startup dependencies still apply.

See the [documentation module](../../../../crates/spendsense-http/src/docs.rs), [router/access tests](../../../../crates/spendsense-http/src/lib.rs), and [coverage and limits](../documentation-coverage.md). Tests confirmed public access with auth installed, content type, generated content and request ID. Browser verification with a temporary health adapter confirmed rendering, examples, token input and health request testing. Valid Auth0-token requests remain unverified.
