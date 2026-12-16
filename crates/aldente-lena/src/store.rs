//! Al Dente's nodes and edges in a Leña store (MesoDB), for the WPL.3 scale
//! check. A first cut of the mapping in `13-lena-integration.md`: the fields
//! traversal needs are their own attributes; the rest of each node or edge
//! rides along as JSON in `:aldente/rest`.
//!
//! Until upstream item U8 lands, Leña's own store would accept `:aldente/*`
//! only untyped (MesoDB's on-the-fly schema), so this opens MesoDB directly
//! with Leña's schema plus the extension declared.

use std::collections::HashMap;
use std::path::Path;

use aldente_model::graph::{Edge, Node};
use mesodb_core::config::Config;
use mesodb_core::db::MesoDb;
use mesodb_core::schema::{SchemaMap, ValueType};
use mesodb_core::transactor::Fact;
use mesodb_core::types::Value;
use serde_json::{Map, Value as Json};
use thiserror::Error;

/// Why a store operation failed.
#[derive(Debug, Error)]
pub enum StoreError {
    #[error("MesoDB: {0}")]
    Meso(String),
    #[error("stored JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("stored data: {0}")]
    Shape(String),
}

const FQSN: &str = ":symbol/fqsn";
const NAME: &str = ":symbol/name";
const MODULE: &str = ":symbol/module";
const CALLER: &str = ":call/caller";
const CALLEE: &str = ":call/callee";
const KIND: &str = ":aldente/kind";
const UNIT: &str = ":aldente/unit";
const EDGE_KIND: &str = ":aldente/edge-kind";
const CERTAINTY: &str = ":aldente/certainty";
const REASON: &str = ":aldente/reason";
const ORDER: &str = ":aldente/order";
const REST: &str = ":aldente/rest";

/// Facts per transaction: MesoDB syncs its log once per transaction.
const BATCH: usize = 100_000;

/// Leña's schema plus the `:aldente/*` attributes.
///
/// Example: `schema().get_by_ident(":aldente/rest")` is `Some(..)`.
pub fn schema() -> SchemaMap {
    let mut s = lena_core::schema::bootstrap();
    for ident in [KIND, UNIT, EDGE_KIND, CERTAINTY, REASON, REST] {
        s.add_attribute(ident, ValueType::String, false);
    }
    s.add_attribute(ORDER, ValueType::Int64, false);
    s
}

/// Opens (or creates) the store whose files live in `dir`.
///
/// Example: `open(Path::new("/tmp/store"))` creates `/tmp/store/db.wal` and its indexes.
pub fn open(dir: &Path) -> Result<MesoDb, StoreError> {
    std::fs::create_dir_all(dir).map_err(|e| StoreError::Meso(e.to_string()))?;
    MesoDb::open(dir.join("db"), schema(), Config::default())
        .map_err(|e| StoreError::Meso(e.to_string()))
}

