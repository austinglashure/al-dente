//! A repository's modules, definitions and calls in memory, and the
//! questions the GUI asks about them.

use std::collections::{BTreeSet, HashMap};

use aldente_model::{
    Affected, Edge, FindResult, GraphPayload, ImpactResult, Neighbor, Node, NodeId, ShowResult,
};

/// The most nodes one payload may carry; the canvas is unreadable long before.
pub const MAX_NODES: usize = 2000;
/// The most calls one payload may carry.
pub const MAX_EDGES: usize = 10_000;

/// Everything the GUI can show. Nodes are referred to by position; every list
/// is sorted, so a node's calls are found by binary search.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Graph {
    /// Sorted by ID: a module comes right before its definitions.
    nodes: Vec<Node>,
    /// The position of each node's module (its own for a module).
    module: Vec<usize>,
    /// `(caller, callee, 1)` between definitions. A module is the caller of what
    /// its code outside any definition calls.
    calls: Calls,
    /// `(caller, callee, pairs of definitions)` between different modules.
    module_calls: Calls,
}

/// Weighted calls, sorted from both ends.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Calls {
    by_caller: Vec<(usize, usize, u64)>,
    /// `(callee, caller, weight)`.
    by_callee: Vec<(usize, usize, u64)>,
}

impl Calls {
    fn new(mut by_caller: Vec<(usize, usize, u64)>) -> Calls {
        by_caller.sort_unstable();
        let mut by_callee: Vec<_> = by_caller.iter().map(|&(a, b, n)| (b, a, n)).collect();
        by_callee.sort_unstable();
        Calls {
            by_caller,
            by_callee,
        }
    }

    /// `(callee, weight)` for each call `i` makes.
    fn from(&self, i: usize) -> impl Iterator<Item = (usize, u64)> {
        of(&self.by_caller, i)
    }

    /// `(caller, weight)` for each call to `i`.
    fn to(&self, i: usize) -> impl Iterator<Item = (usize, u64)> {
        of(&self.by_callee, i)
    }

    /// The weight of all calls from and to `i`.
    fn degree(&self, i: usize) -> u64 {
        self.from(i).chain(self.to(i)).map(|(_, n)| n).sum()
    }
}

/// The entries starting with `i` in a sorted list.
fn of(list: &[(usize, usize, u64)], i: usize) -> impl Iterator<Item = (usize, u64)> {
    let start = list.partition_point(|e| e.0 < i);
    list[start..]
        .iter()
        .take_while(move |e| e.0 == i)
        .map(|e| (e.1, e.2))
}

/// The `calls` between the nodes `shown`, which are sorted. Calls to itself
/// are not drawn.
fn between(shown: &[usize], calls: &Calls) -> Vec<(usize, usize, u64)> {
    shown
        .iter()
        .flat_map(|&a| calls.from(a).map(move |(b, n)| (a, b, n)))
        .filter(|(a, b, _)| a != b && shown.binary_search(b).is_ok())
        .collect()
}

/// The `top` of `candidates` with the most `calls`, ties by position, sorted.
fn top_by_calls(mut candidates: Vec<usize>, top: usize, calls: &Calls) -> Vec<usize> {
    candidates.sort_by_cached_key(|&i| (std::cmp::Reverse(calls.degree(i)), i));
    candidates.truncate(top.min(MAX_NODES));
    candidates.sort_unstable();
    candidates
}

