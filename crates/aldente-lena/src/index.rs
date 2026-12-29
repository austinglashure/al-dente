//! Running `lena index`.
//!
//! Each repository has one directory in Al Dente's cache, holding the store
//! and the key it was built for. It has to be a directory of its own: MesoDB
//! writes index files next to the store, so two stores side by side mix.
//!
//! A changed repository is indexed from scratch into a new directory. Leña
//! can update a store in place, but at 0.3.0 that loses the calls into every
//! file it re-reads (upstream item U5).

use std::path::Path;
use std::process::{Command, Stdio};

use crate::IndexError;

/// Holds the key a store was built for; written last, so a store without it
/// is unfinished.
const KEY_FILE: &str = "aldente-key";
/// Holds the indexed directory's path, for `aldente cache ls`.
const ROOT_FILE: &str = "aldente-root";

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
    let note = |file: &str, text: &str| std::fs::write(fresh.join(file), text).map_err(io(&fresh));
    let built = run(lena, root, &fresh)
        .and_then(|()| note(ROOT_FILE, &root.display().to_string()))
        .and_then(|()| note(KEY_FILE, key));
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
