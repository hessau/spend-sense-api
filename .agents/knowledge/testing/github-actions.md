# GitHub Actions checks

Last verified: 2026-12-26

Four workflows in [.github/workflows](../../../.github/workflows) run on GitHub:

| Workflow | What it does | Needed to merge |
| --- | --- | --- |
| [Checks](../../../.github/workflows/backend.yml) | Starts PostgreSQL 16, sets `DATABASE_URL` to the test database, runs `./scripts/verify`, then runs `cargo test --workspace --locked --test '*'`. Runs on pull requests and on pushes to `main`. | Yes |
| [PR rules](../../../.github/workflows/pr-rules.yml) | Runs `./scripts/check-pr` for the size limit and the plan | Yes |
| [Agent review](../../../.github/workflows/review.yml) | Two Claude agents review the change | Yes, both |
| [Merge low-risk documents](../../../.github/workflows/auto-merge.yml) | Merges Claude's own low-risk document changes when the checks above pass | No |

The ruleset on `main` makes the checks required. It is a GitHub setting, so the repository does not show it. The [checks guide](../../../scripts/README.md) explains each check and how to turn automatic merging off.

The application does not read `.github/` at runtime. The same fast checks run locally with `./scripts/verify`, and `make test` handles the local PostgreSQL setup through the [Makefile](../../../Makefile).
