//! What repeats: the templates that add items to each new month.
use crate::{
    Postgres,
    budget::{
        current, decimal_places, first_item, insert_item, lock_budget, replay, save_receipt,
        settings, storage,
    },
};
use async_trait::async_trait;
use bigdecimal::BigDecimal;
use chrono::{DateTime, Utc};
use serde_json::json;
use spendsense_app::budget::*;
use sqlx::{Postgres as Pg, Transaction as Tx};

type Row = (
    i64,
    i64,
    String,
    i64,
    i64,
    String,
    BigDecimal,
    String,
    i16,
    Option<i16>,
    Option<i16>,
);

fn template(r: Row) -> Result<Template, BudgetError> {
    let second_day = r.9.map(u8::try_from).transpose().map_err(storage)?;
    let month = r.10.map(u32::try_from).transpose().map_err(storage)?;
    let day = u8::try_from(r.8).map_err(storage)?;
    Ok(Template {
        id: r.0,
        version: r.1,
        fields: TemplateFields {
            name: r.2,
            category_id: r.3,
            currency_id: r.4,
            kind: ItemKind::parse(&r.5).ok_or(BudgetError::Storage)?,
            amount: r.6,
            schedule: Schedule::from_parts(&r.7, day, second_day, month)
                .ok_or(BudgetError::Storage)?,
        },
    })
}

/// The user's templates that were not stopped.
pub(crate) async fn live_templates(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
) -> Result<Vec<Template>, BudgetError> {
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT id,version,name,category_id,currency_id,kind,amount,every,day,second_day,month
         FROM budget_template WHERE user_id=$1 AND removed_at IS NULL ORDER BY lower(name),id",
    )
    .bind(owner)
    .fetch_all(&mut **tx)
    .await
    .map_err(storage)?;
    rows.into_iter().map(template).collect()
}

/// What starting this month will add, by date.
pub(crate) async fn items_to_add(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    month: BudgetMonth,
) -> Result<Vec<ItemFields>, BudgetError> {
    let templates = live_templates(tx, owner).await?;
    let items = templates.iter().flat_map(|t| t.fields.items_in(month));
    let mut items: Vec<_> = items.collect();
    items.sort_by_key(|item| item.expected_date);
    Ok(items)
}

async fn saved_template(tx: &mut Tx<'_, Pg>, owner: i64, id: i64) -> Result<Template, BudgetError> {
    let templates = live_templates(tx, owner).await?;
    let found = templates.into_iter().find(|template| template.id == id);
    found.ok_or(BudgetRefusal::TemplateNotFound.into())
}

/// The parts of a schedule as its columns: day, second day and month.
fn columns(schedule: Schedule) -> (i16, Option<i16>, Option<i16>) {
    let day = |day: RepeatDay| i16::from(day.day());
    // A month is from 1 to 12.
    let month = schedule.month().and_then(|month| i16::try_from(month).ok());
    (day(schedule.day()), schedule.second_day().map(day), month)
}

/// The caller must have checked the fields.
async fn save_template(
    tx: &mut Tx<'_, Pg>,
    id: i64,
    fields: TemplateFields,
) -> Result<SavedItem, BudgetError> {
    let (day, second_day, month) = columns(fields.schedule);
    let version = sqlx::query_scalar(
        "UPDATE budget_template SET name=$2,category_id=$3,currency_id=$4,kind=$5,amount=$6,
         every=$7,day=$8,second_day=$9,month=$10,version=version+1,updated_at=now()
         WHERE id=$1 RETURNING version",
    )
    .bind(id)
    .bind(fields.name)
    .bind(fields.category_id)
    .bind(fields.currency_id)
    .bind(fields.kind.as_str())
    .bind(fields.amount)
    .bind(fields.schedule.every())
    .bind(day)
    .bind(second_day)
    .bind(month)
    .fetch_one(&mut **tx)
    .await
    .map_err(storage)?;
    Ok(SavedItem { id, version })
}

/// Changes a template as one of its items changed. The item's new fields must have been checked.
pub(crate) async fn change_from_item(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    id: i64,
    before: &ItemFields,
    after: &ItemFields,
) -> Result<(), BudgetError> {
    let saved = saved_template(tx, owner, id).await?;
    let fields = saved.fields.clone().after_change(before, after)?;
    if fields != saved.fields {
        save_template(tx, id, fields).await?;
    }
    Ok(())
}

