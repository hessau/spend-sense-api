# GET /v1/categories

Last verified: 2026-10-03

Returns `data` as an array combining shared system categories and only the caller's personal categories. Inactive categories are included by default. Optional `type=income|expense` and `status=active|inactive` query filters combine with owner visibility. Ordering is type, `lower(name)`, system origin descending, then ID. The list is unpaginated.

Unknown/repeated query fields, malformed query extraction, or invalid type/status produce 400 `validation_error`. No writes occur. Frontends can request `status=active&type=expense` (or income) for category selection; transaction-write validation remains a BE-09 dependency.

All requests require Bearer authentication and a complete local profile. The shared [sign-in flow](../../flows/sign-in-and-profile.md) describes provisioning and its provider/storage failures. Missing/invalid bearer credentials return 401 `unauthorized`; incomplete profiles return 403 `profile_required`. Unexpected category storage failures return sanitized 500 `internal_error`.

Success uses `{"data": ...}`. A category object contains `id`, `name`, `type`, `status`, `is_system`; owner IDs, timestamps and transaction counts are omitted. Errors use `{"error":{"code":"...","message":"...","request_id":"..."}}`, plus `fields` for validation errors. The error request ID matches the response's `x-request-id` header.

Sources: [HTTP feature and routed tests](../../../../crates/spendsense-http/src/category.rs), [protected router and bearer tests](../../../../crates/spendsense-http/src/lib.rs), [authentication/profile gate](../../../../crates/spendsense-http/src/auth.rs), [application rules](../../../../crates/spendsense-app/src/category.rs), [adapter](../../../../crates/spendsense-postgres/src/category.rs), [database integration test](../../../../crates/spendsense-postgres/tests/categories.rs). Shared business invariants: [category rules](../../domains/categories/rules.md).
