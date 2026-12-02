//! The enums of the `OpenAPI` document: every enum schema lists exactly the members of its Rust
//! enum, in their order, and no value list hides anywhere else in the document.
#![expect(
    clippy::unwrap_used,
    reason = "helpers of a test file: a value that is no text aborts the test"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;

use rauction_api::dto::HealthStatus;
use rauction_api::query::{RulesetSortColumn, SortColumn};
use rauction_api::{ErrorCode, openapi};
use rauction_domain::views::HistoryRange;
use rauction_domain::{
    Faction, ScanFailure, ScanStatus, SnapshotKind, Stat, TimeLeft, TooltipSource,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// The texts an enum is written as, member by member.
fn written<T: Serialize>(all: &[T]) -> Vec<String> {
    all.iter()
        .map(|member| serde_json::to_value(member).unwrap().as_str().unwrap().to_owned())
        .collect()
}

/// The texts of an enum that is only read: every listed text must read as a member, and the
/// members read are all of them, in order.
fn read<T: DeserializeOwned + PartialEq + Debug>(all: &[T], listed: &[String]) -> Vec<String> {
    let members: Vec<T> = listed
        .iter()
        .map(|text| serde_json::from_value(Value::String(text.clone())).unwrap())
        .collect();
    assert_eq!(members, all, "the listed texts read as every member, in order");
    listed.to_vec()
}

/// Every `enum` list of the document by the path of the object that holds it.
fn value_lists(node: &Value, path: &str, found: &mut BTreeMap<String, Vec<String>>) {
    match node {
        Value::Object(fields) => {
            if let Some(Value::Array(values)) = fields.get("enum") {
                let texts = values.iter().map(|v| v.as_str().unwrap().to_owned()).collect();
                found.insert(path.to_owned(), texts);
            }
            for (key, child) in fields {
                value_lists(child, &format!("{path}/{key}"), found);
            }
        }
        Value::Array(items) => {
            for (index, child) in items.iter().enumerate() {
                value_lists(child, &format!("{path}/{index}"), found);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

#[test]
fn every_enum_schema_lists_exactly_its_rust_enum() {
    let document = serde_json::to_value(openapi()).unwrap();
    let mut found = BTreeMap::new();
    value_lists(&document, "", &mut found);
    let listed = |schema: &str| -> Vec<String> {
        found
            .get(&format!("/components/schemas/{schema}"))
            .unwrap_or_else(|| panic!("{schema} is no enum schema"))
            .clone()
    };

    let expected = BTreeMap::from([
        ("ErrorCode", written(&ErrorCode::ALL)),
        ("Faction", written(&Faction::ALL)),
        ("HealthStatus", written(&HealthStatus::ALL)),
        ("HistoryRange", written(&HistoryRange::ALL)),
        ("RulesetSortColumn", read(&RulesetSortColumn::ALL, &listed("RulesetSortColumn"))),
        ("ScanFailure", written(&ScanFailure::ALL)),
        ("ScanStatus", written(&ScanStatus::ALL)),
        ("SnapshotKind", written(&SnapshotKind::ALL)),
        ("SortColumn", read(&SortColumn::ALL, &listed("SortColumn"))),
        ("Stat", written(&Stat::ALL)),
        ("TimeLeft", written(&TimeLeft::ALL)),
        ("TooltipSource", written(&TooltipSource::ALL)),
    ]);

    let documented: BTreeSet<&str> = found.keys().map(String::as_str).collect();
    let schemas: Vec<String> =
        expected.keys().map(|name| format!("/components/schemas/{name}")).collect();
    assert_eq!(
        documented,
        schemas.iter().map(String::as_str).collect(),
        "every value list of the document is a named enum schema with a Rust enum"
    );
    for (name, members) in expected {
        assert_eq!(listed(name), members, "{name}");
    }
}

#[test]
fn the_wire_texts_are_the_ones_clients_know() {
    let texts = |all: Vec<String>| all.join(" ");
    assert_eq!(texts(written(&Faction::ALL)), "alliance horde neutral", "factions");
    assert_eq!(texts(written(&HistoryRange::ALL)), "day week month quarter all", "ranges");
    assert_eq!(texts(written(&ScanStatus::ALL)), "ok failed rejected", "scan statuses");
    assert_eq!(texts(written(&SnapshotKind::ALL)), "items commodities", "snapshot kinds");
    assert_eq!(texts(written(&TimeLeft::ALL)), "SHORT MEDIUM LONG VERY_LONG", "time left");
    assert_eq!(texts(written(&TooltipSource::ALL)), "forever classic", "tooltip sources");
    assert_eq!(texts(written(&HealthStatus::ALL)), "ok degraded", "health");
    assert_eq!(
        texts(written(&ErrorCode::ALL)),
        "invalid_parameter not_found unavailable internal",
        "error codes"
    );
    let document = serde_json::to_value(openapi()).unwrap();
    let mut found = BTreeMap::new();
    value_lists(&document, "", &mut found);
    let sorts = |schema: &str| texts(found[&format!("/components/schemas/{schema}")].clone());
    assert_eq!(sorts("SortColumn"), "name price quantity sold_per_day", "item sorts");
    assert_eq!(
        sorts("RulesetSortColumn"),
        "name price price_alliance price_horde price_neutral quantity sold_per_day spread",
        "ruleset item sorts"
    );
    assert_eq!(
        texts(written(&ScanFailure::ALL)),
        "source_unavailable source_status source_decode source_auth storage no_snapshot unknown",
        "scan failures"
    );
}

#[test]
fn the_fields_refer_to_the_enum_schemas() {
    let document = serde_json::to_value(openapi()).unwrap();
    let schemas = &document["components"]["schemas"];
    for (pointer, schema) in [
        ("/VariantLabelDto/properties/stats/items/$ref", "Stat"),
        ("/ScanDto/properties/kind/$ref", "SnapshotKind"),
        ("/ScanDto/properties/status/$ref", "ScanStatus"),
        ("/ListingDto/properties/time_left/$ref", "TimeLeft"),
        ("/RulesetMarketDto/properties/faction/$ref", "Faction"),
        ("/TooltipDto/properties/source/$ref", "TooltipSource"),
    ] {
        assert_eq!(
            schemas.pointer(pointer),
            Some(&Value::String(format!("#/components/schemas/{schema}"))),
            "{pointer}"
        );
    }
}
