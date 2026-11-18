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

/// Offered billing zones for Mexico and the 50 US states plus DC.
/// Source: IANA zone1970.tab MX/US entries, reviewed 2026-11-17.
/// Keep regional IDs distinct: matching today's offset does not imply equal rules.
pub const TIMEZONES: &[(&str, &str, &str)] = &[
    ("America/Mexico_City", "Mexico City", "MX"),
    ("America/Cancun", "Cancun", "MX"),
    ("America/Merida", "Merida", "MX"),
    ("America/Monterrey", "Monterrey", "MX"),
    ("America/Matamoros", "Matamoros", "MX"),
    ("America/Chihuahua", "Chihuahua", "MX"),
    ("America/Ciudad_Juarez", "Ciudad Juarez", "MX"),
    ("America/Ojinaga", "Ojinaga", "MX"),
    ("America/Mazatlan", "Mazatlan", "MX"),
    ("America/Bahia_Banderas", "Bahia Banderas", "MX"),
    ("America/Hermosillo", "Hermosillo", "MX"),
    ("America/Tijuana", "Tijuana", "MX"),
    ("America/New_York", "New York", "US"),
    ("America/Detroit", "Detroit", "US"),
    ("America/Kentucky/Louisville", "Kentucky — Louisville", "US"),
    ("America/Kentucky/Monticello", "Kentucky — Monticello", "US"),
    (
        "America/Indiana/Indianapolis",
        "Indiana — Indianapolis",
        "US",
    ),
    ("America/Indiana/Vincennes", "Indiana — Vincennes", "US"),
    ("America/Indiana/Winamac", "Indiana — Winamac", "US"),
    ("America/Indiana/Marengo", "Indiana — Marengo", "US"),
    ("America/Indiana/Petersburg", "Indiana — Petersburg", "US"),
    ("America/Indiana/Vevay", "Indiana — Vevay", "US"),
    ("America/Chicago", "Chicago", "US"),
    ("America/Indiana/Tell_City", "Indiana — Tell City", "US"),
    ("America/Indiana/Knox", "Indiana — Knox", "US"),
    ("America/Menominee", "Menominee", "US"),
    ("America/North_Dakota/Center", "North Dakota — Center", "US"),
    (
        "America/North_Dakota/New_Salem",
        "North Dakota — New Salem",
        "US",
    ),
    ("America/North_Dakota/Beulah", "North Dakota — Beulah", "US"),
    ("America/Denver", "Denver", "US"),
    ("America/Boise", "Boise", "US"),
    ("America/Phoenix", "Phoenix", "US"),
    ("America/Los_Angeles", "Los Angeles", "US"),
    ("America/Anchorage", "Anchorage", "US"),
    ("America/Juneau", "Juneau", "US"),
    ("America/Sitka", "Sitka", "US"),
    ("America/Metlakatla", "Metlakatla", "US"),
    ("America/Yakutat", "Yakutat", "US"),
    ("America/Nome", "Nome", "US"),
    ("America/Adak", "Adak", "US"),
    ("Pacific/Honolulu", "Honolulu", "US"),
];

pub fn is_available_timezone(id: &str) -> bool {
    TIMEZONES.iter().any(|&(available, _, _)| available == id)
}

#[cfg(test)]
mod timezone_tests {
    use super::*;

    #[test]
    fn catalog_is_unique_and_only_offers_mexico_and_us() {
        let ids: std::collections::HashSet<_> = TIMEZONES.iter().map(|row| row.0).collect();
        assert_eq!(ids.len(), TIMEZONES.len());
        assert_eq!(TIMEZONES.iter().filter(|row| row.2 == "MX").count(), 12);
        assert_eq!(TIMEZONES.iter().filter(|row| row.2 == "US").count(), 29);
        assert!(
            TIMEZONES
                .iter()
                .all(|row| !row.1.is_empty() && matches!(row.2, "MX" | "US"))
        );
        for &(id, _, _) in TIMEZONES {
            assert!(is_available_timezone(id));
        }
        for id in [
            "Europe/London",
            "UTC",
            "US/Eastern",
            "Invalid/Zone",
            "",
            " America/Mexico_City ",
        ] {
            assert!(!is_available_timezone(id), "{id}");
        }
    }
}
