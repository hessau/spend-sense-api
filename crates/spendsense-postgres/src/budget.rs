use crate::{
    Postgres,
    budget_template::{change_from_item, items_to_add, live_templates, stop_template},
    credit_card,
    dashboard::active_balances,
    transaction::{OWNED, can_use_category},
};
use async_trait::async_trait;
use bigdecimal::BigDecimal;
use chrono::{DateTime, NaiveDate, Utc};
use serde_json::{Value, json};
use spendsense_app::{
    budget::*,
    reference_data::is_available_timezone,
    transaction::{Transaction, TransactionDraft, TransactionError, validate_amount},
};
use sqlx::{Postgres as Pg, Transaction as Tx};
use std::collections::BTreeMap;

pub(crate) fn storage<E>(_: E) -> BudgetError {
    BudgetError::Storage
}

/// For a transaction whose links do not allow what was asked.
fn for_transaction(error: BudgetError) -> TransactionError {
    match error {
        BudgetError::Refused(refusal) => TransactionError::Budget(refusal),
        BudgetError::InvalidInput => TransactionError::InvalidInput,
        BudgetError::IdempotencyConflict => TransactionError::IdempotencyConflict,
        BudgetError::Storage => TransactionError::Storage,
    }
}

/// Every change to a transaction takes this before it locks an account. Otherwise two links could
/// use the same money, or two requests could wait for each other forever.
pub(crate) async fn lock_links(tx: &mut Tx<'_, Pg>, owner: i64) -> Result<(), TransactionError> {
    lock_budget(tx, owner).await.map_err(for_transaction)
}

/// Links a new transaction to an item, for its whole amount.
pub(crate) async fn link_new_transaction(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    transaction: &Transaction,
    item_id: i64,
    final_payment: bool,
) -> Result<(), TransactionError> {
    let link = Link {
        item_id,
        amount: transaction.fields.amount.clone(),
    };
    insert_link(tx, owner, transaction.id, &link, final_payment)
        .await
        .map(|_| ())
        .map_err(for_transaction)
}

/// Checks a change against the transaction's links, and changes the link that follows its amount.
pub(crate) async fn change_links(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    transaction_id: i64,
    next: &TransactionDraft,
) -> Result<(), TransactionError> {
    let (saved, links) = link_source(tx, owner, transaction_id)
        .await
        .map_err(for_transaction)?;
    let next = LinkSource {
        kind: ItemKind::parse(next.kind.as_str()),
        currency_id: next.currency_id,
        amount: next.amount.clone(),
    };
    let follows = saved.allow_change(&next, &links);
    let Some(amount) = follows.map_err(TransactionError::Budget)? else {
        return Ok(());
    };
    sqlx::query(
        "UPDATE budget_link SET amount=$2,updated_at=now() WHERE transaction_id=$1 AND removed_at IS NULL",
    )
    .bind(transaction_id)
    .bind(amount)
    .execute(&mut **tx)
    .await
    .map(|_| ())
    .map_err(|_| TransactionError::Storage)
}

/// A deleted transaction pays for nothing.
pub(crate) async fn remove_links(
    tx: &mut Tx<'_, Pg>,
    transaction_id: i64,
) -> Result<(), TransactionError> {
    sqlx::query(
        "UPDATE budget_link SET removed_at=now(),updated_at=now() WHERE transaction_id=$1 AND removed_at IS NULL",
    )
    .bind(transaction_id)
    .execute(&mut **tx)
    .await
    .map(|_| ())
    .map_err(|_| TransactionError::Storage)
}

async fn today(
    tx: &mut Tx<'_, Pg>,
    timezone: &str,
    now: DateTime<Utc>,
) -> Result<NaiveDate, BudgetError> {
    sqlx::query_scalar("SELECT ($1::timestamptz AT TIME ZONE $2)::date")
        .bind(now)
        .bind(timezone)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)
}

fn month_of(day: NaiveDate) -> Result<BudgetMonth, BudgetError> {
    BudgetMonth::containing(day).ok_or(BudgetError::Storage)
}

pub(crate) async fn settings(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    now: DateTime<Utc>,
) -> Result<Option<BudgetSettings>, BudgetError> {
    let timezone: Option<String> =
        sqlx::query_scalar("SELECT reporting_timezone FROM app_user WHERE id=$1")
            .bind(owner)
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
    let Some(timezone) = timezone else {
        return Ok(None);
    };
    let today = today(tx, &timezone, now).await?;
    Ok(Some(BudgetSettings {
        timezone,
        today,
        current_month: month_of(today)?,
    }))
}

/// Makes one user's budget changes wait for each other. Read everything else after this.
pub(crate) async fn lock_budget(tx: &mut Tx<'_, Pg>, owner: i64) -> Result<(), BudgetError> {
    sqlx::query("SELECT 1 FROM app_user WHERE id=$1 FOR NO KEY UPDATE")
        .bind(owner)
        .execute(&mut **tx)
        .await
        .map(|_| ())
        .map_err(storage)
}

pub(crate) async fn current(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    settings: Option<&BudgetSettings>,
) -> Result<Option<CurrentMonth>, BudgetError> {
    let Some(settings) = settings else {
        return Ok(None);
    };
    let month = settings.current_month;
    let version =
        sqlx::query_scalar("SELECT version FROM budget_month WHERE user_id=$1 AND month=$2")
            .bind(owner)
            .bind(month.first_day())
            .fetch_optional(&mut **tx)
            .await
            .map_err(storage)?;
    Ok(Some(CurrentMonth { month, version }))
}

async fn saved_roles(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    month: BudgetMonth,
) -> Result<AccountRoles, BudgetError> {
    let rows: Vec<(i64, String)> = sqlx::query_as(
        "SELECT r.account_id,r.role FROM budget_account_role r
         JOIN budget_month m ON m.id=r.budget_month_id WHERE m.user_id=$1 AND m.month=$2",
    )
    .bind(owner)
    .bind(month.first_day())
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    rows.into_iter()
        .map(|(id, role)| {
            AccountRole::parse(&role)
                .map(|role| (id, role))
                .ok_or(BudgetError::Storage)
        })
        .collect()
}

