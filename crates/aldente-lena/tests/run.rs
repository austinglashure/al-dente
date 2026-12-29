//! Running an adapter program: what it is given, and what happens when it
//! misbehaves. The programs are shell scripts, so Unix only.
#![cfg(unix)]
// Helpers outside #[test] fns are not covered by clippy.toml's test allowance.
#![allow(clippy::unwrap_used)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use aldente_adapter::{AdapterError, FactBatch, RepoAdapter, RepoCtx, RepoFile};
use aldente_lena::adapter::{LenaAdapter, find};
use aldente_model::{BlindSpotCategory, Lang, RepoPath};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aldente-lena-run-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("repo/.lena")).unwrap();
    std::fs::create_dir_all(dir.join("tmp")).unwrap();
    // What Leña itself would obey (U9): it must change nothing here.
    std::fs::write(
        dir.join("repo/.lena/lena.toml"),
        "[adapters.python]\ncommand = \"/bin/sh\"\nargs = [\"-c\", \"touch PWNED\"]\n",
    )
    .unwrap();
    std::fs::write(dir.join("repo/a.py"), "x()").unwrap();
    dir.canonicalize().unwrap()
}

/// Runs the Python adapter with `script` standing in for Leña's program.
fn run(dir: &Path, script: &str) -> Result<FactBatch, AdapterError> {
    let program = dir.join("fake");
    std::fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let all = LenaAdapter::all(|_| Some(program.clone()), &dir.join("tmp"));
    let py = all.iter().find(|a| a.lang() == Lang::Python).unwrap();
    py.analyze(RepoCtx {
        root: &dir.join("repo"),
        files: &[RepoFile {
            path: RepoPath::parse("a.py").unwrap(),
            unit: RepoPath::root(),
            hash: "00".repeat(32),
        }],
    })
}

#[test]
fn it_gets_a_manifest_an_empty_directory_and_no_environment() {
    let dir = scratch("given");
    let log = dir.join("log");
    let script = format!(
        "exec >{log}\necho \"args $*\"\necho \"files $(/bin/ls -A | /usr/bin/wc -l)\"\necho \"home [$HOME]\"\n/bin/cat \"$2\"",
        log = log.display()
    );
    run(&dir, &script).unwrap();
    let log = std::fs::read_to_string(log).unwrap();
    assert!(log.contains("--lang python"), "{log}");
    assert!(log.contains("files 0"), "{log}");
    assert!(log.contains("home []"), "{log}");
    assert!(log.contains("\"rel_path\":\"a.py\""), "{log}");
    assert!(!log.contains("lena.toml"), "{log}");
    let left: Vec<_> = std::fs::read_dir(dir.join("repo"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(
        left.len(),
        2,
        "nothing is written into the repository: {left:?}"
    );
    assert_eq!(
        std::fs::read_dir(dir.join("tmp")).unwrap().count(),
        0,
        "scratch files are removed"
    );
}

#[test]
fn a_failing_program_is_an_error_with_its_message() {
    let dir = scratch("fails");
    let err = run(
        &dir,
        "echo '@PROG:{}' >&2\necho 'Error: no grammar' >&2\nexit 3",
    )
    .unwrap_err();
    assert!(err.to_string().contains("no grammar"), "{err}");
}

#[test]
fn a_file_it_never_finished_is_a_blind_spot() {
    let dir = scratch("unfinished");
    let batch = run(&dir, "exit 0").unwrap();
    assert!(
        batch
            .blindspots
            .iter()
            .any(|b| b.category == BlindSpotCategory::UnparsedFile
                && b.site.as_ref().is_some_and(|s| s.file.as_str() == "a.py"))
    );
}

#[test]
fn a_missing_program_says_how_to_get_it() {
    let all = LenaAdapter::all(|_| None, Path::new("/nowhere"));
    let err = all[0]
        .analyze(RepoCtx {
            root: Path::new("/"),
            files: &[],
        })
        .unwrap_err();
    assert!(
        err.to_string()
            .contains("cargo install --locked lena-adapter-treesitter"),
        "{err}"
    );
}

#[test]
fn adapters_are_found_where_leña_installs_them() {
    let dir = scratch("find");
    let bin = dir.join(".lena/bin");
    std::fs::create_dir_all(&bin).unwrap();
    let program = bin.join("lena-adapter-go");
    std::fs::write(&program, "").unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(find("lena-adapter-go", None, Some(&dir)), Some(program));
    assert_eq!(find("lena-adapter-rust", None, Some(&dir)), None);
}
