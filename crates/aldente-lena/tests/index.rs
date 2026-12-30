//! Reading a store, and when `lena index` runs again. The program is
//! `examples/fake_lena.rs`, or a shell script where that is enough.

// Helpers outside #[test] fns are not covered by clippy.toml's test allowance.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};

use aldente_lena::{ensure, read};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aldente-index-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// `cargo test` builds the examples in `target/debug/examples`. How deep below
/// `target/debug` this test's own program is depends on the version of Cargo.
fn fake_lena() -> PathBuf {
    let name = format!("fake_lena{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .unwrap()
        .ancestors()
        .map(|dir| dir.join("examples").join(&name))
        .find(|p| p.is_file())
        .expect("cargo build -p aldente-lena --example fake_lena")
}

fn poly() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/poly-mini")
        .canonicalize()
        .unwrap()
}

#[test]
fn a_store_gives_definitions_and_the_calls_between_them() {
    let dir = scratch("read");
    let store = dir.join("poly");
    assert!(!ensure(&fake_lena(), &poly(), &store, "k").unwrap());
    let graph = read(&store).unwrap();

    let langs: std::collections::BTreeSet<&str> =
        graph.nodes().iter().map(|n| n.lang.as_str()).collect();
    assert_eq!(langs.len(), 10, "{langs:?}");
    let show = |id: &str| graph.show(&id.parse().unwrap()).unwrap();
    let checkout = show("python:py.shop.cart/checkout");
    let loc = checkout.node.loc.unwrap();
    assert_eq!((loc.file.as_str(), loc.line), ("py/shop/cart.py", 16));
    assert_eq!(loc.end_line, Some(19));
    let callees: Vec<String> = checkout.callees.iter().map(|n| n.id.to_string()).collect();
    assert!(callees.contains(&"python:py.shop.cart/Cart.add".to_owned()));
    let module = show("clojure:shop.core").node;
    assert_eq!(module.loc.unwrap().file.as_str(), "src/shop/core.clj");
    assert!(module.members > Some(0));
    let run = show("typescript:web.till/run");
    let callers: Vec<String> = run.callers.iter().map(|n| n.id.to_string()).collect();
    assert_eq!(
        callers,
        ["typescript:web.till"],
        "called when the file loads"
    );
    let outside = show("typescript:web.till").top_level_callees;
    assert_eq!(outside.len(), 1);
    assert_eq!(outside[0].id.to_string(), "typescript:web.till/run");
    std::fs::remove_dir_all(dir).unwrap();
}

/// Al Dente re-indexes when a file it knows changes, so it has to know every
/// kind of file Leña reads.
#[test]
fn both_know_the_same_languages() {
    for ext in [
        "bash", "clj", "cljc", "cljs", "go", "java", "js", "jsx", "php", "py", "rb", "rs", "sh",
        "ts", "tsx", "md", "edn",
    ] {
        assert_eq!(
            aldente_acquire::walk::language(&format!("a.{ext}")),
            lena_core::state::language_for_extension(ext),
            "{ext}"
        );
    }
}

#[cfg(unix)]
mod runs {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn script(dir: &Path, body: &str) -> PathBuf {
        let file = dir.join("lena");
        std::fs::write(&file, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        file
    }

    #[test]
    fn it_runs_once_per_key_from_scratch_and_outside_the_repository() {
        let dir = scratch("runs");
        let log = dir.join("log");
        let lena = script(
            &dir,
            &format!(
                "echo \"$PWD|$HOME|$(/bin/ls -A)|$*|${{MESODB_API_KEY:-none}}\" >>{}\n/bin/mkdir db",
                log.display()
            ),
        );
        let (repo, store) = (dir.join("repo"), dir.join("stores/x"));
        std::fs::create_dir_all(&repo).unwrap();
        assert!(!ensure(&lena, &repo, &store, "one").unwrap());
        assert!(ensure(&lena, &repo, &store, "one").unwrap(), "reused");
        assert!(!ensure(&lena, &repo, &store, "two").unwrap(), "changed");

        let log = std::fs::read_to_string(log).unwrap();
        assert_eq!(log.lines().count(), 2, "{log}");
        for line in log.lines() {
            let parts: Vec<&str> = line.split('|').collect();
            assert!(parts[0].starts_with(&format!("{}/stores/", dir.display())));
            assert_eq!(parts[1], parts[0], "its home is its own directory");
            assert_eq!(parts[2], "", "each index starts from nothing");
            let want = format!("index {} --all --db-path {}/db", repo.display(), parts[0]);
            assert_eq!((parts[3], parts[4]), (want.as_str(), "none"));
        }
        assert!(store.join("db").is_dir());
        let root = std::fs::read_to_string(store.join("aldente-root")).unwrap();
        assert_eq!(root, repo.display().to_string());
        assert_eq!(std::fs::read_dir(dir.join("stores")).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_failed_index_is_an_error_and_keeps_the_last_good_store() {
        let dir = scratch("fails");
        let store = dir.join("stores/x");
        ensure(&script(&dir, "/bin/mkdir db"), &dir, &store, "one").unwrap();
        let err = ensure(&script(&dir, "exit 3"), &dir, &store, "two").unwrap_err();
        assert!(err.to_string().contains("lena index failed"), "{err}");
        assert!(ensure(&script(&dir, "exit 3"), &dir, &store, "one").unwrap());
        assert_eq!(std::fs::read_dir(dir.join("stores")).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
