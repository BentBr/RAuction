//! HTTP client for Blizzard's Game Data API. Implements the domain
//! [`rauction_domain::AuctionSource`] and [`rauction_domain::CatalogueSource`]
//! traits: OAuth token handling, the house index and item / commodity snapshots
//! parsed straight into typed listings, and the static item catalogue.
//!
//! Depends only on `rauction-domain` among internal crates. The client secret
//! and the access token never appear in errors, logs or `Debug` output.

mod auctions;
mod catalogue;
mod client;
mod token;
mod tooltip;
mod wire;

pub use client::{BlizzardClient, BlizzardConfig};
