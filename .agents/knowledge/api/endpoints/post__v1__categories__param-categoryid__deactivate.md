# POST /v1/categories/{categoryId}/deactivate

Last verified: 2026-10-03

Requires no body; submitted bodies are ignored. Sets a caller-owned category to `inactive` and returns 200 with that category in `data`. Repeating deactivation succeeds and retains the no-op timestamp. ID/owner/type/origin remain unchanged and the row is retained without a deleted marker.

Malformed/nonpositive/overflow IDs return 400 `validation_error`; system rows return 403 `system_category_immutable`; hidden/missing resources return 404 `not_found`. Inactive categories remain visible to management listing but compatibility resolution rejects them for new transaction use.

All requests require Bearer authentication and a complete local profile. The shared [sign-in flow](../../flows/sign-in-and-profile.md) describes provisioning and its provider/storage failures. Missing/invalid bearer credentials return 401 `unauthorized`; incomplete profiles return 403 `profile_required`. Unexpected category storage failures return sanitized 500 `internal_error`.

Success uses `{"data": ...}`. A category object contains `id`, `name`, `type`, `status`, `is_system`; owner IDs, timestamps and transaction counts are omitted. Errors use `{"error":{"code":"...","message":"...","request_id":"..."}}`, plus `fields` for validation errors. The error request ID matches the response's `x-request-id` header.

Sources: [HTTP feature and routed tests](../../../../crates/spendsense-http/src/category.rs), [protected router and bearer tests](../../../../crates/spendsense-http/src/lib.rs), [authentication/profile gate](../../../../crates/spendsense-http/src/auth.rs), [application rules](../../../../crates/spendsense-app/src/category.rs), [adapter](../../../../crates/spendsense-postgres/src/category.rs), [database integration test](../../../../crates/spendsense-postgres/tests/categories.rs). Shared business invariants: [category rules](../../domains/categories/rules.md).
