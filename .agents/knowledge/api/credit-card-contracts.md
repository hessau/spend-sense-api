# Shared credit card API contracts

Last verified: 2026-11-17

The live /openapi.json schemas and [22 checked frontend examples](../../../docs/fixtures/credit-card-contracts.json) define wire fields. Examples are independent mocked scenarios with illustrative IDs; discover real account types, categories and currencies rather than hardcoding example IDs. [Product/frontend guide](../../../docs/proposals/credit-card-installments.md) explains the intended screens and refresh behavior.

All card operations require completed-profile bearer authentication and owner scope. Missing/foreign/non-card resources share 404. A summary/forecast currency different from the card's currency returns 404. Money is an exact decimal string; billing dates are YYYY-MM-DD in the card timezone, ledger timestamps include offsets, forecast months are YYYY-MM. List pages default to 50/max 100 with offset and has_more; totals never depend on page size. Forecast is a complete bounded month window with has_more for later unbilled principal.

Settings PATCH and installment preview/create use expected settings versions. Closing uses the reviewed statement version and returns 409 statement_version_conflict if sources changed; retrying an already closed bill returns it. Item pages identify statement_version so clients can detect mixed-version pagination. Draft item IDs are null; source IDs remain stable. Closed items retain saved labels/amounts.

Card creation, purchases, combined payments and allocation require durable idempotency keys in their documented scopes. Identical retries return original financial results; changed intent conflicts. Refetch current balances/status after replay. No acknowledgement field is needed to record an over-limit purchase: warnings are successful, nonblocking output. Frontend shows the projected excess with Go back / Record anyway, refreshes preview when credit inputs change, and sends no save when cancelled.

Summary next_payment is the earliest unpaid closed bill, including overdue obligations. It is independent of open_statement, whose total is an estimate and whose payment status/remainder are null. Debt includes future principal. No configured limit yields null credit_limit/available_credit/over_limit_amount/is_over_limit, not zero. Closed bills derive payment status from allocations; closed is not synonymous with paid.

Capabilities contain allowed and blocked_reason. Summary describes card-level actions; statement capabilities describe close/payment/allocation for that bill. Initial calendar edits are always blocked; inactive/closed cards expose lifecycle reasons. Servers still revalidate at write time. Purchase financial edit/delete restrictions return installment_purchase_immutable or billed_purchase_immutable; allocated transfer mutations return payment_allocation_conflict. Refund/import/rescheduling routes are absent by design.

Evidence: [HTTP DTOs/routed tests](../../../crates/spendsense-http/src/credit_card.rs), [generated documentation](../../../crates/spendsense-http/src/docs.rs), [card rules](../domains/credit-cards/rules.md), [purchase-to-payment flow](../flows/credit-card-purchase-to-payment.md). Current generated OpenAPI has 42 operations across 32 paths; category/reference endpoints retain separate README contracts. Authenticated local frontend integration passed; production deployment was not performed.

## Frontend integration update — 2026-11-16

POST statements/{statementId}/payment-preview now provides same-currency source/card balance effects and intended allocation in one repeatable-read read-only snapshot. It requires no idempotency key, creates no receipts/financial writes, and reserves nothing; actual payment revalidates under existing locks. See the [endpoint](endpoints/post__v1__statements__param-statementid__payment-preview.md).

The frontend normalizes these published fields, consumes embedded schedules, preserves nullable draft/version data and distinguishes durable financial retries from settings version reconciliation. It uses authoritative obligation totals rather than assuming one page contains all unpaid bills. Unsupported date filters and card corrections/metadata saving remain unavailable. Local contract/database tests and authenticated desktop/mobile acceptance pass; production deployment remains separate. The [meta integration record](../../../../.agents/knowledge/integrations/credit-card-frontend-backend.md) tracks the cross-repository flow.

## Authenticated local acceptance — 2026-11-16

Genuine Auth0 sessions against the isolated current API/frontend passed desktop/mobile card purchase, closure, partial/final payment and allocation journeys, independent financial reads and real owner isolation checks. Limit unknown-outcome/authentication recovery and connected accessibility/keyboard checks also passed. The disposable dataset was backed up/restored with matching table/sequence fingerprints and valid complete receipts. Temporary resources/credentials were cleaned up; production deployment was not performed. See the [current integration evidence](../../../../SpendSense/docs/validation/credit-card-frontend.md) for the exact scope.

## Due rules — 2026-11-17

New credit_card_settings input sends closing_day, billing_timezone, optional credit_limit and exactly one `due_rule`: `{"type":"days_after_close","days":15}` or `{"type":"day_of_month","day":5,"month_offset":1}`. Legacy offset-only `due_days_after_close` requests remain accepted and canonicalize identically for retry comparison. Sending both representations or neither is invalid; explicit null and unknown variant fields are rejected. Rules are validated before persistence, including all-month validity for same-month rules.

Responses include due_rule and retain due_days_after_close as an integer for offset mode or null for fixed mode. Settings PATCH remains limit-only. Existing financial amounts, concrete statement dates and owner scopes are unchanged. OpenAPI and 22 copied fixtures match actual DTO serialization. The new fixed settings fixture is a serialized DTO; PostgreSQL tests independently prove its persistence semantics. See [billing storage](../data/tables/credit-card-billing.md) and [domain rules](../domains/credit-cards/rules.md).
