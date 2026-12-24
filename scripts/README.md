# Local checks

- `./scripts/verify` runs every fast check: typos, formatting, Clippy and the tests that need no database.
- `./scripts/setup-hooks` makes `verify` run before each push. Run it once after cloning.

Install the spelling checker with `brew install typos-cli`. If it reports a word that is correct, add that word to `_typos.toml` under `[default.extend-words]`.
