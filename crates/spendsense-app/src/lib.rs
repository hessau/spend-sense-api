pub mod account;
pub mod budget;
pub mod credit_card;
use async_trait::async_trait;
use std::sync::Arc;

/// Application port. Adapters supply the implementation; use cases never import a database SDK.
#[async_trait]
pub trait DatabaseHealth: Send + Sync {
    async fn check(&self) -> Result<(), HealthError>;
}

#[derive(Debug)]
pub struct HealthError;

pub struct Readiness {
    database: Arc<dyn DatabaseHealth>,
}

impl Readiness {
    pub fn new(database: Arc<dyn DatabaseHealth>) -> Self {
        Self { database }
    }

    pub async fn check(&self) -> Result<(), HealthError> {
        self.database.check().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Unavailable;

    #[async_trait]
    impl DatabaseHealth for Unavailable {
        async fn check(&self) -> Result<(), HealthError> {
            Err(HealthError)
        }
    }

    #[tokio::test]
    async fn readiness_reports_adapter_failure() {
        assert!(Readiness::new(Arc::new(Unavailable)).check().await.is_err());
    }
}

pub mod identity;

pub mod category;
pub mod reference_data;

pub mod transaction;

pub mod dashboard;
pub mod transfer;
