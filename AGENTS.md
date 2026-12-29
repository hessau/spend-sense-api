# SpendSense API

Rust API with PostgreSQL for a personal finance app. The frontend is a separate project. This file is a map: keep it under 100 lines and put details in the linked documents.

## Where things are

| Path | What it is |
| --- | --- |
| `crates/spendsense-domain` | Business rules with no database, HTTP or async code. Protected: ask first. Holds the billing dates and the budget figures so far |
| `crates/spendsense-app` | Use cases, the interfaces they need, and the rules that have not moved to the domain yet |
| `crates/spendsense-postgres` | Database adapter and migrations |
| `crates/spendsense-http` | HTTP routes, sign-in and startup |
| [README](README.md) | Setup, configuration and the API contract |
| [How to write a plan](docs/PLANS.md) | When a plan is needed and what goes in it |
| [Plans](docs/exec-plans/) | `active/` for work in progress, `completed/` for finished work |
| [Budget backlog](docs/backlog/budget.md) | Budget features agreed for later, with no plan yet |
| [Knowledge index](.agents/knowledge/INDEX.md) | Verified facts about how the API behaves |

`.agents/plans/` holds older plans, for reference only. If `.agents/skills/` has planning or implementation instructions, `docs/PLANS.md` replaces them: do not write every code edit into a plan before building.

## Before changing code

1. Check [docs/PLANS.md](docs/PLANS.md) to see whether the change needs a plan.
2. If it does, draft it and get the owner's agreement on the intent before writing code.
3. Update the plan while building, and update the knowledge pages when documented behavior changes.

## Ask the owner first

- Changing a business rule, in Rust or SQL
- Adding or changing a database migration
- Changing sign-in or access code (`auth.rs`, `oidc.rs`, `identity.rs`)
- Weakening, skipping or deleting a test
- Changing the checks themselves: workflows, lint settings, `scripts/` or `.githooks/`
- Refactoring that was not part of the agreed work

### Unattended runs

The owner starts one with `/work-unattended`, and is not there to answer. In such a run only, when an agreed task needs something from the list above:

- **Do it without asking, in the simplest way:** business rules and calculations, migrations, sign-in and access code, and refactoring the task cannot do without. Give each its own PR and leave it unmerged for the owner.
- **Still never:** weakening, skipping or deleting a test, or changing the checks themselves. Leave that step undone and write down why.
- **Record it in the PR:** start the description with "Unattended run", and add a "Decisions" section with what was chosen, the alternative, and what changes if the owner disagrees. Put "Look first" on anything from the list above. Lasting decisions also go in the plan's Decision Log.

The stop conditions in "Long runs" still apply. As nobody can answer, leave that step undone and continue with independent ones.

## Checks

Run `./scripts/verify`. It checks typos, formatting, Clippy and the tests that need no database, and says how to fix what failed. It also runs before every push; never skip it with `git push --no-verify`. In a new clone, run `./scripts/setup-hooks` once.

`make test` also runs the database tests. It needs Docker.

Report what you ran and the result. Do not say something works if you did not run it.

## Pull requests

- Keep each one under 800 changed lines (`./scripts/pr-size origin/main`). Split larger work into a stack of about four small PRs, each built on the one before, and say where each one sits.
- When a check asks for a plan, put the plan file's path in the PR description.
- Two agents review every PR. Fix or answer each comment before merging. [How the checks work](scripts/README.md).

## Long runs

When you carry out an agreed plan with several steps by yourself:

- Start on your own branch with `verify` passing. Do one step at a time, with its tests, and commit only when `verify` passes.
- Keep the plan's Progress and Surprises sections current, so another session can continue.
- Finish with `./scripts/verify-full`, then have a second agent review the changes against the plan. Report anything that was not run.
- Stop and ask when the same check fails after three different fixes, when the plan's intent turns out to be wrong, or when you need something from "Ask the owner first" that neither the plan nor "Unattended runs" allows. If nobody can answer, leave that step undone, write down why, and continue only with steps that do not depend on it.

## Code rules

- Target design: hexagonal architecture. Business rules belong in `spendsense-domain`, in one place; the database keeps data integrity only. The code is not fully there yet: some rules still live in SQL functions and triggers.
- Do not add a new copy of a rule. If you find one, report it.
- Dependencies point inward: `http` and `postgres` use `app`, and `app` uses `domain`, never the reverse.
- The frontend depends on this API's contract. Add the new behavior first, and remove the old one only after the frontend has moved.
- Do not add an abstraction before it is needed.
- Money uses an exact decimal type, never a floating-point number.
