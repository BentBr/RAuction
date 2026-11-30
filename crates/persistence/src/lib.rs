//! Postgres access for rauction: the only crate that contains SQL. It owns the
//! pool, the installation guard and the repositories; business rules stay in
//! `rauction-domain`.

mod error;
mod installation;
pub mod markets;
mod pool;

pub use error::{InstallationKey, PersistenceError};
pub use installation::ensure_installation;
pub use markets::MarketRow;
pub use pool::connect;
