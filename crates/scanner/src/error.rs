//! The scanner's error type.

use rauction_domain::{ItemId, SourceError};
use rauction_persistence::PersistenceError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ScannerError {
    #[error(transparent)]
    Source(#[from] SourceError),
    #[error(transparent)]
    Persistence(#[from] PersistenceError),
    /// The item search returned a page whose highest ID is not past the cursor.
    #[error("the item search did not advance past item {after}")]
    NoProgress { after: ItemId },
    #[error("invalid setting: {0}")]
    Setting(&'static str),
    #[error("cannot listen for shutdown signals: {0}")]
    Signal(#[from] std::io::Error),
}
