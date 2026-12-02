//! The key rewrite of the database (`variant_suffix_key`) and the key builder of the domain
//! agree on every variant key a database scanned with real auction data held in the old form.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helper outside #[test] fns: a fixture line that does not parse fails the test"
)]

mod common;

use common::TestDb;
use rauction_domain::Variant;

const OLD_KEYS: &str = include_str!("data/old_variant_keys.txt");

/// Bonus list ids and modifier pairs of an old key, parsed independently of the domain.
fn parts(key: &str) -> (Vec<i32>, Vec<(i32, i32)>) {
    let mut bonus = Vec::new();
    let mut modifiers = Vec::new();
    for part in key.split(';').filter(|part| !part.is_empty()) {
        if let Some(list) = part.strip_prefix("b:") {
            bonus.extend(list.split(',').map(|id| id.parse::<i32>().unwrap()));
        } else {
            let list = part.strip_prefix("m:").unwrap_or_else(|| panic!("{key}: unknown part"));
            for pair in list.split(',') {
                let (kind, value) = pair.split_once('=').unwrap();
                modifiers.push((kind.parse().unwrap(), value.parse().unwrap()));
            }
        }
    }
    (bonus, modifiers)
}

#[tokio::test]
async fn the_database_rewrite_and_the_domain_key_agree_on_every_real_key() {
    // The plain item (the empty key) is not in the file.
    let listed = OLD_KEYS.lines().filter(|line| !line.starts_with('#'));
    let keys: Vec<&str> =
        std::iter::once("").chain(listed.flat_map(str::split_whitespace)).collect();
    assert!(keys.len() > 2000, "the fixture holds the real keys: {}", keys.len());
    assert!(keys.iter().filter(|key| key.contains("m:28=")).count() > 1900, "with scaling");
    let several = keys.iter().filter(|key| key.contains(',') && key.contains(";m:")).count();
    assert!(several >= 5, "keys of several bonus ids with a modifier: {several}");
    let db = TestDb::new().await;
    let owned: Vec<String> = keys.iter().map(|key| (*key).to_owned()).collect();

    let rewritten: Vec<(String, String)> = sqlx::query_as(
        "SELECT k, variant_suffix_key(k) FROM UNNEST($1::text[]) WITH ORDINALITY AS u(k, n) \
         ORDER BY n",
    )
    .bind(&owned)
    .fetch_all(&db.pool)
    .await
    .unwrap();

    assert_eq!(rewritten.len(), keys.len(), "one result per key");
    for (old, new) in &rewritten {
        let (bonus, modifiers) = parts(old);
        assert!(modifiers.iter().all(|(kind, _)| *kind == 28), "{old}: only type 28 is stored");
        assert_eq!(Variant::from_bonus_lists(&bonus).as_str(), new, "{old}: built from parts");
        assert_eq!(Variant::normalized(old).as_str(), new, "{old}: normalised");
    }
    db.teardown().await;
}