pub(crate) async fn stop_template(tx: &mut Tx<'_, Pg>, id: i64) -> Result<(), BudgetError> {
    sqlx::query(
        "UPDATE budget_template SET removed_at=now(),version=version+1,updated_at=now() WHERE id=$1",
    )
    .bind(id)
    .execute(&mut **tx)
    .await
    .map(|_| ())
    .map_err(storage)
}

/// Checks what depends on the category and the currency. `before` is the template being changed.
async fn checked(
    tx: &mut Tx<'_, Pg>,
    owner: i64,
    fields: TemplateFields,
    before: Option<(i64, ItemKind)>,
) -> Result<TemplateFields, BudgetError> {
    let category = (fields.category_id, fields.kind);
    let places = decimal_places(tx, owner, category, fields.currency_id, before).await?;
    fields.checked(places)
}

#[async_trait]
impl TemplateStore for Postgres {
    async fn templates(&self, owner: i64) -> Result<Vec<Template>, BudgetError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        live_templates(&mut tx, owner).await
    }

    async fn add_template(
        &self,
        owner: i64,
        key: &str,
        fields: TemplateFields,
        month: Option<BudgetMonth>,
        now: DateTime<Utc>,
    ) -> Result<SavedItem, BudgetError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        lock_budget(&mut tx, owner).await?;
        let (day, second_day, month_of_year) = columns(fields.schedule);
        let request = json!({
            "type": fields.kind.as_str(), "name": fields.name.trim(),
            "category_id": fields.category_id, "currency_id": fields.currency_id,
            "amount": fields.amount.normalized().to_plain_string(),
            "every": fields.schedule.every(), "day": day, "second_day": second_day,
            "month": month_of_year, "add_to_month": month.map(BudgetMonth::first_day),
        });
        if let Some(first) = replay(&mut tx, owner, "template", key, &request).await? {
            return first_item(&first);
        }
        let settings = settings(&mut tx, owner, now).await?;
        let current = current(&mut tx, owner, settings.as_ref()).await?;
        if let Some(month) = month {
            require_current(current, month)?.allow_item(month.first_day())?;
        }
        let fields = checked(&mut tx, owner, fields, None).await?;
        let (id, version) = sqlx::query_as(
            "INSERT INTO budget_template(user_id,name,category_id,currency_id,kind,amount,every,day,second_day,month)
             VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) RETURNING id,version",
        )
        .bind(owner)
        .bind(&fields.name)
        .bind(fields.category_id)
        .bind(fields.currency_id)
        .bind(fields.kind.as_str())
        .bind(&fields.amount)
        .bind(fields.schedule.every())
        .bind(day)
        .bind(second_day)
        .bind(month_of_year)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage)?;
        if let Some(month) = month {
            for item in fields.items_in(month) {
                insert_item(&mut tx, owner, month, item, Some(id)).await?;
            }
        }
        let answer = json!({"id": id, "version": version});
        save_receipt(&mut tx, owner, "template", key, request, answer).await?;
        tx.commit().await.map_err(storage)?;
        Ok(SavedItem { id, version })
    }

    async fn change_template(
        &self,
        owner: i64,
        template: SavedItem,
        fields: TemplateFields,
    ) -> Result<SavedItem, BudgetError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        lock_budget(&mut tx, owner).await?;
        let saved = saved_template(&mut tx, owner, template.id).await?;
        require_version(saved.version, template.version)?;
        let before = (saved.fields.category_id, saved.fields.kind);
        let fields = checked(&mut tx, owner, fields, Some(before)).await?;
        let saved = save_template(&mut tx, template.id, fields).await?;
        tx.commit().await.map_err(storage)?;
        Ok(saved)
    }

    async fn remove_template(&self, owner: i64, template: SavedItem) -> Result<(), BudgetError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        lock_budget(&mut tx, owner).await?;
        let saved: Option<(i64, bool)> = sqlx::query_as(
            "SELECT version,removed_at IS NOT NULL FROM budget_template WHERE id=$1 AND user_id=$2",
        )
        .bind(template.id)
        .bind(owner)
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?;
        let (version, stopped) = saved.ok_or(BudgetRefusal::TemplateNotFound)?;
        if stopped {
            return Ok(());
        }
        require_version(version, template.version)?;
        stop_template(&mut tx, template.id).await?;
        tx.commit().await.map_err(storage)
    }
}
