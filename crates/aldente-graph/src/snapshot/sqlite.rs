//! The SQLite snapshot format, kept behind `ALDENTE_STORE=sqlite` until
//! WPL.10. One file per key, `snapshots/<hex>.db`, written in one transaction
//! to a temporary file and renamed into place.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use aldente_adapter::LiteralFact;
use aldente_model::{BlindSpot, Diagnostic, Edge, Node, NodeId, RepoPath, Site};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};

use super::{SCHEMA_VERSION, Snapshot, StoreError, literal_kind};
use crate::build::Graph;

const TABLES: &str = "
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE unit (id INTEGER PRIMARY KEY, dir TEXT NOT NULL UNIQUE, json TEXT NOT NULL);
CREATE TABLE node (id INTEGER PRIMARY KEY, node_id TEXT NOT NULL UNIQUE, kind TEXT NOT NULL, json TEXT NOT NULL);
CREATE TABLE edge (id INTEGER PRIMARY KEY, src INTEGER NOT NULL REFERENCES node(id),
                   dst INTEGER NOT NULL REFERENCES node(id), kind TEXT NOT NULL,
                   certainty TEXT, reason TEXT, lang TEXT);
CREATE TABLE site (id INTEGER PRIMARY KEY, edge INTEGER NOT NULL REFERENCES edge(id),
                   file TEXT NOT NULL, line INTEGER NOT NULL, col INTEGER NOT NULL);
CREATE TABLE file (path TEXT PRIMARY KEY, hash TEXT NOT NULL);
CREATE TABLE literal (id INTEGER PRIMARY KEY, file TEXT NOT NULL, line INTEGER NOT NULL,
                      col INTEGER NOT NULL, kind TEXT NOT NULL, text TEXT NOT NULL);
CREATE TABLE diagnostic (id INTEGER PRIMARY KEY, json TEXT NOT NULL);
CREATE TABLE blindspot (id INTEGER PRIMARY KEY, category TEXT NOT NULL, json TEXT NOT NULL);
CREATE TABLE analysis_result (name TEXT NOT NULL, params TEXT NOT NULL, json TEXT NOT NULL,
                              PRIMARY KEY (name, params));
CREATE INDEX edge_src ON edge(src);
CREATE INDEX edge_dst ON edge(dst);
CREATE INDEX site_edge ON site(edge);
";

