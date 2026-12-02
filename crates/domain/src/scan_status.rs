//! How a stored scan ended.

use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::text_set::{UnknownText, member};

/// How a stored scan ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum ScanStatus {
    /// The snapshot was stored.
    Ok,
    /// The snapshot could not be fetched or stored.
    Failed,
    /// The snapshot was far smaller than the previous one and nothing was written.
    Rejected,
}

impl ScanStatus {
    /// Every status.
    pub const ALL: [Self; 3] = [Self::Ok, Self::Failed, Self::Rejected];

    /// The stored and wire text.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Failed => "failed",
            Self::Rejected => "rejected",
        }
    }
}

impl FromStr for ScanStatus {
    type Err = UnknownText;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        member("scan status", &Self::ALL, Self::as_str, text)
    }
}
