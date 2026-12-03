//! Pure domain core of RAuction: money, IDs, listings, the variant key, the
//! sold rule, the clock and the source traits. No I/O, no internal crate
//! dependencies (enforced by `crates/arch-tests`).

pub mod catalogue;
pub mod clock;
pub mod deals;
pub mod failure;
pub mod fees;
pub mod ids;
pub mod listing;
pub mod money;
pub mod monotonic;
pub mod ruleset_views;
pub mod rulesets;
pub mod scan_status;
pub mod schedule;
pub mod sold;
pub mod source;
pub mod text_set;
pub mod tooltip;
pub mod variant;
pub mod variant_label;
pub mod views;

pub use catalogue::{
    CatalogueItem, CatalogueSource, ItemClass, LOOKUP_RETRY_DAYS, NameSource, ResolvedItem,
};
pub use clock::{Clock, FixedClock, SystemClock};
pub use deals::{Deal, DealFilter, DealInput, DealParams, ah_cut_for, deal_order, rank, score};
pub use failure::{NOT_MODIFIED_WITHOUT_SNAPSHOT, STORAGE_FAILURE_PREFIX, ScanFailure};
pub use fees::{DepositRate, FeeRates, SaleFees, deposit_rate_for, unit_sale_fees};
pub use ids::{AuctionId, HouseId, ItemId, ScanId};
pub use listing::{Listing, ParseTimeLeftError, TimeLeft};
pub use money::{Bps, Copper};
pub use monotonic::{MonotonicClock, StepMonotonic, SystemMonotonic};
pub use rulesets::{Faction, HouseAssignment, HouseSet, ParseFactionError, assignments};
pub use scan_status::ScanStatus;
pub use schedule::{Schedule, next_check, next_expected};
pub use sold::{ListingOutcome, outcome_for_missing};
pub use source::{AuctionSource, House, Snapshot, SnapshotKind, SourceError};
pub use text_set::UnknownText;
pub use tooltip::{
    Found, Held, TOOLTIP_SHAPE, Tooltip, TooltipSet, TooltipSource, TooltipStat, Verdict, judge,
};
pub use variant::Variant;
pub use variant_label::{Stat, TableError, VariantLabel, describe};