/// Writes `snap` to `path` atomically (temporary file, one transaction, rename).
///
/// Example: `write(&path_for(dir, &snap.key), &snap)` creates `dir/<hex>.db`.
pub(super) fn write(path: &Path, snap: &Snapshot) -> Result<(), StoreError> {
    let tmp = path.with_extension(format!("db.tmp-{}", std::process::id()));
    if tmp.exists() {
        std::fs::remove_file(&tmp)?;
    }
    let result = write_file(&tmp, snap);
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
        return result;
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// Writes every table into a new database at `path`.
///
/// Example: see [`write`].
fn write_file(path: &Path, snap: &Snapshot) -> Result<(), StoreError> {
    let mut conn = Connection::open(path)?;
    let tx = conn.transaction()?;
    tx.execute_batch(TABLES)?;
    let created = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let meta = [
        ("schema_version", SCHEMA_VERSION.to_owned()),
        ("key", snap.key.clone()),
        ("repo", snap.repo.clone()),
        ("rev", snap.rev.clone().unwrap_or_default()),
        ("git", snap.git.to_string()),
        ("analyzer", snap.analyzer.clone()),
        ("created", created.to_string()),
    ];
    for (k, v) in meta {
        tx.execute(
            "INSERT INTO meta (key, value) VALUES (?1, ?2)",
            params![k, v],
        )?;
    }
    for (path, hash) in &snap.files {
        tx.execute(
            "INSERT INTO file (path, hash) VALUES (?1, ?2)",
            params![path.as_str(), hash],
        )?;
    }
    for unit in &snap.units {
        tx.execute(
            "INSERT INTO unit (dir, json) VALUES (?1, ?2)",
            params![unit.dir.as_str(), serde_json::to_string(unit)?],
        )?;
    }
    let mut rowid: BTreeMap<&NodeId, i64> = BTreeMap::new();
    for (i, node) in snap.graph.nodes.values().enumerate() {
        let id = i as i64 + 1;
        tx.execute(
            "INSERT INTO node (id, node_id, kind, json) VALUES (?1, ?2, ?3, ?4)",
            params![
                id,
                node.id.to_string(),
                token(&node.kind)?,
                serde_json::to_string(node)?
            ],
        )?;
        rowid.insert(&node.id, id);
    }
    for (i, edge) in snap.graph.edges.iter().enumerate() {
        let id = i as i64 + 1;
        let (Some(src), Some(dst)) = (rowid.get(&edge.from), rowid.get(&edge.to)) else {
            return Err(StoreError::Bad(format!(
                "edge to a missing node: {} -> {}",
                edge.from, edge.to
            )));
        };
        tx.execute(
            "INSERT INTO edge (id, src, dst, kind, certainty, reason, lang) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                id,
                src,
                dst,
                token(&edge.kind)?,
                edge.certainty.as_ref().map(token).transpose()?,
                edge.reason.as_ref().map(token).transpose()?,
                edge.lang.as_ref().map(token).transpose()?,
            ],
        )?;
        for site in &edge.sites {
            tx.execute(
                "INSERT INTO site (edge, file, line, col) VALUES (?1, ?2, ?3, ?4)",
                params![id, site.file.as_str(), site.line, site.col],
            )?;
        }
    }
    for l in &snap.graph.literals {
        tx.execute(
            "INSERT INTO literal (file, line, col, kind, text) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![l.file.as_str(), l.line, l.col, l.kind, l.text],
        )?;
    }
    for d in &snap.graph.diagnostics {
        tx.execute(
            "INSERT INTO diagnostic (json) VALUES (?1)",
            params![serde_json::to_string(d)?],
        )?;
    }
    for b in &snap.graph.blindspots {
        tx.execute(
            "INSERT INTO blindspot (category, json) VALUES (?1, ?2)",
            params![token(&b.category)?, serde_json::to_string(b)?],
        )?;
    }
    tx.commit()?;
    Ok(())
}

/// The `repo` and `rev` a snapshot was made from, read without loading
/// the graph. `Ok(None)` for anything [`load`] would also refuse.
///
/// Example: `read_meta(&path)` gives `Some(("/home/u/proj", Some("1d2f…")))`.
pub(super) fn read_meta(path: &Path) -> Result<Option<(String, Option<String>)>, StoreError> {
    if !path.is_file() {
        return Ok(None);
    }
    let Ok(conn) = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY) else {
        return Ok(None);
    };
    match meta(&conn, "schema_version") {
        Ok(Some(v)) if v == SCHEMA_VERSION => {}
        _ => return Ok(None),
    }
    let (Some(repo), Some(rev)) = (meta(&conn, "repo")?, meta(&conn, "rev")?) else {
        return Ok(None);
    };
    Ok(Some((repo, (!rev.is_empty()).then_some(rev))))
}

/// A stored analysis result (`analysis_result`), or `None` when the
/// snapshot file or the row is missing.
///
/// Example: after `write_result(&path, "measures", "{…}", "[1]")`,
/// `read_result(&path, "measures", "{…}")` is `Ok(Some("[1]"))`.
pub(super) fn read_result(
    path: &Path,
    name: &str,
    params: &str,
) -> Result<Option<String>, StoreError> {
    if !path.is_file() {
        return Ok(None);
    }
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    Ok(conn
        .query_row(
            "SELECT json FROM analysis_result WHERE name = ?1 AND params = ?2",
            params![name, params],
            |r| r.get(0),
        )
        .optional()?)
}