/// Writes `nodes` and `edges`; returns the number of facts written.
///
/// Example: two nodes and one edge give about 15 facts.
pub async fn write(db: &MesoDb, nodes: &[Node], edges: &[Edge]) -> Result<usize, StoreError> {
    let mut ids: HashMap<String, u64> = HashMap::with_capacity(nodes.len());
    let mut facts = Vec::with_capacity(BATCH);
    let mut written = 0;
    for (i, n) in nodes.iter().enumerate() {
        let e = i as u64 + 1;
        let id = n.id.to_string();
        let mut obj = to_object(n)?;
        for k in ["id", "kind", "name", "namespace", "unit"] {
            obj.remove(k);
        }
        push(&mut facts, e, FQSN, Value::String(id.clone()));
        push(&mut facts, e, NAME, Value::String(n.name.clone()));
        push(&mut facts, e, KIND, Value::String(tag(&n.kind)?));
        if let Some(ns) = &n.namespace {
            push(&mut facts, e, MODULE, Value::String(ns.clone()));
        }
        if let Some(u) = &n.unit {
            push(&mut facts, e, UNIT, Value::String(u.to_string()));
        }
        push(
            &mut facts,
            e,
            REST,
            Value::String(Json::Object(obj).to_string()),
        );
        ids.insert(id, e);
        written += flush_if_full(db, &mut facts).await?;
    }
    let base = nodes.len() as u64 + 1;
    for (i, edge) in edges.iter().enumerate() {
        let e = base + i as u64;
        let from = lookup(&ids, &edge.from.to_string())?;
        let to = lookup(&ids, &edge.to.to_string())?;
        let mut obj = to_object(edge)?;
        for k in ["from", "to", "kind", "certainty", "reason"] {
            obj.remove(k);
        }
        push(&mut facts, e, CALLER, Value::Ref(from));
        push(&mut facts, e, CALLEE, Value::Ref(to));
        push(&mut facts, e, EDGE_KIND, Value::String(tag(&edge.kind)?));
        if let Some(c) = &edge.certainty {
            push(&mut facts, e, CERTAINTY, Value::String(tag(c)?));
        }
        if let Some(r) = &edge.reason {
            push(&mut facts, e, REASON, Value::String(tag(r)?));
        }
        push(&mut facts, e, ORDER, Value::Int64(i as i64));
        push(
            &mut facts,
            e,
            REST,
            Value::String(Json::Object(obj).to_string()),
        );
        written += flush_if_full(db, &mut facts).await?;
    }
    written += transact(db, std::mem::take(&mut facts)).await?;
    Ok(written)
}

/// Reads every node and edge back, edges in the order they were written.
///
/// Example: after `write(db, &nodes, &edges)`, `read(db)` gives `(nodes, edges)` again (nodes sorted by ID).
pub async fn read(db: &MesoDb) -> Result<(Vec<Node>, Vec<Edge>), StoreError> {
    let names = pairs(db, NAME).await?;
    let kinds = pairs(db, KIND).await?;
    let modules = pairs(db, MODULE).await?;
    let units = pairs(db, UNIT).await?;
    let rests = pairs(db, REST).await?;
    let fqsns = pairs(db, FQSN).await?;
    let mut nodes = Vec::with_capacity(fqsns.len());
    for (e, id) in &fqsns {
        let mut obj = rest_of(&rests, *e)?;
        obj.insert("id".into(), Json::String(text(id)?));
        obj.insert("name".into(), Json::String(text(get(&names, *e)?)?));
        obj.insert("kind".into(), Json::String(text(get(&kinds, *e)?)?));
        if let Some(v) = modules.get(e) {
            obj.insert("namespace".into(), Json::String(text(v)?));
        }
        if let Some(v) = units.get(e) {
            obj.insert("unit".into(), Json::String(text(v)?));
        }
        nodes.push(serde_json::from_value::<Node>(Json::Object(obj))?);
    }
    nodes.sort_by(|a, b| a.id.cmp(&b.id));

    let callers = pairs(db, CALLER).await?;
    let callees = pairs(db, CALLEE).await?;
    let edge_kinds = pairs(db, EDGE_KIND).await?;
    let certainties = pairs(db, CERTAINTY).await?;
    let reasons = pairs(db, REASON).await?;
    let orders = pairs(db, ORDER).await?;
    let mut edges = Vec::with_capacity(callers.len());
    for (e, from) in &callers {
        let mut obj = rest_of(&rests, *e)?;
        obj.insert(
            "from".into(),
            Json::String(text(get(&fqsns, entity(from)?)?)?),
        );
        obj.insert(
            "to".into(),
            Json::String(text(get(&fqsns, entity(get(&callees, *e)?)?)?)?),
        );
        obj.insert("kind".into(), Json::String(text(get(&edge_kinds, *e)?)?));
        if let Some(v) = certainties.get(e) {
            obj.insert("certainty".into(), Json::String(text(v)?));
        }
        if let Some(v) = reasons.get(e) {
            obj.insert("reason".into(), Json::String(text(v)?));
        }
        let order = match get(&orders, *e)? {
            Value::Int64(i) => *i,
            other => return Err(StoreError::Shape(format!("order {other:?}"))),
        };
        edges.push((order, serde_json::from_value::<Edge>(Json::Object(obj))?));
    }
    edges.sort_by_key(|(o, _)| *o);
    Ok((nodes, edges.into_iter().map(|(_, e)| e).collect()))
}

