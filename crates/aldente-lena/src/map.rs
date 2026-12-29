//! Leña's facts as Al Dente's nodes and edges (`13-lena-integration.md`,
//! "Model mapping").
//!
//! Every call is `possible`, reason `name-match`: the adapters do not say
//! which calls they resolved and which they guessed (upstream item U2).
//!
//! An adapter may print a call whose callee it never defines: Tree-sitter's
//! does so for a name with several definitions, Go's for built-ins. The name
//! is then read from the source at the call site, and the call goes to an
//! external node in [`AMBIGUOUS`] or [`UNRESOLVED`], so no call disappears.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use aldente_acquire::walk::{Limits, read_inside};
use aldente_adapter::{FactBatch, RepoFile};
use aldente_model::{
    BlindSpot, BlindSpotCategory, Certainty, Diagnostic, DiagnosticCode, Edge, EdgeKind,
    ExternalId, Lang, Location, NamespaceId, Node, NodeId, NodeKind, Reason, RepoPath, Site,
    SymbolFlag, SymbolId, SymbolSubkind,
};

use crate::facts::{Facts, Symbol};

/// Namespace of names the repository does not define, as far as the adapter
/// can tell. No module can have this name.
pub const UNRESOLVED: &str = "(unresolved)";
/// Namespace of names with several definitions the adapter did not choose from.
pub const AMBIGUOUS: &str = "(ambiguous)";

/// Turns one adapter run into a batch.
///
/// Example: `pkg/app.py` holding `def main(): helper()` gives
/// `python:.//pkg.app/main -calls-> python:.//pkg.util/helper`, `possible`.
pub fn map(lang: Lang, root: &Path, files: &[RepoFile], facts: &Facts) -> FactBatch {
    let mut m = Mapper {
        lang,
        root,
        files: files.iter().map(|f| (f.path.as_str(), f)).collect(),
        namespaces: namespace_names(facts.symbols.values().map(|s| s.module.as_str())),
        sources: HashMap::new(),
        nodes: BTreeMap::new(),
        dropped: 0,
    };
    let mut batch = FactBatch::default();
    let ids = m.symbols(facts);
    m.calls(facts, &ids, &mut batch.edges);
    batch.edges.extend(m.contains());
    m.reports(facts, &mut batch);
    batch.nodes = m.nodes.into_values().collect();
    batch
}

struct Mapper<'a> {
    lang: Lang,
    root: &'a Path,
    files: HashMap<&'a str, &'a RepoFile>,
    /// Leña module → namespace name.
    namespaces: HashMap<&'a str, String>,
    /// Lines of the files call sites were read from.
    sources: HashMap<&'a str, Vec<String>>,
    nodes: BTreeMap<NodeId, Node>,
    /// Facts that could not become a node or an edge.
    dropped: usize,
}

impl<'a> Mapper<'a> {
    /// Adds a node per symbol and namespace; returns each entity's node.
    fn symbols(&mut self, facts: &'a Facts) -> HashMap<u64, NodeId> {
        let mut out = HashMap::with_capacity(facts.symbols.len());
        // In entity order, so equal IDs merge the same way every run.
        let mut symbols: Vec<(&u64, &Symbol)> = facts.symbols.iter().collect();
        symbols.sort_unstable_by_key(|(id, _)| **id);
        for (id, s) in symbols {
            match self.symbol(s) {
                Some(node) => {
                    out.insert(*id, node);
                }
                None => self.dropped += 1,
            }
        }
        out
    }

    fn symbol(&mut self, s: &'a Symbol) -> Option<NodeId> {
        if s.external {
            // Tree-sitter and Rust put every such name in a module "external".
            let ns = match s.module.as_str() {
                "" | "external" => UNRESOLVED,
                module => self.namespaces.get(module)?,
            }
            .to_owned();
            return self.external(&ns, &s.name);
        }
        let file = *self.files.get(s.file.as_str())?;
        let ns_name = self.namespaces.get(s.module.as_str())?.clone();
        let ns = NamespaceId::new(self.lang, file.unit.clone(), &ns_name).ok()?;
        let at = |line: u32, col: u32, end: Option<(u32, u32)>| {
            let (end_line, end_col) = end.unwrap_or((line, col));
            Location {
                file: file.path.clone(),
                line: line.max(1),
                col: col.max(1),
                end_line: end_line.max(1),
                end_col: end_col.max(1),
            }
        };
        let ns_id = NodeId::Namespace(ns.clone());
        let mut node = self.node(ns_id.clone(), NodeKind::Namespace, &ns_name);
        node.unit = Some(NodeId::Unit(file.unit.clone()));
        node.loc = Some(at(1, 1, None));
        self.insert(node);
        if s.entity_type == "module" {
            return Some(ns_id);
        }
        let name = qualified(s);
        let id = NodeId::Symbol(SymbolId::new(ns, &name).ok()?);
        let mut node = self.node(id.clone(), NodeKind::Symbol, &name);
        node.namespace = Some(ns_name);
        node.unit = Some(NodeId::Unit(file.unit.clone()));
        node.subkind = subkind(s);
        node.loc = Some(at(s.line, s.col, s.end));
        node.signature.clone_from(&s.signature);
        node.doc.clone_from(&s.doc);
        if s.private {
            node.flags.insert(SymbolFlag::Private);
        }
        self.insert(node);
        Some(id)
    }

