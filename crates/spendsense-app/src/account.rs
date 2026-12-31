use async_trait::async_trait;
use bigdecimal::{BigDecimal, Zero};
use chrono::{DateTime, Utc};
use std::sync::Arc;
use std::{collections::HashSet, str::FromStr};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountStatus {
    Active,
    Inactive,
    Closed,
}
impl AccountStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Inactive => "inactive",
            Self::Closed => "closed",
        }
    }
    pub fn parse(s: &str) -> Result<Self, AccountError> {
        match s {
            "active" => Ok(Self::Active),
            "inactive" => Ok(Self::Inactive),
            "closed" => Ok(Self::Closed),
            _ => Err(AccountError::InvalidInput),
        }
    }
}
/// A first-time currency setup. Money is exact and dates are normalized to UTC.
#[derive(Clone, Debug)]
pub struct CurrencySetup {
    pub currency_id: i64,
    pub is_primary: bool,
    pub opening_balance: BigDecimal,
    pub opening_balance_at: Option<DateTime<Utc>>,
}
impl CurrencySetup {
    pub fn zero(currency_id: i64, is_primary: bool) -> Self {
        Self {
            currency_id,
            is_primary,
            opening_balance: BigDecimal::zero(),
            opening_balance_at: None,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountCurrency {
    pub currency_id: i64,
    pub code: String,
    pub name: String,
    pub decimal_places: i16,
    pub status: String,
    pub is_primary: bool,
    pub balance: BigDecimal,
}
#[derive(Clone, Debug)]
pub enum CurrencyChange {
    Add(CurrencySetup),
    Reactivate(i64),
    MakePrimary(i64),
    Deactivate(i64),
}
/// Only plain decimal strings are accepted; never round a submitted amount.
pub fn parse_money(raw: &str) -> Result<BigDecimal, AccountError> {
    let unsigned = raw.strip_prefix('-').unwrap_or(raw);
    let mut parts = unsigned.split('.');
    let whole = parts.next().unwrap_or_default();
    let fractional = parts.next();
    if whole.is_empty()
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || fractional.is_some_and(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
        || parts.next().is_some()
        || raw.len() > 128
    {
        return Err(AccountError::InvalidInput);
    }
    let value = BigDecimal::from_str(raw).map_err(|_| AccountError::InvalidInput)?;
    validate_money(&value, 4)?;
    Ok(value)
}
pub fn validate_money(value: &BigDecimal, places: i16) -> Result<(), AccountError> {
    let limit = BigDecimal::from(1_000_000_000_000_000_i64);
    if value.abs() >= limit || value != &value.with_scale(i64::from(places)) {
        return Err(AccountError::InvalidInput);
    }
    Ok(())
}
pub fn validate_currencies(values: &[CurrencySetup]) -> Result<(), AccountError> {
    let mut ids = HashSet::new();
    if values.is_empty() || values.iter().filter(|v| v.is_primary).count() != 1 {
        return Err(AccountError::InvalidInput);
    }
    for value in values {
        if value.currency_id <= 0 || !ids.insert(value.currency_id) {
            return Err(AccountError::InvalidInput);
        }
        validate_money(&value.opening_balance, 4)?;
    }
    Ok(())
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    pub currencies: Vec<AccountCurrency>,
    pub id: i64,
    pub person_id: i64,
    pub name: String,
    pub alias: Option<String>,
    pub account_type_id: i64,
    pub account_type_name: String,
    pub category: String,
    pub status: AccountStatus,
    pub credit_card_settings: Option<crate::credit_card::CardSettings>,
}
#[derive(Clone, Debug, Default)]
pub struct AccountCreateOptions {
    pub key: Option<String>,
    pub card_settings: Option<crate::credit_card::CardSettings>,
}
#[derive(Clone, Debug, Default)]
pub struct AccountFilter {
    pub currency_id: Option<i64>,
    pub category: Option<String>,
    pub account_type_id: Option<i64>,
    pub status: Option<AccountStatus>,
}
#[derive(Clone, Debug, Default)]
pub enum AliasPatch {
    #[default]
    Keep,
    Set(Option<String>),
}
#[derive(Clone, Debug)]
pub enum AccountChange {
    Currency(CurrencyChange),
    Update {
        name: Option<String>,
        alias: AliasPatch,
        account_type_id: Option<i64>,
    },
    SetStatus(AccountStatus),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccountError {
    Storage,
    NotFound,
    SelfPersonRequired,
    InvalidType,
    InvalidInput,
    Closed,
    /// An inactive account takes no new money.
    Inactive,
    InvalidCurrency,
    CurrencyExists,
    CurrencyInactive,
    PrimaryCurrency,
    LastCurrency,
    NonzeroBalance,
    CardConfiguration,
    BillingTimezoneUnavailable,
    CardImmutable,
    CardObligations,
    IdempotencyConflict,
}
#[async_trait]
pub trait AccountStore: Send + Sync {
    async fn list(&self, user_id: i64, filter: AccountFilter)
    -> Result<Vec<Account>, AccountError>;
    async fn get(&self, user_id: i64, id: i64) -> Result<Option<Account>, AccountError>;
    async fn create(
        &self,
        user_id: i64,
        name: &str,
        alias: Option<&str>,
        account_type_id: i64,
        currencies: &[CurrencySetup],
    ) -> Result<Account, AccountError>;
    async fn create_configured(
        &self,
        user_id: i64,
        name: &str,
        alias: Option<&str>,
        account_type_id: i64,
        currencies: &[CurrencySetup],
        options: AccountCreateOptions,
    ) -> Result<Account, AccountError> {
        if options.card_settings.is_some() || options.key.is_some() {
            return Err(AccountError::Storage);
        }
        self.create(user_id, name, alias, account_type_id, currencies)
            .await
    }
    async fn change(
        &self,
        user_id: i64,
        id: i64,
        change: AccountChange,
    ) -> Result<Account, AccountError>;
}
pub fn normalize_text(s: &str, limit: usize) -> Result<String, AccountError> {
    let s = s.trim();
    if s.is_empty() || s.chars().count() > limit || s.chars().any(char::is_control) {
        return Err(AccountError::InvalidInput);
    }
    Ok(s.to_owned())
}
pub fn normalize_alias(s: Option<&str>) -> Result<Option<String>, AccountError> {
    s.filter(|v| !v.trim().is_empty())
        .map(|v| normalize_text(v, 50))
        .transpose()
}
pub struct Accounts {
    store: Arc<dyn AccountStore>,
}
impl Accounts {
    pub fn new(store: Arc<dyn AccountStore>) -> Self {
        Self { store }
    }
    pub async fn list(&self, user: i64, f: AccountFilter) -> Result<Vec<Account>, AccountError> {
        if f.currency_id.is_some_and(|id| id <= 0)
            || f.account_type_id.is_some_and(|id| id <= 0)
            || f.category
                .as_deref()
                .is_some_and(|c| !matches!(c, "transactional" | "savings" | "credit"))
        {
            return Err(AccountError::InvalidInput);
        }
        self.store.list(user, f).await
    }
    pub async fn get(&self, user: i64, id: i64) -> Result<Account, AccountError> {
        if id <= 0 {
            return Err(AccountError::InvalidInput);
        }
        self.store
            .get(user, id)
            .await?
            .ok_or(AccountError::NotFound)
    }
    pub async fn create(
        &self,
        user: i64,
        name: &str,
        alias: Option<&str>,
        type_id: i64,
        currencies: &[CurrencySetup],
    ) -> Result<Account, AccountError> {
        self.create_configured(
            user,
            name,
            alias,
            type_id,
            currencies,
            AccountCreateOptions::default(),
        )
        .await
    }
    pub async fn create_configured(
        &self,
        user: i64,
        name: &str,
        alias: Option<&str>,
        type_id: i64,
        currencies: &[CurrencySetup],
        options: AccountCreateOptions,
    ) -> Result<Account, AccountError> {
        if type_id <= 0 {
            return Err(AccountError::InvalidInput);
        }
        validate_currencies(currencies)?;
        let name = normalize_text(name, 150)?;
        let alias = normalize_alias(alias)?;
        if let Some(key) = options.key.as_deref() {
            crate::transaction::validate_key(key).map_err(|_| AccountError::InvalidInput)?;
        }
        if let Some(settings) = &options.card_settings {
            settings
                .validate(4)
                .map_err(|_| AccountError::CardConfiguration)?;
            if options.key.is_none()
                || settings.version != 1
                || currencies.len() != 1
                || !currencies[0].opening_balance.is_zero()
            {
                return Err(AccountError::CardConfiguration);
            }
        }
        self.store
            .create_configured(user, &name, alias.as_deref(), type_id, currencies, options)
            .await
    }
    pub async fn currency(
        &self,
        user: i64,
        id: i64,
        change: CurrencyChange,
    ) -> Result<Account, AccountError> {
        let currency_id = match &change {
            CurrencyChange::Add(v) => {
                validate_money(&v.opening_balance, 4)?;
                if v.is_primary {
                    return Err(AccountError::InvalidInput);
                }
                v.currency_id
            }
            CurrencyChange::Reactivate(id)
            | CurrencyChange::MakePrimary(id)
            | CurrencyChange::Deactivate(id) => *id,
        };
        if id <= 0 || currency_id <= 0 {
            return Err(AccountError::InvalidInput);
        }
        self.store
            .change(user, id, AccountChange::Currency(change))
            .await
    }
    pub async fn update(
        &self,
        user: i64,
        id: i64,
        name: Option<&str>,
        alias: AliasPatch,
        type_id: Option<i64>,
    ) -> Result<Account, AccountError> {
        if id <= 0
            || type_id.is_some_and(|v| v <= 0)
            || (name.is_none() && matches!(alias, AliasPatch::Keep) && type_id.is_none())
        {
            return Err(AccountError::InvalidInput);
        }
        let name = name.map(|v| normalize_text(v, 150)).transpose()?;
        let alias = match alias {
            AliasPatch::Keep => AliasPatch::Keep,
            AliasPatch::Set(v) => AliasPatch::Set(normalize_alias(v.as_deref())?),
        };
        self.store
            .change(
                user,
                id,
                AccountChange::Update {
                    name,
                    alias,
                    account_type_id: type_id,
                },
            )
            .await
    }
    pub async fn set_status(
        &self,
        user: i64,
        id: i64,
        status: AccountStatus,
    ) -> Result<Account, AccountError> {
        if id <= 0 {
            return Err(AccountError::InvalidInput);
        }
        self.store
            .change(user, id, AccountChange::SetStatus(status))
            .await
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    #[test]
    fn text_and_alias_boundaries() {
        assert_eq!(
            normalize_text("\u{2003}Wallet\u{2003}", 150),
            Ok("Wallet".into())
        );
        for (value, limit) in [("é".repeat(150), 150), ("é".repeat(50), 50)] {
            assert!(normalize_text(&value, limit).is_ok());
            assert!(normalize_text(&(value + "x"), limit).is_err());
        }
        for value in ["", "  ", "A\nB", "A\0B"] {
            assert!(normalize_text(value, 150).is_err());
        }
        assert_eq!(normalize_alias(None), Ok(None));
        assert_eq!(normalize_alias(Some("  ")), Ok(None));
        assert_eq!(normalize_alias(Some(" Cash ")), Ok(Some("Cash".into())));
        assert!(normalize_alias(Some("A\nB")).is_err());
        assert_eq!(
            AccountStatus::parse("other"),
            Err(AccountError::InvalidInput)
        );
    }
    #[test]
    fn currency_selection_and_decimal_validation() {
        for raw in [
            "",
            " ",
            "1e2",
            "NaN",
            "+1",
            "1.",
            ".1",
            "--1",
            "1.00001",
            "1000000000000000",
            "-1000000000000000",
        ] {
            assert_eq!(parse_money(raw), Err(AccountError::InvalidInput), "{raw}");
        }
        for raw in ["0", "-0", "-25.00", "999999999999999.9999", "1.230000"] {
            assert!(parse_money(raw).is_ok(), "{raw}");
        }
        assert!(validate_money(&parse_money("1.23000").unwrap(), 2).is_ok());
        assert!(validate_money(&parse_money("1.231").unwrap(), 2).is_err());
        assert!(validate_money(&parse_money("1.1").unwrap(), 0).is_err());
        assert!(validate_currencies(&[]).is_err());
        for values in [
            vec![CurrencySetup::zero(1, false)],
            vec![CurrencySetup::zero(1, true), CurrencySetup::zero(2, true)],
            vec![CurrencySetup::zero(1, true), CurrencySetup::zero(1, false)],
            vec![CurrencySetup::zero(0, true)],
        ] {
            assert!(validate_currencies(&values).is_err());
        }
        assert!(
            validate_currencies(&[CurrencySetup::zero(1, true), CurrencySetup::zero(2, false)])
                .is_ok()
        );
    }
    #[derive(Default)]
    struct Recording(Mutex<Vec<String>>);
    #[async_trait]
    impl AccountStore for Recording {
        async fn list(&self, user: i64, f: AccountFilter) -> Result<Vec<Account>, AccountError> {
            assert_eq!(user, 42);
            assert_eq!(f.category.as_deref(), Some("savings"));
            assert_eq!(f.account_type_id, Some(9));
            assert_eq!(f.status, Some(AccountStatus::Inactive));
            self.0.lock().unwrap().push("list".into());
            Ok(vec![])
        }
        async fn get(&self, user: i64, id: i64) -> Result<Option<Account>, AccountError> {
            assert_eq!((user, id), (42, 7));
            self.0.lock().unwrap().push("get".into());
            Ok(None)
        }
        async fn create(
            &self,
            user: i64,
            name: &str,
            alias: Option<&str>,
            type_id: i64,
            _: &[CurrencySetup],
        ) -> Result<Account, AccountError> {
            assert_eq!(
                (user, name, alias, type_id),
                (42, "Wallet", Some("Cash"), 9)
            );
            self.0.lock().unwrap().push("create".into());
            Err(AccountError::Storage)
        }
        async fn change(
            &self,
            user: i64,
            id: i64,
            c: AccountChange,
        ) -> Result<Account, AccountError> {
            assert_eq!((user, id), (42, 7));
            let label = match c {
                AccountChange::Update {
                    name,
                    alias,
                    account_type_id,
                } => {
                    assert_eq!(name.as_deref(), Some("Wallet"));
                    assert_eq!(account_type_id, Some(9));
                    match alias {
                        AliasPatch::Set(None) => "clear",
                        AliasPatch::Keep => "keep",
                        AliasPatch::Set(Some(v)) => {
                            assert_eq!(v, "Cash");
                            "set"
                        }
                    }
                }
                AccountChange::Currency(_) => unreachable!(),
                AccountChange::SetStatus(s) => {
                    assert_eq!(s, AccountStatus::Closed);
                    "close"
                }
            };
            self.0.lock().unwrap().push(label.into());
            Err(AccountError::Closed)
        }
    }
    #[tokio::test]
    async fn validates_before_store_and_preserves_normalization_and_failures() {
        let store = Arc::new(Recording::default());
        let accounts = Accounts::new(store.clone());
        assert_eq!(
            accounts
                .create(42, " ", None, 9, &[CurrencySetup::zero(1, true)])
                .await,
            Err(AccountError::InvalidInput)
        );
        assert_eq!(
            accounts
                .create(42, "Wallet", None, 0, &[CurrencySetup::zero(1, true)])
                .await,
            Err(AccountError::InvalidInput)
        );
        assert_eq!(accounts.get(42, 0).await, Err(AccountError::InvalidInput));
        assert_eq!(
            accounts.update(42, 7, None, AliasPatch::Keep, None).await,
            Err(AccountError::InvalidInput)
        );
        assert_eq!(
            accounts
                .update(42, 7, Some("Wallet"), AliasPatch::Keep, Some(-1))
                .await,
            Err(AccountError::InvalidInput)
        );
        assert_eq!(
            accounts.set_status(42, 0, AccountStatus::Closed).await,
            Err(AccountError::InvalidInput)
        );
        assert_eq!(
            accounts
                .list(
                    42,
                    AccountFilter {
                        category: Some("investment".into()),
                        ..Default::default()
                    }
                )
                .await,
            Err(AccountError::InvalidInput)
        );
        assert_eq!(
            accounts
                .list(
                    42,
                    AccountFilter {
                        account_type_id: Some(0),
                        ..Default::default()
                    }
                )
                .await,
            Err(AccountError::InvalidInput)
        );
        assert!(store.0.lock().unwrap().is_empty());
        assert_eq!(
            accounts
                .create(
                    42,
                    " Wallet ",
                    Some(" Cash "),
                    9,
                    &[CurrencySetup::zero(1, true)]
                )
                .await,
            Err(AccountError::Storage)
        );
        assert_eq!(accounts.get(42, 7).await, Err(AccountError::NotFound));
        assert_eq!(
            accounts
                .list(
                    42,
                    AccountFilter {
                        category: Some("savings".into()),
                        account_type_id: Some(9),
                        status: Some(AccountStatus::Inactive),
                        currency_id: None,
                    }
                )
                .await,
            Ok(vec![])
        );
        for alias in [
            AliasPatch::Keep,
            AliasPatch::Set(Some(" Cash ".into())),
            AliasPatch::Set(None),
            AliasPatch::Set(Some(" ".into())),
        ] {
            assert_eq!(
                accounts
                    .update(42, 7, Some(" Wallet "), alias, Some(9))
                    .await,
                Err(AccountError::Closed)
            );
        }
        assert_eq!(
            accounts.set_status(42, 7, AccountStatus::Closed).await,
            Err(AccountError::Closed)
        );
        assert_eq!(
            *store.0.lock().unwrap(),
            vec![
                "create", "get", "list", "keep", "set", "clear", "clear", "close"
            ]
        );
    }
}
