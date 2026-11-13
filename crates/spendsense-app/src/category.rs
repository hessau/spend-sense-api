use async_trait::async_trait;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CategoryType {
    Income,
    Expense,
}
impl CategoryType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Income => "income",
            Self::Expense => "expense",
        }
    }
    pub fn parse(value: &str) -> Result<Self, CategoryError> {
        match value {
            "income" => Ok(Self::Income),
            "expense" => Ok(Self::Expense),
            _ => Err(CategoryError::InvalidType),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Category {
    pub id: i64,
    pub user_id: Option<i64>,
    pub name: String,
    pub kind: CategoryType,
    pub active: bool,
    pub is_system: bool,
    pub transaction_count: i64,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct CategoryFilter {
    pub kind: Option<CategoryType>,
    pub active: Option<bool>,
}
#[derive(Clone, Debug)]
pub enum CategoryChange {
    Update {
        name: Option<String>,
        kind: Option<CategoryType>,
    },
    SetActive(bool),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CategoryError {
    Storage,
    NotFound,
    SystemImmutable,
    DuplicateName,
    InvalidName,
    InvalidType,
    InvalidUpdate,
    Inactive,
    Incompatible,
    Referenced,
}
#[async_trait]
pub trait CategoryStore: Send + Sync {
    async fn list(
        &self,
        user_id: i64,
        filter: CategoryFilter,
    ) -> Result<Vec<Category>, CategoryError>;
    async fn visible(&self, user_id: i64, id: i64) -> Result<Option<Category>, CategoryError>;
    async fn create(
        &self,
        user_id: i64,
        name: &str,
        kind: CategoryType,
    ) -> Result<Category, CategoryError>;
    async fn change(
        &self,
        user_id: i64,
        id: i64,
        change: CategoryChange,
    ) -> Result<Category, CategoryError>;
}
pub fn normalize_name(name: &str) -> Result<String, CategoryError> {
    let name = name.trim();
    if !(1..=100).contains(&name.chars().count()) || name.chars().any(char::is_control) {
        return Err(CategoryError::InvalidName);
    }
    Ok(name.to_owned())
}
pub struct Categories {
    store: Arc<dyn CategoryStore>,
}
impl Categories {
    pub fn new(store: Arc<dyn CategoryStore>) -> Self {
        Self { store }
    }
    pub async fn list(
        &self,
        owner: i64,
        filter: CategoryFilter,
    ) -> Result<Vec<Category>, CategoryError> {
        self.store.list(owner, filter).await
    }
    pub async fn create(
        &self,
        owner: i64,
        name: &str,
        kind: CategoryType,
    ) -> Result<Category, CategoryError> {
        let name = normalize_name(name)?;
        self.store.create(owner, &name, kind).await
    }
    pub async fn update(
        &self,
        owner: i64,
        id: i64,
        name: Option<&str>,
        kind: Option<CategoryType>,
    ) -> Result<Category, CategoryError> {
        if name.is_none() && kind.is_none() {
            return Err(CategoryError::InvalidUpdate);
        }
        let name = name.map(normalize_name).transpose()?;
        self.store
            .change(owner, id, CategoryChange::Update { name, kind })
            .await
    }
    pub async fn set_active(
        &self,
        owner: i64,
        id: i64,
        active: bool,
    ) -> Result<Category, CategoryError> {
        self.store
            .change(owner, id, CategoryChange::SetActive(active))
            .await
    }
    pub async fn compatible(
        &self,
        owner: i64,
        id: i64,
        expected: CategoryType,
    ) -> Result<Category, CategoryError> {
        let category = self
            .store
            .visible(owner, id)
            .await?
            .ok_or(CategoryError::NotFound)?;
        if !category.active {
            return Err(CategoryError::Inactive);
        }
        if category.kind != expected {
            return Err(CategoryError::Incompatible);
        }
        Ok(category)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_name_boundaries() {
        assert_eq!(normalize_name(" Food "), Ok("Food".into()));
        assert_eq!(normalize_name("\u{2003}Food\u{2003}"), Ok("Food".into()));
        for name in ["", "  ", "Food\nDrink", "Food\0"] {
            assert_eq!(normalize_name(name), Err(CategoryError::InvalidName));
        }
        assert!(normalize_name(&"é".repeat(100)).is_ok());
        assert_eq!(
            normalize_name(&"é".repeat(101)),
            Err(CategoryError::InvalidName)
        );
        assert_eq!(
            CategoryType::parse("transfer_out"),
            Err(CategoryError::InvalidType)
        );
    }
}
