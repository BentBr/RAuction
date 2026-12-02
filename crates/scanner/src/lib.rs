//! The scanner service: the update-aware scan loop, the catalogue sync and the
//! daily prune. `main` wires them to the environment, the Blizzard client and
//! Postgres; everything here is driven through traits and an injected clock so
//! it can be tested with a scripted source.

mod app;
mod catalogue_loop;
mod catalogue_sync;
mod error;
mod item_lookup;
mod progress;
mod prune;
mod round_log;
mod runner;
mod scan;
mod settings;
mod shutdown;
mod store;
mod tooltip_sync;

pub use app::{run, serve};
pub use catalogue_loop::{CatalogueClocks, CatalogueTiming, catalogue_loop};
pub use catalogue_sync::{CatalogueSettings, ListedSync, sync_catalogue, sync_listed, sync_search};
pub use error::ScannerError;
pub use prune::{PruneLimits, PruneRun, prune, prune_due, prune_loop};
pub use runner::Scanner;
pub use scan::{CheckOutcome, Checked, Endpoint, ScanReport, check_endpoint, scan_once};
pub use settings::{Settings, blizzard_config, house_sets, schedule};
pub use shutdown::{Shutdown, ShutdownTrigger};
pub use store::StoreSetup;
