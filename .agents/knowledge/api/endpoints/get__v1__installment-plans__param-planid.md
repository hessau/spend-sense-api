# GET /v1/installment-plans/{planId}

Last verified: 2026-11-15

Requires authenticated completed profile and an owned plan. Invalid ID returns 400; missing/foreign returns 404. Reads preserve inactive/closed account history. Returns plan/purchase/account/currency identity, full purchase amount, current source description, billing status/count/first date and installment records with saved IDs, principal/date and derived closing/due dates.

A repeatable-read snapshot covers source/settings/schedule. Monthly due dates use the immutable card calendar. No paid flag is inferred from schedule generation. Status active/fully_billed and each billed_statement_id derive from closed items. These billing links do not imply payment settlement.

Sources: [HTTP](../../../../crates/spendsense-http/src/credit_card.rs), [adapter](../../../../crates/spendsense-postgres/src/credit_card.rs), [tests](../../../../crates/spendsense-postgres/tests/installments.rs). Owned/foreign/inactive reads and exact schedule fields are tested.
