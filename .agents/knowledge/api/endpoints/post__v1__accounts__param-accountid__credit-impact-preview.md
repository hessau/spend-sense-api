# POST /v1/accounts/{accountId}/credit-impact-preview

Last verified: 2026-11-15

Read-only owned active-card expense preview; authenticated completed profile required. Input: positive currency_id, positive decimal-string amount, optional transaction_id for a live expense on the same card/currency. Actual currency precision is validated. New expense projects balance minus amount; edit projects balance plus old expense minus replacement amount.

Returns account/currency identity, current/projected balances, nullable limit/availability/excess and warnings. Exceeded limits return successful 200 warnings with credit_limit_exceeded and blocking=false. Unconfigured limit yields null calculations and empty warnings. No key/reservation/ledger write occurs. One repeatable-read snapshot covers settings/balance. Foreign/missing/non-card returns 404; lifecycle conflicts 409; invalid input 400.

Planned/billed expense protections await those tables. Sources: [HTTP/routed tests](../../../../crates/spendsense-http/src/credit_card.rs), [adapter](../../../../crates/spendsense-postgres/src/credit_card.rs), [core calculation](../../../../crates/spendsense-app/src/credit_card.rs), [DB tests](../../../../crates/spendsense-postgres/tests/credit_cards.rs). Ownership, exactness, replacement and read-only behavior are tested.
