//! Shared application state.

use std::sync::Arc;

use rauction_config::DealSettings;
use rauction_domain::views::RulesetHouses;
use rauction_domain::{Clock, Faction, HouseId, HouseSet, ItemId, MonotonicClock, SystemMonotonic};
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
    /// The expected time between two publications of one endpoint in seconds
    /// (`SCAN_EXPECTED_PERIOD_SECONDS`): the next publication is expected this long after the last.
    pub expected_period_seconds: i64,
}

/// The scanner's fallback interval when none is configured: ten minutes.
const DEFAULT_SCAN_INTERVAL_SECONDS: i64 = 600;

/// The expected time between two publications when none is configured: an hour.
const DEFAULT_EXPECTED_PERIOD_SECONDS: i64 = 3600;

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
            expected_period_seconds: DEFAULT_EXPECTED_PERIOD_SECONDS,
        }
    }

    /// The state with the configured rulesets, which only name and order the rulesets the
    /// scanner stored (none by default: every ruleset is then shown by its key).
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

    /// The state with the expected time between two publications in seconds
    /// (`SCAN_EXPECTED_PERIOD_SECONDS`).
    #[must_use]
    pub const fn with_expected_period_seconds(mut self, seconds: i64) -> Self {
        self.expected_period_seconds = seconds;
        self
    }

    /// The time and the expected publication period the status of a market is measured against.
    #[must_use]
    pub fn scan_timing(&self) -> crate::dto::ScanTiming {
        crate::dto::ScanTiming {
            now: self.clock.now(),
            expected_period_seconds: self.expected_period_seconds,
        }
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

    /// Fail with 404 unless `house` is a market of this installation; otherwise the market's
    /// stored faction (`None` for a house no configured set names).
    ///
    /// # Errors
    /// [`ApiError::NotFound`] for an unknown market, [`ApiError::Storage`] on a database failure.
    pub async fn require_market(&self, house: HouseId) -> Result<Option<Faction>, ApiError> {
        let markets = rauction_persistence::markets::list(&self.db).await?;
        markets
            .iter()
            .find(|m| m.house_id == house)
            .map(|m| m.faction)
            .ok_or(ApiError::NotFound("market"))
    }
}

impl AppState {
    /// The houses of the ruleset `key`, as the scanner stored them. The database alone decides
    /// which rulesets exist: the configuration only names and orders them.
    ///
    /// # Errors
    /// [`ApiError::NotFound`] for a key no stored market names, [`ApiError::Storage`] (or
    /// unavailable) on a database failure.
    pub async fn require_ruleset(&self, key: &str) -> Result<RulesetHouses, ApiError> {
        rauction_persistence::read::ruleset_houses(&self.db, key)
            .await?
            .ok_or(ApiError::NotFound("ruleset"))
    }

    /// The name to show for the ruleset `key`: the configured display name, the key as given
    /// for a ruleset this API's configuration does not know.
    #[must_use]
    pub fn ruleset_name(&self, key: &str) -> String {
        self.house_sets
            .iter()
            .find(|set| set.key == key)
            .map_or_else(|| key.to_owned(), HouseSet::display_name)
    }

    /// Where the ruleset `key` sorts: its position in the configuration, unknown keys after
    /// all configured ones.
    #[must_use]
    pub fn ruleset_position(&self, key: &str) -> usize {
        self.house_sets.iter().position(|set| set.key == key).unwrap_or(self.house_sets.len())
    }
}

impl AppState {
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
