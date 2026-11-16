# GET /v1/accounts/{accountId}/installment-plans

Last verified: 2026-11-15

Authenticated completed-profile owned-card plan list, including inactive history. Parent account lookup prevents foreign IDs from appearing as an owned empty list. Optional currency_id and status (active/fully_billed), limit default 50/max 100, offset default 0. Unknown/invalid query fields return 400. Missing/foreign/non-card parent returns 404.

Returns data summaries and pagination(limit,offset,has_more), ordered plan ID descending. Each summary preserves full purchase amount and schedule identity; installment records are retrieved through detail. One read-only snapshot keeps settings/summary reads consistent. Plan status active/fully_billed derives from actual closed items; fully_billed means every portion was billed, not paid.

Sources: [HTTP](../../../../crates/spendsense-http/src/credit_card.rs), [queries](../../../../crates/spendsense-postgres/src/credit_card.rs), [tests](../../../../crates/spendsense-postgres/tests/installments.rs). Ownership, offset/limit behavior and unknown filters are verified.
