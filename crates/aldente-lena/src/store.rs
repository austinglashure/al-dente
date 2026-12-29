//! Al Dente's graph in a Leña store (MesoDB): the mapping of
//! `13-lena-integration.md`.
//!
//! Nodes and edges carry Leña's own attributes where they exist, so Leña's
//! queries can walk the graph. Everything else about them is JSON, packed
//! [`ROWS`] to a value: MesoDB gives each text longer than 22 bytes at least
//! one 4 KB page in each of three indexes, so a value per edge made a 3 GB
//! store out of a 37 MB graph (WPL.7).
//!
//! Leña's `LenaDb::open` cannot declare extra attributes yet (upstream item
//! U8), so this opens MesoDB directly with Leña's schema plus the `:aldente/*`
//! attributes, and turns on-the-fly attributes off.

use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

use aldente_model::{Certainty, Edge, EdgeKind, Lang, Node, NodeId, Reason, Site};
use lena_core::arrow_decode::{col_str, col_u64};
use mesodb_core::config::{Config, WalSyncMode};
use mesodb_core::db::MesoDb;
use mesodb_core::error::MesoError;
use mesodb_core::schema::{SchemaMap, ValueType};
use mesodb_core::transactor::Fact;
use mesodb_core::types::Value;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Why a store operation failed.
#[derive(Debug, Error)]
pub enum StoreError {
    #[error("MesoDB: {0}")]
    Meso(#[from] MesoError),
    #[error("stored JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("stored data: {0}")]
    Shape(String),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

/// Everything one store holds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Contents {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub records: Vec<Record>,
}

/// Data that is not part of the graph (units, files, literals, reports),
/// kept as JSON the caller defines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub kind: String,
    pub json: String,
}

const FQSN: &str = ":symbol/fqsn";
const NAME: &str = ":symbol/name";
const MODULE: &str = ":symbol/module";
const CALLER: &str = ":call/caller";
const CALLEE: &str = ":call/callee";
const KIND: &str = ":aldente/kind";
/// Packed node details, in entity order.
const NODES: &str = ":aldente/nodes";
/// What a `:call/caller` → `:call/callee` pair means here: not every edge is
/// a call.
const EDGE_KIND: &str = ":aldente/edge-kind";
/// Packed edge details, in entity order.
const EDGES: &str = ":aldente/edges";
const RECORD_KIND: &str = ":aldente/record-kind";
const RECORD: &str = ":aldente/record";

/// Nodes or edges per packed value.
const ROWS: usize = 200;

/// Facts per transaction: MesoDB appends its log once per transaction.
const BATCH: usize = 100_000;

/// Text bytes per transaction: MesoDB refuses a log entry over 64 MiB, and
/// packed details reach that long before [`BATCH`] facts.
const BATCH_BYTES: usize = 16 * 1024 * 1024;

/// How long to wait for another process that has the store open. MesoDB lets
/// one process in at a time, even to read; a load takes a few seconds.
const LOCK_WAIT: Duration = Duration::from_secs(30);

/// An edge without its ends and kind, which are attributes of their own.
#[derive(Serialize, Deserialize)]
struct EdgeRest {
    kind: EdgeKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    certainty: Option<Certainty>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reason: Option<Reason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lang: Option<Lang>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    sites: Vec<Site>,
}

impl EdgeRest {
    fn of(edge: &Edge) -> EdgeRest {
        EdgeRest {
            kind: edge.kind,
            certainty: edge.certainty,
            reason: edge.reason,
            lang: edge.lang,
            sites: edge.sites.clone(),
        }
    }
}

/// Leña's schema plus the `:aldente/*` attributes.
///
/// Example: `schema().get_by_ident(":aldente/nodes")` is `Some(..)`.
pub fn schema() -> SchemaMap {
    let mut s = lena_core::schema::bootstrap();
    for ident in [KIND, NODES, EDGE_KIND, EDGES, RECORD_KIND, RECORD] {
        s.add_attribute(ident, ValueType::String, false);
    }
    s
}

