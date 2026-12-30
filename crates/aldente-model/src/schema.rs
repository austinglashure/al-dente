//! JSON Schemas generated from the model types, as printed by
//! `aldente schema <name>`.

use schemars::Schema;
use serde_json::Value;

use crate::cache::{CacheRemoval, CacheReport};
use crate::doctor::DoctorReport;
use crate::envelope::{Envelope, ServeInfo};
use crate::graph::{FindResult, GraphPayload, ImpactResult, ShowResult};

/// Names `schema_by_name` understands, sorted.
pub const SCHEMA_NAMES: &[&str] = &[
    "cache",
    "cache-removal",
    "doctor",
    "envelope",
    "find",
    "graph",
    "impact",
    "serve",
    "show",
];

/// The JSON Schema (draft 2020-12) for the envelope with `data` of any shape.
///
/// Example: `envelope_schema()["required"]` lists `schema`, `ok`, `data`, ….
pub fn envelope_schema() -> Value {
    schemars::schema_for!(Envelope<Value>).to_value()
}

/// Marks every property as required while leaving nullable types nullable.
/// Used on output types whose keys are always present, even when null.
///
/// Example: `{ "properties": { "a": {}, "b": {} } }` gains
/// `"required": ["a", "b"]`.
pub(crate) fn all_keys_required(schema: &mut Schema) {
    let keys: Vec<Value> = schema
        .get("properties")
        .and_then(Value::as_object)
        .map(|props| props.keys().cloned().map(Value::String).collect())
        .unwrap_or_default();
    schema.insert("required".to_owned(), Value::Array(keys));
}

/// The schema called `name`, or `None` if there is no such schema.
///
/// The `data` shapes are schemas of `data` alone, not of the whole envelope.
///
/// Example: `schema_by_name("envelope")` is `Some(..)`; `schema_by_name("x")` is `None`.
pub fn schema_by_name(name: &str) -> Option<Value> {
    match name {
        "cache" => Some(schemars::schema_for!(CacheReport).to_value()),
        "cache-removal" => Some(schemars::schema_for!(CacheRemoval).to_value()),
        "doctor" => Some(schemars::schema_for!(DoctorReport).to_value()),
        "envelope" => Some(envelope_schema()),
        "find" => Some(schemars::schema_for!(FindResult).to_value()),
        "graph" => Some(schemars::schema_for!(GraphPayload).to_value()),
        "impact" => Some(schemars::schema_for!(ImpactResult).to_value()),
        "serve" => Some(schemars::schema_for!(ServeInfo).to_value()),
        "show" => Some(schemars::schema_for!(ShowResult).to_value()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doctor::{CacheCheck, DoctorReport, Platform, ToolCheck, ToolStatus};
    use crate::envelope::{ErrorCode, SnapshotInfo};
    use crate::graph::{Edge, Location, Node};

    #[test]
    fn envelope_schema_is_valid_json_schema() {
        let schema = envelope_schema();
        assert!(jsonschema::meta::is_valid(&schema), "{schema:#}");
        assert_eq!(
            schema["$schema"],
            "https://json-schema.org/draft/2020-12/schema"
        );
    }

    #[test]
    fn every_name_resolves() {
        for name in SCHEMA_NAMES {
            assert!(schema_by_name(name).is_some(), "{name}");
        }
        assert!(schema_by_name("nope").is_none());
    }

    #[test]
    fn null_keys_stay_nullable_and_required() {
        let schema = envelope_schema();
        let validator = jsonschema::validator_for(&schema).unwrap();
        let minimal = serde_json::json!({
            "schema": "aldente/x/v2", "ok": true, "snapshot": null, "data": null, "error": null
        });
        assert!(validator.is_valid(&minimal));
    }

    #[test]
    fn schema_rejects_envelopes_missing_keys() {
        let validator = jsonschema::validator_for(&envelope_schema()).unwrap();
        let missing_error = serde_json::json!({
            "schema": "aldente/x/v2", "ok": true, "snapshot": null, "data": {}
        });
        assert!(!validator.is_valid(&missing_error));
    }

    fn sample_report() -> DoctorReport {
        DoctorReport {
            tools: vec![ToolCheck {
                name: "git".into(),
                status: ToolStatus::TooOld,
                path: Some("/usr/bin/git".into()),
                version: Some("2.20.0".into()),
                minimum: "2.30.0".into(),
                detail: None,
                hint: Some("upgrade git".into()),
            }],
            optional: Vec::new(),
            cache: CacheCheck {
                path: None,
                writable: false,
                detail: Some("no cache directory".into()),
            },
            platform: Platform {
                os: "linux".into(),
                arch: "x86_64".into(),
            },
        }
    }

    #[test]
    fn doctor_schema_is_valid_and_matches_a_report() {
        let schema = schema_by_name("doctor").unwrap();
        assert!(jsonschema::meta::is_valid(&schema), "{schema:#}");
        let validator = jsonschema::validator_for(&schema).unwrap();
        let value = serde_json::to_value(sample_report()).unwrap();
        assert!(validator.is_valid(&value), "{value:#}");
        assert_eq!(value["tools"][0]["status"], "too-old");

        let mut missing_hint = value.clone();
        missing_hint["tools"][0]
            .as_object_mut()
            .unwrap()
            .remove("hint");
        assert!(!validator.is_valid(&missing_hint));
    }

    #[test]
    fn all_ok_needs_every_tool_ok_and_a_writable_cache() {
        let mut report = sample_report();
        assert!(!report.all_ok());
        report.tools[0].status = ToolStatus::Ok;
        assert!(!report.all_ok());
        report.cache.writable = true;
        assert!(report.all_ok());
    }

    #[test]
    fn a_graph_in_its_envelope_round_trips_and_matches_the_schemas() {
        let (module, run) = ("go:main".parse().unwrap(), "go:main/run".parse().unwrap());
        let mut node = Node::new(run);
        node.loc = Some(Location {
            file: crate::RepoPath::parse("main.go").unwrap(),
            line: 1,
            end_line: Some(2),
        });
        let payload = GraphPayload {
            edges: vec![Edge {
                from: node.id.clone(),
                to: node.id.clone(),
                count: 1,
            }],
            nodes: vec![Node::new(module), node],
            truncated: false,
        };
        let info = SnapshotInfo {
            key: "b3:00".into(),
            repo: "/r".into(),
            rev: None,
            analyzer: "lena 0.3.0".into(),
        };
        for env in [
            Envelope::success("graph", Some(info), payload.clone()),
            Envelope::failure("graph", ErrorCode::NotFound, "no such node"),
        ] {
            let value = serde_json::to_value(&env).unwrap();
            let validator = jsonschema::validator_for(&envelope_schema()).unwrap();
            assert!(validator.is_valid(&value), "{value:#}");
            let back: Envelope<GraphPayload> = serde_json::from_value(value).unwrap();
            assert_eq!(back, env);
        }
        let schema = schema_by_name("graph").unwrap();
        let validator = jsonschema::validator_for(&schema).unwrap();
        assert!(validator.is_valid(&serde_json::to_value(&payload).unwrap()));
    }
}