async fn last_month_roles(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    month: BudgetMonth,
) -> Result<AccountRoles, BudgetError> {
    match month.previous() {
        Some(previous) => saved_roles(tx, owner, previous).await,
        None => Ok(AccountRoles::new()),
    }
}

/// The user's accounts that can have a role: ID and name.
async fn role_accounts(tx: &mut Tx<'_, Pg>, owner: i64) -> Result<Vec<(i64, String)>, BudgetError> {
    let rows: Vec<(i64, String, bool, bool)> = sqlx::query_as(
        "SELECT a.id,a.name,a.status='active',t.category='credit' FROM account a
         JOIN person p ON p.id=a.person_id JOIN account_type t ON t.id=a.account_type_id
         WHERE p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL ORDER BY a.id",
    )
    .bind(owner)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    Ok(rows
        .into_iter()
        .filter(|(_, _, active, card)| can_have_role(*active, *card))
        .map(|(id, name, _, _)| (id, name))
        .collect())
}

async fn role_account_ids(tx: &mut Tx<'_, Pg>, owner: i64) -> Result<Vec<i64>, BudgetError> {
    let accounts = role_accounts(tx, owner).await?;
    Ok(accounts.into_iter().map(|(id, _)| id).collect())
}

async fn accounts(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    roles: &AccountRoles,
) -> Result<Vec<BudgetAccount>, BudgetError> {
    let mut balances: BTreeMap<i64, BTreeMap<i64, BigDecimal>> = BTreeMap::new();
    for row in active_balances(tx, owner, None, None)
        .await
        .map_err(storage)?
    {
        balances
            .entry(row.account_id)
            .or_default()
            .insert(row.currency_id, row.balance);
    }
    let accounts = role_accounts(tx, owner).await?;
    Ok(accounts
        .into_iter()
        .map(|(id, name)| BudgetAccount {
            id,
            name,
            role: roles.get(&id).copied(),
            balances: balances.remove(&id).unwrap_or_default(),
        })
        .collect())
}

/// Every card that is not closed, also an inactive one: its bills must still be paid.
async fn cards(tx: &mut Tx<'_, Pg>, owner: i64) -> Result<Vec<BudgetCard>, BudgetError> {
    let rows: Vec<(i64, String, i64)> = sqlx::query_as(
        "SELECT a.id,a.name,ac.currency_id FROM credit_card_settings cc
         JOIN account a ON a.id=cc.account_id JOIN person p ON p.id=a.person_id
         JOIN account_currency ac ON ac.account_id=a.id AND ac.deleted_at IS NULL
         WHERE p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL
         AND a.status<>'closed' ORDER BY a.id",
    )
    .bind(owner)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    let statements = credit_card::unpaid_statements(tx, owner)
        .await
        .map_err(storage)?;
    let mut cards = Vec::with_capacity(rows.len());
    for (account_id, name, currency_id) in rows {
        let (unassigned_payments, _) =
            credit_card::unassigned_payments(tx, account_id, currency_id)
                .await
                .map_err(storage)?;
        let own = || statements.iter().filter(|s| s.account_id == account_id);
        cards.push(BudgetCard {
            account_id,
            name,
            closing_pending: own().any(|s| s.can_close),
            bills: CardBills {
                currency_id,
                unassigned_payments,
                bills: own()
                    .map(|s| CardBill {
                        due_date: s.period.due_date,
                        amount: s
                            .remaining_payment
                            .as_ref()
                            .unwrap_or(&s.statement_total)
                            .clone(),
                    })
                    .collect(),
            },
        });
    }
    Ok(cards)
}

type ItemRow = (
    i64,
    i64,
    String,
    i64,
    NaiveDate,
    i64,
    String,
    BigDecimal,
    bool,
    Option<i64>,
);

const ITEM_FIELDS: &str = "i.id,i.version,i.name,i.category_id,i.expected_date,i.currency_id,i.kind,i.amount,i.included,i.template_id";

fn budget_item(
    r: ItemRow,
    links: Vec<ItemLink>,
    templates: &[Template],
) -> Result<BudgetItem, BudgetError> {
    let template = templates.iter().find(|template| Some(template.id) == r.9);
    Ok(BudgetItem {
        id: r.0,
        version: r.1,
        fields: ItemFields {
            name: r.2,
            category_id: r.3,
            expected_date: r.4,
            planned: PlannedItem {
                currency_id: r.5,
                kind: ItemKind::parse(&r.6).ok_or(BudgetError::Storage)?,
                amount: r.7,
                included: r.8,
            },
        },
        template: template.map(|template| ItemTemplate {
            id: template.id,
            schedule: template.fields.schedule,
        }),
        links,
    })
}

/// The items of the last month that was started before this one.
async fn last_items(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    month: BudgetMonth,
) -> Result<Vec<BudgetItem>, BudgetError> {
    let last: Option<NaiveDate> =
        sqlx::query_scalar("SELECT max(month) FROM budget_month WHERE user_id=$1 AND month<$2")
            .bind(owner)
            .bind(month.first_day())
            .fetch_one(&mut **tx)
            .await
            .map_err(storage)?;
    match last.and_then(BudgetMonth::containing) {
        Some(last) => items(tx, owner, last).await,
        None => Ok(Vec::new()),
    }
}

/// The month must have started, and the caller must have checked the fields.
pub(crate) async fn insert_item(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    month: BudgetMonth,
    fields: ItemFields,
    template: Option<i64>,
) -> Result<SavedItem, BudgetError> {
    let (id, version) = sqlx::query_as(
        "INSERT INTO budget_item(budget_month_id,name,category_id,expected_date,currency_id,kind,amount,included,template_id)
         SELECT id,$3,$4,$5,$6,$7,$8,$9,$10 FROM budget_month WHERE user_id=$1 AND month=$2 RETURNING id,version",
    )
    .bind(owner)
    .bind(month.first_day())
    .bind(fields.name)
    .bind(fields.category_id)
    .bind(fields.expected_date)
    .bind(fields.planned.currency_id)
    .bind(fields.planned.kind.as_str())
    .bind(fields.planned.amount)
    .bind(fields.planned.included)
    .bind(template)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    Ok(SavedItem { id, version })
}