/// Stores (or replaces) an analysis result in an existing snapshot file.
///
/// Example: see [`read_result`].
pub(super) fn write_result(
    path: &Path,
    name: &str,
    params: &str,
    json: &str,
) -> Result<(), StoreError> {
    if !path.is_file() {
        return Err(StoreError::Bad(format!(
            "no snapshot at {}",
            path.display()
        )));
    }
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    conn.execute(
        "INSERT OR REPLACE INTO analysis_result (name, params, json) VALUES (?1, ?2, ?3)",
        params![name, params, json],
    )?;
    Ok(())
}

/// Reads a snapshot. `Ok(None)` when the file is missing, has another schema
/// version, or is not a snapshot at all.
///
/// Example: `load(&path_for(dir, key))` after [`write`] gives the same snapshot.
pub(super) fn load(path: &Path) -> Result<Option<Snapshot>, StoreError> {
    if !path.is_file() {
        return Ok(None);
    }
    let Ok(conn) = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY) else {
        return Ok(None);
    };
    let Ok(Some(version)) = meta(&conn, "schema_version") else {
        return Ok(None);
    };
    if version != SCHEMA_VERSION {
        return Ok(None);
    }
    let get = |k: &str| -> Result<String, StoreError> {
        meta(&conn, k)?.ok_or_else(|| StoreError::Bad(format!("meta {k} missing")))
    };
    let rev = get("rev")?;
    let mut snap = Snapshot {
        key: get("key")?,
        repo: get("repo")?,
        rev: (!rev.is_empty()).then_some(rev),
        git: get("git")? == "true",
        analyzer: get("analyzer")?,
        units: Vec::new(),
        files: Vec::new(),
        graph: Graph::default(),
    };
    let mut stmt = conn.prepare("SELECT path, hash FROM file ORDER BY path")?;
    for row in stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (path, hash) = row?;
        snap.files.push((
            RepoPath::parse(&path).map_err(|e| StoreError::Bad(e.to_string()))?,
            hash,
        ));
    }
    drop(stmt);
    for json in column(&conn, "SELECT json FROM unit ORDER BY id")? {
        snap.units.push(serde_json::from_str(&json)?);
    }
    let mut by_rowid: BTreeMap<i64, NodeId> = BTreeMap::new();
    let mut stmt = conn.prepare("SELECT id, json FROM node ORDER BY id")?;
    for row in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
        let (id, json) = row?;
        let node: Node = serde_json::from_str(&json)?;
        by_rowid.insert(id, node.id.clone());
        snap.graph.nodes.insert(node.id.clone(), node);
    }
    snap.graph.edges = load_edges(&conn, &by_rowid)?;
    let mut stmt = conn.prepare("SELECT file, line, col, kind, text FROM literal ORDER BY id")?;
    for row in stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, u32>(1)?,
            r.get::<_, u32>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
        ))
    })? {
        let (file, line, col, kind, text) = row?;
        snap.graph.literals.push(LiteralFact {
            file: RepoPath::parse(&file).map_err(|e| StoreError::Bad(e.to_string()))?,
            line,
            col,
            kind: literal_kind(&kind)?,
            text,
        });
    }
    for json in column(&conn, "SELECT json FROM diagnostic ORDER BY id")? {
        snap.graph
            .diagnostics
            .push(serde_json::from_str::<Diagnostic>(&json)?);
    }
    for json in column(&conn, "SELECT json FROM blindspot ORDER BY id")? {
        snap.graph
            .blindspots
            .push(serde_json::from_str::<BlindSpot>(&json)?);
    }
    Ok(Some(snap))
}

