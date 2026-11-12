# API response documentation coverage

Last verified: 2026-11-12

The public Scalar/OpenAPI document covers 15 operations across 12 paths: health live/ready, profile GET/POST, seven account metadata/lifecycle operations and four currency operations. Category and shared reference-data operations remain excluded. Account DTOs document required currencies, decimal strings, optional RFC3339 opening timestamps, complete currency/balance projections and currency filtering. All protected operations declare bearer security and explicit errors.

Tests check operation/path counts, security, response codes, strict inputs, required currencies, string balances and schema references. Verification on 2026-11-12: 34 unit tests and nine PostgreSQL integration tests passed; formatting and workspace Clippy with warnings denied passed. No new live Auth0 or Scalar browser request was verified in BE-08.

Sources: [annotations](../../../crates/spendsense-http/src/account.rs), [aggregation](../../../crates/spendsense-http/src/docs.rs), [contracts](../../../crates/spendsense-http/src/lib.rs).
