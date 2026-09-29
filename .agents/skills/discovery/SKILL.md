---
name: discovery
description: Investigate a person's question about this repository's current code and update the .agents knowledge base with verified findings. Use for codebase discovery and documentation, not implementation.
---

# Discovery

Answer the person's question from the current codebase and maintain the relevant knowledge pages. Start with the [live index](../../knowledge/INDEX.md) to find existing pages and the [structure guide](../../knowledge/README.md) for naming and page format.

## Knowledge structure

Keep observed facts in `.agents/knowledge/`:

| Location | Save here |
| --- | --- |
| `api/endpoints/` | One page per HTTP method and route; name it with `__` between path segments, such as `get__v1__me__profile.md` |
| `api/` | Rules shared by endpoints, such as response envelopes, authentication, and errors |
| `domains/<domain>/` | Business terms and invariants shared across features |
| `flows/` | Behavior spanning several routes or components |
| `data/tables/` and `data/migrations/` | Persistence structure, constraints, and migration behavior |
| `integrations/<service>/` | External service contracts and failure behavior |
| `architecture/components/` | Component responsibilities and boundaries |
| `operations/` | Environments and runbooks |
| `testing/` | Test setup and verification boundaries |

The top-level `.agents/decisions/` is for decisions that were actually made, `.agents/plans/` for task plans, and `.agents/skills/` for workflows. Do not put observed code behavior in those folders. Create folders only when there is content to save.

1. Check existing knowledge for the topic, then trace the relevant code path. Inspect tests, migrations, and configuration where they affect the answer. Treat plans, requirements, and old knowledge as context; distinguish them from implemented behavior.
2. Give a direct answer supported by specific repository paths. Separate observed behavior from inference and identify meaningful gaps or uncertainty. Do not claim that an absent feature is impossible merely because one search missed it.
3. Create or revise the smallest set of knowledge pages needed to preserve the finding. Put each fact in its primary location and link related pages rather than duplicating it. Follow the structure guide's endpoint filename rules, including parameter names.
4. Add every new topic page to the live `knowledge/INDEX.md` with a short description and direct link. If a section grows too large, create a local `INDEX.md` for that section and link it from the root index. Keep every page reachable through index links; update links when pages move or are removed.
5. Correct stale findings instead of appending contradictory notes. Include a verification date and links to supporting code or tests; do not copy secrets, tokens, or private environment values.
6. Report the answer, the knowledge files changed, and anything that could not be verified.

This workflow updates knowledge, not runtime code. A separate implementation request can authorize code changes; discovery alone does not. If the codebase cannot answer the question, say so and avoid inventing a knowledge entry.
