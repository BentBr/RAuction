//! The routes under `/api/v1`, one group per file. All are `GET`.
//!
//! Every group registers its handlers through a `configure` function that
//! `api_scope` calls on the one `/api/v1` scope: a second scope with the same
//! prefix would shadow the first.
#![expect(
    unreachable_pub,
    reason = "the route attribute macros expand each handler into a public struct with the function nested in its impl"
)]

pub mod categories;
pub mod deals;
pub mod docs;
pub mod health;
pub mod history;
pub mod items;
pub mod listings;
pub mod markets;
pub mod ruleset_deals;
pub mod rulesets;
pub mod sales;
pub mod scans;
pub mod tooltip;

use actix_web::{Scope, web};

/// Description of the `house_id` path parameter.
pub(crate) const HOUSE_ID: &str = "Blizzard auction house ID of the market (see `/markets`).";

/// The `/api/v1` scope with every route group.
#[must_use]
pub fn api_scope() -> Scope {
    web::scope("/api/v1")
        .configure(health::configure)
        .configure(markets::configure)
        .configure(rulesets::configure)
        .configure(categories::configure)
        .configure(items::configure)
        .configure(listings::configure)
        .configure(history::configure)
        .configure(sales::configure)
        .configure(deals::configure)
        .configure(ruleset_deals::configure)
        .configure(scans::configure)
        .configure(tooltip::configure)
}