impl Graph {
    /// Builds the graph. Two nodes with one ID become the one defined first
    /// (a Go package spans files; a function may be defined twice). A
    /// definition's module is added if it is missing, and a call with an end
    /// that is not a node is left out.
    ///
    /// Example: nodes `go:a/f` and `go:b/g` with the call `f → g` give four
    /// nodes, and one call between the modules `a` and `b`.
    pub fn new(mut nodes: Vec<Node>, calls: impl IntoIterator<Item = (NodeId, NodeId)>) -> Graph {
        let modules: Vec<Node> = nodes
            .iter()
            .filter(|n| !n.id.is_module())
            .map(|n| Node {
                loc: n.loc.clone(),
                ..Node::new(n.id.to_module())
            })
            .collect();
        nodes.extend(modules);
        nodes.sort_by(|a, b| (&a.id, &a.loc).cmp(&(&b.id, &b.loc)));
        nodes.dedup_by(|later, first| later.id == first.id);

        let mut module = Vec::with_capacity(nodes.len());
        let mut last = 0;
        for i in 0..nodes.len() {
            if nodes[i].id.is_module() {
                last = i;
                nodes[i].members = Some(0);
            } else if let Some(n) = &mut nodes[last].members {
                *n += 1;
            }
            module.push(last);
        }
        let mut graph = Graph {
            nodes,
            module,
            ..Graph::default()
        };
        let mut pairs: Vec<(usize, usize, u64)> = calls
            .into_iter()
            .filter_map(|(a, b)| Some((graph.position(&a)?, graph.position(&b)?, 1)))
            .collect();
        pairs.sort_unstable();
        pairs.dedup();
        let mut between: HashMap<(usize, usize), u64> = HashMap::new();
        for (a, b, _) in &pairs {
            let ends = (graph.module[*a], graph.module[*b]);
            if ends.0 != ends.1 {
                *between.entry(ends).or_default() += 1;
            }
        }
        graph.calls = Calls::new(pairs);
        graph.module_calls = Calls::new(between.into_iter().map(|((a, b), n)| (a, b, n)).collect());
        graph
    }

    fn position(&self, id: &NodeId) -> Option<usize> {
        self.nodes.binary_search_by(|n| n.id.cmp(id)).ok()
    }

    /// Every node, sorted by ID.
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// One node.
    pub fn node(&self, id: &NodeId) -> Option<&Node> {
        self.position(id).map(|i| &self.nodes[i])
    }

    /// The `top` modules with the most calls in and out, and the calls
    /// between them.
    ///
    /// Example: `modules(300)` on a repository with 2,000 modules gives the
    /// 300 busiest, `truncated`.
    pub fn modules(&self, top: usize) -> GraphPayload {
        let all = (0..self.nodes.len()).filter(|&i| self.module[i] == i);
        let all: Vec<usize> = all.collect();
        let total = all.len();
        let shown = top_by_calls(all, top, &self.module_calls);
        let edges = between(&shown, &self.module_calls);
        self.payload(&shown, edges, shown.len() < total)
    }

    /// The `top` definitions of a module with the most calls in and out, and
    /// the calls between them; `None` if there is no such module. The module
    /// itself is among them if its code outside any definition makes calls.
    ///
    /// Example: `definitions(&"go:main".parse()?, 200)`.
    pub fn definitions(&self, module: &NodeId, top: usize) -> Option<GraphPayload> {
        let m = self.position(module).filter(|&m| self.module[m] == m)?;
        let all: Vec<usize> = self.members(m).collect();
        let total = all.len();
        let mut shown = top_by_calls(all, top, &self.calls);
        let truncated = shown.len() < total;
        if self.is_caller(m) {
            // A module's position is before its definitions'.
            shown.insert(0, m);
        }
        Some(self.payload(&shown, between(&shown, &self.calls), truncated))
    }

    /// The map of [`Graph::modules`] with some modules replaced by their `each`
    /// busiest definitions, as [`Graph::definitions`] shows them. A call ends at a definition where there is one,
    /// and at its module elsewhere; `truncated` is about modules and calls.
    ///
    /// Example: with `go:a` opened, `go:a/f → go:b` is a line of the map.
    pub fn unpacked(&self, top: usize, opened: &[NodeId], each: usize) -> GraphPayload {
        let opened: BTreeSet<usize> = opened
            .iter()
            .filter_map(|id| self.position(id))
            .filter(|&i| self.module[i] == i)
            .collect();
        let all: Vec<usize> = (0..self.nodes.len())
            .filter(|&i| self.module[i] == i)
            .collect();
        let total = all.len();
        let kept = top_by_calls(all, top, &self.module_calls);
        let truncated = kept.len() < total;

        // What stands for each node on the map, if anything does.
        let mut shown: Vec<Option<usize>> = vec![None; self.nodes.len()];
        for m in kept.into_iter().filter(|m| !opened.contains(m)) {
            shown[m] = Some(m);
            for i in self.members(m) {
                shown[i] = Some(m);
            }
        }
        for &m in &opened {
            if self.is_caller(m) {
                shown[m] = Some(m);
            }
            for i in top_by_calls(self.members(m).collect(), each, &self.calls) {
                shown[i] = Some(i);
            }
        }
        let mut lines: HashMap<(usize, usize), u64> = HashMap::new();
        for &(a, b, n) in &self.calls.by_caller {
            if let (Some(a), Some(b)) = (shown[a], shown[b])
                && a != b
            {
                *lines.entry((a, b)).or_default() += n;
            }
        }
        let mut edges: Vec<_> = lines.into_iter().map(|((a, b), n)| (a, b, n)).collect();
        edges.sort_unstable();
        let nodes: Vec<usize> = (0..shown.len()).filter(|&i| shown[i] == Some(i)).collect();
        self.payload(&nodes, edges, truncated)
    }

