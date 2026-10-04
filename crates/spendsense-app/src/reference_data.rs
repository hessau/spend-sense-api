use async_trait::async_trait;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Currency {
    pub id: i64,
    pub name: String,
    pub code: String,
    pub decimal_places: i16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountType {
    pub id: i64,
    pub name: String,
    pub category: String,
}

#[derive(Debug)]
pub struct ReferenceDataError;

#[async_trait]
pub trait ReferenceDataStore: Send + Sync {
    async fn currencies(&self) -> Result<Vec<Currency>, ReferenceDataError>;
    async fn account_types(&self) -> Result<Vec<AccountType>, ReferenceDataError>;
}

pub struct ReferenceData {
    store: Arc<dyn ReferenceDataStore>,
}

impl ReferenceData {
    pub fn new(store: Arc<dyn ReferenceDataStore>) -> Self {
        Self { store }
    }

    pub async fn currencies(&self) -> Result<Vec<Currency>, ReferenceDataError> {
        self.store.currencies().await
    }

    pub async fn account_types(&self) -> Result<Vec<AccountType>, ReferenceDataError> {
        self.store.account_types().await
    }
}
