# GET /v1/accounts/{accountId}/installment-forecast

Last verified: 2026-11-15

Optional currency_id, from_month (strict YYYY-MM; default current card-local month) and months (1–24; default 12). Returns data containing every requested month, zero months included, scheduled_principal/count, bills with exact period/closing/due dates and optional existing statement ID, and has_more for later unbilled commitments. Groups by due month; two periods may share a month. Excludes closed portions, unknown purchases and prepayment netting. Calendar dates use the immutable card rules.

Completed-profile bearer authentication and ownership are required. Missing/foreign/non-card or mismatched-currency resources return 404; invalid/unknown queries return 400; auth/profile failures return 401/403; internal failures return generic 500. GET writes nothing and supports inactive/closed history. Money is exact decimal strings, dates are date-only, timestamps include offsets.

Evidence: [handlers/routed tests](../../../../crates/spendsense-http/src/credit_card.rs), [adapter](../../../../crates/spendsense-postgres/src/credit_card.rs), [reporting tests](../../../../crates/spendsense-postgres/tests/credit_card_reporting.rs), [shared API conventions](../credit-card-contracts.md). Six reporting tests and 40 HTTP tests pass; frontend/deployed integration remains unverified.
