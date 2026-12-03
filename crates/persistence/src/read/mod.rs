//! The read side: the queries a read-only API serves.
//!
//! Every query is scoped to one house (except the item catalogue ones), takes the time it
//! needs as a parameter and maps rows into the plain view types of `rauction_domain::views`.

mod categories;
mod deals;
mod history;
mod items;
mod listings;
mod overview;
mod ruleset_item;
mod ruleset_items;
mod rulesets;
mod sales;
mod scans;
mod search;
mod sold;
mod tooltip;
mod window;

pub use categories::categories;
pub use deals::deal_candidates;
pub use history::history;
pub use items::{item_row, item_variants, list_items};
pub use listings::current_listings;
pub use overview::{
    item_exists, item_labels, markets_overview, newest_ok_scan, ping, scanner_activity,
};
pub use ruleset_item::{ruleset_item, vendor_price};
pub use ruleset_items::list_ruleset_items;
pub use rulesets::{ruleset_houses, rulesets};
pub use sales::sales;
pub use scans::{recent_scans, scan_log};
pub use tooltip::item_tooltip;
