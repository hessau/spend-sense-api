# Local checks

- `./scripts/verify` runs every fast check: typos, formatting, Clippy and the tests that need no database.
- `./scripts/verify-full` runs `verify` and then the slow checks. A check that cannot run is reported as not run, never as passed.
- `./scripts/claude-stop-hook` keeps Claude Code from finishing while `verify` fails. It lets go after three blocks in a row. It works when Claude is opened in this folder, not in a parent folder.
- `./scripts/setup-hooks` makes `verify` run before each push. Run it once after cloning.

Install the spelling checker with `brew install typos-cli`. If it reports a word that is correct, add that word to `_typos.toml` under `[default.extend-words]`.

# Pull request checks

| Check on GitHub | What it does | Blocks the merge |
| --- | --- | --- |
| Checks | Runs `verify` and the slower checks from a clean copy | Yes |
| PR rules | Runs `./scripts/check-pr`: at most 800 changed lines, and a plan for risky changes | Yes |
| Review (quality), Review (breaker) | Two Claude agents comment on the change. Each fails while a problem it found, or an earlier one, is not fixed | Yes |

`./scripts/pr-size origin/main` shows the size of your branch. Lock files, generated files and code moved without edits do not count.

The owner can merge past a failed check from the pull request page. GitHub records it.

## Automatic merging

When all four checks pass, `./scripts/auto-merge` merges a pull request that Claude opened and that adds or edits only low-risk documents: the README and `.agents/knowledge/`, except the business rules in `domains/`. Everything else waits for the owner, including deleted files. `./scripts/auto-merge --low-risk origin/main HEAD` tells whether a branch qualifies.

To hold one back, make it a draft or request changes. To turn this off, disable "Merge low-risk documents" in the repository's Actions tab. `Checks` does not run again on `main` after an automatic merge, because GitHub starts no workflows for merges made with its own token.

## Reviewers

The review agents need a `CLAUDE_CODE_OAUTH_TOKEN` repository secret. Create the token with `claude setup-token`, then store it with `gh secret set CLAUDE_CODE_OAUTH_TOKEN`. Without it the reviews fail and say so.

If a reviewer is wrong, say why in the pull request description and run its check again. It reads the new description.
