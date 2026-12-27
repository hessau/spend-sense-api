# Budget rules

Last verified: 2026-12-27

## The current month

- The user's saved time zone decides which month it is. 23:30 on January 31 in Mexico City is still January, although it is February in UTC.
- Only the current month can be started.
- **Setup** saves the time zone and starts the current month, together or not at all. It happens once; the time zone cannot be changed afterwards yet.
- **Starting a later month** copies the roles of the month right before it. Choices sent with the request replace or complete them. If the previous month was never started, there is nothing to copy.

## Account roles

- A role is available, reserve or excluded, and belongs to one month.
- Active accounts have a role, except credit cards. Starting a month needs one for each of them.
- An account that belongs to someone else, is a card or is not active gives the same "not found" answer.

## Several requests at once

- One user's budget changes wait for each other, by locking their `app_user` row.
- Sending the same setup or start again with its key returns the first answer, also after later changes. The same key with other content is refused. A refused request leaves its key free.

Sources: [rules](../../../../crates/spendsense-domain/src/budget.rs), [types and interface](../../../../crates/spendsense-app/src/budget.rs), [adapter](../../../../crates/spendsense-postgres/src/budget.rs), [database tests](../../../../crates/spendsense-postgres/tests/budget_months.rs), [tables](../../data/tables/budget.md).