/// Creates a store in the new directory `dir` and writes `contents`.
///
/// Example: `write_dir(dir, &contents)` then `read_dir(dir)` gives `contents` back.
pub fn write_dir(dir: &Path, contents: &Contents) -> Result<(), StoreError> {
    blocking(async {
        let db = open(dir).await?;
        let written = write(&db, contents).await;
        // Flushes; without it the last facts are only in the log.
        db.shutdown().await?;
        written
    })
}

/// Reads everything a store holds: nodes, edges and records, each in the
/// order they were written.
///
/// Example: see [`write_dir`].
pub fn read_dir(dir: &Path) -> Result<Contents, StoreError> {
    if !dir.is_dir() {
        // Opening would create an empty store.
        return Err(StoreError::Shape(format!("no store in {}", dir.display())));
    }
    blocking(async {
        let db = open(dir).await?;
        let contents = read(&db).await;
        db.shutdown().await?;
        contents
    })
}

/// Runs a store operation to its end on a thread of its own, so callers may
/// be synchronous or inside another async runtime.
fn blocking<T: Send>(
    work: impl Future<Output = Result<T, StoreError>> + Send,
) -> Result<T, StoreError> {
    std::thread::scope(|s| {
        s.spawn(|| {
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()?
                .block_on(work)
        })
        .join()
        .unwrap_or_else(|_| Err(StoreError::Shape("the store thread panicked".into())))
    })
}

/// Opens (or creates) the store in `dir`, waiting while another process has it.
async fn open(dir: &Path) -> Result<MesoDb, StoreError> {
    let mut config = Config::default();
    // A store is written once, beside its final name: after a crash it is
    // rebuilt, so syncing every transaction buys nothing.
    config.storage.wal_sync_mode = WalSyncMode::Background;
    config.storage.allow_jit_schema = false;
    let deadline = Instant::now() + LOCK_WAIT;
    loop {
        match MesoDb::open(dir.join("db"), schema(), config.clone()) {
            Err(MesoError::DatabaseLocked(_)) if Instant::now() < deadline => {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            other => return Ok(other?),
        }
    }
}

/// Collects facts and transacts them in batches.
struct Writer<'a> {
    db: &'a MesoDb,
    facts: Vec<Fact>,
    /// Text bytes in `facts`.
    bytes: usize,
}

impl Writer<'_> {
    fn push(&mut self, e: u64, ident: &str, v: Value) {
        self.facts.push(Fact {
            e,
            ident: ident.to_owned(),
            v,
            op: true,
            cas_old_v: None,
            valid_time: None,
        });
    }

    fn text(&mut self, e: u64, ident: &str, v: impl Into<String>) {
        let v = v.into();
        self.bytes += v.len();
        self.push(e, ident, Value::String(v));
    }

    /// Transacts what is collected once there are at least `min` facts, or
    /// [`BATCH_BYTES`] of text.
    async fn flush(&mut self, min: usize) -> Result<(), StoreError> {
        if self.facts.len() >= min.max(1) || self.bytes >= BATCH_BYTES {
            self.bytes = 0;
            self.db.transact(std::mem::take(&mut self.facts)).await?;
        }
        Ok(())
    }
}

