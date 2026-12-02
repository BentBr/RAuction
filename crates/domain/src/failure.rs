//! What kind of failure a stored scan error text describes.
//!
//! A failed scan stores the error text of the scanner: either the display text
//! of a [`SourceError`] or [`STORAGE_FAILURE_PREFIX`] followed by the storage
//! error. The text can carry internal detail (response snippets, database
//! messages), so readers outside the scanner only get the [`ScanFailure`].

use serde::Serialize;

use crate::source::SourceError;

/// Starts the stored text of a scan that fetched a snapshot but could not store it.
pub const STORAGE_FAILURE_PREFIX: &str = "storing the snapshot failed:";

/// The stored text of a scan whose source answered "not modified" although no
/// snapshot of that endpoint is stored.
pub const NOT_MODIFIED_WITHOUT_SNAPSHOT: &str = "not modified, but no snapshot is stored";

/// Why a scan failed. The full text stays in the database and the scanner log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum ScanFailure {
    /// The source could not be reached or the request failed.
    SourceUnavailable,
    /// The source answered with an unexpected HTTP status.
    SourceStatus,
    /// The source's answer could not be decoded.
    SourceDecode,
    /// The source rejected the credentials.
    SourceAuth,
    /// The snapshot was fetched but storing it failed.
    Storage,
    /// The source reported "not modified" although nothing is stored to compare with.
    NoSnapshot,
    /// Text that matches none of the above.
    Unknown,
}

impl ScanFailure {
    /// Every category.
    pub const ALL: [Self; 7] = [
        Self::SourceUnavailable,
        Self::SourceStatus,
        Self::SourceDecode,
        Self::SourceAuth,
        Self::Storage,
        Self::NoSnapshot,
        Self::Unknown,
    ];

    /// The category of a stored error text.
    #[must_use]
    pub fn from_stored(text: &str) -> Self {
        let text = text.trim_start();
        if text.starts_with(STORAGE_FAILURE_PREFIX) {
            Self::Storage
        } else if text.starts_with("http error:") {
            Self::SourceUnavailable
        } else if text.starts_with("unexpected status ") {
            Self::SourceStatus
        } else if text.starts_with("decode error:") {
            Self::SourceDecode
        } else if text == "authentication failed" {
            Self::SourceAuth
        } else if text == NOT_MODIFIED_WITHOUT_SNAPSHOT {
            Self::NoSnapshot
        } else {
            Self::Unknown
        }
    }

    /// The category of a source error, the same one its stored text maps to.
    #[must_use]
    pub const fn of_source(error: &SourceError) -> Self {
        match error {
            SourceError::Http(_) => Self::SourceUnavailable,
            SourceError::Status(_) => Self::SourceStatus,
            SourceError::Decode(_) => Self::SourceDecode,
            SourceError::Auth => Self::SourceAuth,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_of_every_source_error_maps_to_its_category() {
        for error in [
            SourceError::Http("connection reset".to_owned()),
            SourceError::Status(503),
            SourceError::Decode("expected value at line 1".to_owned()),
            SourceError::Auth,
        ] {
            assert_eq!(
                ScanFailure::from_stored(&error.to_string()),
                ScanFailure::of_source(&error),
                "{error}"
            );
        }
    }

    #[test]
    fn a_storage_failure_is_recognised_whatever_follows_the_prefix() {
        let text = format!(
            "{STORAGE_FAILURE_PREFIX} duplicate key value violates constraint \"scans_ok_unique\""
        );
        assert_eq!(ScanFailure::from_stored(&text), ScanFailure::Storage);
    }

    #[test]
    fn every_text_the_scanner_records_has_a_category() {
        let recorded = [
            SourceError::Http("x".to_owned()).to_string(),
            SourceError::Status(500).to_string(),
            SourceError::Decode("x".to_owned()).to_string(),
            SourceError::Auth.to_string(),
            format!("{STORAGE_FAILURE_PREFIX} x"),
            NOT_MODIFIED_WITHOUT_SNAPSHOT.to_owned(),
        ];
        for text in recorded {
            assert_ne!(ScanFailure::from_stored(&text), ScanFailure::Unknown, "{text:?}");
        }
    }

    #[test]
    fn text_that_matches_nothing_is_unknown() {
        for text in [
            "",
            "boom",
            "http errors are fine",
            "authentication failed twice",
            "STORING the snapshot failed: x",
        ] {
            assert_eq!(ScanFailure::from_stored(text), ScanFailure::Unknown, "{text:?}");
        }
    }
}
