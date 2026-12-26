# POST /v1/billing-schedule-preview

Last verified: 2026-12-26

Authenticated completed-profile read-only preview of a card schedule before the card exists. Input: closing_date (date-only, YYYY-MM-DD) and due_rule, the same object used by the card settings. No account, currency or key is needed, and nothing is stored.

Returns closing_day (the day of closing_date), the due_rule, and cycles: three consecutive closing and due dates, starting with closing_date. Closing days beyond a short month use its final day and recover in the next month.

A date that does not exist, or a rule that is invalid for that closing day, returns 400 validation_error with the field `closing_date` or `due_rule`. The `due_rule` message says what is allowed, so a form can show it as it is. An unknown field or rule type returns 400 invalid_json.

Sources: [HTTP handler and tests](../../../../crates/spendsense-http/src/credit_card.rs), [billing rules](../../../../crates/spendsense-domain/src/billing.rs).
