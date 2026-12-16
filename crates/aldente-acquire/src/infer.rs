//! Source roots inferred from a file's own `ns` form, for files that sit
//! under no declared or fallback root (`st-modules/indus/test/st/indus/x.clj`
//! declaring `st.indus.x` implies the root `st-modules/indus/test`).
//!
//! The `ns` form is read as data with [`crate::edn`]; nothing is evaluated.

use aldente_model::RepoPath;

use crate::edn::{self, Edn};

/// The namespace name declared by the first form of `text`, if that form is
/// `(ns <symbol> …)`.
///
/// Example: `ns_name("(ns ^:no-doc st.indus.test-data (:require [a]))")`
/// gives `Some("st.indus.test-data")`; `ns_name("(defproject a \"1\")")` gives `None`.
pub fn ns_name(text: &str) -> Option<String> {
    let Ok(Some(Edn::List(items))) = edn::read_first(text) else {
        return None;
    };
    match items.as_slice() {
        [Edn::Symbol(head), Edn::Symbol(name), ..] if head == "ns" => Some(name.clone()),
        _ => None,
    }
}

/// Whether a file declaring namespace `ns` may imply a source root. Only
/// namespaces of two or more segments do: one-segment namespaces (`user`,
/// `build`, `dev`) are REPL and tooling scripts by convention, and a
/// directory of them is not a source root.
///
/// Example: `implies_root("st.indus.x")` is `true`; `implies_root("user")` is `false`.
pub fn implies_root(ns: &str) -> bool {
    ns.contains('.')
}

/// The directory that would hold `file` as a classpath root for namespace
/// `ns`: `file` with the munged namespace path (`.`→`/`, `-`→`_`) and its
/// extension removed from the end. `None` when the path does not end that way.
///
/// Example: `root_for("a/test/st/indus/test_data.clj", "st.indus.test-data")`
/// gives `Some("a/test")`; with `"other.ns"` it gives `None`.
pub fn root_for(file: &RepoPath, ns: &str) -> Option<RepoPath> {
    let expected: Vec<String> = ns.split('.').map(|part| part.replace('-', "_")).collect();
    if expected.iter().any(String::is_empty) {
        return None;
    }
    let mut parts: Vec<&str> = file.components().collect();
    let (stem, _ext) = parts.pop()?.rsplit_once('.')?;
    parts.push(stem);
    let keep = parts.len().checked_sub(expected.len())?;
    if parts[keep..] != expected {
        return None;
    }
    match &parts[..keep] {
        [] => Some(RepoPath::root()),
        dirs => RepoPath::parse(&dirs.join("/")).ok(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> RepoPath {
        RepoPath::parse(s).unwrap()
    }

    #[test]
    fn reads_the_ns_name_from_the_first_form() {
        assert_eq!(
            ns_name("; header\n(ns ^:no-doc st.indus.test-data\n  (:require [a.b :as b]))\n(def x #\"re\")").as_deref(),
            Some("st.indus.test-data")
        );
        assert_eq!(ns_name("(defproject a \"1.0\")"), None);
        assert_eq!(ns_name("(ns)"), None);
        assert_eq!(ns_name("(ns \"str\")"), None);
        assert_eq!(ns_name("(def x 1) (ns late)"), None);
        assert_eq!(ns_name("(ns"), None);
        assert_eq!(ns_name(""), None);
    }

    #[test]
    fn only_namespaces_with_two_or_more_segments_imply_a_root() {
        assert!(implies_root("st.indus.x"));
        assert!(implies_root("a.b"));
        assert!(!implies_root("user"));
        assert!(!implies_root("build"));
    }

    #[test]
    fn the_root_is_the_path_minus_the_munged_namespace() {
        let file = p("st-modules/indus/test/st/indus/test_data.clj");
        assert_eq!(
            root_for(&file, "st.indus.test-data"),
            Some(p("st-modules/indus/test"))
        );
        assert_eq!(root_for(&p("x/a.cljc"), "a"), Some(p("x")));
        assert_eq!(root_for(&p("a/b.cljs"), "a.b"), Some(RepoPath::root()));
    }

    #[test]
    fn a_namespace_that_does_not_match_the_path_gives_no_root() {
        let file = p("st-modules/indus/test/st/indus/test_data.clj");
        assert_eq!(root_for(&file, "other.ns"), None);
        assert_eq!(
            root_for(&file, "indus.test_data"),
            Some(p("st-modules/indus/test/st"))
        );
        // Whole components only: `xindus` is not `indus`.
        assert_eq!(root_for(&p("src/xindus/a.clj"), "indus.a"), None);
        assert_eq!(root_for(&p("a.clj"), "b.a"), None);
        assert_eq!(root_for(&p("src/a.clj"), ""), None);
        assert_eq!(root_for(&p("src/a..clj"), "a."), None);
    }
}