/// Edges with their sites, in stored order.
///
/// Example: see [`load`].
fn load_edges(conn: &Connection, nodes: &BTreeMap<i64, NodeId>) -> Result<Vec<Edge>, StoreError> {
    let mut sites: BTreeMap<i64, Vec<Site>> = BTreeMap::new();
    let mut stmt = conn.prepare("SELECT edge, file, line, col FROM site ORDER BY id")?;
    for row in stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, u32>(2)?,
            r.get::<_, u32>(3)?,
        ))
    })? {
        let (edge, file, line, col) = row?;
        let file = RepoPath::parse(&file).map_err(|e| StoreError::Bad(e.to_string()))?;
        sites
            .entry(edge)
            .or_default()
            .push(Site { file, line, col });
    }
    let mut edges = Vec::new();
    let mut stmt =
        conn.prepare("SELECT id, src, dst, kind, certainty, reason, lang FROM edge ORDER BY id")?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, i64>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, Option<String>>(4)?,
            r.get::<_, Option<String>>(5)?,
            r.get::<_, Option<String>>(6)?,
        ))
    })?;
    for row in rows {
        let (id, src, dst, kind, certainty, reason, lang) = row?;
        let node = |n: i64| {
            nodes
                .get(&n)
                .cloned()
                .ok_or_else(|| StoreError::Bad(format!("edge {id} names node row {n}")))
        };
        edges.push(Edge {
            from: node(src)?,
            to: node(dst)?,
            kind: untoken(&kind)?,
            certainty: certainty.as_deref().map(untoken).transpose()?,
            reason: reason.as_deref().map(untoken).transpose()?,
            lang: lang.as_deref().map(untoken).transpose()?,
            sites: sites.remove(&id).unwrap_or_default(),
            count: None,
            by_certainty: None,
        });
    }
    Ok(edges)
}

/// One `meta` value.
///
/// Example: `meta(&conn, "schema_version")` is `Ok(Some("1"))`.
fn meta(conn: &Connection, key: &str) -> Result<Option<String>, StoreError> {
    Ok(conn
        .query_row("SELECT value FROM meta WHERE key = ?1", params![key], |r| {
            r.get(0)
        })
        .optional()?)
}

/// The first column of every row of `sql`.
///
/// Example: `column(&conn, "SELECT json FROM unit ORDER BY id")`.
fn column(conn: &Connection, sql: &str) -> Result<Vec<String>, StoreError> {
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The JSON string form of a model enum value.
///
/// Example: `token(&EdgeKind::Calls)` is `Ok("calls")`.
fn token<T: serde::Serialize>(value: &T) -> Result<String, StoreError> {
    match serde_json::to_value(value)? {
        serde_json::Value::String(s) => Ok(s),
        other => Err(StoreError::Bad(format!("not a string token: {other}"))),
    }
}

/// Parses a model enum value from its JSON string form.
///
/// Example: `untoken::<EdgeKind>("calls")` is `Ok(EdgeKind::Calls)`.
fn untoken<T: serde::de::DeserializeOwned>(s: &str) -> Result<T, StoreError> {
    Ok(serde_json::from_value(serde_json::Value::String(
        s.to_owned(),
    ))?)
}

/// The repository and creation time (seconds) of a snapshot file, for
/// pruning; `None` when it cannot be read.
///
/// Example: `created(&path)` gives `Some(("/repo", 1790000000))`.
pub(super) fn created(path: &Path) -> Option<(String, u64)> {
    let c = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    Some((
        meta(&c, "repo").ok()??,
        meta(&c, "created").ok()??.parse().ok()?,
    ))
}

#[cfg(test)]
mod tests {
    use super::super::tests::{sample, scratch};
    use super::*;
    use aldente_model::NodeKind;

    fn snap_kinds(path: &Path) -> Vec<String> {
        let conn = Connection::open(path).unwrap();
        column(&conn, "SELECT kind FROM node ORDER BY kind").unwrap()
    }

    #[test]
    fn node_kinds_are_their_own_column() {
        let path = scratch("sqlite-kinds").join("0a.db");
        write(&path, &sample("b3:0a", "/repo")).unwrap();
        assert_eq!(
            snap_kinds(&path),
            [NodeKind::External, NodeKind::Symbol].map(|k| token(&k).unwrap())
        );
    }

    #[test]
    fn other_schema_versions_are_ignored() {
        let path = scratch("sqlite-schema").join("01.db");
        write(&path, &sample("b3:01", "/repo")).unwrap();
        Connection::open(&path)
            .unwrap()
            .execute(
                "UPDATE meta SET value = '0' WHERE key = 'schema_version'",
                [],
            )
            .unwrap();
        assert_eq!(load(&path).unwrap(), None);
    }
}
