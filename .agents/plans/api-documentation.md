# Generated API documentation with Utoipa and Scalar

Status: Complete
Date: 2026-10-03
Code state: detached HEAD at `a3eaff0`. Preserve the existing uncommitted knowledge index edit and new API documentation coverage page from the preceding audit.

## Outcome and acceptance criteria

Generate OpenAPI 3.1 schemas from existing HTTP types and serve Scalar at `/docs` plus JSON at `/openapi.json`.

- Both GET endpoints return 200 without a token, with correct content types and the existing `x-request-id` header.
- Document exactly four API operations: health live/ready GET and profile GET/POST; omit development pages, docs infrastructure and future finance endpoints.
- Profile operations declare HTTP Bearer JWT authentication; health operations remain public.
- Schemas preserve the actual success/error envelopes, nullable output fields, optional completion input fields and omitted error `fields`.
- Examples cover pending/complete profile, completion input/output, health success and representative errors. Explicit response declarations cover middleware and handler failures.
- Browser renders Scalar and sends same-origin health requests. Its authentication input accepts a manually obtained Auth0 access token.
- Existing runtime response serialization, auth, validation and persistence behavior remain unchanged.
- Targeted tests, formatting, Clippy and workspace checks pass; record any unverified browser/Auth0 path honestly.

## Evidence, assumptions and decisions

Verified current code: [router/tests](../../crates/spendsense-http/src/lib.rs), [profile DTOs/tests](../../crates/spendsense-http/src/profile.rs), [errors](../../crates/spendsense-http/src/error.rs), [auth](../../crates/spendsense-http/src/auth.rs), [extractor](../../crates/spendsense-http/src/validation.rs), [business validation](../../crates/spendsense-app/src/identity.rs), [startup](../../crates/spendsense-http/src/main.rs), [CI](../../.github/workflows/backend.yml). Knowledge reviewed: [index](../knowledge/INDEX.md), [coverage](../knowledge/api/documentation-coverage.md), [GET profile](../knowledge/api/endpoints/get__v1__me__profile.md), [POST profile](../knowledge/api/endpoints/post__v1__me__profile.md), [environment](../knowledge/operations/environment.md). The current coverage page's absence-of-OpenAPI finding becomes stale after implementation.

The person selected Utoipa + Scalar. Proposed defaults for review:

