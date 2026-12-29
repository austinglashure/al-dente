//! Leña's graph of a target, for the GUI (D17): `lena index` when the files
//! changed, then its store as a snapshot the server can show.

use std::collections::BTreeSet;
use std::path::PathBuf;

use aldente_acquire::cache::{Layout, default_dir};
use aldente_acquire::key::{KeyInputs, snapshot_key};
use aldente_acquire::local_git::head_rev;
use aldente_acquire::remote::{EmptyDirs, Git};
use aldente_acquire::tools;
use aldente_acquire::units::{Discovery, discover};
use aldente_acquire::walk::{Limits, walk};
use aldente_graph::build::build;
use aldente_graph::snapshot::Snapshot;
use aldente_lena::adapter::{PROGRAMS, installed};
use aldente_lena::index::{IndexError, ensure, read};
use aldente_model::doctor::ToolStatus;
use aldente_model::{ErrorCode, Lang, NodeId, RepoPath, UnitInfo};

use crate::commands::target::{Failure, Opened};

/// Part of the key. Bump it when a store must be built again.
const VERSION: &str = "lena-index 1";

/// Indexes the target with Leña unless its store is current, and reads it.
/// Leña missing or too old is exit 5 with the `doctor` hint.
///
/// Example: `load(&opened)` on poly-mini runs `lena index` the first time
/// only, and gives definitions in ten languages under one unit, `.`.
pub fn load(target: &Opened) -> Result<Snapshot, Failure> {
    let internal = |m: String| Failure::new(ErrorCode::Internal, m);
    let lena = tools::check_at(&tools::LENA, installed("lena"), std::env::consts::OS);
    let (Some(program), ToolStatus::Ok) = (&lena.path, lena.status) else {
        return Err(Failure::new(
            ErrorCode::ToolMissing,
            format!(
                "lena is not usable ({:?}); {}",
                lena.status,
                lena.hint.unwrap_or_default()
            ),
        ));
    };
    let program = PathBuf::from(program);
    let cache = default_dir()
        .ok_or_else(|| internal("no user cache directory; set ALDENTE_CACHE_DIR".into()))?;
    let layout =
        Layout::open(&cache).map_err(|e| internal(format!("cannot create the cache: {e}")))?;

    let discovery = discover(
        &target.root,
        target.git,
        walk(&target.root, &Limits::default()),
    );
    warn_missing(&discovery);
    let key = key(&program, &discovery);
    let name = blake3::hash(target.root.as_os_str().as_encoded_bytes()).to_hex();
    let stores = layout.root.join("lena");
    let dir = stores.join(name.as_str());
    std::fs::create_dir_all(&stores).map_err(|e| internal(format!("{}: {e}", stores.display())))?;

    let failed = |e: IndexError| internal(e.to_string());
    if ensure(&program, &target.root, &dir, &key).map_err(failed)? {
        eprintln!("aldente: nothing changed; using Leña's last index");
    }
    let indexed = read(&dir, &target.root).map_err(failed)?;
    let unit = whole_repository(indexed.files.len());
    Ok(Snapshot {
        key,
        repo: target.origin.clone(),
        rev: rev(target, &layout),
        git: target.git,
        analyzer: format!("lena {}", lena.version.unwrap_or_default()),
        graph: build(std::slice::from_ref(&unit), indexed.batches),
        units: vec![unit],
        // The server shows a file only while its content has this hash.
        files: discovery
            .key_files()
            .into_iter()
            .filter(|(path, _)| indexed.files.binary_search(path).is_ok())
            .collect(),
    })
}

/// The program that reads a language.
fn program_for(lang: Lang) -> &'static str {
    PROGRAMS
        .iter()
        .find(|(l, _)| *l == lang)
        .map_or("lena-adapter-clojure", |(_, p)| p)
}

/// Leña skips a language silently when its adapter is not installed.
fn warn_missing(discovery: &Discovery) {
    let needed: BTreeSet<&str> = discovery
        .analyzed
        .iter()
        .flat_map(|f| f.ext.langs())
        .map(|l| program_for(*l))
        .collect();
    for tool in tools::LENA_ADAPTERS {
        if needed.contains(tool.name) && installed(tool.name).is_none() {
            let hint = tools::install_hint(tool, std::env::consts::OS);
            eprintln!("aldente: some files will be missing: {hint}");
        }
    }
}

/// Changes when a source file, Leña or one of its adapters does.
fn key(lena: &std::path::Path, discovery: &Discovery) -> String {
    let hash = |p: PathBuf| std::fs::read(p).map(|b| blake3::hash(&b).to_hex().to_string());
    let mut adapters = vec![("lena".to_owned(), hash(lena.into()).unwrap_or_default())];
    for tool in tools::LENA_ADAPTERS {
        let found = installed(tool.name).and_then(|p| hash(p).ok());
        adapters.push((tool.name.to_owned(), found.unwrap_or_default()));
    }
    let inputs = KeyInputs {
        analyzer: VERSION.to_owned(),
        schema: String::new(),
        adapters,
        clj_kondo: None,
        config: String::new(),
    };
    snapshot_key(&inputs, &discovery.key_files())
}

/// Leña has no build units, so everything is in one.
fn whole_repository(files: usize) -> UnitInfo {
    let dir = RepoPath::root();
    UnitInfo {
        id: NodeId::Unit(dir.clone()),
        dir,
        manifests: Vec::new(),
        langs: BTreeSet::new(),
        roots: Vec::new(),
        service: false,
        entry_points: Vec::new(),
        deps: Vec::new(),
        files,
    }
}

fn rev(target: &Opened, layout: &Layout) -> Option<String> {
    if !target.git {
        return None;
    }
    let git = tools::locate("git", std::env::var_os("PATH").as_deref())?;
    let empty = EmptyDirs::prepare(&layout.tmp).ok()?;
    head_rev(&Git::new(git, empty), &target.root)
}