/// The links of these items, by item ID.
async fn links_by_item(
    tx: &mut Tx<'_, Pg>,
    items: &[i64],
) -> Result<BTreeMap<i64, Vec<ItemLink>>, BudgetError> {
    type Row = (i64, i64, i64, String, DateTime<Utc>, BigDecimal, bool, bool);
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT l.budget_item_id,l.id,ft.id,ft.description,ft.transaction_date,l.amount,t.category='credit',l.final_payment
         FROM budget_link l JOIN financial_transaction ft ON ft.id=l.transaction_id
         JOIN account a ON a.id=ft.account_id JOIN account_type t ON t.id=a.account_type_id
         WHERE l.budget_item_id=ANY($1) AND l.removed_at IS NULL ORDER BY ft.transaction_date,l.id",
    )
    .bind(items)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    let mut links: BTreeMap<i64, Vec<ItemLink>> = BTreeMap::new();
    for (item, id, transaction_id, description, transaction_date, amount, on_card, final_payment) in
        rows
    {
        links.entry(item).or_default().push(ItemLink {
            id,
            transaction_id,
            description,
            transaction_date,
            amount,
            on_card,
            final_payment,
        });
    }
    Ok(links)
}

async fn items(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    month: BudgetMonth,
) -> Result<Vec<BudgetItem>, BudgetError> {
    let rows: Vec<ItemRow> = sqlx::query_as(&format!(
        "SELECT {ITEM_FIELDS} FROM budget_item i JOIN budget_month m ON m.id=i.budget_month_id
         WHERE m.user_id=$1 AND m.month=$2 AND i.removed_at IS NULL ORDER BY i.expected_date,i.id"
    ))
    .bind(owner)
    .bind(month.first_day())
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    let ids: Vec<_> = rows.iter().map(|row| row.0).collect();
    let mut links = links_by_item(tx, &ids).await?;
    let templates = live_templates(tx, owner).await?;
    rows.into_iter()
        .map(|row| {
            let links = links.remove(&row.0).unwrap_or_default();
            budget_item(row, links, &templates)
        })
        .collect()
}

struct ItemInMonth {
    item: BudgetItem,
    month: BudgetMonth,
    removed: bool,
}

