//! Postgres access for RAuction: the only crate that contains SQL. It owns the
//! pool, the installation guard and the repositories; business rules stay in
//! `rauction-domain`.

mod candidates;
pub mod catalogue;
pub mod daily_rebuild;
mod error;
mod installation;
pub mod lookup_failures;
pub mod markets;
mod pool;
pub mod prune;
pub mod read;
mod sales_cause;
mod scan_report;
mod scan_sql;
pub mod scan_writer;
pub mod tooltips;

pub use daily_rebuild::{DailyKey, rebuild_daily};
pub use error::PersistenceError;
pub use installation::{ensure_installation, verify_installation};
pub use markets::MarketRow;
pub use pool::{ConnectOptions, Db, connect, connect_read_only, connect_with};
pub use sales_cause::SalesCause;
pub use scan_report::{StoreTimings, Written};
pub use scan_writer::{
    ScanResult, StoreOptions, record_failure, store_snapshot, store_snapshot_with,
};
