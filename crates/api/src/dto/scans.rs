use rauction_domain::views::ScanRow;
use rauction_domain::{ScanFailure, ScanStatus, SnapshotKind};
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;

/// One stored scan of a market.
#[derive(Debug, Serialize, ToSchema)]
pub struct ScanDto {
    pub id: i64,
    /// `items` or `commodities`.
    pub kind: SnapshotKind,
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
    pub status: ScanStatus,
    /// The category of the failure of a `failed` scan; `null` for scans that did not fail.
    /// The stored error text is never returned.
    #[schema(required = true)]
    pub error: Option<ScanFailure>,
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
            error: scan.error.as_deref().map(ScanFailure::from_stored),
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
            kind: SnapshotKind::Items,
            started_at: OffsetDateTime::UNIX_EPOCH,
            source_modified_at: None,
            listing_count: 0,
            skipped_count: 0,
            status: ScanStatus::Failed,
            error: error.map(str::to_owned),
        }
    }

    #[test]
    fn the_stored_text_becomes_a_category() {
        let stored = format!("{STORAGE_FAILURE_PREFIX} violates constraint \"scans_ok_unique\"");
        for (text, kind) in [
            ("http error: timed out", ScanFailure::SourceUnavailable),
            ("unexpected status 502", ScanFailure::SourceStatus),
            ("decode error: expected value", ScanFailure::SourceDecode),
            ("authentication failed", ScanFailure::SourceAuth),
            (stored.as_str(), ScanFailure::Storage),
            ("something else entirely", ScanFailure::Unknown),
        ] {
            assert_eq!(ScanDto::from(row(Some(text))).error, Some(kind), "{text}");
        }
        assert_eq!(ScanDto::from(row(None)).error, None, "no error stays null");
    }

    #[test]
    fn kind_status_and_category_keep_their_wire_text() {
        let sent = serde_json::to_value(ScanDto::from(row(Some("authentication failed"))))
            .expect("serializes");
        assert_eq!(sent["kind"], "items", "kind");
        assert_eq!(sent["status"], "failed", "status");
        assert_eq!(sent["error"], "source_auth", "category");
    }
}
