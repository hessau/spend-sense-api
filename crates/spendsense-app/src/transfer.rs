use crate::transaction::{
    NullablePatch, TransactionError, valid_id, validate_amount, validate_notes,
};
use async_trait::async_trait;
use bigdecimal::BigDecimal;
use chrono::{DateTime, Utc};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransferDraft {
    pub source_account_id: i64,
    pub source_currency_id: i64,
    pub source_amount: BigDecimal,
    pub destination_account_id: i64,
    pub destination_currency_id: i64,
    pub destination_amount: BigDecimal,
    pub exchange_rate: BigDecimal,
    pub transfer_date: DateTime<Utc>,
    pub description: Option<String>,
    pub notes: Option<String>,
}
impl TransferDraft {
    pub fn normalize(mut self) -> Result<Self, TransactionError> {
        if [
            self.source_account_id,
            self.source_currency_id,
            self.destination_account_id,
            self.destination_currency_id,
        ]
        .iter()
        .any(|v| valid_id(*v).is_err())
            || self.same_position()
        {
            return Err(TransactionError::InvalidInput);
        }
        validate_amount(&self.source_amount, 4)?;
        validate_amount(&self.destination_amount, 4)?;
        validate_rate(&self.exchange_rate)?;
        if self.source_currency_id == self.destination_currency_id
            && !(same_currency_amounts(&self.source_amount, &self.destination_amount)
                && same_currency_rate(&self.exchange_rate))
        {
            return Err(TransactionError::InvalidInput);
        }
        self.description = self
            .description
            .map(|s| {
                crate::account::normalize_text(&s, 300).map_err(|_| TransactionError::InvalidInput)
            })
            .transpose()?;
        self.notes.as_deref().map_or(Ok(()), validate_notes)?;
        Ok(self)
    }
    /// Both sides are the same position, so the transfer would move nothing. Following BE-10,
    /// only this is refused: different currencies inside one account are a real exchange.
    pub fn same_position(&self) -> bool {
        self.source_account_id == self.destination_account_id
            && self.source_currency_id == self.destination_currency_id
    }
}
/// A rate is above zero, below ten thousand million, with at most 10 decimals.
pub fn validate_rate(rate: &BigDecimal) -> Result<(), TransactionError> {
    if *rate <= 0 || *rate >= 10_000_000_000_i64 || *rate != rate.with_scale(10) {
        return Err(TransactionError::InvalidInput);
    }
    Ok(())
}
/// With one currency on both sides, what leaves is what arrives.
pub fn same_currency_amounts(source: &BigDecimal, destination: &BigDecimal) -> bool {
    source == destination
}
/// With one currency on both sides, the rate is 1.
pub fn same_currency_rate(rate: &BigDecimal) -> bool {
    *rate == 1
}
#[derive(Clone, Debug, Default)]
pub struct TransferPatch {
    pub source_account_id: Option<i64>,
    pub source_currency_id: Option<i64>,
    pub source_amount: Option<BigDecimal>,
    pub destination_account_id: Option<i64>,
    pub destination_currency_id: Option<i64>,
    pub destination_amount: Option<BigDecimal>,
    pub exchange_rate: Option<BigDecimal>,
    pub transfer_date: Option<DateTime<Utc>>,
    pub description: NullablePatch<String>,
    pub notes: NullablePatch<String>,
}
impl TransferPatch {
    pub fn apply(self, mut v: TransferDraft) -> Result<TransferDraft, TransactionError> {
        if self.source_account_id.is_none()
            && self.source_currency_id.is_none()
            && self.source_amount.is_none()
            && self.destination_account_id.is_none()
            && self.destination_currency_id.is_none()
            && self.destination_amount.is_none()
            && self.exchange_rate.is_none()
            && self.transfer_date.is_none()
            && self.description.is_keep()
            && self.notes.is_keep()
        {
            return Err(TransactionError::InvalidInput);
        }
        if let Some(x) = self.source_account_id {
            v.source_account_id = x;
        }
        if let Some(x) = self.source_currency_id {
            v.source_currency_id = x;
        }
        if let Some(x) = self.source_amount {
            v.source_amount = x;
        }
        if let Some(x) = self.destination_account_id {
            v.destination_account_id = x;
        }
        if let Some(x) = self.destination_currency_id {
            v.destination_currency_id = x;
        }
        if let Some(x) = self.destination_amount {
            v.destination_amount = x;
        }
        if let Some(x) = self.exchange_rate {
            v.exchange_rate = x;
        }
        if let Some(x) = self.transfer_date {
            v.transfer_date = x;
        }
        if let NullablePatch::Set(x) = self.description {
            v.description = x;
        }
        if let NullablePatch::Set(x) = self.notes {
            v.notes = x;
        }
        v.normalize()
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transfer {
    pub id: i64,
    pub fields: TransferDraft,
    pub source_transaction_id: i64,
    pub destination_transaction_id: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
#[async_trait]
pub trait TransferStore: Send + Sync {
    async fn create_transfer(
        &self,
        owner: i64,
        key: &str,
        draft: TransferDraft,
    ) -> Result<Transfer, TransactionError>;
    async fn get_transfer(&self, owner: i64, id: i64) -> Result<Transfer, TransactionError>;
    async fn update_transfer(
        &self,
        owner: i64,
        id: i64,
        patch: TransferPatch,
    ) -> Result<Transfer, TransactionError>;
    async fn delete_transfer(&self, owner: i64, id: i64) -> Result<(), TransactionError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    fn draft() -> TransferDraft {
        TransferDraft {
            source_account_id: 1,
            source_currency_id: 1,
            source_amount: 1.into(),
            destination_account_id: 2,
            destination_currency_id: 1,
            destination_amount: 1.into(),
            exchange_rate: 1.into(),
            transfer_date: Utc::now(),
            description: None,
            notes: None,
        }
    }
    #[test]
    fn validates_transfer_shapes_and_patch_merges() {
        let v = draft();
        assert!(v.clone().normalize().is_ok());
        for rate in ["0", "-1", "10000000000", "0.00000000001"] {
            let mut d = v.clone();
            d.destination_currency_id = 2;
            d.exchange_rate = rate.parse().unwrap();
            assert!(d.normalize().is_err());
        }
        // The same account and the same currency moves nothing, so it is refused.
        let mut d = v.clone();
        d.destination_account_id = 1;
        assert!(d.normalize().is_err());
        // The same account with another currency is an exchange, so it is allowed (BE-10).
        let mut d = v.clone();
        d.destination_account_id = 1;
        d.destination_currency_id = 2;
        d.source_amount = 400.into();
        d.destination_amount = 20.into();
        d.exchange_rate = "0.05".parse().unwrap();
        assert!(d.normalize().is_ok());
        let mut d = v.clone();
        d.destination_amount = 2.into();
        assert!(d.normalize().is_err());
        assert!(TransferPatch::default().apply(v.clone()).is_err());
        assert!(
            TransferPatch {
                source_amount: Some(0.into()),
                ..Default::default()
            }
            .apply(v.clone())
            .is_err()
        );
        let next = TransferPatch {
            description: NullablePatch::Set(Some(" Test ".into())),
            ..Default::default()
        }
        .apply(v)
        .unwrap();
        assert_eq!(next.description.as_deref(), Some("Test"));
        let next = TransferPatch {
            description: NullablePatch::Set(None),
            ..Default::default()
        }
        .apply(next)
        .unwrap();
        assert_eq!(next.description, None);
    }
}
