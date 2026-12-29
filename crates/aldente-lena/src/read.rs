//! Reading the store `lena index` wrote.

use std::collections::HashMap;
use std::path::Path;

use aldente_graph::Graph;
use aldente_model::{Location, Node, NodeId, RepoPath};
use arrow::record_batch::RecordBatch;
use lena_core::QueryOptions;
use lena_core::arrow_decode::{col_bool, col_i64, col_str, col_u64};
use lena_core::db::LenaDb;

use crate::IndexError;
use crate::names::module_names;

/// Reads the store in `dir`, which [`crate::ensure`] built. Calls to things
/// Leña has no definition for (libraries, built-ins, and names it could not
/// resolve) are left out.
///
/// Example: for poly-mini, `python:py.shop.cart/checkout` calls
/// `python:py.shop.cart/Cart.add`.
pub fn read(dir: &Path) -> Result<Graph, IndexError> {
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
    Ok(graph(store))
}

/// A module, function, class or other definition, as Leña stores it.
#[derive(Debug, Default)]
struct Symbol {
    lang: String,
    /// Leña's `:entity/type` without `:type/`, e.g. `function`.
    kind: String,
    name: String,
    module: String,
    container: Option<String>,
    signature: Option<String>,
    doc: Option<String>,
    file: String,
    line: u32,
    end_line: Option<u32>,
}

/// A store's symbols by entity, and its calls as `(caller, callee)`.
struct Loaded {
    symbols: HashMap<u64, Symbol>,
    calls: Vec<(u64, u64)>,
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
    let end_lines = numbers(&db, ":location/end-line").await?;
    let callers = column(&db, ":call/caller", |b, r| col_u64(b, 1, r)).await?;
    let callees = column(&db, ":call/callee", |b, r| col_u64(b, 1, r)).await?;

    let word = |s: String, prefix: &str| s.trim_start_matches(':').replacen(prefix, "", 1);
    let mut symbols = HashMap::new();
    for (e, lang) in langs {
        if external.get(&e) == Some(&true) {
            continue;
        }
        let line = lines.get(&e).copied().unwrap_or(1).max(1);
        let symbol = Symbol {
            lang: word(lang, "lang/"),
            kind: word(types.remove(&e).unwrap_or_default(), "type/"),
            name: names.remove(&e).unwrap_or_default(),
            module: modules.remove(&e).unwrap_or_default(),
            container: containers.remove(&e),
            signature: signatures.remove(&e),
            doc: docs.remove(&e),
            file: files.remove(&e).unwrap_or_default(),
            line,
            end_line: end_lines.get(&e).map(|&end| end.max(line)),
        };
        symbols.insert(e, symbol);
    }
    let calls = callers
        .into_iter()
        .filter_map(|(e, caller)| Some((caller, *callees.get(&e)?)))
        .collect();
    Ok(Loaded { symbols, calls })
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

/// The graph a store describes. Every symbol's module becomes a node too.
fn graph(store: Loaded) -> Graph {
    let modules = module_names(store.symbols.values().map(|s| s.module.as_str()));
    let mut ids: HashMap<u64, NodeId> = HashMap::new();
    let mut nodes = Vec::new();
    for (entity, s) in &store.symbols {
        // Without a module or a file inside the repository it cannot be shown.
        let Some([module, node]) = nodes_for(s, &modules) else {
            continue;
        };
        ids.insert(*entity, node.id.clone());
        nodes.extend([module, node]);
    }
    let calls = store
        .calls
        .iter()
        .filter_map(|(a, b)| Some((ids.get(a)?.clone(), ids.get(b)?.clone())));
    Graph::new(nodes, calls)
}

/// A symbol's module and the symbol itself (twice the module, for a module).
fn nodes_for(s: &Symbol, modules: &HashMap<&str, String>) -> Option<[Node; 2]> {
    let id = NodeId::module(&s.lang, modules.get(s.module.as_str())?).ok()?;
    let at = |line, end_line| {
        RepoPath::parse(&s.file).ok().map(|file| Location {
            file,
            line,
            end_line,
        })
    };
    let module = Node {
        loc: Some(at(1, None)?),
        ..Node::new(id.clone())
    };
    if s.kind == "module" {
        return Some([module.clone(), module]);
    }
    let definition = Node {
        loc: at(s.line, s.end_line),
        doc: s.doc.clone(),
        signature: s.signature.clone(),
        ..Node::new(id.with_name(&qualified(s)).ok()?)
    };
    Some([module, definition])
}

/// A symbol's name with its class or type in front.
///
/// Example: `total` in container `Shop` is `Shop.total`; the class `Shop`
/// (which Tree-sitter puts in container `Shop`) is `Shop`.
fn qualified(s: &Symbol) -> String {
    match &s.container {
        Some(c) if !(s.kind == "class" && *c == s.name) => format!("{c}.{}", s.name),
        _ => s.name.clone(),
    }
}
