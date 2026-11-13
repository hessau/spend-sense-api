# Account rules

Last verified: 2026-11-13

Accounts belong to the authenticated user's self Person, assigned by the server. Create requires an active self Person and selectable transactional/savings type. Missing and foreign resources share 404; reads allow inactive Persons and preserve retired reference metadata. Names/aliases retain BE-07 normalization and length limits; PATCH metadata cannot change ownership, balances or currencies. Closed accounts are terminal/read-only, including all currency changes; repeated closure is idempotent. No balance precondition is added to account closure.

Creation requires distinct currencies, at least one active position and exactly one active primary. Setup/opening changes commit atomically with the account. Additions are active/non-primary; duplicate additions return 409. First addition may create an opening adjustment; reactivation never repeats it. Non-retired reference currencies are required for additions and inactive-to-active transitions. Repeated reactivation of an already active position is a no-op, including when its reference currency has since retired.

Make-primary requires an active position and switches atomically. Deactivate requires another active currency, a non-primary position and zero balance. Switch primary explicitly first. Repeated primary/deactivation/reactivation calls preserve timestamps. Configuration works on inactive accounts. History is never deleted by currency lifecycle operations.

Opening balances are plain decimal strings, range-limited to NUMERIC(19,4), validated against currency decimal places without rounding (insignificant trailing zeros allowed). Optional RFC3339 timestamps include an offset and normalize to UTC; defaults share one server UTC timestamp per operation. Nonzero openings use positive amounts plus increase/decrease direction, description Opening balance and an audit marker. Zero creates no transaction.

Balances sum non-deleted income, expense and directional adjustments independently per account/currency; negative balances are allowed. Account responses include all active/inactive positions. Currency filtering matches active positions but does not trim responses. BE-09 transaction CRUD/history is implemented; ordinary mutations require active self Person/accounts and active old/new positions. Opening entries remain read-only. Deactivation and history edits share parent-account locks, preventing inactive zero-balance positions acquiring a nonzero balance through historical mutation. Transfers remain BE-10. See [transaction rules](../transactions/rules.md).

Sources: [application](../../../../crates/spendsense-app/src/account.rs), [HTTP and routed tests](../../../../crates/spendsense-http/src/account.rs), [adapter](../../../../crates/spendsense-postgres/src/account.rs), [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs). Verification: 34 unit tests and nine PostgreSQL integration tests passed; no live Auth0 tenant was tested.
