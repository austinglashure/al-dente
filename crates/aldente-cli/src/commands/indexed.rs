//! Leña's graph of a target, for the GUI (D17): `lena index` when the files
//! changed, then its store in memory.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use aldente_acquire::cache::{Layout, default_dir};
use aldente_acquire::key::index_key;
use aldente_acquire::local_git::head_rev;
use aldente_acquire::remote::{EmptyDirs, Git};
use aldente_acquire::tools::{self, installed};
use aldente_acquire::walk::{Limits, WalkedFile, language, walk};
use aldente_lena::{IndexError, ensure, read};
use aldente_model::doctor::ToolStatus;
use aldente_model::{ErrorCode, SnapshotInfo};
use aldente_server::Repository;

use crate::commands::target::{Failure, Opened};

/// Indexes the target with Leña unless its index is current, and reads it.
/// Leña missing or too old is exit 5 with the `doctor` hint.
///
/// Example: `load(opened)` on poly-mini runs `lena index` the first time
/// only, and gives definitions in ten languages.
pub fn load(target: Opened) -> Result<Repository, Failure> {
    let internal = |m: String| Failure::new(ErrorCode::Internal, m);
    let lena = tools::check(&tools::LENA, installed("lena"), std::env::consts::OS);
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
    let program = Path::new(program);
    let cache = default_dir()
        .ok_or_else(|| internal("no user cache directory; set ALDENTE_CACHE_DIR".into()))?;
    let layout =
        Layout::open(&cache).map_err(|e| internal(format!("cannot create the cache: {e}")))?;

    let files = walk(&target.root, &Limits::default()).files;
    warn_missing(&files);
    let files: Vec<_> = files.into_iter().map(|f| (f.path, f.hash)).collect();
    let key = index_key(&programs(program), &files);
    let name = blake3::hash(target.root.as_os_str().as_encoded_bytes()).to_hex();
    let dir = layout.indexes.join(name.as_str());

    let failed = |e: IndexError| internal(e.to_string());
    if ensure(program, &target.root, &dir, &key).map_err(failed)? {
        eprintln!("aldente: nothing changed; using Leña's last index");
    }
    Ok(Repository {
        graph: read(&dir).map_err(failed)?,
        info: SnapshotInfo {
            key,
            rev: rev(&target, &layout),
            repo: target.origin,
            analyzer: format!("lena {}", lena.version.unwrap_or_default()),
        },
        root: target.root,
        files: files.into_iter().collect(),
    })
}

/// Leña skips a language silently when its adapter is not installed.
fn warn_missing(files: &[WalkedFile]) {
    let needed: BTreeSet<&str> = files
        .iter()
        .filter_map(|f| language(f.path.as_str()))
        .map(|l| tools::adapter_for(l).name)
        .collect();
    for tool in tools::ADAPTERS {
        if needed.contains(tool.name) && installed(tool.name).is_none() {
            let hint = tools::install_hint(tool, std::env::consts::OS);
            eprintln!("aldente: some files will be missing: {hint}");
        }
    }
}

/// Leña and its adapters with their content hashes: another build of one may
/// find something else.
fn programs(lena: &Path) -> Vec<(&'static str, String)> {
    let hash = |path: Option<PathBuf>| {
        let bytes = path.and_then(|p| std::fs::read(p).ok());
        bytes.map_or_else(String::new, |b| blake3::hash(&b).to_hex().to_string())
    };
    let adapters = tools::ADAPTERS.map(|t| (t.name, hash(installed(t.name))));
    std::iter::once(("lena", hash(Some(lena.into()))))
        .chain(adapters)
        .collect()
}

fn rev(target: &Opened, layout: &Layout) -> Option<String> {
    if !target.git {
        return None;
    }
    let git = tools::locate("git", std::env::var_os("PATH").as_deref())?;
    let empty = EmptyDirs::prepare(&layout.tmp).ok()?;
    head_rev(&Git::new(git, empty), &target.root)
}