/// Every `(entity, value)` of one attribute. The attribute is one of this
/// module's constants, never caller input, so building the query string
/// here interpolates nothing from a repository.
async fn pairs(db: &MesoDb, attr: &str) -> Result<HashMap<u64, Value>, StoreError> {
    let rows = db
        .query_native(&format!("[:find ?e ?v :where [?e {attr} ?v]]"))
        .await
        .map_err(|e| StoreError::Meso(e.to_string()))?;
    let mut out = HashMap::with_capacity(rows.len());
    for mut row in rows {
        let e = row
            .remove("e")
            .ok_or_else(|| StoreError::Shape("row without ?e".into()))?;
        let v = row
            .remove("v")
            .ok_or_else(|| StoreError::Shape("row without ?v".into()))?;
        out.insert(entity(&e)?, v);
    }
    Ok(out)
}

fn push(facts: &mut Vec<Fact>, e: u64, ident: &str, v: Value) {
    facts.push(Fact {
        e,
        ident: ident.to_owned(),
        v,
        op: true,
        cas_old_v: None,
        valid_time: None,
    });
}

async fn flush_if_full(db: &MesoDb, facts: &mut Vec<Fact>) -> Result<usize, StoreError> {
    if facts.len() < BATCH {
        return Ok(0);
    }
    transact(db, std::mem::replace(facts, Vec::with_capacity(BATCH))).await
}

async fn transact(db: &MesoDb, facts: Vec<Fact>) -> Result<usize, StoreError> {
    if facts.is_empty() {
        return Ok(0);
    }
    let report = db
        .transact(facts)
        .await
        .map_err(|e| StoreError::Meso(e.to_string()))?;
    Ok(report.datoms_written)
}

fn to_object<T: serde::Serialize>(v: &T) -> Result<Map<String, Json>, StoreError> {
    match serde_json::to_value(v)? {
        Json::Object(m) => Ok(m),
        other => Err(StoreError::Shape(format!("not an object: {other}"))),
    }
}

/// The JSON tag of a unit enum variant, e.g. `EdgeKind::Calls` → `"calls"`.
fn tag<T: serde::Serialize>(v: &T) -> Result<String, StoreError> {
    match serde_json::to_value(v)? {
        Json::String(s) => Ok(s),
        other => Err(StoreError::Shape(format!("not a tag: {other}"))),
    }
}

fn lookup(ids: &HashMap<String, u64>, id: &str) -> Result<u64, StoreError> {
    ids.get(id)
        .copied()
        .ok_or_else(|| StoreError::Shape(format!("edge to unknown node {id}")))
}

fn get(m: &HashMap<u64, Value>, e: u64) -> Result<&Value, StoreError> {
    m.get(&e)
        .ok_or_else(|| StoreError::Shape(format!("entity {e} lacks an attribute")))
}

fn text(v: &Value) -> Result<String, StoreError> {
    match v {
        Value::String(s) => Ok(s.clone()),
        other => Err(StoreError::Shape(format!(
            "expected a string, got {other:?}"
        ))),
    }
}

fn entity(v: &Value) -> Result<u64, StoreError> {
    match v {
        Value::Ref(e) => Ok(*e),
        Value::Int64(i) => u64::try_from(*i).map_err(|_| StoreError::Shape(format!("entity {i}"))),
        other => Err(StoreError::Shape(format!(
            "expected an entity, got {other:?}"
        ))),
    }
}

fn rest_of(rests: &HashMap<u64, Value>, e: u64) -> Result<Map<String, Json>, StoreError> {
    match serde_json::from_str::<Json>(&text(get(rests, e)?)?)? {
        Json::Object(m) => Ok(m),
        other => Err(StoreError::Shape(format!("rest is not an object: {other}"))),
    }
}
