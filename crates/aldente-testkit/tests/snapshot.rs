//! Fixture graphs survive a write and load of their snapshot exactly, in the
//! Leña store and in SQLite (WPL.6).

// Helpers outside #[test] fns are not covered by clippy.toml's test allowance.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use aldente_graph::snapshot::{Backend, Snapshot, load, path_in, write};
use aldente_testkit::{analyze_fixture, fixture_dir};

fn snapshot_of(fixture: &str) -> Snapshot {
    let analyzed = analyze_fixture(&fixture_dir(fixture));
    Snapshot {
        key: "b3:0123".into(),
        repo: format!("fixtures/{fixture}"),
        rev: None,
        git: false,
        analyzer: "test".into(),
        units: analyzed.discovery.report.units.clone(),
        files: analyzed
            .discovery
            .analyzed
            .iter()
            .map(|f| (f.path.clone(), f.hash.clone()))
            .collect(),
        graph: analyzed.graph,
    }
}

/// Every part is compared on its own first, for a readable failure.
fn assert_round_trips(fixture: &str) {
    let snap = snapshot_of(fixture);
    assert!(!snap.graph.edges.is_empty());
    let dir = std::env::temp_dir().join(format!(
        "aldente-testkit-snap-{}-{fixture}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for backend in [Backend::Lena, Backend::Sqlite] {
        let path = path_in(&dir, &snap.key, backend);
        write(&path, &snap).unwrap();
        let back = load(&path).unwrap().expect("snapshot loads");
        assert_eq!(back.graph.nodes, snap.graph.nodes, "{backend:?}");
        assert_eq!(back.graph.edges, snap.graph.edges, "{backend:?}");
        assert_eq!(back.graph.blindspots, snap.graph.blindspots, "{backend:?}");
        assert_eq!(back.graph.diagnostics, snap.graph.diagnostics);
        assert_eq!(back.graph.literals, snap.graph.literals, "{backend:?}");
        assert_eq!(back, snap, "{backend:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn clj_mini_round_trips() {
    assert_round_trips("clj-mini");
}

#[test]
fn clj_rules_round_trips() {
    assert_round_trips("clj-rules");
}

#[test]
fn hostile_round_trips() {
    assert_round_trips("hostile");
}
