use rauction_domain::FailureKind;
use rauction_domain::views::ScanRow;
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;

/// Why a scan failed. The full text stays in the database and the scanner log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ScanErrorKind {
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
    /// The source reported "not modified" although no snapshot is stored.
    NoSnapshot,
    /// None of the above.
    Unknown,
}

impl From<FailureKind> for ScanErrorKind {
    fn from(kind: FailureKind) -> Self {
        match kind {
            FailureKind::SourceUnavailable => Self::SourceUnavailable,
            FailureKind::SourceStatus => Self::SourceStatus,
            FailureKind::SourceDecode => Self::SourceDecode,
            FailureKind::SourceAuth => Self::SourceAuth,
            FailureKind::Storage => Self::Storage,
            FailureKind::NoSnapshot => Self::NoSnapshot,
            FailureKind::Unknown => Self::Unknown,
        }
    }
}

/// One stored scan of a market.
#[derive(Debug, Serialize, ToSchema)]
pub struct ScanDto {
    pub id: i64,
    /// `items` or `commodities`.
    pub kind: String,
    #[serde(with = "time::serde::rfc3339")]
    pub started_at: OffsetDateTime,
    /// When the source published the scanned snapshot; `null` for a failed scan.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    pub source_modified_at: Option<OffsetDateTime>,
    pub listing_count: i32,
    /// Auctions skipped (bid-only or quantity 0).
    pub skipped_count: i32,
    /// `ok`, `failed` or `rejected` (a snapshot far smaller than the previous one).
    pub status: String,
    /// The category of the failure of a `failed` scan; `null` for scans that did not fail.
    /// The stored error text is never returned.
    #[schema(required = true)]
    pub error: Option<ScanErrorKind>,
}

impl From<ScanRow> for ScanDto {
    fn from(scan: ScanRow) -> Self {
        Self {
            id: scan.id.0,
            kind: scan.kind,
            started_at: scan.started_at,
            source_modified_at: scan.source_modified_at,
            listing_count: scan.listing_count,
            skipped_count: scan.skipped_count,
            status: scan.status,
            error: scan.error.as_deref().map(|text| FailureKind::from_stored(text).into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use rauction_domain::{STORAGE_FAILURE_PREFIX, ScanId};

    use super::*;

    fn row(error: Option<&str>) -> ScanRow {
        ScanRow {
            id: ScanId(1),
            kind: "items".to_owned(),
            started_at: OffsetDateTime::UNIX_EPOCH,
            source_modified_at: None,
            listing_count: 0,
            skipped_count: 0,
            status: "failed".to_owned(),
            error: error.map(str::to_owned),
        }
    }

    #[test]
    fn the_stored_text_becomes_a_category() {
        let stored = format!("{STORAGE_FAILURE_PREFIX} violates constraint \"scans_ok_unique\"");
        for (text, kind) in [
            ("http error: timed out", ScanErrorKind::SourceUnavailable),
            ("unexpected status 502", ScanErrorKind::SourceStatus),
            ("decode error: expected value", ScanErrorKind::SourceDecode),
            ("authentication failed", ScanErrorKind::SourceAuth),
            (stored.as_str(), ScanErrorKind::Storage),
            ("something else entirely", ScanErrorKind::Unknown),
        ] {
            assert_eq!(ScanDto::from(row(Some(text))).error, Some(kind), "{text}");
        }
        assert_eq!(ScanDto::from(row(None)).error, None, "no error stays null");
    }
}
