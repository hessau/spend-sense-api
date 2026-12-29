# Budget rules

Last verified: 2026-12-29

## The current month

- The user's saved time zone decides which month it is. 23:30 on January 31 in Mexico City is still January, although it is February in UTC.
- Only the current month can be started, changed or read.
- **Setup** saves the time zone and starts the current month, together or not at all. It happens once; the time zone cannot be changed afterwards yet.
- **Starting a later month** copies the roles of the month right before it. Choices sent with the request replace or complete them. If the previous month was never started, there are no roles to copy.
- It also adds the items of every template that falls in the month.

## Account roles

- A role is available, reserve or excluded, and belongs to one month. Changing it leaves other months alone.
- Active accounts have a role, except credit cards. Starting a month needs one for each of them.
- An account added later has no role until the user chooses one. Its money is not counted until then.
- An account that belongs to someone else, is a card or is not active gives the same "not found" answer.

## Planned items

- An item is one income or expense: name, category, currency, amount, expected date, and whether it is included. An excluded item stays listed but counts in no figure.
- Items can be added, changed and removed only in the current month, once it has started. The expected date must be in that month.
- The category must be active, of the item's type, and shared or the user's own. A change may keep a category that has become inactive. Transactions use the same check.
- The currency is any the API supports, also one the user has no account in. The amount is above zero, with no more decimals than the currency has.
- An item has its own version. Changing or removing it needs that version, and changing it does not affect the month's.
- Removing an item keeps its row. Removing it again succeeds; changing it answers "not found".

## What repeats

- A template repeats every month, twice a month or every year. Twice a month is one template that adds two items. Day 31 is the last day of a shorter month.
- An added item is included and has no links. Excluding or removing it changes only its month, unless the removal is from now on.
- An item can change for its month only, or from now on. From now on, its template gets only what that change really changed. The type goes with the category, and the amount with the currency. Another date moves the template's day; with two days, the one nearest to where the item was.
- With twice a month, the other item of the month stays as it is.
- A change to a template itself counts from the next month that is started. Stopping it keeps its items, which then no longer repeat.
- A template may keep a category that became inactive. Months that were never started do not matter.

## Carrying over

- An item is unfinished when it is included, not removed, and still has something to pay or receive. A started month lists what the last started month left unfinished; those items count in none of its figures.
- Carrying one over moves the same item to the current month, with its plan and links. It is expected today, and it leaves its template, because the month already got its own item. Several move together: all or none.
- The month it left keeps the name, category, currency, date and planned amount it had. An item can move again later.
- A payment of a carried item counts in the month of the payment's own date, in the user's time zone. If the item was not in that month, it counts in the nearest one before it, or in the first.
- Only an unfinished item of an earlier month can move, from its current version, once the current month has started.

## Links

- A link says how much of one transaction belongs to one item. It never moves money.
- Income can be linked to planned income and an expense to a planned expense, in the same currency and of the same user. Transfers and adjustments cannot, which includes opening balances. The date and the category do not matter.
- A link is above zero. A transaction's links never add up to more than its amount, and it has at most one with each item. An item can receive more than planned.
- Links are added and removed in any month, so a late payment reaches the item it was for. Removing one again succeeds.
- A linked item keeps its type and currency; everything else can change. Removing an item keeps its links, which still use up the transaction.
- A transaction can be recorded together with a link for its whole amount. Both are saved or neither is.
- A single link for the whole transaction follows its new amount. Otherwise the amount cannot go below what is linked. A linked transaction keeps its type and currency. Deleting it removes its links.
- A link can be marked as the final payment. The item is then paid with nothing left, so the rest of its plan returns to the money left, and it is not unfinished. Its plan stays, next to what was really paid. Removing that link takes the mark away.
- Otherwise an item is unpaid with nothing linked, partially paid below the plan, and paid from the plan up. What is left never goes below zero.
- The part linked to purchases on a credit card is known apart, because the card's bill asks for that money.

## What a month shows

