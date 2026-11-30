//! Every workspace package is listed in the release config's `Cargo.lock` entries.

use std::fs;

use rauction_arch_tests::release::{check_lock_entries, lock_packages};
use rauction_arch_tests::repo;
use rauction_arch_tests::violation::report;

#[test]
fn release_config_bumps_every_workspace_package_in_the_lockfile() {
    let config = fs::read_to_string(repo::root().join("release-please-config.json"));
    assert!(config.is_ok(), "release-please-config.json is readable: {config:?}");
    let listed = lock_packages(&config.unwrap_or_default());
    assert!(listed.is_ok(), "release-please-config.json is valid JSON: {listed:?}");
    let members = repo::workspace_packages();
    assert!(members.is_ok(), "cargo metadata failed: {members:?}");
    let violations = check_lock_entries(&members.unwrap_or_default(), &listed.unwrap_or_default());
    assert!(violations.is_empty(), "release config out of step:\n{}", report(&violations));
}
