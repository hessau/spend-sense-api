# POST /v1/categories

Last verified: 2026-10-03

Accepts JSON `{"name":"Food","type":"expense"}`; both fields are required and no other fields are accepted. Creates an active personal category owned by the authenticated caller and returns 201 with one category object in `data`.

The stored name is trimmed and validated. Malformed JSON, missing/wrong-shaped fields and unknown fields return 400 `invalid_json`. Invalid name/type returns 400 `validation_error`. Duplicate active personal name within the caller/type returns 409 `category_name_taken`. A personal category may not repeat the name and type of an **active system** category, which returns 409 `category_name_taken`: from the person's seat a system category is one of their own active categories (requirement 8.11). Other users' names stay free. There is no public system-category creation route.

All requests require Bearer authentication and a complete local profile. The shared [sign-in flow](../../flows/sign-in-and-profile.md) describes provisioning and its provider/storage failures. Missing/invalid bearer credentials return 401 `unauthorized`; incomplete profiles return 403 `profile_required`. Unexpected category storage failures return sanitized 500 `internal_error`.

Success uses `{"data": ...}`. A category object contains `id`, `name`, `type`, `status`, `is_system`; owner IDs, timestamps and transaction counts are omitted. Errors use `{"error":{"code":"...","message":"...","request_id":"..."}}`, plus `fields` for validation errors. The error request ID matches the response's `x-request-id` header.

Sources: [HTTP feature and routed tests](../../../../crates/spendsense-http/src/category.rs), [protected router and bearer tests](../../../../crates/spendsense-http/src/lib.rs), [authentication/profile gate](../../../../crates/spendsense-http/src/auth.rs), [application rules](../../../../crates/spendsense-app/src/category.rs), [adapter](../../../../crates/spendsense-postgres/src/category.rs), [database integration test](../../../../crates/spendsense-postgres/tests/categories.rs). Shared business invariants: [category rules](../../domains/categories/rules.md).
