//! Reading a store, and when `lena index` runs again. The program is
//! `examples/fake_lena.rs`, or a shell script where that is enough.

// Helpers outside #[test] fns are not covered by clippy.toml's test allowance.
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};

use aldente_lena::index::{ensure, read};
use aldente_model::{Edge, Lang};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aldente-index-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// `cargo test` builds the examples next to this test's own directory.
fn fake_lena() -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    let target = exe.parent().unwrap().parent().unwrap();
    target
        .join("examples")
        .join(format!("fake_lena{}", std::env::consts::EXE_SUFFIX))
}

fn poly() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/poly-mini")
        .canonicalize()
        .unwrap()
}

fn call<'a>(edges: &'a [Edge], from: &str, to: &str) -> Option<&'a Edge> {
    edges
        .iter()
        .find(|e| e.from.to_string() == from && e.to.to_string() == to)
}

#[test]
fn a_store_gives_definitions_and_the_calls_between_them() {
    let dir = scratch("read");
    let store = dir.join("poly");
    assert!(!ensure(&fake_lena(), &poly(), &store, "k").unwrap());
    let got = read(&store, &poly()).unwrap();

    assert_eq!(got.batches.len(), 10, "one per language");
    assert!(got.files.iter().any(|f| f.as_str() == "src/shop/core.clj"));
    let nodes: Vec<_> = got.batches.iter().flat_map(|b| &b.nodes).collect();
    let edges: Vec<Edge> = got.batches.iter().flat_map(|b| b.edges.clone()).collect();
    let node = |id: &str| nodes.iter().find(|n| n.id.to_string() == id).unwrap();

    let checkout = node("python:.//py.shop.cart/checkout");
    let loc = checkout.loc.as_ref().unwrap();
    assert_eq!((loc.file.as_str(), loc.line), ("py/shop/cart.py", 16));
    assert!(node("clj:.//shop.core").langs.contains(&Lang::Clj));
    let to_add = call(
        &edges,
        "python:.//py.shop.cart/checkout",
        "python:.//py.shop.cart/Cart.add",
    );
    assert_eq!(to_add.unwrap().sites.len(), 2);

    assert!(got.calls_out > 0, "calls to libraries are counted");
    let known: std::collections::HashSet<_> = nodes.iter().map(|n| &n.id).collect();
    assert!(edges.iter().all(|e| known.contains(&e.to)), "and left out");
    assert!(got.batches.iter().all(|b| b.diagnostics.is_empty()));
    std::fs::remove_dir_all(dir).unwrap();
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
