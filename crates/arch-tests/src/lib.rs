//! Repository rules enforced as tests.
//!
//! Each module holds pure checker functions that take repo content and
//! return [`violation::Violation`]s. The integration tests under `tests/`
//! run them against the real repository, so `cargo test -p rauction-arch-tests`
//! (pre-push) and `cargo test --workspace` (CI) enforce them.

pub mod deps;
pub mod docs;
pub mod pins;
pub mod release;
pub mod repo;
pub mod rules;
pub mod skills;
pub mod sql;
pub mod violation;
pub mod workflows;
