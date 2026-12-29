//! Running Leña's language adapters as separate processes
//! (`13-lena-integration.md`, "How Al Dente uses Leña").
//!
//! An adapter gets exactly the files the walker kept, through a manifest, so
//! it never walks the repository itself (upstream item U12). It runs from an
//! empty directory with an empty environment, a time limit and an output
//! limit. Leña's own command line is never run and `.lena/` never read (U9).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use aldente_acquire::process::run_command_limited;
use aldente_acquire::tools::{LENA_ADAPTERS, install_hint, locate};
use aldente_acquire::walk::native_path;
use aldente_adapter::{AdapterError, FactBatch, RepoAdapter, RepoCtx, RepoFile};
use aldente_model::Lang;
use aldente_model::timing::Timings;
use lena_protocol::manifest::{AdapterManifest, MANIFEST_VERSION, ManifestFile};

use crate::{facts, map};

/// Part of the snapshot key. Bump it when the mapping's output changes.
pub const VERSION: &str = "1";

/// How long one language may take.
const TIMEOUT: Duration = Duration::from_secs(600);

/// The most one adapter may print. Python's standard library (1,852 files,
/// 378,000 calls) prints 195 MB.
const MAX_OUTPUT: u64 = 2 * 1024 * 1024 * 1024;

/// The languages read through Leña and the program that reads each.
pub const PROGRAMS: &[(Lang, &str)] = &[
    (Lang::Bash, TREESITTER),
    (Lang::Go, "lena-adapter-go"),
    (Lang::Java, TREESITTER),
    (Lang::Javascript, TREESITTER),
    (Lang::Php, TREESITTER),
    (Lang::Python, TREESITTER),
    (Lang::Ruby, TREESITTER),
    (Lang::Rust, "lena-adapter-rust"),
    (Lang::Typescript, TREESITTER),
];
const TREESITTER: &str = "lena-adapter-treesitter";

/// What Leña calls a language.
///
/// Example: `lena_name(Lang::Java)` is `"java"`, where Al Dente says `javasrc`.
pub fn lena_name(lang: Lang) -> &'static str {
    match lang {
        Lang::Java => "java",
        other => other.as_str(),
    }
}

/// Finds an adapter on `PATH`, then in `~/.lena/bin`, where Leña installs them.
///
/// Example: `find("lena-adapter-go", Some("/usr/bin".as_ref()), None)` is
/// `None` when it is not installed.
pub fn find(program: &str, path_var: Option<&OsStr>, home: Option<&Path>) -> Option<PathBuf> {
    let installed = home.map(|h| h.join(".lena").join("bin"));
    locate(program, path_var).or_else(|| locate(program, installed.as_ref().map(|d| d.as_os_str())))
}

/// [`find`] with this process's `PATH` and home directory.
///
/// Example: `installed("lena-adapter-go")`.
pub fn installed(program: &str) -> Option<PathBuf> {
    find(
        program,
        std::env::var_os("PATH").as_deref(),
        std::env::home_dir().as_deref(),
    )
}

/// One language, read by one of Leña's adapters.
#[derive(Debug, Clone)]
pub struct LenaAdapter {
    id: String,
    lang: Lang,
    program: &'static str,
    path: Option<PathBuf>,
    /// Al Dente's scratch directory, outside any repository.
    tmp: PathBuf,
}

impl LenaAdapter {
    /// One adapter per language in [`PROGRAMS`], present or not: a missing
    /// one reports itself when the repository has files for it.
    ///
    /// Example: `LenaAdapter::all(|p| find(p, path, home), &layout.tmp).len()` is 9.
    pub fn all(find: impl Fn(&str) -> Option<PathBuf>, tmp: &Path) -> Vec<LenaAdapter> {
        PROGRAMS
            .iter()
            .map(|(lang, program)| LenaAdapter {
                id: format!("lena-{}", lang.as_str()),
                lang: *lang,
                program,
                path: find(program),
                tmp: tmp.to_owned(),
            })
            .collect()
    }

