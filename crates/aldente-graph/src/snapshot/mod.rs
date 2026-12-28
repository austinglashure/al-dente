//! Stored analyses (`02-architecture.md`, "Snapshots and the cache").
//!
//! Two formats, told apart by extension: a Leña store in a directory
//! `snapshots/<hex>.lena` ([`lena`], the default since WPL.7) and the older
//! SQLite file `snapshots/<hex>.db` ([`sqlite`]). Both are written beside
//! their final name and renamed into place. A snapshot whose schema version
//! differs from [`SCHEMA_VERSION`], or that cannot be read, counts as absent.

mod lena;
mod sqlite;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use aldente_model::{RepoPath, UnitInfo};
use thiserror::Error;

use crate::build::Graph;

/// Bump when the tables or the meaning of stored data change.
pub const SCHEMA_VERSION: &str = "4";

/// A stored analysis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// `b3:<hex>`.
    pub key: String,
    /// Where it came from: the URL, or the canonical local path.
    pub repo: String,
    /// The commit checked out, when the target is a git repository.
    pub rev: Option<String>,
    /// Whether a `.git` was found.
    pub git: bool,
    /// Al Dente's version.
    pub analyzer: String,
    pub units: Vec<UnitInfo>,
    /// Every analyzed source file with its content hash, sorted. `/source`
    /// serves only these.
    pub files: Vec<(RepoPath, String)>,
    pub graph: Graph,
}

/// Why a snapshot could not be written or read.
#[derive(Debug, Error)]
pub enum StoreError {
    #[error("Leña store: {0}")]
    Lena(#[from] aldente_lena::store::StoreError),
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("bad stored value: {0}")]
    Bad(String),
}

/// How new snapshots are stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    Lena,
    Sqlite,
}

/// Environment variable that selects the snapshot format until WPL.10
/// removes SQLite: `sqlite`, or anything else for Leña.
pub const STORE_ENV: &str = "ALDENTE_STORE";

impl Backend {
    /// The format chosen by `ALDENTE_STORE`.
    ///
    /// Example: with `ALDENTE_STORE=sqlite` gives `Backend::Sqlite`; unset gives `Backend::Lena`.
    pub fn from_env() -> Backend {
        match std::env::var(STORE_ENV) {
            Ok(v) if v == "sqlite" => Backend::Sqlite,
            _ => Backend::Lena,
        }
    }

    /// The file extension of this format.
    fn extension(self) -> &'static str {
        match self {
            Backend::Lena => "lena",
            Backend::Sqlite => "db",
        }
    }

    /// The format of an existing or future snapshot at `path`. Any other
    /// extension is taken for SQLite, which refuses what it cannot read.
    fn of(path: &Path) -> Backend {
        if path.extension().is_some_and(|x| x == "lena") {
            Backend::Lena
        } else {
            Backend::Sqlite
        }
    }
}

/// Where the snapshot for a key lives, in the format `ALDENTE_STORE` selects.
///
/// Example: `path_for(dir, "b3:abcd")` is `dir/abcd.lena`.
pub fn path_for(dir: &Path, key: &str) -> PathBuf {
    path_in(dir, key, Backend::from_env())
}

/// Where the snapshot for a key lives in a given format.
///
/// Example: `path_in(dir, "b3:abcd", Backend::Sqlite)` is `dir/abcd.db`.
pub fn path_in(dir: &Path, key: &str, backend: Backend) -> PathBuf {
    let hex = key.strip_prefix("b3:").unwrap_or(key);
    dir.join(format!("{hex}.{}", backend.extension()))
}

/// Whether `path` is named like a finished snapshot of either format.
///
/// Example: `is_snapshot_name(Path::new("s/ab.lena"))` is true; `s/ab.lena.tmp-7` is not.
pub fn is_snapshot_name(path: &Path) -> bool {
    path.extension().is_some_and(|x| x == "lena" || x == "db")
}