    /// The node for a name outside the repository's definitions.
    fn external(&mut self, ns: &str, name: &str) -> Option<NodeId> {
        let id = NodeId::External(ExternalId::new(self.lang, ns, name).ok()?);
        let mut node = self.node(id.clone(), NodeKind::External, name);
        node.namespace = Some(ns.to_owned());
        self.insert(node);
        Some(id)
    }

    fn node(&self, id: NodeId, kind: NodeKind, name: &str) -> Node {
        Node {
            id,
            kind,
            subkind: None,
            name: name.to_owned(),
            namespace: None,
            unit: None,
            langs: [self.lang].into(),
            flags: BTreeSet::new(),
            loc: None,
            doc: None,
            signature: None,
            members: None,
            symbols: None,
        }
    }

    /// Keeps the first position when two entities share an ID (a Go package
    /// spans files; a function may be defined twice).
    fn insert(&mut self, node: Node) {
        match self.nodes.get(&node.id) {
            Some(old) if old.loc <= node.loc => {}
            _ => {
                self.nodes.insert(node.id.clone(), node);
            }
        }
    }

    /// One `calls` edge per caller and callee, with every site.
    fn calls(&mut self, facts: &'a Facts, ids: &HashMap<u64, NodeId>, out: &mut Vec<Edge>) {
        let mut defined: HashMap<&str, usize> = HashMap::new();
        for s in facts.symbols.values().filter(|s| !s.external) {
            *defined.entry(s.name.as_str()).or_default() += 1;
        }
        let mut sites: BTreeMap<(NodeId, NodeId), Vec<Site>> = BTreeMap::new();
        for call in &facts.calls {
            let to = match ids.get(&call.callee) {
                Some(id) => Some(id.clone()),
                None => {
                    let name = self.name_at(&call.file, call.line, call.col);
                    let name = name.as_deref().unwrap_or("?");
                    let several = defined.get(name).is_some_and(|n| *n > 1);
                    self.external(if several { AMBIGUOUS } else { UNRESOLVED }, name)
                }
            };
            let file = self.files.get(call.file.as_str()).map(|f| f.path.clone());
            let (Some(from), Some(to), Some(file)) = (ids.get(&call.caller), to, file) else {
                self.dropped += 1;
                continue;
            };
            sites.entry((from.clone(), to)).or_default().push(Site {
                file,
                line: call.line.max(1),
                col: call.col.max(1),
            });
        }
        out.extend(sites.into_iter().map(|((from, to), mut sites)| {
            sites.sort();
            edge(from, to, EdgeKind::Calls, sites)
        }));
    }

    /// `namespace contains symbol` for every symbol.
    fn contains(&self) -> Vec<Edge> {
        self.nodes
            .keys()
            .filter_map(|id| match id {
                NodeId::Symbol(s) => Some(edge(
                    NodeId::Namespace(s.namespace().clone()),
                    id.clone(),
                    EdgeKind::Contains,
                    Vec::new(),
                )),
                _ => None,
            })
            .collect()
    }

