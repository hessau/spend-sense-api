use crate::Postgres;
use async_trait::async_trait;
use spendsense_app::category::{
    Category, CategoryChange, CategoryError, CategoryFilter, CategoryStore, CategoryType,
};
type Row = (i64, Option<i64>, String, String, String, bool, i64);
fn decode(row: Row) -> Result<Category, CategoryError> {
    let active = match row.4.as_str() {
        "active" => true,
        "inactive" => false,
        _ => return Err(CategoryError::Storage),
    };
    Ok(Category {
        id: row.0,
        user_id: row.1,
        name: row.2,
        kind: CategoryType::parse(&row.3).map_err(|_| CategoryError::Storage)?,
        active,
        is_system: row.5,
        transaction_count: row.6,
    })
}
fn map_error(error: sqlx::Error) -> CategoryError {
    if error.as_database_error().is_some_and(|e| {
        e.code().as_deref() == Some("23505")
            && e.constraint() == Some("category_user_active_name_unique")
    }) {
        CategoryError::DuplicateName
    } else if error.as_database_error().is_some_and(|e| {
        matches!(
            e.constraint(),
            Some(
                "category_type_referenced"
                    | "budget_item_category_kind_fkey"
                    | "budget_item_past_month_category_kind_fkey"
                    | "budget_template_category_kind_fkey"
            )
        )
    }) {
        CategoryError::Referenced
    } else {
        CategoryError::Storage
    }
}
/// Requirement 8.11 from the person's seat: a system category is one of their active categories,
/// so a personal one may not repeat its name and type. A unique index cannot say this, because a
/// system row has no owner and so must clash with every user's rows.
async fn repeats_a_system_name<'a, E: sqlx::PgExecutor<'a>>(
    db: E,
    name: &str,
    kind: &str,
) -> Result<bool, CategoryError> {
    sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM category WHERE is_system AND status='active'
         AND deleted_at IS NULL AND type=$1 AND lower(btrim(name))=lower(btrim($2)))",
    )
    .bind(kind)
    .bind(name)
    .fetch_one(db)
    .await
    .map_err(map_error)
}
#[async_trait]
impl CategoryStore for Postgres {
    async fn list(
        &self,
        owner: i64,
        filter: CategoryFilter,
    ) -> Result<Vec<Category>, CategoryError> {
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT id,user_id,name,type,status,is_system,(SELECT count(*) FROM financial_transaction ft JOIN account a ON a.id=ft.account_id JOIN person p ON p.id=a.person_id WHERE ft.category_id=category.id AND ft.deleted_at IS NULL AND a.deleted_at IS NULL AND p.deleted_at IS NULL AND p.user_id=$1) FROM category
             WHERE deleted_at IS NULL AND (is_system OR user_id=$1)
             AND ($2::text IS NULL OR type=$2) AND ($3::text IS NULL OR status=$3)
             ORDER BY type,lower(name),is_system DESC,id",
        )
        .bind(owner)
        .bind(filter.kind.map(CategoryType::as_str))
        .bind(filter.active.map(|a| if a { "active" } else { "inactive" }))
        .fetch_all(&self.pool)
        .await
        .map_err(map_error)?;
        rows.into_iter().map(decode).collect()
    }
    async fn visible(&self, owner: i64, id: i64) -> Result<Option<Category>, CategoryError> {
        let row: Option<Row> = sqlx::query_as(
            "SELECT id,user_id,name,type,status,is_system,(SELECT count(*) FROM financial_transaction ft JOIN account a ON a.id=ft.account_id JOIN person p ON p.id=a.person_id WHERE ft.category_id=category.id AND ft.deleted_at IS NULL AND a.deleted_at IS NULL AND p.deleted_at IS NULL AND p.user_id=$2) FROM category
             WHERE id=$1 AND deleted_at IS NULL AND (is_system OR user_id=$2)",
        )
        .bind(id)
        .bind(owner)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_error)?;
        row.map(decode).transpose()
    }
    async fn create(
        &self,
        owner: i64,
        name: &str,
        kind: CategoryType,
    ) -> Result<Category, CategoryError> {
        if repeats_a_system_name(&self.pool, name, kind.as_str()).await? {
            return Err(CategoryError::DuplicateName);
        }
        let row: Row = sqlx::query_as(
            "INSERT INTO category(user_id,name,type) VALUES ($1,$2,$3)
             RETURNING id,user_id,name,type,status,is_system,0::bigint",
        )
        .bind(owner)
        .bind(name)
        .bind(kind.as_str())
        .fetch_one(&self.pool)
        .await
        .map_err(map_error)?;
        decode(row)
    }
    async fn change(
        &self,
        owner: i64,
        id: i64,
        change: CategoryChange,
    ) -> Result<Category, CategoryError> {
        let mut tx = self.pool.begin().await.map_err(map_error)?;
        let row:Option<Row>=sqlx::query_as("SELECT id,user_id,name,type,status,is_system,(SELECT count(*) FROM financial_transaction ft JOIN account a ON a.id=ft.account_id JOIN person p ON p.id=a.person_id WHERE ft.category_id=category.id AND ft.deleted_at IS NULL AND a.deleted_at IS NULL AND p.deleted_at IS NULL AND p.user_id=$2) FROM category WHERE id=$1 AND deleted_at IS NULL AND (is_system OR user_id=$2) FOR UPDATE")
            .bind(id).bind(owner).fetch_optional(&mut *tx).await.map_err(map_error)?;
        let current = decode(row.ok_or(CategoryError::NotFound)?)?;
        if current.is_system {
            return Err(CategoryError::SystemImmutable);
        }
        let (name, status, kind) = match change {
            CategoryChange::Update { name, kind } => (name, None, kind.map(CategoryType::as_str)),
            CategoryChange::SetActive(active) => {
                (None, Some(if active { "active" } else { "inactive" }), None)
            }
        };
        // A rename, a change of type and a reactivation can each land on a system name.
        if name.is_some() || kind.is_some() || status == Some("active") {
            let next_name = name.as_deref().unwrap_or(&current.name);
            let next_kind = kind.unwrap_or(current.kind.as_str());
            if repeats_a_system_name(&mut *tx, next_name, next_kind).await? {
                return Err(CategoryError::DuplicateName);
            }
        }
        if kind.is_some_and(|kind| kind != current.kind.as_str()) {
            let referenced: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM financial_transaction WHERE category_id=$1)",
            )
            .bind(id)
            .fetch_one(&mut *tx)
            .await
            .map_err(map_error)?;
            if referenced {
                return Err(CategoryError::Referenced);
            }
        }
        let row: Option<Row> = sqlx::query_as(
            "UPDATE category SET name=COALESCE($3::text,name),status=COALESCE($4::text,status),type=COALESCE($5::text,type),
             updated_at=CASE WHEN name IS DISTINCT FROM COALESCE($3::text,name)
             OR status IS DISTINCT FROM COALESCE($4::text,status) OR type IS DISTINCT FROM COALESCE($5::text,type) THEN now() ELSE updated_at END
             WHERE id=$1 AND user_id=$2 AND NOT is_system AND deleted_at IS NULL
             RETURNING id,user_id,name,type,status,is_system,(SELECT count(*) FROM financial_transaction ft JOIN account a ON a.id=ft.account_id JOIN person p ON p.id=a.person_id WHERE ft.category_id=category.id AND ft.deleted_at IS NULL AND a.deleted_at IS NULL AND p.deleted_at IS NULL AND p.user_id=$2)")
            .bind(id).bind(owner).bind(name).bind(status).bind(kind)
            .fetch_optional(&mut *tx).await.map_err(map_error)?;
        let result = decode(row.ok_or(CategoryError::NotFound)?)?;
        tx.commit().await.map_err(map_error)?;
        Ok(result)
    }
}
