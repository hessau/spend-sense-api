# GET /v1/statements/{statementId}/items

Last verified: 2026-11-15

Read a bounded bill breakdown: limit default 50/max 100, offset default zero. Returns data, statement_id, statement_version and pagination. Each item identifies purchase and optional installment/plan, full purchase_amount and billed_amount. Draft IDs are null; closed IDs and labels are saved snapshots. Refetch pages if parent versions differ. Totals come from statement detail rather than summing a partial page.

Requires completed-profile bearer authentication. Missing/foreign resources return 404 not_found; invalid path/query/body returns 400; auth/profile failures return 401/403. Errors use the standard request-ID envelope. All queries are owner-scoped. Internal failures return generic 500.

See [card rules](../../domains/credit-cards/rules.md), [HTTP handlers and routed tests](../../../../crates/spendsense-http/src/credit_card.rs), [persistence](../../../../crates/spendsense-postgres/src/credit_card.rs), and [statement tests](../../../../crates/spendsense-postgres/tests/statements.rs). Nine statement integration tests and 40 HTTP tests pass. Frontend/deployed verification remains outstanding; payment/reporting backend integration is implemented.
