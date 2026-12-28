//! The snapshot as a Leña store (WPL.6, WPL.7). A directory per key:
//!
//! - `meta.json`: what the snapshot is, readable without opening the store
//!   (listing, pruning, finding a base snapshot);
//! - `store/`: the MesoDB files, written by [`aldente_lena::store`];
//! - `results/`: computed analyses, one file each. They are a cache derived
//!   from the graph, and a file needs no database lock.

use std::path::{Path, PathBuf};

use aldente_adapter::LiteralFact;
use aldente_lena::store::{self, Contents, Record};
use aldente_model::{Node, RepoPath};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::{SCHEMA_VERSION, Snapshot, StoreError, literal_kind, now, remove};
use crate::build::Graph;

/// Bump when this directory's layout or the store mapping changes.
const FORMAT: u32 = 1;

/// Rows per stored record: these lists are only ever read whole, so many
/// rows share one entity.
const ROWS_PER_RECORD: usize = 200;

/// `meta.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Meta {
    format: u32,
    schema_version: String,
    key: String,
    pub repo: String,
    pub rev: Option<String>,
    git: bool,
    analyzer: String,
    pub created: u64,
}

/// A literal as stored: file, line, column, kind, text.
type LiteralRow = (RepoPath, u32, u32, String, String);

/// Whether a finished snapshot is at `path` (`meta.json` is there).
pub(super) fn exists(path: &Path) -> bool {
    path.join("meta.json").is_file()
}

/// Writes the snapshot beside `path` and renames it into place.
///
/// Example: `write(Path::new("s/ab.lena"), &snap)` creates `s/ab.lena/meta.json` and `s/ab.lena/store/`.
pub(super) fn write(path: &Path, snap: &Snapshot) -> Result<(), StoreError> {
    let tmp = path.with_extension(format!("lena.tmp-{}", std::process::id()));
    remove(&tmp)?;
    let result = write_dir(&tmp, snap).and_then(|()| {
        remove(path)?;
        Ok(std::fs::rename(&tmp, path)?)
    });
    if result.is_err() {
        let _ = remove(&tmp);
    }
    result
}

/// Writes every part of the snapshot into the new directory `dir`.
fn write_dir(dir: &Path, snap: &Snapshot) -> Result<(), StoreError> {
    std::fs::create_dir_all(dir)?;
    store::write_dir(&dir.join("store"), &contents(snap)?)?;
    let meta = Meta {
        format: FORMAT,
        schema_version: SCHEMA_VERSION.to_owned(),
        key: snap.key.clone(),
        repo: snap.repo.clone(),
        rev: snap.rev.clone(),
        git: snap.git,
        analyzer: snap.analyzer.clone(),
        created: now(),
    };
    std::fs::write(dir.join("meta.json"), serde_json::to_vec_pretty(&meta)?)?;
    Ok(())
}

/// The snapshot as store contents: the graph, and every other list as records.
fn contents(snap: &Snapshot) -> Result<Contents, StoreError> {
    let g = &snap.graph;
    let literals: Vec<LiteralRow> = g
        .literals
        .iter()
        .map(|l| (l.file.clone(), l.line, l.col, l.kind.into(), l.text.clone()))
        .collect();
    let mut records = Vec::new();
    push_rows(&mut records, "unit", &snap.units)?;
    push_rows(&mut records, "file", &snap.files)?;
    push_rows(&mut records, "literal", &literals)?;
    push_rows(&mut records, "diagnostic", &g.diagnostics)?;
    push_rows(&mut records, "blindspot", &g.blindspots)?;
    Ok(Contents {
        nodes: g.nodes.values().cloned().collect(),
        edges: g.edges.clone(),
        records,
    })
}

/// Appends `rows` as records of `kind`.
///
/// Example: 450 rows give three records.
fn push_rows<T: Serialize>(
    out: &mut Vec<Record>,
    kind: &str,
    rows: &[T],
) -> Result<(), StoreError> {
    for chunk in rows.chunks(ROWS_PER_RECORD) {
        out.push(Record {
            kind: kind.to_owned(),
            json: serde_json::to_string(chunk)?,
        });
    }
    Ok(())
}

/// The rows of every record of `kind`, in stored order.
fn rows<T: DeserializeOwned>(records: &[Record], kind: &str) -> Result<Vec<T>, StoreError> {
    let mut out = Vec::new();
    for r in records.iter().filter(|r| r.kind == kind) {
        out.extend(serde_json::from_str::<Vec<T>>(&r.json)?);
    }
    Ok(out)
}

