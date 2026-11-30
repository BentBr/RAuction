//! The dependency matrix data.

/// Dependency rule for one workspace crate. Names are package names.
#[derive(Debug, Clone, Copy)]
pub struct Rule {
    pub krate: &'static str,
    /// Workspace crates this crate may depend on.
    pub allowed_internal: &'static [&'static str],
    /// External crates this crate must not depend on.
    pub forbidden_external: &'static [&'static str],
    /// Forbidden externals that are fine when the dependency is optional.
    pub optional_ok: &'static [&'static str],
    /// `(dependency, reason)` pairs allowed despite `forbidden_external`.
    pub exceptions: &'static [(&'static str, &'static str)],
}

/// The dependency matrix, the "May depend on" column of the design spec's
/// crate table. A crate may be listed before it exists in the workspace.
///
/// External groups: WEB = actix-web, actix-cors, tracing-actix-web, utoipa-swagger-ui ·
/// DB = sqlx, tokio-postgres, postgres, diesel, sea-orm · OPENAPI = utoipa.
/// `rauction-domain` additionally forbids the HTTP client `reqwest` (I/O stays behind traits).
///
/// `persistence` is the only crate allowed a normal DB dependency; `migrator`
/// is the one documented exception. Dev-dependencies are unrestricted.
pub const RULES: &[Rule] = &[
    Rule {
        krate: "rauction-config",
        allowed_internal: &[],
        forbidden_external: &[
            "actix-web",
            "actix-cors",
            "tracing-actix-web",
            "utoipa-swagger-ui",
            "sqlx",
            "tokio-postgres",
            "postgres",
            "diesel",
            "sea-orm",
            "utoipa",
        ],
        optional_ok: &[],
        exceptions: &[],
    },
    Rule {
        krate: "rauction-domain",
        allowed_internal: &[],
        forbidden_external: &[
            "actix-web",
            "actix-cors",
            "tracing-actix-web",
            "utoipa-swagger-ui",
            "sqlx",
            "tokio-postgres",
            "postgres",
            "diesel",
            "sea-orm",
            "utoipa",
            "tokio",
            "reqwest",
        ],
        optional_ok: &["utoipa"],
        exceptions: &[],
    },
    Rule {
        krate: "rauction-persistence",
        allowed_internal: &["rauction-domain"],
        forbidden_external: &[
            "actix-web",
            "actix-cors",
            "tracing-actix-web",
            "utoipa-swagger-ui",
            "utoipa",
        ],
        optional_ok: &[],
        exceptions: &[],
    },
    Rule {
        krate: "rauction-blizzard",
        allowed_internal: &["rauction-domain"],
        forbidden_external: &[
            "actix-web",
            "actix-cors",
            "tracing-actix-web",
            "utoipa-swagger-ui",
            "sqlx",
            "tokio-postgres",
            "postgres",
            "diesel",
            "sea-orm",
            "utoipa",
        ],
        optional_ok: &[],
        exceptions: &[],
    },
    Rule {
        krate: "rauction-scanner",
        allowed_internal: &[
            "rauction-config",
            "rauction-domain",
            "rauction-persistence",
            "rauction-blizzard",
        ],
        forbidden_external: &[
            "actix-web",
            "actix-cors",
            "tracing-actix-web",
            "utoipa-swagger-ui",
            "sqlx",
            "tokio-postgres",
            "postgres",
            "diesel",
            "sea-orm",
            "utoipa",
        ],
        optional_ok: &[],
        exceptions: &[],
    },
    Rule {
        krate: "rauction-api",
        allowed_internal: &["rauction-config", "rauction-domain", "rauction-persistence"],
        forbidden_external: &["sqlx", "tokio-postgres", "postgres", "diesel", "sea-orm"],
        optional_ok: &[],
        exceptions: &[],
    },
    Rule {
        krate: "rauction-migrator",
        allowed_internal: &["rauction-config", "rauction-persistence"],
        forbidden_external: &[
            "actix-web",
            "actix-cors",
            "tracing-actix-web",
            "utoipa-swagger-ui",
            "utoipa",
            "sqlx",
            "tokio-postgres",
            "postgres",
            "diesel",
            "sea-orm",
        ],
        optional_ok: &[],
        exceptions: &[(
            "sqlx",
            "runs sqlx::migrate! and reads the migrations table; no application queries",
        )],
    },
    Rule {
        krate: "rauction-openapi",
        allowed_internal: &["rauction-api"],
        forbidden_external: &["sqlx", "tokio-postgres", "postgres", "diesel", "sea-orm"],
        optional_ok: &[],
        exceptions: &[],
    },
    Rule {
        krate: "rauction-arch-tests",
        allowed_internal: &[],
        forbidden_external: &["sqlx", "tokio-postgres", "postgres", "diesel", "sea-orm"],
        optional_ok: &[],
        exceptions: &[],
    },
];
