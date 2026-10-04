# GET /v1/currencies

Last verified: 2026-09-30

Returns active shared currency options with no request body or query parameters. Requires an API Bearer access token, active local identity, and completed local profile. The response is `200` with `data` as a code-ordered array of `{id,name,code,decimal_places}`. Initial codes are EUR, MXN, and USD, each with decimal places 2. The route has no side effect and accepts no `userId`.

Missing or invalid tokens and inactive identities return 401; a pending profile returns JSON `403 profile_required`; database failure returns generic 500 with request ID. See the [router](../../../../crates/spendsense-http/src/lib.rs), [middleware](../../../../crates/spendsense-http/src/auth.rs), [handler and unit tests](../../../../crates/spendsense-http/src/reference_data.rs), [query](../../../../crates/spendsense-postgres/src/lib.rs), and [seed migration](../../../../crates/spendsense-postgres/migrations/20260930000000_reference_data.sql). The route and handler tests do not constitute a live Auth0 round trip; that manual check remains open.
