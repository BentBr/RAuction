//! The read side: the queries a read-only API serves. Every query is scoped to
//! one house, takes the time it needs as a parameter and maps rows into the
//! plain view types of `rauction_domain::views`.

mod categories;
mod deals;
mod history;
mod items;
mod listings;
mod scans;
mod search;
mod sold;
mod window;

pub use categories::categories;
pub use deals::deal_candidates;
pub use history::history;
pub use items::{item_variants, list_items};
pub use listings::current_listings;
pub use scans::recent_scans;