    /// The definitions of the module at `m`.
    fn members(&self, m: usize) -> impl Iterator<Item = usize> {
        (m + 1..self.nodes.len()).take_while(move |&i| self.module[i] == m)
    }

    /// Whether the module at `m` makes calls outside any definition.
    fn is_caller(&self, m: usize) -> bool {
        self.calls.from(m).next().is_some()
    }

    /// Nodes and the heaviest [`MAX_EDGES`] of the calls between them.
    fn payload(
        &self,
        nodes: &[usize],
        mut edges: Vec<(usize, usize, u64)>,
        truncated: bool,
    ) -> GraphPayload {
        let truncated = truncated || edges.len() > MAX_EDGES;
        if edges.len() > MAX_EDGES {
            edges.sort_by_key(|&(a, b, n)| (std::cmp::Reverse(n), a, b));
            edges.truncate(MAX_EDGES);
            edges.sort_unstable();
        }
        GraphPayload {
            nodes: nodes.iter().map(|&i| self.nodes[i].clone()).collect(),
            edges: edges
                .into_iter()
                .map(|(a, b, count)| Edge {
                    from: self.nodes[a].id.clone(),
                    to: self.nodes[b].id.clone(),
                    count,
                })
                .collect(),
            truncated,
        }
    }

    /// A node with its direct callers and callees: modules for a module,
    /// definitions for a definition. A module also has the definitions it
    /// calls outside any definition.
    ///
    /// Example: `show(&"python:cart/checkout".parse()?)` has callee `Cart.add`.
    pub fn show(&self, id: &NodeId) -> Option<ShowResult> {
        let i = self.position(id)?;
        let is_module = self.module[i] == i;
        let calls = if is_module {
            &self.module_calls
        } else {
            &self.calls
        };
        let neighbor = |(j, _): (usize, u64)| Neighbor {
            id: self.nodes[j].id.clone(),
            name: self.nodes[j].name.clone(),
        };
        Some(ShowResult {
            node: self.nodes[i].clone(),
            callers: calls.to(i).map(neighbor).collect(),
            callees: calls.from(i).map(neighbor).collect(),
            top_level_callees: if is_module {
                self.calls.from(i).map(neighbor).collect()
            } else {
                Vec::new()
            },
        })
    }

    /// Everything that calls a definition, or any definition of a module,
    /// directly or through others; the nearest `limit` of them.
    ///
    /// Example: if `a` calls `b` and `b` calls `c`, then `impact(c, 10)` has
    /// `b` one step away, and `a` two steps away via `b`.
    pub fn impact(&self, id: &NodeId, limit: usize) -> Option<ImpactResult> {
        let start = self.position(id)?;
        let mut frontier: Vec<usize> = if self.module[start] == start {
            self.members(start).collect()
        } else {
            vec![start]
        };
        let mut seen = vec![false; self.nodes.len()];
        seen[start] = true;
        for &i in &frontier {
            seen[i] = true;
        }
        let mut found: Vec<(u32, usize, usize)> = Vec::new();
        let mut steps = 0;
        while !frontier.is_empty() {
            steps += 1;
            let mut next = Vec::new();
            for &callee in &frontier {
                for (caller, _) in self.calls.to(callee) {
                    if !std::mem::replace(&mut seen[caller], true) {
                        found.push((steps, caller, callee));
                        next.push(caller);
                    }
                }
            }
            // By ID, so that the way found does not depend on the search.
            next.sort_unstable();
            frontier = next;
        }
        found.sort_unstable();
        let top_level = found.iter().filter(|f| self.module[f.1] == f.1).count();
        let modules: BTreeSet<usize> = found.iter().map(|&(_, i, _)| self.module[i]).collect();
        Some(ImpactResult {
            node: self.nodes[start].clone(),
            definitions: found.len() - top_level,
            top_level,
            modules: modules.len(),
            truncated: found.len() > limit,
            affected: found
                .iter()
                .take(limit)
                .map(|&(steps, i, via)| Affected {
                    id: self.nodes[i].id.clone(),
                    name: self.nodes[i].name.clone(),
                    steps,
                    via: self.nodes[via].id.clone(),
                })
                .collect(),
        })
    }

