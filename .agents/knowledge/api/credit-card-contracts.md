# Shared credit card API contracts

Last verified: 2026-11-15

The live /openapi.json schemas and [20 checked frontend examples](../../../docs/fixtures/credit-card-contracts.json) define wire fields. Examples are independent mocked scenarios with illustrative IDs; discover real account types, categories and currencies rather than hardcoding example IDs. [Product/frontend guide](../../../docs/proposals/credit-card-installments.md) explains the intended screens and refresh behavior.

All card operations require completed-profile bearer authentication and owner scope. Missing/foreign/non-card resources share 404. A summary/forecast currency different from the card's currency returns 404. Money is an exact decimal string; billing dates are YYYY-MM-DD in the card timezone, ledger timestamps include offsets, forecast months are YYYY-MM. List pages default to 50/max 100 with offset and has_more; totals never depend on page size. Forecast is a complete bounded month window with has_more for later unbilled principal.

Settings PATCH and installment preview/create use expected settings versions. Closing uses the reviewed statement version and returns 409 statement_version_conflict if sources changed; retrying an already closed bill returns it. Item pages identify statement_version so clients can detect mixed-version pagination. Draft item IDs are null; source IDs remain stable. Closed items retain saved labels/amounts.

Card creation, purchases, combined payments and allocation require durable idempotency keys in their documented scopes. Identical retries return original financial results; changed intent conflicts. Refetch current balances/status after replay. No acknowledgement field is needed to record an over-limit purchase: warnings are successful, nonblocking output. Frontend shows the projected excess with Go back / Record anyway, refreshes preview when credit inputs change, and sends no save when cancelled.

Summary next_payment is the earliest unpaid closed bill, including overdue obligations. It is independent of open_statement, whose total is an estimate and whose payment status/remainder are null. Debt includes future principal. No configured limit yields null credit_limit/available_credit/over_limit_amount/is_over_limit, not zero. Closed bills derive payment status from allocations; closed is not synonymous with paid.

Capabilities contain allowed and blocked_reason. Summary describes card-level actions; statement capabilities describe close/payment/allocation for that bill. Initial calendar edits are always blocked; inactive/closed cards expose lifecycle reasons. Servers still revalidate at write time. Purchase financial edit/delete restrictions return installment_purchase_immutable or billed_purchase_immutable; allocated transfer mutations return payment_allocation_conflict. Refund/import/rescheduling routes are absent by design.

Evidence: [HTTP DTOs/routed tests](../../../crates/spendsense-http/src/credit_card.rs), [generated documentation](../../../crates/spendsense-http/src/docs.rs), [card rules](../domains/credit-cards/rules.md), [purchase-to-payment flow](../flows/credit-card-purchase-to-payment.md). Current generated OpenAPI has 41 operations across 31 paths; category/reference endpoints retain separate README contracts. Frontend/deployed integration remains unverified.