- Figures are separate for each currency: available now, reserve, income expected, planned expenses, unpaid expenses, card payments due, remaining commitments and projected money left. Their formulas are in the rules file. Income expected and unpaid expenses are what links have left; planned expenses is the full plan.
- Balances are the current ones, counted as on the dashboard: active accounts and active currencies only.
- **Card payments due** counts closed bills that are not fully paid and the open bill, when due this month or earlier. Payments not assigned to a bill are taken off, never below zero. Inactive cards count, because their bills must still be paid; closed cards do not.
- A bill can be past its closing date and still open. The next bill does not exist until the user closes it, so newer purchases are missing from what is due. `closing_pending` marks this.
- Before the month starts, the same view is a forecast: last month's roles, no items, no version. It lists and counts what the templates will add. Reading never saves anything.
- Everything is read at one point in time, so the figures always match the lists below them.

## Health and the months ahead

- A currency is covered when its projected money left is zero or more, needs the reserve when only the reserve makes it so, and is short otherwise.
- The outlook starts from the current month's projected money left. Each later month adds repeating income and takes off repeating expenses and card payments. Each template counts in the months it falls in, also when this month's item is excluded.
- Card payments of a later month are the bills due by its end, less what earlier months already counted. Installments not billed yet are placed in the bill their date falls in, unless that bill exists, because its estimate has them.
- A card purchase recorded after a closing date is in no bill until the user closes that bill, so it is missing from every month. Money in an account without a role is missing too, which includes every account when the month before was not started. The outlook says when either is the case.
- The outlook leaves out later card purchases, one-time items and unfinished items. The reserve stays as it is today. Nothing is saved.

## Planning a purchase

- A preview takes a price, 1 to 24 monthly payments and how they are paid. With cash or a debit card, the first one is this month or one of the next 24. With a credit card, the purchase is made from today to 24 months from now, and each payment is in the month its bill is due, by the card's closing and due dates. The first is in the next bill to close. The price is divided as card installments are. There is no interest.
- Each month's money left goes down by every payment up to that month. The current month comes from its budget and the others from the outlook.
- The health of a purchase is that of its worst month. The same is given without the purchase, so an existing problem is not blamed on it.
- With a credit card, it warns when the whole price passes the credit limit with today's balance. A purchase of a later month is compared with today's balance too. Nothing is saved.

## Earlier months

- Any started month before the current one shows its items and totals: planned, and paid or received. Excluded items are listed and count in no total. Reading does not show balances or spending that was not planned.
- For an item that was carried over, a payment counts in the month that its own date decides, whenever it was linked: see "Carrying over". The payments of any other item count in its only month. A link that is removed counts in no month.
- An item that left the month counts with the plan it had then, also if it was removed later. An item that arrived counts with what the payments of its earlier months left, which is nothing after a final payment. Each payment therefore counts in one month. When that leaves nothing planned and nothing paid, the month does not list the item.
- So linking a payment late, or correcting its date, can change a month that ended.

## Several requests at once

- One user's budget changes wait for each other, by locking their `app_user` row. Changing or deleting a transaction, and recording one for an item, take the same lock before any account lock.
- Changing a role needs the month's current version, and adds one to it. Of two changes from the same version, the second is refused.
- Of two links that need the same money, the second is refused.
- Sending the same setup, start, new item or new link again with its key returns the first answer, also after later changes. The same key with other content is refused. A refused request leaves its key free.

Sources: [rules](../../../../crates/spendsense-domain/src/budget.rs), [types and interface](../../../../crates/spendsense-app/src/budget.rs), [adapter](../../../../crates/spendsense-postgres/src/budget.rs), [card bills](../../../../crates/spendsense-postgres/src/credit_card.rs), [balances](../../../../crates/spendsense-postgres/src/dashboard.rs), [database tests](../../../../crates/spendsense-postgres/tests/budget_months.rs), [link tests](../../../../crates/spendsense-postgres/tests/budget_links.rs), [tables](../../data/tables/budget.md).