/// Whether a snapshot is there (it may still be unreadable).
///
/// Example: false before [`write`], true after.
pub fn exists(path: &Path) -> bool {
    match Backend::of(path) {
        Backend::Lena => lena::exists(path),
        Backend::Sqlite => path.is_file(),
    }
}

/// Writes `snap` to `path` atomically, in the format its extension names.
///
/// Example: `write(&path_for(dir, &snap.key), &snap)` creates `dir/<hex>.lena`.
pub fn write(path: &Path, snap: &Snapshot) -> Result<(), StoreError> {
    match Backend::of(path) {
        Backend::Lena => lena::write(path, snap),
        Backend::Sqlite => sqlite::write(path, snap),
    }
}

/// Reads a snapshot. `Ok(None)` when it is missing, has another schema
/// version, or is not a snapshot at all.
///
/// Example: `load(&path_for(dir, key))` after [`write`] gives the same snapshot.
pub fn load(path: &Path) -> Result<Option<Snapshot>, StoreError> {
    match Backend::of(path) {
        Backend::Lena => lena::load(path),
        Backend::Sqlite => sqlite::load(path),
    }
}

/// The `repo` and `rev` a snapshot was made from, read without loading
/// the graph. `Ok(None)` for anything [`load`] would also refuse.
///
/// Example: `read_meta(&path)` gives `Some(("/home/u/proj", Some("1d2f…")))`.
pub fn read_meta(path: &Path) -> Result<Option<(String, Option<String>)>, StoreError> {
    match Backend::of(path) {
        Backend::Lena => Ok(lena::read_meta(path).map(|m| (m.repo, m.rev))),
        Backend::Sqlite => sqlite::read_meta(path),
    }
}

/// A stored analysis result, or `None` when the snapshot or the result is
/// missing.
///
/// Example: after `write_result(&path, "measures", "{…}", "[1]")`,
/// `read_result(&path, "measures", "{…}")` is `Ok(Some("[1]"))`.
pub fn read_result(path: &Path, name: &str, params: &str) -> Result<Option<String>, StoreError> {
    match Backend::of(path) {
        Backend::Lena => lena::read_result(path, name, params),
        Backend::Sqlite => sqlite::read_result(path, name, params),
    }
}

/// Stores (or replaces) an analysis result in an existing snapshot.
///
/// Example: see [`read_result`].
pub fn write_result(path: &Path, name: &str, params: &str, json: &str) -> Result<(), StoreError> {
    if !exists(path) {
        return Err(StoreError::Bad(format!(
            "no snapshot at {}",
            path.display()
        )));
    }
    match Backend::of(path) {
        Backend::Lena => lena::write_result(path, name, params, json),
        Backend::Sqlite => sqlite::write_result(path, name, params, json),
    }
}

/// Deletes all but the newest `keep` snapshots per repository in `dir`,
/// counting both formats together. Unreadable snapshots and leftover
/// temporary ones are removed too. Returns the removed names (as
/// `snapshots/<file>`, sorted) and their total size.
///
/// Example: six snapshots of one repository and `keep = 5` removes the oldest.
pub fn prune(dir: &Path, keep: usize) -> Result<(Vec<String>, u64), StoreError> {
    let mut by_repo: BTreeMap<String, Vec<(u64, PathBuf)>> = BTreeMap::new();
    let mut doomed: Vec<PathBuf> = Vec::new();
    for entry in std::fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.contains(".db.tmp-") || name.contains(".lena.tmp-") {
            doomed.push(path);
            continue;
        }
        if !is_snapshot_name(&path) {
            continue;
        }
        let info = match Backend::of(&path) {
            Backend::Lena => lena::read_meta(&path).map(|m| (m.repo, m.created)),
            Backend::Sqlite => sqlite::created(&path),
        };
        match info {
            Some((repo, created)) => by_repo.entry(repo).or_default().push((created, path)),
            None => doomed.push(path),
        }
    }
    for mut snaps in by_repo.into_values() {
        snaps.sort_by(|a, b| b.cmp(a));
        doomed.extend(snaps.into_iter().skip(keep).map(|(_, p)| p));
    }
    let mut removed = Vec::new();
    let mut bytes = 0;
    for path in doomed {
        bytes += size(&path);
        remove(&path)?;
        removed.push(format!(
            "snapshots/{}",
            path.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        ));
    }
    removed.sort();
    Ok((removed, bytes))
}

