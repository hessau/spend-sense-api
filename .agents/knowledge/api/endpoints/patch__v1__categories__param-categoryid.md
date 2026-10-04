# PATCH /v1/categories/{categoryId}

Last verified: 2026-10-03

Accepts `{"name":"Groceries"}`, `{"type":"income"}`, or both. At least one nonnull field is required; null is treated as omitted. Active and inactive personal categories can be updated. A single SQL update applies both fields atomically, preserving omitted values. Success returns 200 with one category object in `data`.

Malformed/nonpositive/overflow IDs, invalid name/type or an empty effective update return 400 `validation_error`. Malformed JSON or unknown fields return 400 `invalid_json`. System categories return 403 `system_category_immutable`; hidden/missing resources return 404 `not_found`. If the resulting active name/type collides within the caller's categories, 409 `category_name_taken` leaves both fields unchanged.

Historical transaction type-change guards remain BE-09 work because transaction storage does not exist yet; see the domain boundary.

All requests require Bearer authentication and a complete local profile. The shared [sign-in flow](../../flows/sign-in-and-profile.md) describes provisioning and its provider/storage failures. Missing/invalid bearer credentials return 401 `unauthorized`; incomplete profiles return 403 `profile_required`. Unexpected category storage failures return sanitized 500 `internal_error`.

Success uses `{"data": ...}`. A category object contains `id`, `name`, `type`, `status`, `is_system`; owner IDs, timestamps and transaction counts are omitted. Errors use `{"error":{"code":"...","message":"...","request_id":"..."}}`, plus `fields` for validation errors. The error request ID matches the response's `x-request-id` header.

Sources: [HTTP feature and routed tests](../../../../crates/spendsense-http/src/category.rs), [protected router and bearer tests](../../../../crates/spendsense-http/src/lib.rs), [authentication/profile gate](../../../../crates/spendsense-http/src/auth.rs), [application rules](../../../../crates/spendsense-app/src/category.rs), [adapter](../../../../crates/spendsense-postgres/src/category.rs), [database integration test](../../../../crates/spendsense-postgres/tests/categories.rs). Shared business invariants: [category rules](../../domains/categories/rules.md).
