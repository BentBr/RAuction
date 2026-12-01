//! Workflow supply-chain rules: every action is pinned by commit SHA, every tool a workflow
//! installs names its version, and the Rust toolchain is named once.

use yaml_rust2::{Yaml, YamlLoader};

use crate::violation::Violation;

/// The workflow-level variable that carries the toolchain channel.
pub const TOOLCHAIN_VARIABLE: &str = "RUST_TOOLCHAIN";

fn key<'a>(map: &'a Yaml, name: &str) -> Option<&'a Yaml> {
    map.as_hash()?.get(&Yaml::String(name.to_owned()))
}

fn load(path: &str, yaml: &str) -> Result<Yaml, Violation> {
    YamlLoader::load_from_str(yaml)
        .map_err(|e| Violation::new(path, format!("invalid YAML: {e}")))?
        .into_iter()
        .next()
        .ok_or_else(|| Violation::new(path, "empty file"))
}

/// Every step of a workflow (`jobs.<job>.steps`) or of a composite action (`runs.steps`),
/// with the name of the job it belongs to (`action` for a composite action).
fn steps(doc: &Yaml) -> Vec<(String, &Yaml)> {
    let mut found = Vec::new();
    if let Some(jobs) = key(doc, "jobs").and_then(Yaml::as_hash) {
        for (name, job) in jobs {
            let list = key(job, "steps").and_then(Yaml::as_vec).into_iter().flatten();
            found.extend(list.map(|step| (name.as_str().unwrap_or("?").to_owned(), step)));
        }
    }
    if let Some(list) = key(doc, "runs").and_then(|r| key(r, "steps")).and_then(Yaml::as_vec) {
        found.extend(list.iter().map(|step| ("action".to_owned(), step)));
    }
    found
}

