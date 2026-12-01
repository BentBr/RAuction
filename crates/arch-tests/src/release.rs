//! `Cargo.lock` stays in step with the released version.
//!
//! release-please bumps the workspace version in `Cargo.toml`, and the images
//! build with `--locked`, so the lockfile entry of every workspace package must
//! be bumped too.

use serde_json::Value;

use crate::violation::Violation;

const CONFIG_FILE: &str = "release-please-config.json";

/// Package names whose `Cargo.lock` version the release config bumps: the
/// `toml` extra-files for `Cargo.lock` with a `@.name.value=='<package>'` filter.
///
/// # Errors
/// When `config` is not valid JSON.
pub fn lock_packages(config: &str) -> Result<Vec<String>, serde_json::Error> {
    let value: Value = serde_json::from_str(config)?;
    let mut names = Vec::new();
    let packages = value.get("packages").and_then(Value::as_object);
    for package in packages.into_iter().flat_map(|p| p.values()) {
        let extras = package.get("extra-files").and_then(Value::as_array);
        for extra in extras.into_iter().flatten() {
            if extra.get("path").and_then(Value::as_str) != Some("Cargo.lock") {
                continue;
            }
            let jsonpath = extra.get("jsonpath").and_then(Value::as_str).unwrap_or_default();
            if let Some(name) = filter_name(jsonpath) {
                names.push(name.to_owned());
            }
        }
    }
    Ok(names)
}

/// `X` from a jsonpath containing `@.name.value=='X'`.
///
/// release-please parses TOML into tagged values, so a string is reached through
/// `.value`; a filter on `@.name=='X'` matches nothing and leaves the lock stale.
fn filter_name(jsonpath: &str) -> Option<&str> {
    let rest = jsonpath.split_once("@.name.value=='")?.1;
    rest.split_once('\'').map(|(name, _)| name)
}

/// Violations: a workspace member missing from the lock entries, and an entry
/// naming a package that is not a member.
#[must_use]
pub fn check_lock_entries(members: &[String], listed: &[String]) -> Vec<Violation> {
    let missing = members.iter().filter(|m| !listed.contains(m)).map(|m| {
        Violation::new(CONFIG_FILE, format!("workspace package `{m}` has no Cargo.lock entry"))
    });
    let unknown = listed.iter().filter(|l| !members.contains(l)).map(|l| {
        Violation::new(CONFIG_FILE, format!("Cargo.lock entry `{l}` is not a workspace package"))
    });
    missing.chain(unknown).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = r#"{"packages": {".": {"extra-files": [
        "Cargo.toml",
        {"type": "toml", "path": "Cargo.lock", "jsonpath": "$.package[?(@.name.value=='a')].version"},
        {"type": "json", "path": "other.json", "jsonpath": "$.package[?(@.name.value=='z')].version"},
        {"type": "toml", "path": "Cargo.lock", "jsonpath": "$.package[?(@.name.value=='b')].version"}
    ]}}}"#;

    #[test]
    fn a_filter_without_the_value_step_is_not_a_lock_entry() {
        let config = r#"{"packages": {".": {"extra-files": [
            {"type": "toml", "path": "Cargo.lock", "jsonpath": "$.package[?(@.name=='a')].version"}
        ]}}}"#;
        assert!(lock_packages(config).unwrap().is_empty(), "the untagged form matches nothing");
    }

    #[test]
    fn reads_the_lock_entries() {
        let names = lock_packages(CONFIG).unwrap();
        assert_eq!(names, vec!["a", "b"], "only Cargo.lock entries count");
    }

    #[test]
    fn invalid_json_is_an_error() {
        assert!(lock_packages("{").is_err(), "not JSON");
    }

    #[test]
    fn matching_lists_pass() {
        let members = vec!["a".to_owned(), "b".to_owned()];
        assert!(check_lock_entries(&members, &members).is_empty(), "same sets");
    }

    #[test]
    fn missing_and_unknown_entries_are_violations() {
        let members = vec!["a".to_owned(), "b".to_owned()];
        let listed = vec!["a".to_owned(), "gone".to_owned()];
        let v = check_lock_entries(&members, &listed);
        assert_eq!(v.len(), 2, "{v:?}");
        assert!(v.iter().any(|x| x.detail.contains("`b` has no")), "missing member: {v:?}");
        assert!(v.iter().any(|x| x.detail.contains("`gone` is not")), "unknown entry: {v:?}");
    }
}
