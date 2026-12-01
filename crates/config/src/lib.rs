//! Typed configuration read from environment variables.
//!
//! Every settings struct offers `from_env()` (process environment) and
//! `from_map()` (an explicit map, used by tests). Loading `.env` into the
//! process environment is the binaries' job, not this crate's.

pub mod api;
pub mod blizzard;
pub mod common;
pub mod deals;
pub mod house_sets;
pub mod installation;
pub mod scan;

pub use api::ApiSettings;
pub use blizzard::BlizzardSettings;
pub use common::{ConfigError, DatabaseSettings};
pub use deals::DealSettings;
pub use house_sets::HouseSetting;
pub use installation::InstallationSettings;
pub use scan::ScanSettings;
