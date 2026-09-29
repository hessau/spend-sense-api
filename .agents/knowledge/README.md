# Codebase knowledge

This guide defines the knowledge structure. Use [INDEX.md](INDEX.md) to find actual pages. Create topic pages as questions reveal a need; do not create empty category folders. Keep each fact in one primary page and link to it from related pages.

## Where findings belong

| Path | Contents |
| --- | --- |
| `api/endpoints/` | One file per HTTP method and route, with exact request and response behavior |
| `api/` | Shared API conventions, envelopes, authentication rules, and error formats |
| `domains/<domain>/` | Business terms, invariants, and rules shared by multiple routes |
| `flows/` | Sequences spanning routes or components, such as sign-in and onboarding |
| `data/tables/` | Table purpose, constraints, ownership, and relationships |
| `data/migrations/` | Migration behavior that needs explanation beyond the SQL |
| `integrations/<service>/` | External service contracts, configuration, and failure behavior |
| `architecture/components/` | Component responsibilities and dependency boundaries |
| `operations/` | Environment setup and operational procedures |
| `testing/` | Test setup, coverage boundaries, and verification procedures |

## Endpoint filenames

Keep endpoint files directly in `api/endpoints/`. Lowercase the HTTP method, remove the leading slash, and join path segments with `__`. Write a path parameter `{id}` as `param-id`. Do not include query strings in filenames.

Examples:

- `GET /v1/me/profile` → `api/endpoints/get__v1__me__profile.md`
- `POST /v1/me/profile` → `api/endpoints/post__v1__me__profile.md`
- `GET /v1/transactions/{id}` → `api/endpoints/get__v1__transactions__param-id.md`

The document heading must show the exact HTTP method and route, including parameter names. If two routes would produce the same filename, use a more explicit parameter token and record the mapping here.

## Page standard

Use a descriptive heading, a `Last verified: YYYY-MM-DD` line, concise findings, and links to the code, tests, configuration, or migrations that support them. State uncertainty and limits explicitly. Endpoint pages should cover purpose, access requirements, input, output, errors, and side effects when applicable. Link to domain or integration pages for shared rules instead of copying them.

Update [INDEX.md](INDEX.md) with links to pages as they are added. Existing `.codex/knowledge` documents may provide context, but verify their claims against current code before incorporating them here.
