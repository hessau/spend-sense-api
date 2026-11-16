# GET /v1/statements/{statementId}

Last verified: 2026-11-15

Read one tracked statement including inactive/closed account history. Returns data with exact decimal-string totals, date-only period_start/period_end_exclusive/closing_date/due_date, timezone, version, status and calculated_at. Closed denotes frozen contents, not settlement. Allocated payments and remaining amount derive from saved allocations; payment_status is unpaid, partially_paid or paid for closed bills and null for drafts.

Requires completed-profile bearer authentication. Missing/foreign resources return 404 not_found; invalid path/query/body returns 400; auth/profile failures return 401/403. Errors use the standard request-ID envelope. All queries are owner-scoped. Internal failures return generic 500.

See [card rules](../../domains/credit-cards/rules.md), [HTTP handlers and routed tests](../../../../crates/spendsense-http/src/credit_card.rs), [persistence](../../../../crates/spendsense-postgres/src/credit_card.rs), and [statement tests](../../../../crates/spendsense-postgres/tests/statements.rs). Nine statement integration tests and 40 HTTP tests pass. Frontend/deployed verification remains outstanding; payment/reporting backend integration is implemented.