    /// The first `limit` nodes whose name or ID contains `text`, ignoring case.
    ///
    /// Example: `search("cart", 50)` finds the module `shop.cart`, what it
    /// defines, and `newCart` anywhere.
    pub fn search(&self, text: &str, limit: usize) -> FindResult {
        let text = text.to_lowercase();
        // The ID contains the name.
        let mut hits = self
            .nodes
            .iter()
            .filter(|n| n.id.to_string().to_lowercase().contains(&text));
        let matches = hits.by_ref().take(limit).cloned().collect();
        FindResult {
            matches,
            truncated: hits.next().is_some(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aldente_model::{Location, RepoPath};

    fn id(s: &str) -> NodeId {
        s.parse().unwrap()
    }

    fn node(s: &str, line: u32) -> Node {
        Node {
            loc: Some(Location {
                file: RepoPath::parse("a").unwrap(),
                line,
                end_line: Some(line),
            }),
            ..Node::new(id(s))
        }
    }

    fn graph(nodes: &[&str], calls: &[(&str, &str)]) -> Graph {
        Graph::new(
            nodes.iter().map(|s| node(s, 1)).collect(),
            calls.iter().map(|(a, b)| (id(a), id(b))),
        )
    }

    /// Three modules; `a` calls `b` through two pairs, `c` is called once.
    fn sample() -> Graph {
        graph(
            &["go:a/f", "go:a/g", "go:b/h", "go:c/k"],
            &[
                ("go:a/f", "go:b/h"),
                ("go:a/f", "go:b/h"),
                ("go:a/g", "go:b/h"),
                ("go:a/f", "go:a/g"),
                ("go:a/f", "go:a/f"),
                ("go:b/h", "go:c/k"),
                ("go:b/h", "go:gone/x"),
            ],
        )
    }

    fn shape(p: &GraphPayload) -> (Vec<String>, Vec<(String, String, u64)>) {
        (
            p.nodes.iter().map(|n| n.id.to_string()).collect(),
            p.edges
                .iter()
                .map(|e| (e.from.to_string(), e.to.to_string(), e.count))
                .collect(),
        )
    }

    fn names(list: &[Neighbor]) -> Vec<&str> {
        list.iter().map(|n| n.name.as_str()).collect()
    }

    #[test]
    fn modules_are_linked_by_how_many_pairs_call_each_other() {
        let p = sample().modules(300);
        let (nodes, edges) = shape(&p);
        assert_eq!(nodes, ["go:a", "go:b", "go:c"]);
        let edge = |a: &str, b: &str, n| (a.to_owned(), b.to_owned(), n);
        assert_eq!(edges, [edge("go:a", "go:b", 2), edge("go:b", "go:c", 1)]);
        assert_eq!(p.nodes[0].members, Some(2));
        assert!(!p.truncated);
    }

    #[test]
    fn only_the_busiest_modules_are_kept() {
        let p = sample().modules(2);
        assert_eq!(shape(&p).0, ["go:a", "go:b"]);
        assert_eq!(p.edges.len(), 1, "no call to a module that is not there");
        assert!(p.truncated);
    }

    #[test]
    fn a_module_opens_into_its_definitions() {
        let g = sample();
        let p = g.definitions(&id("go:a"), 200).unwrap();
        let (nodes, edges) = shape(&p);
        assert_eq!(nodes, ["go:a/f", "go:a/g"]);
        assert_eq!(edges, [("go:a/f".into(), "go:a/g".into(), 1)]);
        assert!(!p.truncated);
        assert!(g.definitions(&id("go:a"), 1).unwrap().truncated);
        assert_eq!(g.definitions(&id("go:a/f"), 200), None);
        assert_eq!(g.definitions(&id("go:z"), 200), None);
    }

    #[test]
    fn an_opened_module_is_replaced_by_its_definitions() {
        let g = sample();
        let edge = |a: &str, b: &str, n| (a.to_owned(), b.to_owned(), n);
        let (nodes, edges) = shape(&g.unpacked(300, &[id("go:a")], 50));
        assert_eq!(nodes, ["go:a/f", "go:a/g", "go:b", "go:c"]);
        assert_eq!(
            edges,
            [
                edge("go:a/f", "go:a/g", 1),
                edge("go:a/f", "go:b", 1),
                edge("go:a/g", "go:b", 1),
                edge("go:b", "go:c", 1),
            ]
        );
        // Between two opened modules, a line goes from definition to definition.
        let (_, edges) = shape(&g.unpacked(300, &[id("go:a"), id("go:b")], 50));
        assert!(edges.contains(&edge("go:a/f", "go:b/h", 1)));
        assert!(edges.contains(&edge("go:b/h", "go:c", 1)));
        // Only the busiest definitions; unknown modules and definitions are ignored.
        let (nodes, _) = shape(&g.unpacked(300, &[id("go:a"), id("go:z"), id("go:b/h")], 1));
        assert_eq!(nodes, ["go:a/f", "go:b", "go:c"]);
        assert_eq!(g.unpacked(300, &[], 50), g.modules(300));
        assert_eq!(g.unpacked(2, &[], 50), g.modules(2));
    }

    #[test]
    fn a_node_has_its_callers_and_callees() {
        let g = sample();
        let h = g.show(&id("go:b/h")).unwrap();
        assert_eq!(names(&h.callers), ["f", "g"]);
        assert_eq!(names(&h.callees), ["k"], "and not the undefined one");
        let b = g.show(&id("go:b")).unwrap();
        assert_eq!(
            (names(&b.callers), names(&b.callees)),
            (vec!["a"], vec!["c"])
        );
        assert_eq!(g.show(&id("go:gone/x")), None);
    }

    #[test]
    fn impact_follows_callers_all_the_way_up() {
        let g = sample();
        let found = |r: &ImpactResult| -> Vec<(String, u32, String)> {
            r.affected
                .iter()
                .map(|a| (a.id.to_string(), a.steps, a.via.to_string()))
                .collect()
        };
        let row = |id: &str, steps, via: &str| (id.to_owned(), steps, via.to_owned());
        let k = g.impact(&id("go:c/k"), 10).unwrap();
        assert_eq!(
            found(&k),
            [
                row("go:b/h", 1, "go:c/k"),
                row("go:a/f", 2, "go:b/h"),
                row("go:a/g", 2, "go:b/h"),
            ]
        );
        assert_eq!((k.definitions, k.modules, k.truncated), (3, 2, false));
        // The nearest are kept, the totals stay.
        let one = g.impact(&id("go:c/k"), 1).unwrap();
        assert_eq!(found(&one), [row("go:b/h", 1, "go:c/k")]);
        assert_eq!((one.definitions, one.truncated), (3, true));
        // A module's own definitions are what changes, not what is affected.
        assert_eq!(found(&g.impact(&id("go:a"), 10).unwrap()), []);
        assert_eq!(g.impact(&id("go:b"), 10).unwrap().definitions, 2);
        assert_eq!(g.impact(&id("go:z/z"), 10), None);
    }

    /// Code outside any function runs when its file loads; the module makes those calls.
    #[test]
    fn a_module_can_be_the_caller() {
        let g = graph(
            &["ts:a/f", "ts:a/g", "ts:b/h", "ts:c/k"],
            &[
                ("ts:a", "ts:a/f"),
                ("ts:b", "ts:a/f"),
                ("ts:a/g", "ts:a/f"),
                ("ts:c/k", "ts:b/h"),
            ],
        );
        assert_eq!(
            names(&g.show(&id("ts:a/f")).unwrap().callers),
            ["a", "g", "b"]
        );
        // Next to the modules it calls, the module says what it calls itself.
        let b = g.show(&id("ts:b")).unwrap();
        assert_eq!(names(&b.callees), ["a"]);
        assert_eq!(names(&b.top_level_callees), ["f"]);
        let within = g.show(&id("ts:a")).unwrap();
        assert_eq!(names(&within.top_level_callees), ["f"]);
        let c = g.show(&id("ts:c")).unwrap();
        assert_eq!(names(&c.top_level_callees), Vec::<&str>::new());
        let k = g.show(&id("ts:c/k")).unwrap();
        assert_eq!(names(&k.top_level_callees), Vec::<&str>::new());
        let lines = shape(&g.modules(300)).1;
        assert_eq!(lines[0], ("ts:b".into(), "ts:a".into(), 1));

        let f = g.impact(&id("ts:a/f"), 10).unwrap();
        assert_eq!(
            names_of(&f),
            ["a", "g", "b"],
            "and not k, which calls b's h"
        );
        assert_eq!((f.definitions, f.top_level, f.modules), (1, 2, 2));
        // The changed module is not affected by itself.
        let a = g.impact(&id("ts:a"), 10).unwrap();
        assert_eq!(names_of(&a), ["b"]);
        assert_eq!((a.definitions, a.top_level, a.modules), (0, 1, 1));
    }

    #[test]
    fn an_opened_module_that_makes_calls_is_shown_among_its_definitions() {
        let g = graph(
            &["ts:a/f", "ts:a/g", "ts:b/h"],
            &[("ts:a", "ts:a/f"), ("ts:a", "ts:b/h"), ("ts:a/f", "ts:a/g")],
        );
        let edge = |a: &str, b: &str| (a.to_owned(), b.to_owned(), 1);
        let (nodes, edges) = shape(&g.definitions(&id("ts:a"), 200).unwrap());
        assert_eq!(nodes, ["ts:a", "ts:a/f", "ts:a/g"]);
        assert_eq!(edges, [edge("ts:a", "ts:a/f"), edge("ts:a/f", "ts:a/g")]);
        let (nodes, edges) = shape(&g.unpacked(300, &[id("ts:a")], 50));
        assert_eq!(nodes, ["ts:a", "ts:a/f", "ts:a/g", "ts:b"]);
        assert!(edges.contains(&edge("ts:a", "ts:b")), "{edges:?}");
        // It is not one of the definitions there is a limit on.
        let p = g.definitions(&id("ts:a"), 2).unwrap();
        assert_eq!((p.nodes.len(), p.truncated), (3, false));
        // Without calls of its own it would say nothing.
        let (nodes, _) = shape(&g.definitions(&id("ts:b"), 200).unwrap());
        assert_eq!(nodes, ["ts:b/h"]);
    }

    #[test]
    fn impact_ends_where_calls_go_round() {
        let g = graph(
            &["go:a/f", "go:a/g"],
            &[
                ("go:a/f", "go:a/g"),
                ("go:a/g", "go:a/f"),
                ("go:a/f", "go:a/f"),
            ],
        );
        let r = g.impact(&id("go:a/f"), 10).unwrap();
        assert_eq!(names_of(&r), ["g"]);
    }

    fn names_of(r: &ImpactResult) -> Vec<&str> {
        r.affected.iter().map(|a| a.name.as_str()).collect()
    }

    #[test]
    fn search_ignores_case_and_says_when_there_is_more() {
        let g = graph(&["go:shop/NewCart", "go:cart/add", "go:shop/pay"], &[]);
        let found = |q, n| {
            let r = g.search(q, n);
            let ids: Vec<String> = r.matches.iter().map(|n| n.id.to_string()).collect();
            (ids, r.truncated)
        };
        let all = vec![
            "go:cart".into(),
            "go:cart/add".into(),
            "go:shop/NewCart".into(),
        ];
        assert_eq!(found("CART", 3), (all, false));
        assert_eq!(found("cart", 1), (vec!["go:cart".into()], true));
        assert_eq!(found("nothing", 9), (vec![], false));
    }

    #[test]
    fn the_first_of_two_definitions_wins() {
        let g = Graph::new(vec![node("go:a/f", 9), node("go:a/f", 2)], []);
        let line = |s: &str| g.node(&id(s)).unwrap().loc.as_ref().unwrap().line;
        assert_eq!((line("go:a/f"), line("go:a")), (2, 2));
        assert_eq!(g.node(&id("go:a")).unwrap().members, Some(1));
    }

    #[test]
    fn a_payload_stays_within_its_limits() {
        // 110 functions that all call each other: 11,990 calls.
        let names: Vec<String> = (0..110).map(|i| format!("go:a/f{i}")).collect();
        let ids: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut calls = Vec::new();
        for a in &ids {
            calls.extend(ids.iter().map(|b| (*a, *b)));
        }
        let p = graph(&ids, &calls).definitions(&id("go:a"), 9_999).unwrap();
        assert_eq!((p.nodes.len(), p.edges.len()), (110, MAX_EDGES));
        assert!(p.truncated);
        let many: Vec<String> = (0..MAX_NODES + 1).map(|i| format!("go:m{i}")).collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        assert_eq!(graph(&many, &[]).modules(9_999).nodes.len(), MAX_NODES);
    }
}