/// Writes nodes, edges, their packed details and the records. Entity IDs
/// count up from 1 in that order, so node `i` is entity `i + 1`, edge `i`
/// follows the last node, and [`read`] restores the order.
async fn write(db: &MesoDb, c: &Contents) -> Result<(), StoreError> {
    let mut w = Writer {
        db,
        facts: Vec::with_capacity(BATCH),
        bytes: 0,
    };
    let mut ids: HashMap<&NodeId, u64> = HashMap::with_capacity(c.nodes.len());
    let mut e = 0;
    for n in &c.nodes {
        e += 1;
        ids.insert(&n.id, e);
        w.text(e, FQSN, n.id.to_string());
        w.text(e, NAME, &n.name);
        w.text(e, KIND, tag(&n.kind)?);
        if let Some(ns) = &n.namespace {
            w.text(e, MODULE, ns);
        }
        w.flush(BATCH).await?;
    }
    for edge in &c.edges {
        e += 1;
        w.push(e, CALLER, Value::Ref(lookup(&ids, &edge.from)?));
        w.push(e, CALLEE, Value::Ref(lookup(&ids, &edge.to)?));
        w.text(e, EDGE_KIND, tag(&edge.kind)?);
        w.flush(BATCH).await?;
    }
    for chunk in c.nodes.chunks(ROWS) {
        e += 1;
        w.text(e, NODES, serde_json::to_string(chunk)?);
        w.flush(BATCH).await?;
    }
    for chunk in c.edges.chunks(ROWS) {
        e += 1;
        let rests: Vec<EdgeRest> = chunk.iter().map(EdgeRest::of).collect();
        w.text(e, EDGES, serde_json::to_string(&rests)?);
        w.flush(BATCH).await?;
    }
    for r in &c.records {
        e += 1;
        w.text(e, RECORD_KIND, &r.kind);
        w.text(e, RECORD, &r.json);
        w.flush(BATCH).await?;
    }
    w.flush(1).await
}

/// Reads back what [`write`] wrote.
async fn read(db: &MesoDb) -> Result<Contents, StoreError> {
    let nodes: Vec<Node> = unpack(db, NODES).await?;
    let rests: Vec<EdgeRest> = unpack(db, EDGES).await?;
    let callers = refs(db, CALLER).await?;
    let callees = refs(db, CALLEE).await?;
    let end = |side: &HashMap<u64, u64>, e: u64| {
        side.get(&e)
            .and_then(|n| nodes.get(usize::try_from(n.checked_sub(1)?).ok()?))
            .map(|n| n.id.clone())
            .ok_or_else(|| StoreError::Shape(format!("edge {e} lacks an end")))
    };
    let mut edges = Vec::with_capacity(rests.len());
    for (e, rest) in (nodes.len() as u64 + 1..).zip(rests) {
        edges.push(Edge {
            from: end(&callers, e)?,
            to: end(&callees, e)?,
            kind: rest.kind,
            certainty: rest.certainty,
            reason: rest.reason,
            lang: rest.lang,
            sites: rest.sites,
            count: None,
            by_certainty: None,
        });
    }
    if edges.len() != callers.len() {
        return Err(StoreError::Shape(format!(
            "{} edges but {} callers",
            edges.len(),
            callers.len()
        )));
    }
    let mut kinds: HashMap<u64, String> = texts(db, RECORD_KIND).await?.into_iter().collect();
    let mut records = Vec::new();
    for (e, json) in texts(db, RECORD).await? {
        let kind = kinds
            .remove(&e)
            .ok_or_else(|| StoreError::Shape(format!("record {e} lacks a kind")))?;
        records.push(Record { kind, json });
    }
    Ok(Contents {
        nodes,
        edges,
        records,
    })
}

/// The query for every `(entity, value)` of one attribute. The attribute is
/// one of this module's constants, never caller input, so nothing from a
/// repository reaches the query text.
fn all_of(attr: &'static str) -> String {
    format!("[:find ?e ?v :where [?e {attr} ?v]]")
}

/// Every `(entity, text)` of an attribute, by entity.
async fn texts(db: &MesoDb, attr: &'static str) -> Result<Vec<(u64, String)>, StoreError> {
    let mut out = Vec::new();
    for batch in db.query(&all_of(attr)).await? {
        for row in 0..batch.num_rows() {
            let (Some(e), Some(v)) = (col_u64(&batch, 0, row), col_str(&batch, 1, row)) else {
                return Err(StoreError::Shape(format!("{attr}: not an entity and text")));
            };
            out.push((e, v.to_owned()));
        }
    }
    out.sort_unstable_by_key(|(e, _)| *e);
    Ok(out)
}

/// The rows packed into an attribute's values, in order.
async fn unpack<T: serde::de::DeserializeOwned>(
    db: &MesoDb,
    attr: &'static str,
) -> Result<Vec<T>, StoreError> {
    let mut out = Vec::new();
    for (_, json) in texts(db, attr).await? {
        out.extend(serde_json::from_str::<Vec<T>>(&json)?);
    }
    Ok(out)
}