    /// The called name written at a position, e.g. `Println` for `fmt.Println(x)`.
    fn name_at(&mut self, file: &str, line: u32, col: u32) -> Option<String> {
        let file = *self.files.get(file)?;
        let root = self.root;
        let lines = self.sources.entry(file.path.as_str()).or_insert_with(|| {
            read_inside(root, &file.path, Limits::default().max_file_bytes)
                .map(|b| {
                    String::from_utf8_lossy(&b)
                        .lines()
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default()
        });
        let text = lines.get(usize::try_from(line).ok()?.checked_sub(1)?)?;
        name_in(text.get(usize::try_from(col).ok()?.checked_sub(1)?..)?)
    }

    /// Files the adapter did not finish, its messages, what could not be
    /// mapped, and what this language's adapter never sees.
    fn reports(&self, facts: &Facts, batch: &mut FactBatch) {
        for file in self.files.values() {
            if !facts.done.contains(file.path.as_str()) {
                batch.blindspots.push(BlindSpot {
                    category: BlindSpotCategory::UnparsedFile,
                    node: None,
                    site: Some(Site {
                        file: file.path.clone(),
                        line: 1,
                        col: 1,
                    }),
                    message: "Leña's adapter did not finish this file".into(),
                });
            }
        }
        for d in &facts.diagnostics {
            batch.diagnostics.push(Diagnostic::new(
                RepoPath::parse(&d.file).ok(),
                DiagnosticCode::ParseError,
                d.message.clone(),
            ));
        }
        let unmapped = facts.unknown.iter().map(|(what, n)| (what.as_str(), *n));
        for (what, n) in
            unmapped.chain((self.dropped > 0).then_some(("facts without a place", self.dropped)))
        {
            batch.diagnostics.push(Diagnostic::new(
                None,
                DiagnosticCode::UnmappedFact,
                format!("Leña's {} adapter: {what} ({n})", self.lang.as_str()),
            ));
        }
        batch
            .blindspots
            .extend(limits(self.lang).iter().map(|l| BlindSpot {
                category: BlindSpotCategory::LimitedAnalysis,
                node: None,
                site: None,
                message: format!("{}: {l}", self.lang.as_str()),
            }));
    }
}

/// What each adapter is known not to see at Leña 0.3.0 (D14).
fn limits(lang: Lang) -> &'static [&'static str] {
    match lang {
        Lang::Rust => &[
            "method calls are not matched to a method; they go to `(unresolved)`",
            "calls through a module path that is not imported, such as `tax::rate()`, go to `(unresolved)`",
            "calls outside functions are not recorded",
        ],
        Lang::Go => &[
            "calls to a method through a variable are not matched to the method",
            "calls outside functions are not recorded",
        ],
        _ => &[
            "calls are matched by name, without imports or types, so one can point at the wrong definition",
            "a call to a name with several definitions goes to `(ambiguous)`, unless one is in the same file",
            "calls outside functions and classes are not recorded",
            "syntax errors are not reported; code near one may be missing",
        ],
    }
}

fn edge(from: NodeId, to: NodeId, kind: EdgeKind, sites: Vec<Site>) -> Edge {
    let calls = kind == EdgeKind::Calls;
    Edge {
        from,
        to,
        kind,
        certainty: calls.then_some(Certainty::Possible),
        reason: calls.then_some(Reason::NameMatch),
        lang: None,
        sites,
        count: None,
        by_certainty: None,
    }
}

/// A symbol's name with its class or type in front.
///
/// Example: `total` in container `Shop` is `Shop.total`; the class `Shop`
/// (which Tree-sitter puts in container `Shop`) is `Shop`.
fn qualified(s: &Symbol) -> String {
    match &s.container {
        Some(c) if !(s.entity_type == "class" && *c == s.name) => format!("{c}.{}", s.name),
        _ => s.name.clone(),
    }
}

fn subkind(s: &Symbol) -> Option<SymbolSubkind> {
    let kind = s.kind.as_deref().unwrap_or(&s.entity_type);
    Some(match kind {
        "function" | "fn" if s.container.is_some() => SymbolSubkind::Method,
        "function" | "fn" => SymbolSubkind::Fn,
        "method" => SymbolSubkind::Method,
        "macro" => SymbolSubkind::Macro,
        "class" => SymbolSubkind::Class,
        "struct" | "enum" | "type" => SymbolSubkind::Type,
        "trait" | "interface" => SymbolSubkind::Interface,
        "const" | "var" => SymbolSubkind::Var,
        _ => return None,
    })
}

/// Namespace names for Leña's modules, which are paths: `/` becomes `.`,
/// since a namespace may not contain `/`. Where that makes two modules equal,
/// the dots a module had itself are written `%2E`.
///
/// Example: `src/a/test` is `src.a.test`; next to it, `src/a.test` is
/// `src.a%2Etest`.
fn namespace_names<'a>(modules: impl Iterator<Item = &'a str>) -> HashMap<&'a str, String> {
    let modules: BTreeSet<&str> = modules.filter(|m| !m.is_empty()).collect();
    let dotted = |m: &str| m.replace('/', ".");
    let mut count: HashMap<String, usize> = HashMap::new();
    for m in &modules {
        *count.entry(dotted(m)).or_default() += 1;
    }
    modules
        .into_iter()
        .map(|m| {
            let name = dotted(m);
            let name = if count.get(&name) > Some(&1) {
                dotted(&m.replace('.', "%2E"))
            } else {
                name
            };
            (m, name)
        })
        .collect()
}

/// The last name of the dotted name `text` starts with.
///
/// Example: `fmt.Println("x")` gives `Println`; `(*T)(x)` gives `None`.
fn name_in(text: &str) -> Option<String> {
    let end = text
        .find(|c: char| !(c.is_alphanumeric() || "_$.?!".contains(c)))
        .unwrap_or(text.len());
    text[..end]
        .split('.')
        .rfind(|p| !p.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modules_that_would_share_a_name_stay_apart() {
        let names = namespace_names(["src/a/test", "src/a.test", "x/y", "b.c"].into_iter());
        assert_eq!(names["src/a/test"], "src.a.test");
        assert_eq!(names["src/a.test"], "src.a%2Etest");
        assert_eq!(names["x/y"], "x.y");
        assert_eq!(names["b.c"], "b.c", "untouched without a clash");
    }

    #[test]
    fn called_names_are_read_from_source() {
        assert_eq!(name_in("fmt.Println(\"x\")").as_deref(), Some("Println"));
        assert_eq!(name_in("close()").as_deref(), Some("close"));
        assert_eq!(name_in("empty? x").as_deref(), Some("empty?"));
        assert_eq!(name_in("(*T)(x)"), None);
        assert_eq!(name_in(""), None);
    }
}
