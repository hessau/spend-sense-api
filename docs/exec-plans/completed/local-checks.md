# Local checks before push

**Status:** Done
**Updated:** December 24, 2026

## Purpose

Catch simple mistakes before code leaves the computer. `./scripts/verify` runs the fast checks, and a push is blocked if any of them fail.

## Scope

Included: typos, formatting, Clippy and the tests that need no database. Not included: database tests, which need Docker.

## How we know it works

In a temporary copy of the project, a typo, bad formatting, a lint warning and a broken test each made `verify` fail with a clear message. A real push with a mistake was blocked, and went through once it was fixed.

## Surprises & Discoveries

- The code passed every check before this work, so nothing needed fixing first.
- With little changed, `verify` takes about 7 to 14 seconds.
- The hook checks the files as they are now, not the exact commit being pushed. GitHub checks should cover that.
- The hook can be skipped with `git push --no-verify`, so it is a convenience, not the real gate.

## Decision Log

| Date | Decision | Why | Replaces |
| --- | --- | --- | --- |
| 2026-12-24 | Use plain git hooks instead of a hook manager | One less tool to install | - |
| 2026-12-24 | Pushes that only delete a branch skip the checks | They send no code | - |
| 2026-12-24 | Leave database tests out of the push check | They need Docker and would slow down every push | - |

## Outcomes & Retrospective

Delivered as planned. Next: run the same checks on GitHub and block merging when they fail.
