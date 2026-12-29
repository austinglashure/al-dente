//! Leña as the analyzer (D17): run `lena index`, then read its store.
//!
//! Each repository has one directory in Al Dente's cache, holding the store
//! and the key it was built for. It has to be a directory of its own: MesoDB
//! writes index files next to the store, so two stores side by side mix.
//!
//! A changed repository is indexed from scratch into a new directory. Leña
//! can update a store in place, but at 0.3.0 that loses the calls into every
//! file it re-reads (upstream item U5).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use aldente_adapter::{FactBatch, RepoFile};
use aldente_model::{Lang, RepoPath};
use arrow::record_batch::RecordBatch;
use lena_core::QueryOptions;
use lena_core::arrow_decode::{col_bool, col_i64, col_str, col_u64};
use lena_core::db::LenaDb;
use thiserror::Error;

use crate::adapter::lena_name;
use crate::facts::{Call, Facts, Symbol};
use crate::map;

/// Why a repository could not be indexed or its store not be read.
#[derive(Debug, Error)]
pub enum IndexError {
    #[error("cannot run lena: {0}")]
    Run(std::io::Error),
    #[error("lena index failed ({0}); its messages are above")]
    Failed(std::process::ExitStatus),
    #[error("Leña's store: {0}")]
    Store(String),
    #[error("{0}: {1}")]
    Io(PathBuf, std::io::Error),
}

/// Holds the key a store was built for; written last, so a store without it
/// is unfinished.
const KEY_FILE: &str = "aldente-key";

/// Makes sure `dir` holds a store for `key`, running `lena index` on `root`
/// if it does not. Returns whether an existing store was reused.
///
/// Example: the first `ensure(lena, root, dir, "b3:1")` indexes and gives
/// `false`; the second gives `true` without running anything.
pub fn ensure(lena: &Path, root: &Path, dir: &Path, key: &str) -> Result<bool, IndexError> {
    if std::fs::read_to_string(dir.join(KEY_FILE)).is_ok_and(|k| k == key) {
        return Ok(true);
    }
    let mut name = dir.file_name().unwrap_or_default().to_owned();
    name.push(format!(".new-{}", std::process::id()));
    let fresh = dir.with_file_name(name);
    let io = |p: &Path| {
        let p = p.to_owned();
        move |e| IndexError::Io(p, e)
    };
    remove(&fresh)?;
    std::fs::create_dir_all(&fresh).map_err(io(&fresh))?;
    let built = run(lena, root, &fresh)
        .and_then(|()| std::fs::write(fresh.join(KEY_FILE), key).map_err(io(&fresh)));
    if let Err(e) = built {
        // Best effort: the error that matters is the first one.
        let _ = std::fs::remove_dir_all(&fresh);
        return Err(e);
    }
    remove(dir)?;
    std::fs::rename(&fresh, dir).map_err(io(dir))?;
    Ok(false)
}

fn remove(dir: &Path) -> Result<(), IndexError> {
    match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(IndexError::Io(dir.into(), e)),
        _ => Ok(()),
    }
}

/// Runs `lena index` from inside `dir`, everything it prints going to our
/// stderr: stdout is for the envelope.
///
/// Leña reads `.lena/lena.toml` from its working directory and its home, and
/// that file can name programs to run and a remote database (U9). Both are
/// `dir` here, so neither the repository nor anything else configures it.
/// Leña then finds its adapters on `PATH`, where `~/.lena/bin` goes first.
fn run(lena: &Path, root: &Path, dir: &Path) -> Result<(), IndexError> {
    let mut cmd = Command::new(lena);
    cmd.env_clear().current_dir(dir).env("HOME", dir);
    let installed = std::env::home_dir().map(|h| h.join(".lena").join("bin"));
    let path = std::env::var_os("PATH").unwrap_or_default();
    let dirs = installed.into_iter().chain(std::env::split_paths(&path));
    if let Ok(path) = std::env::join_paths(dirs) {
        cmd.env("PATH", path);
    }
    // Windows programs cannot start without it.
    if let Some(v) = std::env::var_os("SystemRoot") {
        cmd.env("SystemRoot", v);
    }
    let status = cmd
        .arg("index")
        .arg(root)
        .args(["--all", "--db-path"])
        .arg(dir.join("db"))
        .stdin(Stdio::null())
        .stdout(std::io::stderr())
        .status()
        .map_err(IndexError::Run)?;
    if status.success() {
        Ok(())
    } else {
        Err(IndexError::Failed(status))
    }
}

