# POST /v1/accounts/{accountId}/installment-preview

Last verified: 2026-11-15

Authenticated completed-profile read-only preview for an owned active card/currency. Input: currency_id, full decimal-string amount, explicit-offset transaction_date, installment_count (2–120), optional date-only first_billing_date, expected_settings_version. No key is required. Reject invalid precision/count/zero portions (400), foreign/non-card/missing (404), inactive lifecycle, stale settings or untracked/future purchase dates (409).

One repeatable-read snapshot supplies settings/balance. The schedule exactly conserves principal, distributes remainder minor units earliest, and derives monthly dates from the first anchor. Returns purchase_amount in full, settings_version, each scheduled principal/date and derived closing/due dates, plus full-purchase credit impact/nonblocking warnings. Preview installment IDs are null and no ledger/plan/receipt is created. First date defaults to the eligible period closing date and can be delayed.

Sources: [HTTP/serialization tests](../../../../crates/spendsense-http/src/credit_card.rs), [core](../../../../crates/spendsense-app/src/credit_card.rs), [adapter](../../../../crates/spendsense-postgres/src/credit_card.rs), [database tests](../../../../crates/spendsense-postgres/tests/installments.rs). Preview-to-persisted schedule equivalence and absence of writes are verified. Closed-statement membership checks await stage 4.
