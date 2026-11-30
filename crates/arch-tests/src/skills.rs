//! Claude skills match the code: every crate has a `crate-<dir>` skill, and the
//! repo paths quoted in skills, agents and `CLAUDE.md` exist.

use std::path::Path;

use crate::docs::code_spans;
use crate::violation::Violation;

const DIR_PREFIXES: &[&str] = &[
    "crates/",
    "fe/",
    "scripts/",
    "migrations/",
    ".github/",
    ".claude/",
    ".githooks/",
    ".docker/",
    ".rusty_dev_tool/",
];
const ROOT_FILES: &[&str] = &["Cargo.toml", "compose.yaml", "compose.prod.yaml", "deny.toml"];

/// Repo paths in inline code spans, with any `:<line>` suffix stripped.
/// Spans with placeholders, globs, variables or whitespace are skipped.
#[must_use]
pub fn path_refs(markdown: &str) -> Vec<String> {
    code_spans(markdown)
        .into_iter()
        .filter(|span| {
            !span.contains(['<', '>', '*', '{', '$']) && !span.contains(char::is_whitespace)
        })
        .map(|span| match span.split_once(':') {
            Some((path, line)) if line.chars().all(|c| c.is_ascii_digit() || c == '-') => path,
            _ => span,
        })
        .filter(|path| {
            DIR_PREFIXES.iter().any(|d| path.starts_with(d)) || ROOT_FILES.contains(path)
        })
        .map(str::to_owned)
        .collect()
}

/// Violations for referenced paths missing under `root`.
///
/// `files` are `(path, markdown)` pairs. Paths for which `is_ignored` returns
/// true are gitignored, generated artifacts that exist only after a local
/// build, so they are skipped: a clean checkout and a dev machine must agree.
#[must_use]
pub fn check_refs(
    root: &Path,
    files: &[(String, String)],
    is_ignored: &dyn Fn(&str) -> bool,
) -> Vec<Violation> {
    files
        .iter()
        .flat_map(|(file, md)| {
            path_refs(md).into_iter().filter(|p| !root.join(p).exists() && !is_ignored(p)).map(
                move |p| {
                    Violation::new(file.clone(), format!("referenced path `{p}` does not exist"))
                },
            )
        })
        .collect()
}

/// One violation per crate directory without a `crate-<dir>` skill.
///
/// `crate_dirs` are the directory names under `crates/`, `skills` the directory
/// names under `.claude/skills/`.
#[must_use]
pub fn check_crate_skills(crate_dirs: &[String], skills: &[String]) -> Vec<Violation> {
    crate_dirs
        .iter()
        .filter(|dir| !skills.contains(&format!("crate-{dir}")))
        .map(|dir| {
            Violation::new(
                format!("crates/{dir}"),
                format!("no skill `.claude/skills/crate-{dir}/SKILL.md`"),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_repo_paths() {
        assert_eq!(
            path_refs("see `crates/api/src/state.rs:27` and `scripts/openapi.sh`"),
            vec!["crates/api/src/state.rs", "scripts/openapi.sh"],
            "paths with :line stripped"
        );
    }

    #[test]
    fn finds_root_files() {
        assert_eq!(
            path_refs("`Cargo.toml` and `deny.toml`"),
            vec!["Cargo.toml", "deny.toml"],
            "root files"
        );
    }

    #[test]
    fn ignores_placeholders_and_globs() {
        let md = "`crates/<name>/` `fe/src/**` `migrations/{a,b}` `crates/$X/src` `crates/api/src/x.rs --flag`";
        assert!(path_refs(md).is_empty(), "placeholders, globs, commands: {:?}", path_refs(md));
    }

    #[test]
    fn ignores_non_repo_code() {
        assert!(
            path_refs("`cargo test` `ApiError` `src/lib.rs` `Cargo.toml.bak`").is_empty(),
            "not repo paths"
        );
    }

    #[test]
    fn ignored_generated_path_is_skipped() {
        let root = std::env::temp_dir().join(format!("skills-ignored-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&root));
        assert!(std::fs::create_dir_all(&root).is_ok(), "mkdir");
        let files = vec![("s.md".to_owned(), "`fe/src/gen.d.ts` `crates/gone.rs`".to_owned())];
        let v = check_refs(&root, &files, &|p| p.starts_with("fe/src/gen"));
        drop(std::fs::remove_dir_all(&root));
        assert_eq!(v.len(), 1, "only the non-ignored missing path: {v:?}");
        assert!(v.iter().all(|x| x.detail.contains("crates/gone.rs")), "{v:?}");
    }

    #[test]
    fn missing_path_is_violation() {
        let root = std::env::temp_dir().join(format!("skills-refs-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&root));
        assert!(std::fs::create_dir_all(root.join("crates/api")).is_ok(), "mkdir");
        let files = vec![("s.md".to_owned(), "`crates/api` `crates/gone/src/x.rs`".to_owned())];
        let v = check_refs(&root, &files, &|_| false);
        drop(std::fs::remove_dir_all(&root));
        assert_eq!(v.len(), 1, "{v:?}");
        assert!(
            v.iter().all(|x| x.file == "s.md" && x.detail.contains("crates/gone/src/x.rs")),
            "{v:?}"
        );
    }

    #[test]
    fn crate_without_skill_is_violation() {
        let dirs = vec!["domain".to_owned(), "scanner".to_owned()];
        let skills = vec!["crate-domain".to_owned(), "project-concepts".to_owned()];
        let v = check_crate_skills(&dirs, &skills);
        assert_eq!(v.len(), 1, "{v:?}");
        assert!(v.iter().all(|x| x.file == "crates/scanner"), "names the crate: {v:?}");
    }

    #[test]
    fn crate_with_skill_passes() {
        let dirs = vec!["domain".to_owned()];
        assert!(check_crate_skills(&dirs, &["crate-domain".to_owned()]).is_empty(), "covered");
    }
}
