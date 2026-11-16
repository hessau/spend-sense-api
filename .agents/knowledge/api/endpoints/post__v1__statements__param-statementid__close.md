# POST /v1/statements/{statementId}/close

Last verified: 2026-11-15

Accepts strict JSON { "expected_version": 3 } with positive version. After the entire local closing day, atomically snapshots eligible sources, closes the statement and creates only its immediate successor. Stale draft versions return 409 statement_version_conflict; early close returns 409 statement_not_ready. Already-closed retries return the closed statement even with an old positive version. Inactive card obligations may be closed. GET never performs this write.

Requires completed-profile bearer authentication. Missing/foreign resources return 404 not_found; invalid path/query/body returns 400; auth/profile failures return 401/403. Errors use the standard request-ID envelope. All queries are owner-scoped. Internal failures return generic 500.

See [card rules](../../domains/credit-cards/rules.md), [HTTP handlers and routed tests](../../../../crates/spendsense-http/src/credit_card.rs), [persistence](../../../../crates/spendsense-postgres/src/credit_card.rs), and [statement tests](../../../../crates/spendsense-postgres/tests/statements.rs). Nine statement integration tests and 40 HTTP tests pass. Frontend/deployed verification remains outstanding; payment/reporting backend integration is implemented.
