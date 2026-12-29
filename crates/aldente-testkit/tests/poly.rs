//! Leña's languages through the whole pipeline, on output recorded from its
//! adapters (`fixtures/poly-mini/record.sh`), so no adapter is needed here.

// Helpers outside #[test] fns are not covered by clippy.toml's test allowance.
#![allow(clippy::unwrap_used)]

use aldente_acquire::tools::locate;
use aldente_adapter::{AdapterError, FactBatch, RepoAdapter, RepoCtx};
use aldente_clj::adapter::CljAdapter;
use aldente_clj::kondo::Kondo;
use aldente_graph::pipeline::{Analyzed, analyze};
use aldente_lena::{
    adapter::{PROGRAMS, lena_name},
    facts, map,
};
use aldente_model::{
    AggregationLevel, BlindSpotCategory, Certainty, EdgeKind, Lang, NodeId, Reason,
};
use aldente_testkit::{fixture_dir, render_graph};

/// Prints what the real adapter printed.
struct Replay(Lang);

impl RepoAdapter for Replay {
    fn id(&self) -> &str {
        "replay"
    }
    fn lang(&self) -> Lang {
        self.0
    }
    fn analyze(&self, ctx: RepoCtx<'_>) -> Result<FactBatch, AdapterError> {
        let file = format!("recorded/{}.edn", lena_name(self.0));
        let out = std::fs::read_to_string(fixture_dir("poly-mini").join(file)).unwrap();
        Ok(map::map(
            self.0,
            ctx.root,
            ctx.files,
            &facts::read(&out, ""),
        ))
    }
}

fn poly() -> Analyzed {
    let root = fixture_dir("poly-mini").canonicalize().unwrap();
    let kondo = locate("clj-kondo", std::env::var_os("PATH").as_deref()).unwrap();
    let empty = std::env::temp_dir().join(format!("aldente-poly-kondo-{}", std::process::id()));
    let clj = CljAdapter::new(Kondo::new(kondo, empty));
    let replays: Vec<Replay> = PROGRAMS.iter().map(|(l, _)| Replay(*l)).collect();
    let replays: Vec<&dyn RepoAdapter> = replays.iter().map(|r| r as _).collect();
    analyze(&root, false, &[&clj], &replays).unwrap()
}

fn golden(name: &str, level: AggregationLevel) {
    let rendered = render_graph(&poly().graph.payload(level));
    let mut settings = insta::Settings::clone_current();
    settings.set_snapshot_path(fixture_dir("poly-mini").join("golden"));
    settings.set_prepend_module_to_snapshot(false);
    settings.set_omit_expression(true);
    settings.bind(|| insta::assert_snapshot!(name, rendered));
}

#[test]
fn poly_mini_symbol_level() {
    golden("poly-mini__symbol", AggregationLevel::Symbol);
}

#[test]
fn poly_mini_namespace_level() {
    golden("poly-mini__namespace", AggregationLevel::Namespace);
}

#[test]
fn every_language_is_there_and_no_leña_call_claims_to_be_sure() {
    let g = poly().graph;
    for lang in Lang::ALL.iter().filter(|l| **l != Lang::Cljs) {
        assert!(
            g.nodes
                .values()
                .any(|n| matches!(n.id, NodeId::Symbol(_)) && n.langs.contains(lang)),
            "{lang:?}"
        );
    }
    for e in g.edges.iter().filter(|e| e.kind == EdgeKind::Calls) {
        if g.nodes[&e.from].langs.contains(&Lang::Clj) {
            continue;
        }
        assert_eq!(e.certainty, Some(Certainty::Possible), "{e:?}");
        assert_eq!(e.reason, Some(Reason::NameMatch));
    }
}

#[test]
fn a_call_the_adapter_leaves_dangling_is_kept_by_name() {
    let g = poly().graph;
    let calls = |from: &str| -> Vec<String> {
        g.edges
            .iter()
            .filter(|e| e.kind == EdgeKind::Calls && e.from.to_string() == from)
            .map(|e| e.to.to_string())
            .collect()
    };
    // `close` is defined in two files; the adapter names neither.
    assert!(
        calls("python:.//py.shop.cart/checkout").contains(&"ext:python//(ambiguous)/close".into())
    );
    assert!(calls("go:.//main/main").contains(&"ext:go//(unresolved)/len".into()));
}

#[test]
fn repeated_calls_are_one_edge_with_every_site() {
    let g = poly().graph;
    let e = g
        .edges
        .iter()
        .find(|e| {
            e.to.to_string() == "python:.//py.shop.cart/Cart.add" && e.kind == EdgeKind::Calls
        })
        .unwrap();
    assert_eq!(e.sites.iter().map(|s| s.line).collect::<Vec<_>>(), [17, 18]);
}

#[test]
fn each_language_says_what_its_adapter_does_not_see() {
    let g = poly().graph;
    for (lang, _) in PROGRAMS {
        assert!(
            g.blindspots
                .iter()
                .any(|b| b.category == BlindSpotCategory::LimitedAnalysis
                    && b.message.starts_with(lang.as_str())),
            "{lang:?}"
        );
    }
}
