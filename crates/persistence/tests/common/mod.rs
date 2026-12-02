//! Per-test database: every test creates `rauction_test_<unique>` next to the
//! database named in `DATABASE_URL`, migrates it and drops it at the end.
#![expect(
    clippy::disallowed_methods,
    clippy::expect_used,
    unreachable_pub,
    reason = "test harness: reads DATABASE_URL directly, fails loudly, and is shared as a module (pub vs redundant_pub_crate)"
)]

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use rauction_persistence::{ConnectOptions, Db, connect, connect_read_only};
use sqlx::postgres::PgPoolOptions;
use sqlx::{Executor, PgPool};

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A freshly migrated, throwaway database.
#[derive(Debug)]
pub struct TestDb {
    /// The writable pool the fixtures seed through.
    pub pool: PgPool,
    /// A read-only handle to the same database, like the API's: what handler tests run on.
    pub read_only: Db,
    admin: PgPool,
    name: String,
}

fn database_url() -> String {
    std::env::var("DATABASE_URL")
        .expect("DATABASE_URL must be set; run via ./scripts/cargo-in-network.sh")
}

impl TestDb {
    pub async fn new() -> Self {
        Self::migrated_to(None).await
    }

    /// A database with the migrations up to and including `version` (all with `None`); the
    /// migration tests seed rows in an older schema and then apply the rest with `migrate`.
    pub async fn migrated_to(version: Option<i64>) -> Self {
        let url = database_url();
        let admin = PgPoolOptions::new()
            .max_connections(1)
            .connect(&url)
            .await
            .expect("connect to the admin database");

        let nanos =
            SystemTime::now().duration_since(UNIX_EPOCH).expect("clock after epoch").as_nanos();
        let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
        let name = format!("rauction_test_{}_{nanos}_{seq}", std::process::id());
        admin
            .execute(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")))
            .await
            .expect("create the test database");

        let test_url = options_to_url(&url, &name);
        let pool = connect(&test_url).await.expect("connect to the test database");
        let migrator = sqlx::migrate!("../../migrations");
        match version {
            Some(version) => migrator.run_to(version, &pool).await,
            None => migrator.run(&pool).await,
        }
        .expect("apply migrations");
        let read_only = Db::from(
            connect_read_only(&test_url, &ConnectOptions::default())
                .await
                .expect("connect read-only to the test database"),
        );

        Self { pool, read_only, admin, name }
    }

    /// Close the pool and drop the database.
    pub async fn teardown(self) {
        self.pool.close().await;
        self.read_only.close().await;
        self.admin
            .execute(sqlx::AssertSqlSafe(format!(
                "DROP DATABASE IF EXISTS {} WITH (FORCE)",
                self.name
            )))
            .await
            .expect("drop the test database");
        self.admin.close().await;
    }
}

/// Replace the database name (last path segment, before any query) of `url`.
fn options_to_url(url: &str, database: &str) -> String {
    let (base, query) = url.split_once('?').map_or((url, None), |(b, q)| (b, Some(q)));
    let (prefix, _) = base.rsplit_once('/').expect("DATABASE_URL has a database path");
    query.map_or_else(|| format!("{prefix}/{database}"), |q| format!("{prefix}/{database}?{q}"))
}