    /// Name and version for the snapshot key. The version is a hash of the
    /// program itself, so a rebuilt adapter is never served a stale snapshot.
    ///
    /// Example: `("lena-go", "1:missing")`, or `("lena-go", "1:9f86d0…")`.
    pub fn key(&self) -> (String, String) {
        let hash = self
            .path
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .map_or_else(
                || "missing".to_owned(),
                |b| blake3::hash(&b).to_hex().to_string(),
            );
        (self.id.clone(), format!("{VERSION}:{hash}"))
    }

    /// Writes the manifest, runs the program and returns its two outputs.
    fn run(&self, program: &Path, ctx: RepoCtx<'_>) -> Result<(String, String), String> {
        // A directory of its own: several analyses may run at once.
        let dir = self.tmp.join(format!("{}-{}", self.id, std::process::id()));
        let cwd = dir.join("empty");
        std::fs::create_dir_all(&cwd).map_err(|e| format!("scratch directory: {e}"))?;
        let manifest = dir.join("manifest.json");
        let result = manifest_for(self.program, ctx)
            .write_atomic(&manifest)
            .map_err(|e| format!("manifest: {e}"))
            .and_then(|()| {
                let mut cmd = Command::new(program);
                cmd.env_clear().current_dir(&cwd);
                // Windows programs cannot start without it.
                if let Some(v) = std::env::var_os("SystemRoot") {
                    cmd.env("SystemRoot", v);
                }
                cmd.arg("--manifest").arg(&manifest);
                if self.program == TREESITTER {
                    cmd.arg("--lang").arg(lena_name(self.lang));
                }
                cmd.arg(ctx.root);
                run_command_limited(cmd, TIMEOUT, MAX_OUTPUT).map_err(|e| e.to_string())
            });
        // Best effort: scratch files are harmless.
        let _ = std::fs::remove_dir_all(&dir);
        let out = result?;
        if !out.status.success() {
            let last = out.stderr.lines().rfind(|l| !l.starts_with("@PROG:"));
            return Err(format!("{}: {}", out.status, last.unwrap_or("no message")));
        }
        Ok((out.stdout, out.stderr))
    }
}

/// The files an adapter is to read.
fn manifest_for(program: &str, ctx: RepoCtx<'_>) -> AdapterManifest {
    let file = |f: &RepoFile| {
        let path = native_path(ctx.root, &f.path);
        ManifestFile {
            bytes: path.metadata().map(|m| m.len()).unwrap_or(0),
            path: path.to_string_lossy().into_owned(),
            rel_path: f.path.as_str().to_owned(),
            // Leña only compares these between runs; Al Dente never resumes one.
            content_hash: f.hash.chars().take(32).collect(),
        }
    };
    let files: Vec<ManifestFile> = ctx.files.iter().map(file).collect();
    AdapterManifest {
        version: MANIFEST_VERSION,
        adapter: program.to_owned(),
        target_dir: ctx.root.to_string_lossy().into_owned(),
        total_bytes: files.iter().map(|f| f.bytes).sum(),
        total_discovered_files: files.len(),
        files,
        skipped_unchanged_files: 0,
        seeded_symbols: Vec::new(),
    }
}

impl RepoAdapter for LenaAdapter {
    fn id(&self) -> &str {
        &self.id
    }

    fn lang(&self) -> Lang {
        self.lang
    }

    fn analyze(&self, ctx: RepoCtx<'_>) -> Result<FactBatch, AdapterError> {
        let Some(program) = &self.path else {
            return Err(AdapterError::ToolMissing {
                tool: self.program.to_owned(),
                hint: LENA_ADAPTERS
                    .iter()
                    .find(|t| t.name == self.program)
                    .map(|t| install_hint(t, std::env::consts::OS))
                    .unwrap_or_default(),
            });
        };
        let mut timings = Timings::default();
        let (stdout, stderr) = timings
            .time(&self.id, || self.run(program, ctx))
            .map_err(|e| AdapterError::Failed(format!("{}: {e}", self.program)))?;
        let mut batch = timings.time(&format!("{}-map", self.id), || {
            map::map(
                self.lang,
                ctx.root,
                ctx.files,
                &facts::read(&stdout, &stderr),
            )
        });
        batch.timings = timings;
        Ok(batch)
    }
}
