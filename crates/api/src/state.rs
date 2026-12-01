//! Shared application state.

use std::sync::Arc;

use rauction_config::DealSettings;
use rauction_domain::{Clock, HouseId, ItemId};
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
}

impl AppState {
    #[must_use]
    pub fn new(db: Db, clock: Arc<dyn Clock>, deals: DealSettings) -> Self {
        Self { db, clock, deals, deal_cache: Arc::new(DealCache::default()) }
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
