# Account rules

Last verified: 2026-11-09

Financial accounts belong to a Person, independently from login profiles. Create resolves the caller's active, current self Person and returns 409 self_person_required if none exists. Clients cannot select/change ownership. Every read/mutation traverses Person.user_id; foreign and missing IDs have the same 404. Reads require a non-deleted Person, but allow an inactive Person for history.

Trimmed names contain 1–150 Unicode scalar values and no remaining control characters. Alias is nullable, at most 50 characters after trimming, and blank becomes null. No name/alias uniqueness is imposed. Create starts active. PATCH accepts name, alias and account_type_id: null/omitted name/type keep their values; omitted alias keeps it, null clears it. Empty effective PATCH fails.

Types must be non-retired transactional/savings choices on create or actual type change. Existing retired types remain readable and may be retained during other metadata edits. Account category is the type grouping, not a transaction category.

Active and inactive accounts can be edited, deactivated, reactivated or closed. Closed is terminal/read-only, repeated closure is idempotent, and other closed mutations return 409 account_closed. No-op updates preserve updated_at. Rows and foreign-key references survive closure; no public DELETE or deleted_at mutation exists. Mutations lock the account row to serialize PATCHes and prevent reopening after closure.

List includes all statuses unless filtered by category, account_type_id or status, with lower(name)/ID ordering and no pagination. Responses contain metadata only. Currency filtering/setup, primary currency, opening adjustments and ledger balances await BE-08/09. Metadata-only accounts need an explicit BE-08 upgrade policy. No zero-balance close precondition exists in this increment.

Sources: [application](../../../../crates/spendsense-app/src/account.rs), [HTTP and routed tests](../../../../crates/spendsense-http/src/account.rs), [adapter](../../../../crates/spendsense-postgres/src/account.rs), [database tests](../../../../crates/spendsense-postgres/tests/accounts.rs). Verification results and runtime limits are recorded in the [implementation plan](../../../plans/be-07-account-management.md). No live Auth0 tenant was verified.