/// What a store says about a repository.
#[derive(Debug, Default)]
pub struct Indexed {
    /// Every file a definition is in, sorted.
    pub files: Vec<RepoPath>,
    /// Definitions and the calls between them, one batch per language.
    pub batches: Vec<FactBatch>,
    /// Calls to something Leña has no definition for: libraries, built-ins,
    /// and names it could not resolve. They are not in `batches`.
    pub calls_out: usize,
}

/// Reads the store in `dir`, which [`ensure`] built from `root`.
///
/// Example: for poly-mini, 10 batches, with
/// `python:.//py.shop.cart/checkout -calls-> python:.//py.shop.cart/Cart.add`.
pub fn read(dir: &Path, root: &Path) -> Result<Indexed, IndexError> {
    // On a thread of its own, so callers may be inside another runtime.
    let store = std::thread::scope(|s| {
        s.spawn(|| {
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .map_err(|e| IndexError::Store(e.to_string()))?
                .block_on(load(&dir.join("db")))
        })
        .join()
        .unwrap_or_else(|_| Err(IndexError::Store("the reader panicked".into())))
    })?;
    Ok(graph(store, root))
}

/// A store's symbols with their languages, and its calls.
struct Loaded {
    symbols: HashMap<u64, (Lang, Symbol)>,
    calls: Vec<Call>,
}

/// Every language Al Dente and Leña both know.
fn lang(name: &str) -> Option<Lang> {
    if name == "clojure" {
        // Leña's one language for Clojure, ClojureScript and .cljc files.
        return Some(Lang::Clj);
    }
    crate::adapter::PROGRAMS
        .iter()
        .map(|(lang, _)| *lang)
        .find(|l| lena_name(*l) == name)
}

async fn load(path: &Path) -> Result<Loaded, IndexError> {
    let db = LenaDb::open(path).map_err(|e| IndexError::Store(e.to_string()))?;
    let langs = texts(&db, ":entity/language").await?;
    let mut types = texts(&db, ":entity/type").await?;
    let mut names = texts(&db, ":symbol/name").await?;
    let mut modules = texts(&db, ":symbol/module").await?;
    let mut containers = texts(&db, ":symbol/container").await?;
    let mut signatures = texts(&db, ":code/signature").await?;
    let mut docs = texts(&db, ":doc/text").await?;
    let external = column(&db, ":symbol/external", |b, r| col_bool(b, 1, r)).await?;
    let mut files = texts(&db, ":location/file").await?;
    let lines = numbers(&db, ":location/start-line").await?;
    let cols = numbers(&db, ":location/start-col").await?;
    let end_lines = numbers(&db, ":location/end-line").await?;
    let end_cols = numbers(&db, ":location/end-col").await?;
    let callers = column(&db, ":call/caller", |b, r| col_u64(b, 1, r)).await?;
    let callees = column(&db, ":call/callee", |b, r| col_u64(b, 1, r)).await?;

    let place = |e: &u64| {
        (
            lines.get(e).copied().unwrap_or(1),
            cols.get(e).copied().unwrap_or(1),
        )
    };
    let mut symbols = HashMap::new();
    for (e, l) in langs {
        if external.get(&e) == Some(&true) {
            continue;
        }
        let Some(lang) = lang(l.trim_start_matches(':').trim_start_matches("lang/")) else {
            continue;
        };
        let (line, col) = place(&e);
        let word = types.remove(&e).unwrap_or_default();
        let symbol = Symbol {
            entity_type: word
                .trim_start_matches(':')
                .trim_start_matches("type/")
                .to_owned(),
            name: names.remove(&e).unwrap_or_default(),
            module: modules.remove(&e).unwrap_or_default(),
            container: containers.remove(&e),
            signature: signatures.remove(&e),
            doc: docs.remove(&e),
            file: files.remove(&e).unwrap_or_default(),
            line,
            col,
            end: end_lines
                .get(&e)
                .map(|l| (*l, end_cols.get(&e).copied().unwrap_or(1))),
            ..Symbol::default()
        };
        symbols.insert(e, (lang, symbol));
    }
    let mut calls: Vec<(u64, Call)> = callers
        .into_iter()
        .map(|(e, caller)| {
            let (line, col) = place(&e);
            let call = Call {
                caller,
                callee: callees.get(&e).copied().unwrap_or_default(),
                file: files.remove(&e).unwrap_or_default(),
                line,
                col,
            };
            (e, call)
        })
        .collect();
    calls.sort_unstable_by_key(|(e, _)| *e);
    Ok(Loaded {
        symbols,
        calls: calls.into_iter().map(|(_, c)| c).collect(),
    })
}