async fn saved_item(tx: &mut Tx<'_, Pg>, owner: i64, id: i64) -> Result<ItemInMonth, BudgetError> {
    let place: Option<(NaiveDate, bool)> = sqlx::query_as(
        "SELECT m.month,i.removed_at IS NOT NULL FROM budget_item i
         JOIN budget_month m ON m.id=i.budget_month_id WHERE i.id=$1 AND m.user_id=$2",
    )
    .bind(id)
    .bind(owner)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    let (month, removed) = place.ok_or(BudgetRefusal::ItemNotFound)?;
    let query = format!("SELECT {ITEM_FIELDS} FROM budget_item i WHERE i.id=$1");
    let row: ItemRow = sqlx::query_as(&query)
        .bind(id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    let links = links_by_item(tx, &[id]).await?.remove(&id);
    let templates = live_templates(tx, owner).await?;
    Ok(ItemInMonth {
        item: budget_item(row, links.unwrap_or_default(), &templates)?,
        month: month_of(month)?,
        removed,
    })
}

/// An item that is not removed, and its month.
async fn planned_item(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    id: i64,
) -> Result<(BudgetMonth, BudgetItem), BudgetError> {
    let saved = saved_item(tx, owner, id).await?;
    if saved.removed {
        return Err(BudgetRefusal::ItemNotFound.into());
    }
    Ok((saved.month, saved.item))
}

/// An item that can still change: in the current month and not removed.
async fn current_item(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    id: i64,
    now: DateTime<Utc>,
) -> Result<(CurrentMonth, BudgetItem), BudgetError> {
    let settings = settings(tx, owner, now).await?;
    let current = current(tx, owner, settings.as_ref()).await?;
    let (month, item) = planned_item(tx, owner, id).await?;
    Ok((require_current(current, month)?, item))
}

/// A transaction's own part in the link rules, and the links it has.
async fn link_source(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    transaction_id: i64,
) -> Result<(LinkSource, Vec<Link>), BudgetError> {
    let row: Option<(String, i64, BigDecimal)> = sqlx::query_as(&format!(
        "SELECT ft.type,ft.currency_id,ft.amount {OWNED} AND ft.id=$2 AND ft.deleted_at IS NULL"
    ))
    .bind(owner)
    .bind(transaction_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    let (kind, currency_id, amount) = row.ok_or(BudgetRefusal::TransactionNotFound)?;
    let source = LinkSource {
        kind: ItemKind::parse(&kind),
        currency_id,
        amount,
    };
    let links: Vec<(i64, BigDecimal)> = sqlx::query_as(
        "SELECT budget_item_id,amount FROM budget_link WHERE transaction_id=$1 AND removed_at IS NULL",
    )
    .bind(transaction_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    let links = links.into_iter();
    let links = links.map(|(item_id, amount)| Link { item_id, amount });
    Ok((source, links.collect()))
}

/// A transaction as the link rules see it, and as the user does.
struct LinkCandidate {
    source: LinkSource,
    links: Vec<Link>,
    transaction: LinkableTransaction,
}

/// Some of the user's transactions, newest first, after the one with this date and ID. The rules
/// decide which can be linked, so nothing is left out here for not fitting.
async fn link_candidates(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    before: Option<(DateTime<Utc>, i64)>,
) -> Result<Vec<LinkCandidate>, BudgetError> {
    type Row = (
        i64,
        String,
        String,
        DateTime<Utc>,
        String,
        i64,
        BigDecimal,
        Vec<i64>,
        Vec<BigDecimal>,
    );
    let rows: Vec<Row> = sqlx::query_as(&format!(
        "SELECT t.*,COALESCE(l.items,'{{}}'),COALESCE(l.amounts,'{{}}') FROM (
             SELECT ft.id,a.name,ft.description,ft.transaction_date,ft.type,ft.currency_id,ft.amount
             {OWNED} AND ft.deleted_at IS NULL
             AND ($2::timestamptz IS NULL OR (ft.transaction_date,ft.id)<($2,$3))
             ORDER BY ft.transaction_date DESC,ft.id DESC LIMIT 200) t
         LEFT JOIN LATERAL (SELECT array_agg(budget_item_id) items,array_agg(amount) amounts
             FROM budget_link WHERE transaction_id=t.id AND removed_at IS NULL) l ON true
         ORDER BY t.transaction_date DESC,t.id DESC"
    ))
    .bind(owner)
    .bind(before.map(|(date, _)| date))
    .bind(before.map(|(_, id)| id))
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    let candidates = rows.into_iter().map(|r| {
        let source = LinkSource {
            kind: ItemKind::parse(&r.4),
            currency_id: r.5,
            amount: r.6.clone(),
        };
        let links = r.7.into_iter().zip(r.8);
        let links: Vec<_> = links
            .map(|(item_id, amount)| Link { item_id, amount })
            .collect();
        LinkCandidate {
            transaction: LinkableTransaction {
                id: r.0,
                account_name: r.1,
                description: r.2,
                transaction_date: r.3,
                amount: r.6,
                unlinked: source.unlinked(&links),
            },
            source,
            links,
        }
    });
    Ok(candidates.collect())
}

/// The caller must hold the budget lock.
async fn insert_link(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    transaction_id: i64,
    link: &Link,
    final_payment: bool,
) -> Result<i64, BudgetError> {
    let (_, item) = planned_item(tx, owner, link.item_id).await?;
    let (source, links) = link_source(tx, owner, transaction_id).await?;
    source.allow_link(&links, link, &item.fields.planned)?;
    let places: i16 = sqlx::query_scalar("SELECT decimal_places FROM currency WHERE id=$1")
        .bind(source.currency_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(storage)?;
    validate_amount(&link.amount, places).map_err(|_| BudgetError::InvalidInput)?;
    sqlx::query_scalar(
        "INSERT INTO budget_link(transaction_id,budget_item_id,amount,final_payment) VALUES($1,$2,$3,$4) RETURNING id",
    )
    .bind(transaction_id)
    .bind(link.item_id)
    .bind(&link.amount)
    .bind(final_payment)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)
}

/// Checks what depends on the category and the currency. `before` is the item being changed.
async fn checked_item(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    fields: ItemFields,
    before: Option<(i64, ItemKind)>,
) -> Result<ItemFields, BudgetError> {
    let planned = &fields.planned;
    let category = (fields.category_id, planned.kind);
    let places = decimal_places(tx, owner, category, planned.currency_id, before).await?;
    fields.checked(places)
}

/// How many decimals an amount can have, if this category and currency can be used.
pub(crate) async fn decimal_places(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    category: (i64, ItemKind),
    currency_id: i64,
    before: Option<(i64, ItemKind)>,
) -> Result<i16, BudgetError> {
    let already_chosen = before == Some(category);
    if !can_use_category(tx, owner, category.0, category.1.as_str(), already_chosen)
        .await
        .map_err(storage)?
    {
        return Err(BudgetRefusal::CategoryUnavailable.into());
    }
    let places: Option<i16> = sqlx::query_scalar(
        "SELECT decimal_places FROM currency WHERE id=$1 AND deleted_at IS NULL FOR SHARE",
    )
    .bind(currency_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    places.ok_or(BudgetError::InvalidInput)
}

/// What a create request asked for. The same key with different content is refused.
fn request_content(start: &StartMonth, chosen: &AccountRoles) -> (&'static str, Value) {
    let roles: BTreeMap<_, _> = chosen.iter().map(|(id, r)| (id, r.as_str())).collect();
    match start {
        StartMonth::Setup { timezone } => (
            "setup",
            json!({"timezone": timezone, "account_roles": roles}),
        ),
        StartMonth::Current(month) => (
            "month",
            json!({"month": month.first_day(), "account_roles": roles}),
        ),
    }
}

pub(crate) async fn replay(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    operation: &str,
    key: &str,
    request: &Value,
) -> Result<Option<Value>, BudgetError> {
    let row: Option<(Value, Value)> = sqlx::query_as(
        "SELECT request,response FROM budget_create_receipt WHERE user_id=$1 AND operation=$2 AND key=$3",
    )
    .bind(owner)
    .bind(operation)
    .bind(key)
    .fetch_optional(&mut **tx)
    .await
    .map_err(storage)?;
    let Some((first_request, response)) = row else {
        return Ok(None);
    };
    if &first_request != request {
        return Err(BudgetError::IdempotencyConflict);
    }
    Ok(Some(response))
}

pub(crate) async fn save_receipt(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    operation: &str,
    key: &str,
    request: Value,
    response: Value,
) -> Result<(), BudgetError> {
    sqlx::query("INSERT INTO budget_create_receipt(user_id,operation,key,request,response) VALUES($1,$2,$3,$4,$5)")
        .bind(owner)
        .bind(operation)
        .bind(key)
        .bind(request)
        .bind(response)
        .execute(&mut **tx)
        .await
        .map(|_| ())
        .map_err(storage)
}

fn first_month(response: &Value) -> Result<SavedMonth, BudgetError> {
    let month = response["month"]
        .as_str()
        .and_then(|day| day.parse().ok())
        .and_then(BudgetMonth::containing);
    match (month, response["version"].as_i64()) {
        (Some(month), Some(version)) => Ok(SavedMonth { month, version }),
        _ => Err(BudgetError::Storage),
    }
}

pub(crate) fn first_item(response: &Value) -> Result<SavedItem, BudgetError> {
    match (response["id"].as_i64(), response["version"].as_i64()) {
        (Some(id), Some(version)) => Ok(SavedItem { id, version }),
        _ => Err(BudgetError::Storage),
    }
}

/// Everything read through it is from the same moment, and nothing can be saved.
async fn snapshot(db: &Postgres) -> Result<Tx<'static, Pg>, BudgetError> {
    let mut tx = db.pool.begin().await.map_err(storage)?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
    Ok(tx)
}

async fn read_month(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    settings: Option<BudgetSettings>,
    month: BudgetMonth,
) -> Result<MonthBudget, BudgetError> {
    let current = current(tx, owner, settings.as_ref()).await?;
    let version = require_current(current, month)?.version;
    let mut last = last_items(tx, owner, month).await?;
    let (roles, repeating) = match version {
        Some(_) => (saved_roles(tx, owner, month).await?, Vec::new()),
        None => (
            last_month_roles(tx, owner, month).await?,
            items_to_add(tx, owner, month).await?,
        ),
    };
    last.retain(|item| version.is_some() && item.progress().is_unfinished());
    Ok(MonthBudget {
        month,
        timezone: settings.ok_or(BudgetRefusal::SetupRequired)?.timezone,
        version,
        accounts: accounts(tx, owner, &roles).await?,
        cards: cards(tx, owner).await?,
        items: items(tx, owner, month).await?,
        unfinished: last,
        repeating,
        currency_codes: currency_codes(tx).await?,
    })
}

/// And the settings they were read with.
async fn past_months(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    now: DateTime<Utc>,
) -> Result<(BudgetSettings, Vec<BudgetMonth>), BudgetError> {
    let settings = settings(tx, owner, now).await?;
    let settings = settings.ok_or(BudgetRefusal::SetupRequired)?;
    let months: Vec<NaiveDate> = sqlx::query_scalar(
        "SELECT month FROM budget_month WHERE user_id=$1 AND month<$2 ORDER BY month DESC",
    )
    .bind(owner)
    .bind(settings.current_month.first_day())
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    let months = months.into_iter().map(month_of).collect::<Result<_, _>>()?;
    Ok((settings, months))
}

/// The items carried over from this month, as they were then.
async fn carried_items(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    month: BudgetMonth,
) -> Result<Vec<PastItem>, BudgetError> {
    type Row = (i64, String, i64, NaiveDate, i64, String, BigDecimal);
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT p.budget_item_id,p.name,p.category_id,p.expected_date,p.currency_id,p.kind,p.amount
         FROM budget_item_past_month p JOIN budget_month m ON m.id=p.budget_month_id WHERE m.user_id=$1 AND m.month=$2",
    )
    .bind(owner)
    .bind(month.first_day())
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    let items = rows.into_iter().map(|r| {
        Ok(PastItem {
            id: r.0,
            name: r.1,
            category_id: r.2,
            expected_date: r.3,
            progress: ItemProgress {
                planned: PlannedItem {
                    currency_id: r.4,
                    kind: ItemKind::parse(&r.5).ok_or(BudgetError::Storage)?,
                    amount: r.6,
                    // Only an included item can be carried over.
                    included: true,
                },
                // Set from the dates of its payments, with those of the other items.
                linked: BigDecimal::default(),
                settled: false,
            },
            carried_over: true,
        })
    });
    items.collect()
}

/// The months each item was in, in order.
async fn months_by_item(
    tx: &mut Tx<'_, Pg>,
    items: &[i64],
) -> Result<BTreeMap<i64, Vec<BudgetMonth>>, BudgetError> {
    let rows: Vec<(i64, NaiveDate)> = sqlx::query_as(
        "SELECT p.budget_item_id,m.month FROM budget_item_past_month p
             JOIN budget_month m ON m.id=p.budget_month_id WHERE p.budget_item_id=ANY($1)
         UNION ALL SELECT i.id,m.month FROM budget_item i
             JOIN budget_month m ON m.id=i.budget_month_id WHERE i.id=ANY($1)
         ORDER BY 2",
    )
    .bind(items)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    let mut months: BTreeMap<i64, Vec<BudgetMonth>> = BTreeMap::new();
    for (item, month) in rows {
        months.entry(item).or_default().push(month_of(month)?);
    }
    Ok(months)
}

async fn payments_by_item(
    tx: &mut Tx<'_, Pg>,
    items: &[i64],
    timezone: &str,
) -> Result<BTreeMap<i64, Vec<Payment>>, BudgetError> {
    let rows: Vec<(i64, NaiveDate, BigDecimal, bool)> = sqlx::query_as(
        "SELECT l.budget_item_id,(ft.transaction_date AT TIME ZONE $2)::date,l.amount,l.final_payment
         FROM budget_link l JOIN financial_transaction ft ON ft.id=l.transaction_id
         WHERE l.budget_item_id=ANY($1) AND l.removed_at IS NULL",
    )
    .bind(items)
    .bind(timezone)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    let mut payments: BTreeMap<i64, Vec<Payment>> = BTreeMap::new();
    for (item, date, amount, is_final) in rows {
        payments.entry(item).or_default().push(Payment {
            date,
            amount,
            is_final,
        });
    }
    Ok(payments)
}

async fn currency_codes(tx: &mut Tx<'_, Pg>) -> Result<BTreeMap<i64, String>, BudgetError> {
    let codes: Vec<(i64, String)> = sqlx::query_as("SELECT id,code FROM currency")
        .fetch_all(&mut **tx)
        .await
        .map_err(storage)?;
    Ok(codes.into_iter().collect())
}

#[async_trait]
impl BudgetStore for Postgres {
    async fn budget_settings(
        &self,
        owner: i64,
        now: DateTime<Utc>,
    ) -> Result<Option<BudgetSettings>, BudgetError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        settings(&mut tx, owner, now).await
    }

    async fn month_budget(
        &self,
        owner: i64,
        month: BudgetMonth,
        now: DateTime<Utc>,
    ) -> Result<MonthBudget, BudgetError> {
        let mut tx = snapshot(self).await?;
        let settings = settings(&mut tx, owner, now).await?;
        read_month(&mut tx, owner, settings, month).await
    }

    async fn outlook(&self, owner: i64, now: DateTime<Utc>) -> Result<Outlook, BudgetError> {
        let mut tx = snapshot(self).await?;
        let settings = settings(&mut tx, owner, now).await?;
        let Some(BudgetSettings {
            today,
            current_month: month,
            ..
        }) = settings
        else {
            return Err(BudgetRefusal::SetupRequired.into());
        };
        let current = read_month(&mut tx, owner, settings, month).await?;
        let templates = live_templates(&mut tx, owner).await?;
        let mut cards = Vec::with_capacity(current.cards.len());
        for card in &current.cards {
            let mut bills = card.bills.clone();
            let later =
                credit_card::installment_bills(&mut tx, owner, card.account_id, bills.currency_id)
                    .await
                    .map_err(storage)?;
            let later = later.into_iter().filter(|bill| bill.statement_id.is_none());
            bills.bills.extend(later.map(|bill| CardBill {
                due_date: bill.period.due_date,
                amount: bill.scheduled_principal,
            }));
            cards.push(bills);
        }
        Ok(Outlook {
            today,
            current,
            templates: templates.into_iter().map(|t| t.fields).collect(),
            cards,
        })
    }

    async fn purchase_card(
        &self,
        owner: i64,
        account_id: i64,
    ) -> Result<PurchaseCard, BudgetError> {
        let mut tx = snapshot(self).await?;
        let row: Option<(String, i64)> = sqlx::query_as(
            "SELECT a.name,ac.currency_id FROM credit_card_settings cc
             JOIN account a ON a.id=cc.account_id JOIN person p ON p.id=a.person_id
             JOIN account_currency ac ON ac.account_id=a.id AND ac.deleted_at IS NULL
             WHERE a.id=$2 AND p.user_id=$1 AND p.deleted_at IS NULL AND a.deleted_at IS NULL
             AND a.status='active' AND p.status='active' AND p.is_self AND ac.status='active'",
        )
        .bind(owner)
        .bind(account_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?;
        let (name, currency_id) = row.ok_or(BudgetRefusal::AccountNotFound)?;
        let settings = credit_card::read_settings(&mut tx, owner, account_id);
        let settings = settings.await.map_err(storage)?;
        let balance = credit_card::card_balance(&mut tx, account_id, currency_id);
        Ok(PurchaseCard {
            account_id,
            name,
            currency_id,
            settings,
            balance: balance.await.map_err(storage)?,
        })
    }

    async fn currency_places(&self, currency_id: i64) -> Result<i16, BudgetError> {
        let places: Option<i16> = sqlx::query_scalar(
            "SELECT decimal_places FROM currency WHERE id=$1 AND deleted_at IS NULL",
        )
        .bind(currency_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(storage)?;
        places.ok_or(BudgetError::InvalidInput)
    }

    async fn past_months(
        &self,
        owner: i64,
        now: DateTime<Utc>,
    ) -> Result<Vec<BudgetMonth>, BudgetError> {
        let mut tx = snapshot(self).await?;
        Ok(past_months(&mut tx, owner, now).await?.1)
    }

    async fn past_month(
        &self,
        owner: i64,
        month: BudgetMonth,
        now: DateTime<Utc>,
    ) -> Result<PastMonth, BudgetError> {
        let mut tx = snapshot(self).await?;
        let (settings, started) = past_months(&mut tx, owner, now).await?;
        if !started.contains(&month) {
            return Err(BudgetRefusal::PastMonthNotFound.into());
        }
        let mut past = carried_items(&mut tx, owner, month).await?;
        let stayed = items(&mut tx, owner, month).await?;
        past.extend(stayed.into_iter().map(|item| PastItem {
            id: item.id,
            progress: item.progress(),
            name: item.fields.name,
            category_id: item.fields.category_id,
            expected_date: item.fields.expected_date,
            carried_over: false,
        }));
        let ids: Vec<_> = past.iter().map(|item| item.id).collect();
        let mut months = months_by_item(&mut tx, &ids).await?;
        let mut payments = payments_by_item(&mut tx, &ids, &settings.timezone).await?;
        for item in &mut past {
            item.progress = ItemProgress::in_month(
                item.progress.planned.clone(),
                month,
                &months.remove(&item.id).unwrap_or_default(),
                &payments.remove(&item.id).unwrap_or_default(),
            );
        }
        past.retain(|item| item.progress.has_amounts());
        past.sort_by_key(|item| (item.expected_date, item.id));
        Ok(PastMonth {
            month,
            items: past,
            currency_codes: currency_codes(&mut tx).await?,
        })
    }

    async fn start_month(
        &self,
        owner: i64,
        key: &str,
        start: StartMonth,
        chosen: AccountRoles,
        now: DateTime<Utc>,
    ) -> Result<SavedMonth, BudgetError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        lock_budget(&mut tx, owner).await?;
        let (operation, request) = request_content(&start, &chosen);
        if let Some(first) = replay(&mut tx, owner, operation, key, &request).await? {
            return first_month(&first);
        }
        let settings = settings(&mut tx, owner, now).await?;
        let current = current(&mut tx, owner, settings.as_ref()).await?;
        let month = match start {
            StartMonth::Setup { timezone } => {
                allow_setup(current)?;
                if !is_available_timezone(&timezone) {
                    return Err(BudgetError::InvalidInput);
                }
                sqlx::query(
                    "UPDATE app_user SET reporting_timezone=$2,updated_at=now() WHERE id=$1",
                )
                .bind(owner)
                .bind(&timezone)
                .execute(&mut *tx)
                .await
                .map_err(storage)?;
                month_of(today(&mut tx, &timezone, now).await?)?
            }
            StartMonth::Current(asked) => {
                require_current(current, asked)?.allow_start()?;
                asked
            }
        };
        let accounts = role_account_ids(&mut tx, owner).await?;
        let last_month = last_month_roles(&mut tx, owner, month).await?;
        let roles = starting_roles(&accounts, &last_month, &chosen)?;
        let (id, version): (i64, i64) = sqlx::query_as(
            "INSERT INTO budget_month(user_id,month) VALUES($1,$2) RETURNING id,version",
        )
        .bind(owner)
        .bind(month.first_day())
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        let (ids, names): (Vec<i64>, Vec<&str>) =
            roles.iter().map(|(id, role)| (*id, role.as_str())).unzip();
        sqlx::query(
            "INSERT INTO budget_account_role(budget_month_id,account_id,role)
             SELECT $1,* FROM unnest($2::bigint[],$3::text[])",
        )
        .bind(id)
        .bind(ids)
        .bind(names)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        for template in live_templates(&mut tx, owner).await? {
            for item in template.fields.items_in(month) {
                insert_item(&mut tx, owner, month, item, Some(template.id)).await?;
            }
        }
        let answer = json!({"month": month.first_day(), "version": version});
        save_receipt(&mut tx, owner, operation, key, request, answer).await?;
        tx.commit().await.map_err(storage)?;
        Ok(SavedMonth { month, version })
    }

    async fn set_account_role(
        &self,
        owner: i64,
        saved: SavedMonth,
        account_id: i64,
        role: AccountRole,
        now: DateTime<Utc>,
    ) -> Result<SavedMonth, BudgetError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        lock_budget(&mut tx, owner).await?;
        let settings = settings(&mut tx, owner, now).await?;
        let current = current(&mut tx, owner, settings.as_ref()).await?;
        let accounts = role_account_ids(&mut tx, owner).await?;
        require_current(current, saved.month)?.allow_role_change(
            saved.version,
            account_id,
            &accounts,
        )?;
        let (id, version): (i64, i64) = sqlx::query_as(
            "UPDATE budget_month SET version=version+1,updated_at=now()
             WHERE user_id=$1 AND month=$2 RETURNING id,version",
        )
        .bind(owner)
        .bind(saved.month.first_day())
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        sqlx::query(
            "INSERT INTO budget_account_role(budget_month_id,account_id,role) VALUES($1,$2,$3)
             ON CONFLICT(budget_month_id,account_id) DO UPDATE SET role=excluded.role",
        )
        .bind(id)
        .bind(account_id)
        .bind(role.as_str())
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(SavedMonth {
            month: saved.month,
            version,
        })
    }

    async fn add_item(
        &self,
        owner: i64,
        key: &str,
        month: BudgetMonth,
        fields: ItemFields,
        now: DateTime<Utc>,
    ) -> Result<SavedItem, BudgetError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        lock_budget(&mut tx, owner).await?;
        let planned = &fields.planned;
        let request = json!({
            "month": month.first_day(), "type": planned.kind.as_str(), "name": fields.name.trim(),
            "category_id": fields.category_id, "currency_id": planned.currency_id,
            "amount": planned.amount.normalized().to_plain_string(),
            "expected_date": fields.expected_date, "included": planned.included,
        });
        if let Some(first) = replay(&mut tx, owner, "item", key, &request).await? {
            return first_item(&first);
        }
        let settings = settings(&mut tx, owner, now).await?;
        let current = current(&mut tx, owner, settings.as_ref()).await?;
        require_current(current, month)?.allow_item(fields.expected_date)?;
        let fields = checked_item(&mut tx, owner, fields, None).await?;
        let item = insert_item(&mut tx, owner, month, fields, None).await?;
        let answer = json!({"id": item.id, "version": item.version});
        save_receipt(&mut tx, owner, "item", key, request, answer).await?;
        tx.commit().await.map_err(storage)?;
        Ok(item)
    }

    async fn change_item(
        &self,
        owner: i64,
        item: SavedItem,
        patch: ItemPatch,
        scope: Scope,
        now: DateTime<Utc>,
    ) -> Result<SavedItem, BudgetError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        lock_budget(&mut tx, owner).await?;
        let (current, saved) = current_item(&mut tx, owner, item.id, now).await?;
        require_version(saved.version, item.version)?;
        let before = (saved.fields.category_id, saved.fields.planned.kind);
        let fields = patch.apply_to(saved.fields.clone());
        let planned = &saved.fields.planned;
        planned.allow_change(&fields.planned, !saved.links.is_empty())?;
        current.allow_item(fields.expected_date)?;
        let fields = checked_item(&mut tx, owner, fields, Some(before)).await?;
        if scope == Scope::FromNowOn {
            let template = saved.template.ok_or(BudgetRefusal::DoesNotRepeat)?;
            change_from_item(&mut tx, owner, template.id, &saved.fields, &fields).await?;
        }
        let version = sqlx::query_scalar(
            "UPDATE budget_item SET name=$2,category_id=$3,expected_date=$4,currency_id=$5,kind=$6,
             amount=$7,included=$8,version=version+1,updated_at=now() WHERE id=$1 RETURNING version",
        )
        .bind(item.id)
        .bind(fields.name)
        .bind(fields.category_id)
        .bind(fields.expected_date)
        .bind(fields.planned.currency_id)
        .bind(fields.planned.kind.as_str())
        .bind(fields.planned.amount)
        .bind(fields.planned.included)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        tx.commit().await.map_err(storage)?;
        Ok(SavedItem {
            id: item.id,
            version,
        })
    }

    async fn remove_item(
        &self,
        owner: i64,
        item: SavedItem,
        scope: Scope,
        now: DateTime<Utc>,
    ) -> Result<(), BudgetError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        lock_budget(&mut tx, owner).await?;
        let saved = saved_item(&mut tx, owner, item.id).await?;
        if saved.removed {
            // Removed for its month only: the caller has not seen that, and it still repeats.
            return match (scope, saved.item.template) {
                (Scope::FromNowOn, Some(_)) => Err(BudgetRefusal::VersionConflict.into()),
                _ => Ok(()),
            };
        }
        let settings = settings(&mut tx, owner, now).await?;
        let current = current(&mut tx, owner, settings.as_ref()).await?;
        require_current(current, saved.month)?;
        require_version(saved.item.version, item.version)?;
        if scope == Scope::FromNowOn {
            let template = saved.item.template.ok_or(BudgetRefusal::DoesNotRepeat)?;
            stop_template(&mut tx, template.id).await?;
        }
        sqlx::query(
            "UPDATE budget_item SET removed_at=now(),version=version+1,updated_at=now() WHERE id=$1",
        )
        .bind(item.id)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        tx.commit().await.map_err(storage)
    }

    async fn carry_over(
        &self,
        owner: i64,
        month: BudgetMonth,
        carried: Vec<SavedItem>,
        now: DateTime<Utc>,
    ) -> Result<Vec<SavedItem>, BudgetError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        lock_budget(&mut tx, owner).await?;
        let settings = settings(&mut tx, owner, now).await?;
        let current = current(&mut tx, owner, settings.as_ref()).await?;
        let current = require_current(current, month)?;
        let today = settings.ok_or(BudgetRefusal::SetupRequired)?.today;
        let mut moved = Vec::new();
        for item in carried {
            let (from, saved) = planned_item(&mut tx, owner, item.id).await?;
            require_version(saved.version, item.version)?;
            current.allow_carry_over(from, &saved.progress())?;
            sqlx::query(
                "INSERT INTO budget_item_past_month(budget_item_id,budget_month_id,name,kind,category_id,currency_id,expected_date,amount)
                 SELECT id,budget_month_id,name,kind,category_id,currency_id,expected_date,amount FROM budget_item WHERE id=$1",
            )
            .bind(item.id)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
            // The current month already got its own item from the template, so this one leaves it.
            let version = sqlx::query_scalar(
                "UPDATE budget_item i SET budget_month_id=m.id,expected_date=$4,template_id=NULL,
                 version=i.version+1,updated_at=now() FROM budget_month m
                 WHERE i.id=$1 AND m.user_id=$2 AND m.month=$3 RETURNING i.version",
            )
            .bind(item.id)
            .bind(owner)
            .bind(month.first_day())
            .bind(today)
            .fetch_one(&mut *tx)
            .await
            .map_err(storage)?;
            moved.push(SavedItem {
                id: item.id,
                version,
            });
        }
        tx.commit().await.map_err(storage)?;
        Ok(moved)
    }

    async fn add_link(
        &self,
        owner: i64,
        key: &str,
        transaction_id: i64,
        link: Link,
        final_payment: bool,
    ) -> Result<i64, BudgetError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        lock_budget(&mut tx, owner).await?;
        let mut request = json!({
            "transaction_id": transaction_id, "item_id": link.item_id,
            "amount": link.amount.normalized().to_plain_string(),
        });
        // Only when true, so that a request saved before this field existed can still be retried.
        if final_payment {
            request["final_payment"] = json!(true);
        }
        if let Some(first) = replay(&mut tx, owner, "link", key, &request).await? {
            return first["id"].as_i64().ok_or(BudgetError::Storage);
        }
        let id = insert_link(&mut tx, owner, transaction_id, &link, final_payment).await?;
        save_receipt(&mut tx, owner, "link", key, request, json!({"id": id})).await?;
        tx.commit().await.map_err(storage)?;
        Ok(id)
    }

    async fn remove_link(&self, owner: i64, link_id: i64) -> Result<(), BudgetError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        lock_budget(&mut tx, owner).await?;
        let found = sqlx::query(
            "UPDATE budget_link l SET removed_at=COALESCE(l.removed_at,now()),updated_at=now()
             FROM budget_item i JOIN budget_month m ON m.id=i.budget_month_id
             WHERE i.id=l.budget_item_id AND l.id=$1 AND m.user_id=$2",
        )
        .bind(link_id)
        .bind(owner)
        .execute(&mut *tx)
        .await
        .map_err(storage)?;
        if found.rows_affected() == 0 {
            return Err(BudgetRefusal::LinkNotFound.into());
        }
        tx.commit().await.map_err(storage)
    }

    async fn linkable_transactions(
        &self,
        owner: i64,
        item_id: i64,
        page: Page,
    ) -> Result<LinkablePage, BudgetError> {
        let mut tx = snapshot(self).await?;
        let (_, item) = planned_item(&mut tx, owner, item_id).await?;
        let limit = usize::try_from(page.limit).map_err(storage)?;
        let mut skip = page.offset;
        let mut transactions: Vec<LinkableTransaction> = Vec::new();
        let mut before = None;
        // One more than asked for, to know whether there are more.
        while transactions.len() <= limit {
            let batch = link_candidates(&mut tx, owner, before).await?;
            let Some(last) = batch.last() else { break };
            before = Some((last.transaction.transaction_date, last.transaction.id));
            for LinkCandidate {
                source,
                links,
                transaction,
            } in batch
            {
                if source.fits(&links, item_id, &item.fields.planned).is_err() {
                    continue;
                }
                if skip > 0 {
                    skip -= 1;
                } else {
                    transactions.push(transaction);
                }
            }
        }
        let has_more = transactions.len() > limit;
        transactions.truncate(limit);
        Ok(LinkablePage {
            transactions,
            has_more,
        })
    }

    async fn transaction_links(
        &self,
        owner: i64,
        transaction_id: i64,
        now: DateTime<Utc>,
    ) -> Result<TransactionLinks, BudgetError> {
        let mut tx = snapshot(self).await?;
        let (source, links) = link_source(&mut tx, owner, transaction_id).await?;
        let rows: Vec<(i64, i64, String, NaiveDate, bool, BigDecimal)> = sqlx::query_as(
            "SELECT l.id,i.id,i.name,m.month,i.removed_at IS NOT NULL,l.amount FROM budget_link l
             JOIN budget_item i ON i.id=l.budget_item_id JOIN budget_month m ON m.id=i.budget_month_id
             WHERE l.transaction_id=$1 AND l.removed_at IS NULL ORDER BY l.id",
        )
        .bind(transaction_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(storage)?;
        let items = rows
            .into_iter()
            .map(|(id, item_id, item_name, month, item_removed, amount)| {
                Ok(TransactionLink {
                    id,
                    item_id,
                    item_name,
                    month: month_of(month)?,
                    item_removed,
                    amount,
                })
            })
            .collect::<Result<_, BudgetError>>()?;
        let planned = match settings(&mut tx, owner, now).await? {
            Some(BudgetSettings { current_month, .. }) => {
                let mut planned = self::items(&mut tx, owner, current_month).await?;
                let last = last_items(&mut tx, owner, current_month).await?;
                let unfinished = last.into_iter().filter(|i| i.progress().is_unfinished());
                planned.extend(unfinished);
                planned
            }
            None => Vec::new(),
        };
        let linkable = planned.into_iter().filter(|item| {
            let fits = source.fits(&links, item.id, &item.fields.planned);
            fits.is_ok()
        });
        Ok(TransactionLinks {
            unlinked: source.unlinked(&links),
            linkable: linkable
                .map(|item| {
                    Ok(LinkableItem {
                        id: item.id,
                        // An item is always expected in its own month.
                        month: month_of(item.fields.expected_date)?,
                        name: item.fields.name,
                        expected_date: item.fields.expected_date,
                    })
                })
                .collect::<Result<_, BudgetError>>()?,
            links: items,
        })
    }
}