fn is_commit_sha(text: &str) -> bool {
    text.len() == 40 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Violations for a `uses:` reference that is not pinned by a 40 character commit SHA.
/// Local actions (`./...`) and `docker://` images are not checked here.
#[must_use]
pub fn check_action_pins(path: &str, yaml: &str) -> Vec<Violation> {
    let doc = match load(path, yaml) {
        Ok(doc) => doc,
        Err(violation) => return vec![violation],
    };
    // Steps, and the reusable workflows that jobs call.
    let called =
        key(&doc, "jobs").and_then(Yaml::as_hash).into_iter().flatten().filter_map(
            |(name, job)| Some((name.as_str()?.to_owned(), key(job, "uses")?.as_str()?)),
        );
    let references = steps(&doc)
        .into_iter()
        .filter_map(|(job, step)| Some((job, key(step, "uses")?.as_str()?)))
        .chain(called);
    references
        .into_iter()
        .filter(|(_, uses)| !uses.starts_with("./") && !uses.starts_with("docker://"))
        .filter(|(_, uses)| !uses.split_once('@').is_some_and(|(_, pin)| is_commit_sha(pin)))
        .map(|(job, uses)| {
            Violation::new(
                path,
                format!(
                    "job `{job}`: `{uses}` is not pinned by commit SHA (use `@<sha> # <version>`)"
                ),
            )
        })
        .collect()
}

/// The commands of a shell script: continuation lines joined, then split at `&&`, `||` and `;`.
fn commands(script: &str) -> Vec<String> {
    let mut joined = String::new();
    for line in script.lines() {
        if let Some(head) = line.trim_end().strip_suffix('\\') {
            joined.push_str(head);
            joined.push(' ');
        } else {
            joined.push_str(line);
            joined.push('\n');
        }
    }
    let plain: String = joined
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    plain
        .replace("&&", "\n")
        .replace("||", "\n")
        .replace(';', "\n")
        .lines()
        .map(|part| part.trim().to_owned())
        .filter(|part| !part.is_empty())
        .collect()
}

/// Whether an install command names its version: `--version X`, `--version=X`, or (for
/// `cargo binstall`) `crate@X`.
fn names_version(command: &str) -> bool {
    let tokens: Vec<&str> = command.split_whitespace().collect();
    let followed = tokens.iter().zip(tokens.iter().skip(1));
    let spaced =
        followed.into_iter().any(|(flag, value)| *flag == "--version" && !value.starts_with('-'));
    spaced
        || tokens.iter().any(|token| {
            token.strip_prefix("--version=").is_some_and(|value| !value.is_empty())
                || (command.contains("cargo binstall ")
                    && !token.starts_with('-')
                    && token
                        .split_once('@')
                        .is_some_and(|(name, version)| !name.is_empty() && !version.is_empty()))
        })
}

/// Violations for a `cargo install` or `cargo binstall` in a `run` script that does not name the
/// version to install.
#[must_use]
pub fn check_installed_tools(path: &str, yaml: &str) -> Vec<Violation> {
    let doc = match load(path, yaml) {
        Ok(doc) => doc,
        Err(violation) => return vec![violation],
    };
    steps(&doc)
        .into_iter()
        .filter_map(|(job, step)| Some((job, key(step, "run")?.as_str()?)))
        .flat_map(|(job, script)| {
            commands(script)
                .into_iter()
                .filter(|command| {
                    command.contains("cargo install ") || command.contains("cargo binstall ")
                })
                .filter(|command| !names_version(command))
                .map(|command| {
                    Violation::new(
                        path,
                        format!("job `{job}`: `{command}` installs a tool without a version"),
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Violations for a Rust toolchain that is not read from the workflow-level
/// `RUST_TOOLCHAIN` variable, or a variable that differs from the `channel` of
/// `rust-toolchain.toml`.
#[must_use]
pub fn check_toolchain_source(path: &str, yaml: &str, channel: &str) -> Vec<Violation> {
    let doc = match load(path, yaml) {
        Ok(doc) => doc,
        Err(violation) => return vec![violation],
    };
    let expected = format!("${{{{ env.{TOOLCHAIN_VARIABLE} }}}}");
    let toolchains: Vec<(String, &str)> = steps(&doc)
        .into_iter()
        .filter_map(|(job, step)| Some((job, key(key(step, "with")?, "toolchain")?.as_str()?)))
        .collect();
    let mut violations: Vec<Violation> = toolchains
        .iter()
        .filter(|(_, toolchain)| *toolchain != expected)
        .map(|(job, toolchain)| {
            Violation::new(
                path,
                format!("job `{job}`: toolchain `{toolchain}` must be `{expected}`, the one pin"),
            )
        })
        .collect();
    let declared = key(&doc, "env").and_then(|env| key(env, TOOLCHAIN_VARIABLE));
    match declared.and_then(Yaml::as_str) {
        Some(value) if value != channel => violations.push(Violation::new(
            path,
            format!("{TOOLCHAIN_VARIABLE} is `{value}` but rust-toolchain.toml pins `{channel}`"),
        )),
        None if !toolchains.is_empty() => violations.push(Violation::new(
            path,
            format!("workflow-level env {TOOLCHAIN_VARIABLE} is missing"),
        )),
        _ => {}
    }
    violations
}

/// The `channel` of a `rust-toolchain.toml`.
#[must_use]
pub fn toolchain_channel(toml: &str) -> Option<String> {
    toml.lines().find_map(|line| {
        let (name, value) = line.split_once('=')?;
        (name.trim() == "channel").then(|| value.trim().trim_matches('"').to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "df2a88e9fe4098bad09cb42c3dec7187f15861fc";

    fn pins(yaml: &str) -> Vec<Violation> {
        check_action_pins("w.yml", yaml)
    }

    #[test]
    fn an_action_pinned_by_sha_passes() {
        let yaml = format!("jobs:\n  a:\n    steps:\n      - uses: actions/checkout@{SHA} # v7\n");
        assert!(pins(&yaml).is_empty(), "{:?}", pins(&yaml));
    }

    #[test]
    fn a_tag_or_branch_reference_is_a_violation_naming_the_job() {
        for reference in ["actions/checkout@v7", "actions/checkout@main", "actions/checkout"] {
            let yaml = format!("jobs:\n  build:\n    steps:\n      - uses: {reference}\n");
            let found = pins(&yaml);
            assert_eq!(found.len(), 1, "{reference}: {found:?}");
            assert!(found.iter().all(|v| v.detail.contains("build")), "{found:?}");
        }
    }

    #[test]
    fn a_short_or_non_hex_sha_is_a_violation() {
        for pin in ["df2a88e", "zf2a88e9fe4098bad09cb42c3dec7187f15861fc"] {
            let yaml = format!("jobs:\n  a:\n    steps:\n      - uses: x/y@{pin}\n");
            assert_eq!(pins(&yaml).len(), 1, "{pin}");
        }
    }

    #[test]
    fn local_actions_and_docker_references_are_not_checked() {
        let yaml = "jobs:\n  a:\n    steps:\n      - uses: ./.github/actions/x\n      - uses: docker://alpine:3\n  b:\n    uses: ./.github/workflows/y.yml\n";
        assert!(pins(yaml).is_empty(), "{:?}", pins(yaml));
    }

    #[test]
    fn a_reusable_workflow_from_elsewhere_must_be_pinned_too() {
        let found = pins("jobs:\n  call:\n    uses: org/repo/.github/workflows/w.yml@v1\n");
        assert_eq!(found.len(), 1, "{found:?}");
    }

    #[test]
    fn composite_action_steps_are_checked() {
        let found = pins("runs:\n  using: composite\n  steps:\n    - uses: actions/cache@v6\n");
        assert_eq!(found.len(), 1, "{found:?}");
    }

    fn tools(script: &str) -> Vec<Violation> {
        let yaml = format!("jobs:\n  a:\n    steps:\n      - run: |\n          {script}\n");
        check_installed_tools("w.yml", &yaml)
    }

    #[test]
    fn an_installed_tool_needs_its_version() {
        assert!(tools("cargo install cargo-deny --version 0.22.2 --locked").is_empty(), "pinned");
        assert_eq!(tools("cargo install cargo-deny --locked").len(), 1, "unpinned");
        assert!(tools("# cargo install cargo-deny").is_empty(), "a comment is not a command");
        assert!(tools("cargo build --locked").is_empty(), "not an install");
    }

    #[test]
    fn every_spelling_of_a_pinned_version_passes() {
        for script in [
            "cargo install cargo-deny --version=0.22.2 --locked",
            "cargo install cargo-deny --locked --version 0.22.2",
            "cargo install cargo-deny --version \"$DENY_VERSION\" --locked",
            "cargo install cargo-deny --locked \\\n            --version 0.22.2",
            "cargo install cargo-deny \\\n            --version=0.22.2 \\\n            --locked",
            "cargo binstall --no-confirm cargo-deny --version 0.22.2",
            "cargo binstall --no-confirm cargo-deny@0.22.2",
        ] {
            assert!(tools(script).is_empty(), "{script}: {:?}", tools(script));
        }
    }

    #[test]
    fn a_version_flag_without_a_value_or_an_install_without_one_fails() {
        for script in [
            "cargo install cargo-deny --locked --version",
            "cargo install cargo-deny --version --locked",
            "cargo install cargo-deny --version= --locked",
            "cargo install cargo-deny \\\n            --locked",
            "cargo binstall --no-confirm cargo-deny",
            "cargo binstall cargo-deny@",
            "cargo install a --version 1 && cargo install b --locked",
        ] {
            assert_eq!(tools(script).len(), 1, "{script}: {:?}", tools(script));
        }
    }

    fn toolchain(env: &str, with: &str) -> Vec<Violation> {
        let yaml = format!(
            "{env}jobs:\n  a:\n    steps:\n      - uses: x/y@{SHA}\n        with:\n          {with}\n"
        );
        check_toolchain_source("w.yml", &yaml, "nightly-2026-05-01")
    }

    #[test]
    fn the_toolchain_comes_from_the_one_variable_that_matches_the_toml() {
        let env = "env:\n  RUST_TOOLCHAIN: nightly-2026-05-01\n";
        assert!(toolchain(env, "toolchain: ${{ env.RUST_TOOLCHAIN }}").is_empty(), "the pin");
        assert_eq!(toolchain(env, "toolchain: nightly-2026-05-01").len(), 1, "a literal");
        let stale = "env:\n  RUST_TOOLCHAIN: nightly-2026-04-01\n";
        let found = toolchain(stale, "toolchain: ${{ env.RUST_TOOLCHAIN }}");
        assert!(found.iter().any(|v| v.detail.contains("rust-toolchain.toml")), "{found:?}");
        let missing = toolchain("", "toolchain: ${{ env.RUST_TOOLCHAIN }}");
        assert_eq!(missing.len(), 1, "the variable is not declared: {missing:?}");
    }

    #[test]
    fn a_workflow_without_a_toolchain_needs_no_variable() {
        assert!(toolchain("", "persist-credentials: false").is_empty(), "no toolchain used");
    }

    #[test]
    fn the_channel_is_read_from_the_toml() {
        let toml = "[toolchain]\nchannel = \"nightly-2026-05-01\"\ncomponents = [\"rustfmt\"]\n";
        assert_eq!(toolchain_channel(toml).as_deref(), Some("nightly-2026-05-01"), "channel");
        assert_eq!(toolchain_channel("[toolchain]\n"), None, "none");
    }
}
