use rauction_domain::views::ScanRow;
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;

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
    pub source_modified_at: Option<OffsetDateTime>,
    pub listing_count: i32,
    /// Auctions skipped (bid-only or quantity 0).
    pub skipped_count: i32,
    /// `ok`, `failed` or `rejected` (a snapshot far smaller than the previous one).
    pub status: String,
    /// What went wrong, for a `failed` scan.
    pub error: Option<String>,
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
            error: scan.error,
        }
    }
}
