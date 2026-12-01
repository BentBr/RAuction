//! Workflow supply-chain rules: actions pinned by commit SHA, installed tools versioned, one
//! Rust toolchain pin.

use std::fs;
use std::path::{Path, PathBuf};

use rauction_arch_tests::pins::{
    check_action_pins, check_installed_tools, check_toolchain_source, toolchain_channel,
};
use rauction_arch_tests::repo;
use rauction_arch_tests::violation::{Violation, report};

fn yaml_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .flat_map(|entry| {
            let path = entry.path();
            if path.is_dir() { yaml_files(&path) } else { vec![path] }
        })
        .filter(|p| p.extension().is_some_and(|e| e == "yml" || e == "yaml"))
        .collect();
    files.sort();
    files
}

/// Every workflow and every local composite action, with its path relative to the repository.
fn automation_files() -> Vec<(String, String)> {
    let root = repo::root();
    ["workflows", "actions"]
        .iter()
        .flat_map(|dir| yaml_files(&root.join(".github").join(dir)))
        .map(|p| {
            let name = p.strip_prefix(&root).unwrap_or(&p).display().to_string();
            (name, fs::read_to_string(&p).unwrap_or_default())
        })
        .collect()
}

fn violations(check: impl Fn(&str, &str) -> Vec<Violation>) -> Vec<Violation> {
    let files = automation_files();
    assert!(!files.is_empty(), "expected workflow files");
    files.iter().flat_map(|(name, yaml)| check(name, yaml)).collect()
}

#[test]
fn every_action_is_pinned_by_commit_sha() {
    let found = violations(check_action_pins);
    assert!(found.is_empty(), "unpinned actions:\n{}", report(&found));
}

#[test]
fn every_tool_a_workflow_installs_names_its_version() {
    let found = violations(check_installed_tools);
    assert!(found.is_empty(), "unpinned tools:\n{}", report(&found));
}

#[test]
fn the_rust_toolchain_has_one_source() {
    let toml = fs::read_to_string(repo::root().join("rust-toolchain.toml")).unwrap_or_default();
    let channel = toolchain_channel(&toml);
    assert!(channel.is_some(), "rust-toolchain.toml has a channel");
    let channel = channel.unwrap_or_default();
    let found = violations(|name, yaml| check_toolchain_source(name, yaml, &channel));
    assert!(found.is_empty(), "toolchain pins:\n{}", report(&found));
}