/// Every entity's value of one attribute. The attribute is one of this
/// module's constants, so nothing from a repository reaches the query text.
async fn column<T>(
    db: &LenaDb,
    attr: &'static str,
    get: impl Fn(&RecordBatch, usize) -> Option<T>,
) -> Result<HashMap<u64, T>, IndexError> {
    let query = format!("[:find ?e ?v :where [?e {attr} ?v]]");
    let batches = db
        .query_batches(&query, QueryOptions::default())
        .await
        .map_err(|e| IndexError::Store(format!("{attr}: {e}")))?;
    let mut out = HashMap::new();
    for batch in &batches {
        for row in 0..batch.num_rows() {
            let (Some(e), Some(v)) = (col_u64(batch, 0, row), get(batch, row)) else {
                return Err(IndexError::Store(format!("{attr}: unexpected value type")));
            };
            out.insert(e, v);
        }
    }
    Ok(out)
}

async fn texts(db: &LenaDb, attr: &'static str) -> Result<HashMap<u64, String>, IndexError> {
    column(db, attr, |b, r| col_str(b, 1, r).map(str::to_owned)).await
}

async fn numbers(db: &LenaDb, attr: &'static str) -> Result<HashMap<u64, u32>, IndexError> {
    column(db, attr, |b, r| u32::try_from(col_i64(b, 1, r)?).ok()).await
}

/// Splits a store by language and maps each part.
fn graph(store: Loaded, root: &Path) -> Indexed {
    let mut out = Indexed::default();
    let mut paths: BTreeSet<RepoPath> = BTreeSet::new();
    let mut parts: BTreeMap<Lang, Facts> = BTreeMap::new();
    for call in store.calls {
        match store.symbols.get(&call.callee) {
            Some((lang, _)) => parts.entry(*lang).or_default().calls.push(call),
            None => out.calls_out += 1,
        }
    }
    for (id, (lang, symbol)) in store.symbols {
        paths.extend(RepoPath::parse(&symbol.file).ok());
        parts.entry(lang).or_default().symbols.insert(id, symbol);
    }
    let files: Vec<RepoFile> = paths
        .iter()
        .map(|path| RepoFile {
            path: path.clone(),
            unit: RepoPath::root(),
            hash: String::new(),
        })
        .collect();
    for (lang, facts) in parts {
        let mut batch = map::map(lang, root, &files, &facts);
        // Al Dente does not report on Leña's coverage for now (D17).
        batch.blindspots.clear();
        out.batches.push(batch);
    }
    out.files = paths.into_iter().collect();
    out
}
