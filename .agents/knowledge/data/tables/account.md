# Account storage

Last verified: 2026-11-12

Card storage verification: 2026-11-15. The [account adapter](../../../../crates/spendsense-postgres/src/account.rs) joins nullable card settings into a 16-column projection and supports atomic keyed account/currency/settings/receipt creation. Typed snapshot codecs preserve original results; upgrade/concurrent-create tests pass. HTTP card create/settings DTOs are connected. Initial drafts are created atomically and full billing/future/payment obligation checks protect closure; [billing storage](credit-card-billing.md) records latest evidence.

Account retains its BE-07 metadata, person/type foreign keys, status (active/inactive/closed) and audit timestamps. There is no stored balance or opening-balance column.

The adapter scopes access through account.person_id -> person.user_id, excluding deleted account/Person rows. Mutations lock the owned account first, then reread the full projection in a fresh statement after any lock wait. Currency/reference validation, metadata, positions and openings share a transaction. Closed mutations return 409; no-op timestamps are preserved. Reads project currencies and ledger sums in the same SQL statement using a lateral aggregate, keeping one statement snapshot and avoiding separate per-account fetches.

BE-08 adds deferred invariant checks on account insertion and account-currency mutations. Existing metadata-only accounts cause the new migration to fail explicitly; there is no reset/backfill. See [account-currency storage](account-currency.md), [ledger foundation](financial-transaction.md) and [rules](../../domains/accounts/rules.md).

Sources: [application](../../../../crates/spendsense-app/src/account.rs), [HTTP and routed tests](../../../../crates/spendsense-http/src/account.rs), [adapter](../../../../crates/spendsense-postgres/src/account.rs), [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs).
