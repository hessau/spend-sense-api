# GET /v1/accounts/{accountId}/statements

Last verified: 2026-11-15

List tracked statements, ordered by period descending. Optional currency_id and status (draft/closed); limit defaults to 50, maximum 100; offset defaults to zero. Returns data plus pagination with has_more. Draft statement_total is an estimate; remaining_payment and payment_status are null. GET does not create or close periods.

Requires completed-profile bearer authentication. Missing/foreign resources return 404 not_found; invalid path/query/body returns 400; auth/profile failures return 401/403. Errors use the standard request-ID envelope. All queries are owner-scoped. Internal failures return generic 500.

See [card rules](../../domains/credit-cards/rules.md), [HTTP handlers and routed tests](../../../../crates/spendsense-http/src/credit_card.rs), [persistence](../../../../crates/spendsense-postgres/src/credit_card.rs), and [statement tests](../../../../crates/spendsense-postgres/tests/statements.rs). Nine statement integration tests and 40 HTTP tests pass. Frontend/deployed verification remains outstanding; payment/reporting backend integration is implemented.
