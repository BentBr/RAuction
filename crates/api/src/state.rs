//! Shared application state.

use std::sync::Arc;

use rauction_config::DealSettings;
use rauction_domain::views::RulesetHouses;
use rauction_domain::{Clock, HouseId, HouseSet, ItemId, MonotonicClock, SystemMonotonic};
use rauction_persistence::Db;
use time::{Date, OffsetDateTime, UtcOffset};

use crate::deal_cache::DealCache;
use crate::error::ApiError;

/// What every handler works with.
#[derive(Debug, Clone)]
pub struct AppState {
    pub db: Db,
    pub clock: Arc<dyn Clock>,
    /// Defaults for the suggested-buys thresholds.
    pub deals: DealSettings,
    /// Scored suggested buys per market and parameters.
    pub deal_cache: Arc<DealCache>,
    /// The configured rulesets in configuration order (`BNET_HOUSE_SETS`).
    pub house_sets: Arc<Vec<HouseSet>>,
    /// Times the health probe and handler; the wall clock is `clock`.
    pub monotonic: Arc<dyn MonotonicClock>,
    /// The scanner's fallback interval in seconds; the health endpoint calls the scanner dead
    /// when no market was checked for twice this long.
    pub scan_interval_seconds: i64,
}

/// The scanner's fallback interval when none is configured: ten minutes.
const DEFAULT_SCAN_INTERVAL_SECONDS: i64 = 600;

impl AppState {
    #[must_use]
    pub fn new(db: Db, clock: Arc<dyn Clock>, deals: DealSettings) -> Self {
        Self {
            db,
            clock,
            deals,
            deal_cache: Arc::new(DealCache::default()),
            house_sets: Arc::new(Vec::new()),
            monotonic: Arc::new(SystemMonotonic::new()),
            scan_interval_seconds: DEFAULT_SCAN_INTERVAL_SECONDS,
        }
    }

    /// The state with the configured rulesets (none by default).
    #[must_use]
    pub fn with_house_sets(mut self, house_sets: Vec<HouseSet>) -> Self {
        self.house_sets = Arc::new(house_sets);
        self
    }

    /// The state with another monotonic timer (tests use a stepping one).
    #[must_use]
    pub fn with_monotonic(mut self, monotonic: Arc<dyn MonotonicClock>) -> Self {
        self.monotonic = monotonic;
        self
    }

    /// The state with the scanner's fallback interval in seconds (`SCAN_INTERVAL_SECONDS`).
    #[must_use]
    pub const fn with_scan_interval_seconds(mut self, seconds: i64) -> Self {
        self.scan_interval_seconds = seconds;
        self
    }

    /// The current time from the injected clock.
    #[must_use]
    pub fn now(&self) -> OffsetDateTime {
        self.clock.now()
    }

    /// The current UTC date: the day whose partial data the sold estimate leaves out.
    #[must_use]
    pub fn today(&self) -> Date {
        self.now().to_offset(UtcOffset::UTC).date()
    }

    /// Fail with 404 unless `house` is a market of this installation.
    ///
    /// # Errors
    /// [`ApiError::NotFound`] for an unknown market, [`ApiError::Storage`] on a database failure.
    pub async fn require_market(&self, house: HouseId) -> Result<(), ApiError> {
        let markets = rauction_persistence::markets::list(&self.db).await?;
        if markets.iter().any(|m| m.house_id == house) {
            Ok(())
        } else {
            Err(ApiError::NotFound("market"))
        }
    }
}

impl AppState {
    /// The configured ruleset `key` with its stored houses.
    ///
    /// # Errors
    /// [`ApiError::NotFound`] for a key no configured set has or whose houses are not stored,
    /// [`ApiError::Storage`] (or unavailable) on a database failure.
    pub async fn require_ruleset(&self, key: &str) -> Result<(HouseSet, RulesetHouses), ApiError> {
        let set = self
            .house_sets
            .iter()
            .find(|set| set.key == key)
            .ok_or(ApiError::NotFound("ruleset"))?;
        let houses = rauction_persistence::read::ruleset_houses(&self.db, key)
            .await?
            .ok_or(ApiError::NotFound("ruleset"))?;
        Ok((set.clone(), houses))
    }

    /// Fail with 404 unless `item` has a catalogue row, a listing or a daily row in `house`.
    ///
    /// # Errors
    /// [`ApiError::NotFound`] for an unknown item, [`ApiError::Storage`] on a database failure.
    pub async fn require_item(&self, house: HouseId, item: ItemId) -> Result<(), ApiError> {
        if rauction_persistence::read::item_exists(&self.db, house, item).await? {
            Ok(())
        } else {
            Err(ApiError::NotFound("item"))
        }
    }
}