/// `meta.json`, or `None` when missing, unreadable or from another version.
pub(super) fn read_meta(path: &Path) -> Option<Meta> {
    let bytes = std::fs::read(path.join("meta.json")).ok()?;
    let meta: Meta = serde_json::from_slice(&bytes).ok()?;
    (meta.format == FORMAT && meta.schema_version == SCHEMA_VERSION).then_some(meta)
}

/// Reads the snapshot; `Ok(None)` when [`read_meta`] refuses it.
pub(super) fn load(path: &Path) -> Result<Option<Snapshot>, StoreError> {
    let Some(meta) = read_meta(path) else {
        return Ok(None);
    };
    let Contents {
        nodes,
        edges,
        records,
    } = store::read_dir(&path.join("store"))?;
    let mut literals = Vec::new();
    for (file, line, col, kind, text) in rows::<LiteralRow>(&records, "literal")? {
        literals.push(LiteralFact {
            file,
            line,
            col,
            kind: literal_kind(&kind)?,
            text,
        });
    }
    Ok(Some(Snapshot {
        key: meta.key,
        repo: meta.repo,
        rev: meta.rev,
        git: meta.git,
        analyzer: meta.analyzer,
        units: rows(&records, "unit")?,
        files: rows(&records, "file")?,
        graph: Graph {
            nodes: nodes.into_iter().map(|n: Node| (n.id.clone(), n)).collect(),
            edges,
            blindspots: rows(&records, "blindspot")?,
            diagnostics: rows(&records, "diagnostic")?,
            literals,
        },
    }))
}

/// A stored result with the question it answers, so a file name collision
/// cannot return the wrong one.
#[derive(Serialize, Deserialize)]
struct StoredResult {
    name: String,
    params: String,
    json: String,
}

/// `results/<hash of name and params>.json`.
fn result_path(path: &Path, name: &str, params: &str) -> PathBuf {
    let hash = blake3::hash(format!("{name}\0{params}").as_bytes());
    path.join("results").join(format!("{}.json", hash.to_hex()))
}

/// See [`super::read_result`].
pub(super) fn read_result(
    path: &Path,
    name: &str,
    params: &str,
) -> Result<Option<String>, StoreError> {
    let bytes = match std::fs::read(result_path(path, name, params)) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let stored: StoredResult = serde_json::from_slice(&bytes)?;
    Ok((stored.name == name && stored.params == params).then_some(stored.json))
}

/// See [`super::write_result`]. Written beside its name and renamed, so a
/// reader never sees half a result.
pub(super) fn write_result(
    path: &Path,
    name: &str,
    params: &str,
    json: &str,
) -> Result<(), StoreError> {
    let file = result_path(path, name, params);
    std::fs::create_dir_all(path.join("results"))?;
    let tmp = file.with_extension(format!("tmp-{}", std::process::id()));
    let stored = StoredResult {
        name: name.to_owned(),
        params: params.to_owned(),
        json: json.to_owned(),
    };
    std::fs::write(&tmp, serde_json::to_vec(&stored)?)?;
    std::fs::rename(&tmp, &file)?;
    Ok(())
}

/// Rewrites the creation time (prune tests).
#[cfg(test)]
pub(super) fn set_created(path: &Path, created: u64) {
    let mut meta = read_meta(path).unwrap();
    meta.created = created;
    std::fs::write(path.join("meta.json"), serde_json::to_vec(&meta).unwrap()).unwrap();
}

#[cfg(test)]
mod tests {
    use super::super::tests::{sample, scratch};
    use super::*;

    #[test]
    fn other_versions_are_ignored() {
        let path = scratch("lena-schema").join("01.lena");
        write(&path, &sample("b3:01", "/repo")).unwrap();
        let meta = std::fs::read_to_string(path.join("meta.json")).unwrap();
        let old = meta.replace("\"schema_version\": \"", "\"schema_version\": \"old-");
        assert_ne!(old, meta);
        std::fs::write(path.join("meta.json"), old).unwrap();
        assert_eq!(load(&path).unwrap(), None);
    }

    #[test]
    fn long_lists_span_records() {
        let mut records = Vec::new();
        let many: Vec<u32> = (0..450).collect();
        push_rows(&mut records, "n", &many).unwrap();
        assert_eq!(records.len(), 3);
        assert_eq!(rows::<u32>(&records, "n").unwrap(), many);
        assert!(rows::<u32>(&records, "other").unwrap().is_empty());
    }
}