/// Total size of the files at or under `path`, not following symlinks.
fn size(path: &Path) -> u64 {
    match path.symlink_metadata() {
        Ok(m) if m.is_dir() => std::fs::read_dir(path)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| size(&e.path()))
            .sum(),
        Ok(m) => m.len(),
        Err(_) => 0,
    }
}

/// Removes a file or a directory; a missing one is fine.
fn remove(path: &Path) -> std::io::Result<()> {
    let result = match path.symlink_metadata() {
        Ok(m) if m.is_dir() => std::fs::remove_dir_all(path),
        _ => std::fs::remove_file(path),
    };
    match result {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// Seconds since 1970, for the `created` field pruning sorts by.
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// The static literal kind for a stored string.
///
/// Example: `literal_kind("keyword")` is `Ok("keyword")`.
fn literal_kind(s: &str) -> Result<&'static str, StoreError> {
    ["string", "keyword", "number", "regex"]
        .into_iter()
        .find(|k| *k == s)
        .ok_or_else(|| StoreError::Bad(format!("literal kind {s:?}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use aldente_adapter::LiteralFact;
    use aldente_model::{Certainty, Edge, EdgeKind, Node, NodeId, Reason, Site};
    use std::collections::BTreeSet;
    use std::str::FromStr;

    const BOTH: [Backend; 2] = [Backend::Lena, Backend::Sqlite];

    pub(super) fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("aldente-snap-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    pub(super) fn sample(key: &str, repo: &str) -> Snapshot {
        let mut graph = Graph::default();
        for id in ["clj:.//a/f", "ext:clj//clojure.core/map"] {
            let id = NodeId::from_str(id).unwrap();
            graph.nodes.insert(
                id.clone(),
                Node {
                    id: id.clone(),
                    kind: id.kind(),
                    subkind: None,
                    name: "x".into(),
                    namespace: None,
                    unit: None,
                    langs: BTreeSet::new(),
                    flags: BTreeSet::new(),
                    loc: None,
                    doc: Some("doc with 'quotes' and \u{1b}".into()),
                    signature: None,
                    members: None,
                    symbols: None,
                },
            );
        }
        graph.edges.push(Edge {
            from: NodeId::from_str("clj:.//a/f").unwrap(),
            to: NodeId::from_str("ext:clj//clojure.core/map").unwrap(),
            kind: EdgeKind::Calls,
            certainty: Some(Certainty::Certain),
            reason: Some(Reason::Direct),
            lang: None,
            sites: vec![
                Site {
                    file: RepoPath::parse("a.clj").unwrap(),
                    line: 2,
                    col: 3,
                },
                Site {
                    file: RepoPath::parse("a.clj").unwrap(),
                    line: 9,
                    col: 1,
                },
            ],
            count: None,
            by_certainty: None,
        });
        graph.literals.push(LiteralFact {
            file: RepoPath::parse("a.clj").unwrap(),
            line: 1,
            col: 1,
            kind: "keyword",
            text: ":k".into(),
        });
        Snapshot {
            key: key.into(),
            repo: repo.into(),
            rev: Some("abc".into()),
            git: true,
            analyzer: "0.1.0".into(),
            units: Vec::new(),
            files: vec![(RepoPath::parse("a.clj").unwrap(), "00".into())],
            graph,
        }
    }

    #[test]
    fn write_then_load_round_trips() {
        for (backend, name) in [(Backend::Lena, "00ff.lena"), (Backend::Sqlite, "00ff.db")] {
            let dir = scratch(&format!("roundtrip-{backend:?}"));
            let snap = sample("b3:00ff", "/repo");
            let path = path_in(&dir, &snap.key, backend);
            assert!(!exists(&path));
            write(&path, &snap).unwrap();
            assert!(exists(&path));
            assert_eq!(path.file_name().unwrap(), name);
            assert_eq!(load(&path).unwrap(), Some(snap.clone()));
            assert_eq!(
                read_meta(&path).unwrap(),
                Some(("/repo".to_owned(), Some("abc".to_owned())))
            );
            write(&path, &snap).unwrap();
            assert_eq!(load(&path).unwrap(), Some(snap), "rewriting replaces");
            let missing = path_in(&dir, "b3:99", backend);
            assert_eq!(read_meta(&missing).unwrap(), None);
            assert_eq!(load(&missing).unwrap(), None);
            let entries = std::fs::read_dir(&dir).unwrap().count();
            assert_eq!(entries, 1, "nothing temporary left");
        }
    }

    #[test]
    fn analysis_results_are_stored_and_replaced() {
        for backend in BOTH {
            let dir = scratch(&format!("results-{backend:?}"));
            let path = path_in(&dir, "b3:02", backend);
            assert_eq!(read_result(&path, "m", "p").unwrap(), None);
            assert!(
                write_result(&path, "m", "p", "1").is_err(),
                "no snapshot yet"
            );
            write(&path, &sample("b3:02", "/repo")).unwrap();
            assert_eq!(read_result(&path, "m", "p").unwrap(), None);
            write_result(&path, "m", "p", "1").unwrap();
            write_result(&path, "m", "p", "2").unwrap();
            write_result(&path, "m", "q", "3").unwrap();
            assert_eq!(read_result(&path, "m", "p").unwrap().as_deref(), Some("2"));
            assert_eq!(read_result(&path, "m", "q").unwrap().as_deref(), Some("3"));
            assert!(load(&path).unwrap().is_some(), "still a snapshot");
        }
    }

    #[test]
    fn garbage_is_ignored() {
        let dir = scratch("garbage");
        std::fs::write(dir.join("01.db"), "not sqlite").unwrap();
        std::fs::create_dir(dir.join("02.lena")).unwrap();
        std::fs::write(dir.join("02.lena/meta.json"), "not json").unwrap();
        std::fs::write(dir.join("03.lena"), "a file").unwrap();
        for name in ["01.db", "02.lena", "03.lena"] {
            assert_eq!(load(&dir.join(name)).unwrap(), None, "{name}");
        }
    }

    #[test]
    fn prune_keeps_the_newest_per_repository_across_formats() {
        let dir = scratch("prune");
        let snaps = [
            ("/a", Backend::Sqlite),
            ("/a", Backend::Lena),
            ("/a", Backend::Lena),
            ("/b", Backend::Lena),
        ];
        for (i, (repo, backend)) in snaps.into_iter().enumerate() {
            let key = format!("b3:0{i}");
            let path = path_in(&dir, &key, backend);
            write(&path, &sample(&key, repo)).unwrap();
            if backend == Backend::Lena {
                lena::set_created(&path, u64::MAX - 10 + i as u64);
            }
        }
        std::fs::write(dir.join("junk.db"), "x").unwrap();
        std::fs::create_dir(dir.join("05.lena.tmp-1")).unwrap();
        let (removed, bytes) = prune(&dir, 1).unwrap();
        assert!(bytes > 0);
        assert_eq!(
            removed,
            [
                "snapshots/00.db",
                "snapshots/01.lena",
                "snapshots/05.lena.tmp-1",
                "snapshots/junk.db"
            ]
        );
        assert!(exists(&path_in(&dir, "b3:02", Backend::Lena)));
        assert!(exists(&path_in(&dir, "b3:03", Backend::Lena)));
    }
}
