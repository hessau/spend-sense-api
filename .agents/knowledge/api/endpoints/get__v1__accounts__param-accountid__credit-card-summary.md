# GET /v1/accounts/{accountId}/credit-card-summary

Last verified: 2026-11-15

Optional currency_id must match the card. Returns data with signed_balance, total_debt, card_credit, nullable credit_limit/available_credit/over_limit_amount/is_over_limit, exact unpaid/overdue totals and counts, earliest unpaid next_payment, separate open_statement estimate/breakdown, unbilled principal, unallocated payment amount/count, closing_pending, capabilities and calculated_at. No unpaid closed bill produces null next_payment. Backend derives totals independently of list pages in one repeatable-read snapshot.

Completed-profile bearer authentication and ownership are required. Missing/foreign/non-card or mismatched-currency resources return 404; invalid/unknown queries return 400; auth/profile failures return 401/403; internal failures return generic 500. GET writes nothing and supports inactive/closed history. Money is exact decimal strings, dates are date-only, timestamps include offsets.

Evidence: [handlers/routed tests](../../../../crates/spendsense-http/src/credit_card.rs), [adapter](../../../../crates/spendsense-postgres/src/credit_card.rs), [reporting tests](../../../../crates/spendsense-postgres/tests/credit_card_reporting.rs), [shared API conventions](../credit-card-contracts.md). Six reporting tests and 40 HTTP tests pass; frontend/deployed integration remains unverified.