/// Every entity's reference in an attribute.
async fn refs(db: &MesoDb, attr: &'static str) -> Result<HashMap<u64, u64>, StoreError> {
    let mut out = HashMap::new();
    for batch in db.query(&all_of(attr)).await? {
        for row in 0..batch.num_rows() {
            let (Some(e), Some(v)) = (col_u64(&batch, 0, row), col_u64(&batch, 1, row)) else {
                return Err(StoreError::Shape(format!("{attr}: not two entities")));
            };
            out.insert(e, v);
        }
    }
    Ok(out)
}

/// The JSON tag of a unit enum variant, e.g. `EdgeKind::Calls` → `"calls"`.
fn tag<T: Serialize>(v: &T) -> Result<String, StoreError> {
    match serde_json::to_value(v)? {
        serde_json::Value::String(s) => Ok(s),
        other => Err(StoreError::Shape(format!("not a tag: {other}"))),
    }
}

fn lookup(ids: &HashMap<&NodeId, u64>, id: &NodeId) -> Result<u64, StoreError> {
    ids.get(id)
        .copied()
        .ok_or_else(|| StoreError::Shape(format!("edge to unknown node {id}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("aldente-store-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn sample() -> Contents {
        let node = |id: &str| -> Node {
            serde_json::from_value(serde_json::json!({
                "id": id, "kind": "symbol", "name": "f\"] :find", "namespace": "a",
                "langs": ["clj"], "doc": "quotes \" and \u{1b}\nnewline"
            }))
            .unwrap()
        };
        let edge = |from: &str, to: &str, sites: serde_json::Value| -> Edge {
            serde_json::from_value(serde_json::json!({
                "from": from, "to": to, "kind": "calls", "certainty": "likely",
                "reason": "value-ref", "lang": "cljs", "sites": sites
            }))
            .unwrap()
        };
        Contents {
            nodes: vec![node("clj:.//a/f"), node("clj:.//a/g")],
            // Not in sorted order: the store must keep the order given.
            edges: vec![
                edge("clj:.//a/g", "clj:.//a/f", serde_json::json!([])),
                edge(
                    "clj:.//a/f",
                    "clj:.//a/g",
                    serde_json::json!([{"file": "a.clj", "line": 2, "col": 3},
                                       {"file": "a.clj", "line": 9, "col": 1}]),
                ),
            ],
            records: vec![Record {
                kind: "unit".into(),
                json: "[{\"x\":1}]".into(),
            }],
        }
    }

    #[test]
    fn contents_round_trip_in_order_with_hostile_text() {
        let dir = scratch("round-trip");
        write_dir(&dir, &sample()).unwrap();
        assert_eq!(read_dir(&dir).unwrap(), sample());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_graph_bigger_than_one_log_frame_is_saved() {
        // MesoDB refuses a transaction over 64 MiB.
        let dir = scratch("big");
        let contents = Contents {
            records: (0..70)
                .map(|i| Record {
                    kind: "file".into(),
                    json: format!("\"{i}{}\"", "x".repeat(1024 * 1024)),
                })
                .collect(),
            ..Contents::default()
        };
        write_dir(&dir, &contents).unwrap();
        assert!(read_dir(&dir).unwrap() == contents);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn works_inside_another_runtime() {
        let dir = scratch("nested");
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            write_dir(&dir, &Contents::default()).unwrap();
            assert_eq!(read_dir(&dir).unwrap(), Contents::default());
        });
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn readers_wait_for_each_other() {
        let dir = scratch("lock");
        write_dir(&dir, &sample()).unwrap();
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| assert_eq!(read_dir(&dir).unwrap(), sample()));
            }
        });
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_missing_store_is_an_error_and_stays_missing() {
        let dir = scratch("missing");
        assert!(read_dir(&dir).is_err());
        assert!(!dir.exists());
    }

    #[test]
    fn an_edge_to_an_unknown_node_is_an_error() {
        let dir = scratch("dangling");
        let mut c = sample();
        c.nodes.pop();
        assert!(write_dir(&dir, &c).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