1. Utoipa `5.4` plus utoipa-scalar `0.3` with `axum`. This verified pair supports Axum 0.8; both published manifests specify Rust 1.75, below the workspace minimum 1.88. These are compatibility-selected versions, not a claim about newest releases. Sources: [Utoipa manifest](https://docs.rs/crate/utoipa/5.4.0/source/Cargo.toml), [Scalar manifest](https://docs.rs/crate/utoipa-scalar/0.3.0/source/Cargo.toml), [Utoipa API](https://docs.rs/utoipa/5.4.0/utoipa/), [Scalar API](https://docs.rs/utoipa-scalar/0.3.0/utoipa_scalar/).
2. Public docs in every environment through the shared router. No new environment setting. Public documentation does not grant profile access; normal database/OIDC startup dependencies still apply.
3. Scalar's default HTML/CDN assets. No frontend build, subscription or hosted service. Browser internet access is required; offline bundles or pinning a custom frontend template are separate scope.
4. Manual Bearer input; no new OAuth login flow or embedded credentials.
5. Existing Axum router plus explicit Utoipa annotations; no `utoipa-axum` migration. New routes must update both router registration and documentation.
6. Documentation dependencies stay in the HTTP crate. Schema annotations must not tighten actual request validation: saved values win over submitted values.

No blocking decision remains under these defaults. Different environment exposure, dependency majors, asset delivery or authentication UX requires revising this plan before implementation.

## Single change inventory

| Exact path | Action | Stage | Authorized areas |
| --- | --- | --- | --- |
| `Cargo.toml` | Edit | 1 | Workspace documentation dependencies |
| `crates/spendsense-http/Cargo.toml` | Edit | 1 | Inherit those dependencies |
| `Cargo.lock` | Regenerate | 1 | Dependency resolution caused by these additions only |
| `crates/spendsense-http/src/error.rs` | Edit | 1 | Schema derives, optional-fields metadata, crate visibility for error DTOs |
| `crates/spendsense-http/src/profile.rs` | Edit | 1, 2 | DTO schema metadata and endpoint annotations; no handler body edits |
| `crates/spendsense-http/src/lib.rs` | Edit | 1, 2, 3 | Health schema, health annotations, docs module/merge, documentation tests |
| `crates/spendsense-http/src/docs.rs` | Create | 2 | Aggregated schema, Bearer metadata, JSON/Scalar router |
| `README.md` | Edit | 3 | Documentation access, limitations and maintenance |
| `.agents/knowledge/api/documentation-coverage.md` | Revise | 4 | Generated documentation coverage and limits |
| `.agents/knowledge/api/endpoints/get__docs.md` | Create | 4 | Public HTML endpoint and browser dependencies |
| `.agents/knowledge/api/endpoints/get__openapi.json.md` | Create | 4 | Public generated specification endpoint |
| `.agents/knowledge/INDEX.md` | Edit | 4 | Coverage description and endpoint links |
| `.agents/plans/api-documentation.md` | Create/update | Planning/implementation | This plan, status, results and deviations |
| `.agents/plans/INDEX.md` | Edit | Planning/implementation | Plan entry and status |

No migrations, application/database crate code, auth middleware, configuration, startup, development HTML, CI changes or static schema files are authorized.

## Stage 1 — Dependencies and schema types

Outcome: HTTP DTOs generate schemas without changing serialization.

### Code map and preview

| File | Preview | Step |
| --- | --- | --- |
| `Cargo.toml` | `utoipa = "5.4"` | [1.1](#11-dependencies) |
| HTTP `Cargo.toml` | `utoipa.workspace = true` | [1.1](#11-dependencies) |
| `Cargo.lock` | New documentation dependency packages/edges | [1.1](#11-dependencies) |
| `error.rs` | `#[derive(Serialize, utoipa::ToSchema)]` | [1.2](#12-envelope-schemas) |
| `profile.rs` | Schema derives and nullable required output metadata | [1.3](#13-profile-and-health-schemas) |
| `lib.rs` | `HealthStatus` schema derive | [1.3](#13-profile-and-health-schemas) |

### 1.1 Dependencies

Append to `[workspace.dependencies]` in `Cargo.toml`:

```toml
utoipa = "5.4"
utoipa-scalar = { version = "0.3", features = ["axum"] }
```

Append to the HTTP crate's `[dependencies]`:

```toml
utoipa.workspace = true
utoipa-scalar.workspace = true
```

During implementation, run `cargo check -p spendsense-http` to resolve the new dependencies and regenerate `Cargo.lock`. Review its diff for the new packages and required transitive edges only; do not upgrade unrelated packages or handwrite checksums. Exact generated lock entries depend on Cargo resolution and are authorized only for this dependency addition.

Workspace inheritance shares versions. Utoipa's default macros generate metadata at compile time; Scalar's Axum feature supplies its router integration. Neither dependency belongs in the application core.

### 1.2 Envelope schemas

In `error.rs`, change the declarations as shown. Existing fields and `ApiError` logic stay intact:

```diff
-#[derive(Debug, Serialize, PartialEq, Eq)]
+#[derive(Debug, Serialize, PartialEq, Eq, utoipa::ToSchema)]
 pub struct FieldError {
-#[derive(Serialize)]
+#[derive(Serialize, utoipa::ToSchema)]
 pub struct DataEnvelope<T: Serialize> {
-#[derive(Serialize)]
-struct ErrorEnvelope {
+#[derive(Serialize, utoipa::ToSchema)]
+pub(crate) struct ErrorEnvelope {
-#[derive(Serialize)]
-struct ErrorBody {
+#[derive(Serialize, utoipa::ToSchema)]
+pub(crate) struct ErrorBody {
@@
     #[serde(skip_serializing_if = "Vec::is_empty")]
+    #[schema(required = false)]
     fields: Vec<FieldError>,
```

`ToSchema` adds documentation without changing Serde. Generic `DataEnvelope<T>` specializes for each payload. Crate visibility permits sibling modules to document the actual error DTO. Error `fields` remains absent when empty, so its schema must not require it.

### 1.3 Profile and health schemas

Replace just the three DTO declarations in `profile.rs`:

```rust
#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct ProfileResponse {
    /// "needs_profile" when fields are missing; otherwise "complete".
    #[schema(value_type = String)]
    state: &'static str,
    user: UserResponse,
    missing_fields: Vec<&'static str>,
}

#[derive(Serialize, utoipa::ToSchema)]
pub(crate) struct UserResponse {
    id: i64,
    email: String,
    #[schema(required = true)]
    username: Option<String>,
    #[schema(required = true)]
    first_name: Option<String>,
    #[schema(required = true)]
    last_name: Option<String>,
}

/// Supply missing fields only. Stored values win over submitted values.
/// Omitted/null values are accepted in JSON but completion fails if a required
/// field is still absent after merging saved values. Email is provider-owned.
#[derive(Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CompleteProfile {
    /// Missing username: 3–30 ASCII letters, digits, underscores or hyphens.
    username: Option<String>,
    /// Missing name: trimmed, nonblank, no controls, at most 100 Unicode scalar values.
    first_name: Option<String>,
    /// Same validation as first_name when the stored last name is missing.
    last_name: Option<String>,
}
```

In `lib.rs`:

```diff
-#[derive(Serialize)]
+#[derive(Serialize, utoipa::ToSchema)]
 struct HealthStatus {
```

`Option` allows nullable values. Required output properties are nevertheless always emitted, hence explicit `required = true`. Inputs remain optional because the server merges them with saved values. Describe business validation rather than placing unconditional pattern/length restrictions on input. Serde's `deny_unknown_fields` should generate `additionalProperties: false`; stage 3 checks it.

### Verification

- [x] Implement 1.1 and inspect the lockfile additions.
- [x] Implement 1.2 without changing serialization.
- [x] Implement 1.3 with optional input and present nullable output fields.
- [x] `cargo check -p spendsense-http --locked` succeeds.
- [x] Existing `cargo test -p spendsense-http --lib --locked` tests pass.

## Stage 2 — Endpoint contracts and documentation routes

Depends on stage 1. Outcome: generated docs cover actual success/error paths and are served by the existing shared router.

### Code map and preview

| File | Preview | Step |
| --- | --- | --- |
| `lib.rs` | `#[utoipa::path(...)]` for health | [2.1](#21-health-annotations) |
| `profile.rs` | Explicit bodies/statuses and `security(("bearer_auth" = []))` | [2.2](#22-profile-annotations) |
| `docs.rs` | `ApiDoc::openapi()`; `Scalar::with_url("/docs", spec)` | [2.3](#23-documentation-module) |
| `lib.rs` | `mod docs;` and `.merge(docs::router())` | [2.4](#24-router-wiring) |

### 2.1 Health annotations

Insert immediately before `live`:

```rust
#[utoipa::path(
    get, path = "/v1/health/live", tag = "Health",
    responses((status = 200, description = "Process is serving requests",
        body = DataEnvelope<HealthStatus>, example = json!({"data":{"status":"ok"}})))
)]
```

Insert immediately before `ready`:

```rust
#[utoipa::path(
    get, path = "/v1/health/ready", tag = "Health",
    responses(
        (status = 200, description = "Database is available", body = DataEnvelope<HealthStatus>,
            example = json!({"data":{"status":"ready"}})),
        (status = 503, description = "dependency_unavailable: database readiness failed",
            body = crate::error::ErrorEnvelope,
            example = json!({"error":{"code":"dependency_unavailable","message":"Service is not ready","request_id":"00000000-0000-4000-8000-000000000001"}}))
    )
)]
```

These macros describe functions without changing their `async` bodies. Readiness returns `Result`, so both success and failure require documentation. No security declaration means public health operations.

### 2.2 Profile annotations

Insert before `get_profile`:

```rust
/// Provision or retrieve the local profile. First valid use can create a pending account.
/// Existing profiles need no Auth0 UserInfo fetch.
#[utoipa::path(
    get, path = "/v1/me/profile", tag = "Profile",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "Saved pending or complete profile", body = DataEnvelope<ProfileResponse>,
            examples(
                ("pending" = (value = json!({"data":{"state":"needs_profile","user":{"id":42,"email":"alice@example.com","username":null,"first_name":null,"last_name":null},"missing_fields":["username","first_name","last_name"]}}))),
                ("complete" = (value = json!({"data":{"state":"complete","user":{"id":42,"email":"alice@example.com","username":"alice","first_name":"Alice","last_name":"Smith"},"missing_fields":[]}})))
            )),
        (status = 401, description = "unauthorized: missing/invalid token, inactive identity, or mismatched provider subject", body = crate::error::ErrorEnvelope),
        (status = 409, description = "email_conflict: provider email belongs to another account", body = crate::error::ErrorEnvelope),
        (status = 500, description = "internal_error: storage failure; details hidden", body = crate::error::ErrorEnvelope),
        (status = 502, description = "provider_profile_incomplete: missing/invalid provider email; fields identifies email", body = crate::error::ErrorEnvelope),
        (status = 503, description = "dependency_unavailable: identity provider unavailable", body = crate::error::ErrorEnvelope)
    )
)]
```

Insert before `complete_profile`:

```rust
/// Complete missing fields and create the linked self Person. Retries return the saved
/// user. Stored values win, email cannot be submitted, and no redirect is returned.
#[utoipa::path(
    post, path = "/v1/me/profile", tag = "Profile",
    security(("bearer_auth" = [])),
    request_body(content = CompleteProfile, example = json!({"username":"alice","first_name":"Alice","last_name":"Smith"})),
    responses(
        (status = 200, description = "Completed user including idempotent retries", body = DataEnvelope<UserResponse>,
            example = json!({"data":{"id":42,"email":"alice@example.com","username":"alice","first_name":"Alice","last_name":"Smith"}})),
        (status = 400, description = "invalid_json: malformed JSON, wrong content type, or unknown fields; validation_error: missing/invalid values after merging saved fields", body = crate::error::ErrorEnvelope,
            examples(
                ("invalid_json" = (value = json!({"error":{"code":"invalid_json","message":"Request body must be valid JSON","request_id":"00000000-0000-4000-8000-000000000001"}}))),
                ("validation_error" = (value = json!({"error":{"code":"validation_error","message":"Request validation failed","request_id":"00000000-0000-4000-8000-000000000001","fields":[{"field":"username","message":"This field is required"}]}})))
            )),
        (status = 401, description = "unauthorized: missing/invalid token, inactive identity, or mismatched provider subject", body = crate::error::ErrorEnvelope),
        (status = 409, description = "email_conflict during provisioning or username_conflict during completion", body = crate::error::ErrorEnvelope,
            example = json!({"error":{"code":"username_conflict","message":"Username is already in use","request_id":"00000000-0000-4000-8000-000000000001","fields":[{"field":"username","message":"Choose another username"}]}})),
        (status = 500, description = "internal_error: storage failure; details hidden", body = crate::error::ErrorEnvelope),
        (status = 502, description = "provider_profile_incomplete: missing/invalid provider email; fields identifies email", body = crate::error::ErrorEnvelope),
        (status = 503, description = "dependency_unavailable: identity provider unavailable", body = crate::error::ErrorEnvelope)
    )
)]
```

Explicit input metadata handles `ValidatedJson` without altering the extractor. Middleware errors are declared because failures can occur before a handler. Profile routes are exempt from the completion gate, so they must not advertise 403. Fallback 404/405 and future completion-gate behavior appear in the API introduction rather than invented operations.

### 2.3 Documentation module

Create `crates/spendsense-http/src/docs.rs`:

```rust
use axum::{Json, Router, routing::get};
use utoipa::{Modify, OpenApi};
use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa_scalar::{Scalar, Servable};

#[derive(OpenApi)]
#[openapi(
    info(
        title = "SpendSense API", version = "0.1.0",
        description = "All API responses carry a server-generated x-request-id header. JSON successes use data; errors use error with code, message, request_id, and optional fields. Unknown routes return 404 not_found; unsupported methods return 405 method_not_allowed. Profile GET/POST allow pending users; future protected resources enforce 403 profile_required. The API never redirects to onboarding. Use an Auth0 RS256 access token, not an ID token."
    ),
    paths(crate::live, crate::ready, crate::profile::get_profile, crate::profile::complete_profile),
    modifiers(&BearerSecurity),
    tags(
        (name = "Health", description = "Public process/database checks"),
        (name = "Profile", description = "Authenticated provisioning/completion")
    )
)]
struct ApiDoc;

struct BearerSecurity;
impl Modify for BearerSecurity {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "bearer_auth",
            SecurityScheme::Http(HttpBuilder::new()
                .scheme(HttpAuthScheme::Bearer).bearer_format("JWT").build()),
        );
    }
}

pub(crate) fn router<S>() -> Router<S>
where S: Clone + Send + Sync + 'static,
{
    let spec = ApiDoc::openapi();
    let json_spec = spec.clone();
    Router::new()
        .route("/openapi.json", get(move || {
            let spec = json_spec.clone();
            async move { Json(spec) }
        }))
        .merge(Scalar::with_url("/docs", spec))
}
```

`OpenApi` aggregates annotated operations and collects their schemas. `Modify` mutably borrows the document to add auth metadata; this does not enforce auth. The generic state lets this router merge before `with_state`. The closure owns a spec copy and clones it per request. Scalar embeds the same generated document into HTML; JSON is independently available. Omit explicit servers so requests use the current origin. No credentials are inserted into examples.

### 2.4 Router wiring

In `lib.rs`:

```diff
 mod auth;
+mod docs;
@@
         .route("/v1/health/ready", get(ready))
         .merge(extra)
+        .merge(docs::router())
         .fallback(not_found)
```

This mounts docs outside the protected route group but inside existing request-ID/tracing layers. Both router constructors expose docs. The health-only constructor still serves the complete production specification; `main` uses the authenticated constructor. No middleware ordering changes.

### Verification

- [x] Implement 2.1 with distinct health examples and readiness failure.
- [x] Implement 2.2 with exact envelopes, statuses and auth metadata.
- [x] Implement 2.3 aggregation/security/routes.
- [x] Implement 2.4 preserving auth and middleware ordering.
- [x] `cargo test -p spendsense-http --lib --locked` passes.
- [x] Inspect OpenAPI 3.1 document: four operations, resolvable schema references.

## Stage 3 — Contract tests and browser usage

Depends on stage 2. Outcome: catch key schema mistakes and verify usable documentation.

### Code map and preview

| File | Preview | Step |
| --- | --- | --- |
| `lib.rs` tests | Public docs and schema contract HTTP tests | [3.1](#31-router-and-schema-tests) |
| `README.md` | New `API documentation` section | [3.2](#32-usage-and-browser-verification) |

### 3.1 Router and schema tests

Add these tests/helpers inside the existing `lib.rs` test module, reusing its existing mocks and `json` helper:

```rust
#[tokio::test]
async fn documentation_routes_are_public() {
    let app = router_with_auth(
        Arc::new(Readiness::new(Arc::new(TestDatabase(true)))),
        Arc::new(UserProfiles::new(Arc::new(TestIdentities))),
        Arc::new(crate::oidc::test_stub()),
    );
    for path in ["/docs", "/openapi.json"] {
        let response = app.clone().oneshot(
            Request::builder().uri(path).body(Body::empty()).unwrap()
        ).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert!(response.headers().contains_key("x-request-id"));
        let content_type = response.headers()["content-type"].to_str().unwrap().to_owned();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        if path == "/docs" {
            assert!(content_type.starts_with("text/html"));
            let html = std::str::from_utf8(&bytes).unwrap();
            assert!(html.contains("@scalar/api-reference"));
            assert!(html.contains("/v1/me/profile"));
        } else {
            assert!(content_type.starts_with("application/json"));
            let spec: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(spec["info"]["title"], "SpendSense API");
        }
    }
}

fn resolve_schema<'a>(spec: &'a serde_json::Value, schema: &'a serde_json::Value) -> &'a serde_json::Value {
    match schema.get("$ref").and_then(serde_json::Value::as_str) {
        Some(reference) => spec.pointer(reference.strip_prefix('#').unwrap()).unwrap(),
        None => schema,
    }
}

fn assert_local_references(spec: &serde_json::Value, value: &serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            if let Some(reference) = map.get("$ref").and_then(serde_json::Value::as_str) {
                assert!(reference.starts_with("#/"));
                assert!(spec.pointer(&reference[1..]).is_some(), "unresolved {reference}");
            }
            for child in map.values() { assert_local_references(spec, child); }
        }
        serde_json::Value::Array(values) => {
            for child in values { assert_local_references(spec, child); }
        }
        _ => {}
    }
}

#[tokio::test]
async fn documented_contract_matches_current_api() {
    let response = test_router(true).oneshot(
        Request::builder().uri("/openapi.json").body(Body::empty()).unwrap()
    ).await.unwrap();
    let spec = json(response).await;
    assert_eq!(spec["openapi"], "3.1.0");
    assert_local_references(&spec, &spec);
    assert_eq!(spec["paths"].as_object().unwrap().len(), 3);
    let expected = [
        ("/v1/health/live", "get", vec!["200"]),
        ("/v1/health/ready", "get", vec!["200", "503"]),
        ("/v1/me/profile", "get", vec!["200", "401", "409", "500", "502", "503"]),
        ("/v1/me/profile", "post", vec!["200", "400", "401", "409", "500", "502", "503"]),
    ];
    for (path, method, statuses) in expected {
        let operation = &spec["paths"][path][method];
        assert!(operation.is_object());
        let mut actual: Vec<_> = operation["responses"].as_object().unwrap().keys().map(String::as_str).collect();
        actual.sort();
        assert_eq!(actual, statuses);
        if path == "/v1/me/profile" {
            assert_eq!(operation["security"], serde_json::json!([{"bearer_auth":[]}]));
        } else {
            assert!(operation.get("security").is_none_or(|s| s.as_array().is_some_and(Vec::is_empty)));
        }
    }
    let operation_count: usize = spec["paths"].as_object().unwrap().values().map(|item| {
        ["get", "post", "put", "patch", "delete", "head", "options", "trace"].iter()
            .filter(|method| item.get(**method).is_some()).count()
    }).sum();
    assert_eq!(operation_count, 4);
    assert_eq!(spec["components"]["securitySchemes"]["bearer_auth"]["scheme"], "bearer");
    let completion = &spec["components"]["schemas"]["CompleteProfile"];
    assert_eq!(completion["additionalProperties"], false);
    let properties = completion["properties"].as_object().unwrap();
    assert_eq!(properties.len(), 3);
    for field in ["username", "first_name", "last_name"] {
        assert!(properties.contains_key(field));
    }
    assert!(completion.get("required").is_none_or(|r| r.as_array().is_some_and(Vec::is_empty)));
    let user = &spec["components"]["schemas"]["UserResponse"];
    let required = user["required"].as_array().unwrap();
    for field in ["id", "email", "username", "first_name", "last_name"] {
        assert!(required.contains(&serde_json::json!(field)));
    }
    for field in ["username", "first_name", "last_name"] {
        let property = &user["properties"][field];
        assert!(property["type"].as_array().is_some_and(|types| types.contains(&serde_json::json!("null")))
            || property["oneOf"].as_array().is_some_and(|types| types.iter().any(|t| t["type"] == "null")));
    }
    let error = &spec["components"]["schemas"]["ErrorBody"];
    assert!(!error["required"].as_array().unwrap().contains(&serde_json::json!("fields")));
    let get = &spec["paths"]["/v1/me/profile"]["get"]["responses"]["200"]["content"]["application/json"];
    let get_envelope = resolve_schema(&spec, &get["schema"]);
    let profile = resolve_schema(&spec, &get_envelope["properties"]["data"]);
    for field in ["state", "user", "missing_fields"] {
        assert!(profile["properties"].get(field).is_some());
    }
    assert_eq!(get["examples"]["pending"]["value"]["data"]["state"], "needs_profile");
    let post = &spec["paths"]["/v1/me/profile"]["post"]["responses"]["200"]["content"]["application/json"];
    let post_envelope = resolve_schema(&spec, &post["schema"]);
    let post_user = resolve_schema(&spec, &post_envelope["properties"]["data"]);
    assert!(post_user["properties"].get("email").is_some());
    assert!(post_user["properties"].get("state").is_none());
}
```

Tests send real in-process requests, using existing mocks instead of PostgreSQL/Auth0. They verify docs bypass auth while still receiving request IDs, then check documented operations, failures, security, input restrictions and output presence/nullability. Helpers borrow JSON and follow references without depending on generic schema naming. Nullable checks allow common OpenAPI 3.1 representations. Existing serialization/readiness/auth/fallback tests remain the runtime evidence; these tests are not a full JSON Schema validator or a guarantee against all future drift.

### 3.2 Usage and browser verification

Insert in `README.md` immediately before `Local profile test page`:

```markdown
## API documentation

Open `/docs` on the running API to browse Scalar and try requests.
`/openapi.json` serves the generated OpenAPI 3.1 specification. Both routes
are public in every environment; profile requests still require an Auth0
access token. Use the host/port from `HTTP_BIND`, for example
http://127.0.0.1:3000/docs.

Scalar loads UI assets from a CDN, so the browser needs internet access.
Normal database and OIDC startup dependencies still apply. Enter your Bearer
access token using Scalar's authentication input. Obtain it through your
Auth0 client or the existing local profile test page.

Schemas come from HTTP types; endpoint annotations declare success and middleware
errors. New routes must update their annotation, `docs::ApiDoc` registration,
examples, security, and documentation contract test. Generation cannot infer
every business validation rule or middleware failure.
```

Start the API using existing setup. Open `/docs`, check browser console and schema rendering; verify pending/complete examples, errors and completion input. Send liveness/readiness requests and confirm the current origin. Missing-token profile calls return 401. If a disposable development access token is available, supply it and verify GET profile; do not persist credentials. A first profile call may provision an account as the existing API already does. Record unavailable live Auth0 testing explicitly.

### Verification

- [x] Implement 3.1; targeted HTTP library tests pass.
- [x] Implement 3.2 README instructions.
- [x] `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass.
- [x] `make test` passes the existing workspace/database checks.
- [x] Browser renders four operations and examples; same-origin health testing works without JS errors.
- [x] Profile request without token returns 401; valid-token browser check passes or its unavailable verification is recorded.
- [x] Existing readiness 503 and fallback 404/405 tests remain passing.

## Stage 4 — Verified knowledge refresh

Depends on stage 3. Outcome: knowledge reflects implemented documentation and actual verification evidence.

### Code map and preview

| File | Preview | Step |
| --- | --- | --- |
| `api/documentation-coverage.md` | Replace absence-of-docs finding | [4.1](#41-coverage-and-endpoint-pages) |
| `api/endpoints/get__docs.md` | `# GET /docs` | [4.1](#41-coverage-and-endpoint-pages) |
| `api/endpoints/get__openapi.json.md` | `# GET /openapi.json` | [4.1](#41-coverage-and-endpoint-pages) |
| `knowledge/INDEX.md` | Endpoint links | [4.2](#42-index-and-plan-status) |
| Both plan files | Status and verification records | [4.2](#42-index-and-plan-status) |

### 4.1 Coverage and endpoint pages

Replace the coverage page with:

```markdown
# API response documentation coverage

Last verified: YYYY-MM-DD

The API serves [Scalar](endpoints/get__docs.md) and a generated
[OpenAPI document](endpoints/get__openapi.json.md). It covers health GETs and
profile GET/POST with HTTP DTO schemas, profile Bearer security, examples and
operation-specific errors. See [router/tests](../../../crates/spendsense-http/src/lib.rs),
[profile annotations](../../../crates/spendsense-http/src/profile.rs), and
[aggregation](../../../crates/spendsense-http/src/docs.rs).

Registration and error declarations need explicit maintenance. Future finance,
development and documentation infrastructure routes are excluded. Shared 404/405
and request-ID rules are described in the introduction; profile_required is a
future protected-resource rule, not a profile response. Scalar assets require
the CDN. Automated and browser verification results, including unavailable
Auth0 paths, must be recorded accurately here.
```

Create `get__docs.md`:

```markdown
# GET /docs

Last verified: YYYY-MM-DD

Public in every environment; no token or input body. The handler makes no
database query. Returns 200 text/html containing Scalar and the generated
specification, with x-request-id from shared middleware. Browser assets load
from a CDN; HTML success alone does not verify rendering. Profile requests
still require a Bearer access token, obtained outside this UI.
See [module](../../../../crates/spendsense-http/src/docs.rs) and
[router/tests](../../../../crates/spendsense-http/src/lib.rs).
Normal service startup dependencies still apply. Record actual browser
verification and remaining limits. Unsupported methods use shared 405 errors.
```

Create `get__openapi.json.md`:

```markdown
# GET /openapi.json

Last verified: YYYY-MM-DD

Public in every environment; no token or input body. The handler makes no
database query. Returns 200 application/json with OpenAPI 3.1 metadata, four
health/profile operations, generated HTTP schemas and profile Bearer security,
with x-request-id from shared middleware. Uses the same generated specification
as Scalar; excludes docs/development routes and future finance endpoints.
See [module](../../../../crates/spendsense-http/src/docs.rs) and
[router/contract tests](../../../../crates/spendsense-http/src/lib.rs).
Normal service startup dependencies still apply. Record actual test results.
Unsupported methods use shared 405 errors.
```

Replace `YYYY-MM-DD` with the actual verification date and the verification instructions with actual observations/limits. These are evidence substitutions after implementation, not open design questions. Do not claim tests or live auth were exercised when they were not.

### 4.2 Index and plan status

Replace the coverage description and add to knowledge index:

```markdown
- [API response documentation coverage](api/documentation-coverage.md) — Generated schemas, operation coverage and maintenance limits.
- [GET /docs](api/endpoints/get__docs.md) — Public Scalar UI, assets and request testing.
- [GET /openapi.json](api/endpoints/get__openapi.json.md) — Generated specification and contract checks.
```

Add the plan index entry during planning:

```markdown
- [Generated API documentation with Utoipa and Scalar](api-documentation.md) — **Ready for review**; generated HTTP schemas, explicit endpoint/error contracts, public Scalar UI, and verification.
```

During implementation update both plan statuses, checklists and verification notes. Leave unavailable checks visible; mark Complete only when required work is satisfied.

### Verification

- [x] Implement 4.1 with actual dates, evidence and source links.
- [x] Implement 4.2; all pages reachable from the index.
- [x] Remove stale absence-of-OpenAPI findings while preserving maintenance limits.
- [x] Final diff preserves earlier work and stays within the inventory.

## Final review

- [x] Original acceptance criteria match routes, schema, auth metadata, tests and browser evidence.
- [x] No runtime validation, serialization, auth or database behavior changed.
- [x] Errors checked against middleware/extractor instead of inferred solely from return types.
- [x] Knowledge dates/links are accurate; verification limitations remain visible.

Tradeoffs: explicit declarations need upkeep; default CDN assets require internet and may change independently; docs are public in all environments. Offline/pinned assets, OAuth login, new schema validation dependencies or router migration require replanning. Rollback removes the documentation router/module, annotations/schema derives and dependencies, then regenerates Cargo.lock; database behavior is unaffected.

The inventory is the implementation boundary. Record small behavior-preserving deviations; material findings require replanning and the person's agreement before coding.

## Implementation notes

Stage 1: Cargo check and all 16 existing HTTP library tests passed. The `5.4` Cargo requirement resolved compatible Utoipa/utoipa-gen 5.5.0 and Scalar 0.3.0; lockfile review found only three new packages and required dependency edges. Initial sandbox network resolution failed; the approved Cargo fetch succeeded.

Stage 2: all 16 existing HTTP library tests passed with docs routes and endpoint annotations installed. Generated-document inspection will also use the stage 3 contract test. `make test` was attempted but the Docker daemon is unavailable; no database integration result is claimed.

Stage 3: both new tests passed (18 total HTTP tests), verifying public docs access, content types, request IDs, operation/status inventory, references, security and schema presence/nullability. Formatting and workspace Clippy passed. Starting installed Docker Desktop resolved the initial database environment limitation; `make test` then passed 23 tests (4 application, 18 HTTP, 1 PostgreSQL integration), plus doc-test targets. Missing-token profile 401 is verified by router tests. Real-token Auth0 browser verification is unavailable because this checkout has no local environment configuration or disposable access token; no live Auth0 claim is made.

Browser check: temporary verification-only Cargo harness under `/tmp/spendsense-docs-preview` served the real shared router with a mock health adapter at localhost:3087. Scalar loaded from its CDN, rendered all four operations, complete/pending examples, completion input and errors, and exposed the Bearer-token field. Sending liveness/readiness requests through Scalar returned 200 with `ok`/`ready` bodies. Browser console reported no warnings/errors. This verifies current-origin requests and UI behavior, not database-backed production startup. The temporary server is stopped after verification.

Stage 4: revised the coverage page, created the two docs endpoint pages and linked them from the knowledge index. Verified local source links and the final change inventory; preserved earlier knowledge work. All required implementation checks passed; the explicitly permitted unavailable Auth0 check remains recorded above.

### Deviations

| Date | Stage and step | Planned code | Actual code | Reason | Verification |
| --- | --- | --- | --- | --- | --- |
| 2026-10-03 | Stages 2–3 | Plan code layout | rustfmt import ordering and multiline expressions | Formatting-only differences in listed code areas | Formatting, Clippy and tests passed |
| 2026-10-03 | 3.2 verification | Start configured API for browser checks | Temporary `/tmp` harness invoking the real shared router with mocked readiness | No `.env`/live OIDC configuration in this checkout; no application code or dependencies added to the repository | Scalar rendered, health requests returned expected bodies, no console warnings/errors; production startup and valid Auth0 token not claimed |

### Main-checkout integration

Cherry-picked onto `bcea7cf`, preserving its reference-data routes. Resolved the knowledge-index conflict by keeping both sets of entries; supplied the existing mock reference-data dependency to the documentation access test for the newer router signature. These are integration adjustments, with no route/auth behavior changes. The newer currencies/account-types operations are outside the original four-operation documentation scope and remain undocumented in OpenAPI.

Integration verification: using the main checkout’s own build directory, all 26 workspace tests passed (4 application, 20 HTTP, 2 PostgreSQL integration), along with formatting and Clippy. An initial attempt to reuse the older worktree’s target directory picked up stale application artifacts and failed imports; rebuilding in the main target directory resolved this without code changes.
