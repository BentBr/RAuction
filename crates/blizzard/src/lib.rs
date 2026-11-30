//! HTTP client for Blizzard's Game Data API. Implements the domain
//! [`rauction_domain::AuctionSource`] trait: OAuth token handling, the house
//! index and item / commodity snapshots, parsed straight into typed listings.
//!
//! Depends only on `rauction-domain` among internal crates. The client secret
//! and the access token never appear in errors, logs or `Debug` output.

mod auctions;
mod client;
mod token;
mod wire;

pub use client::{BlizzardClient, BlizzardConfig};
