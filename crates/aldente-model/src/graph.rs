//! Nodes, calls, and the `data` shapes of the API's answers.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::id::NodeId;
use crate::path::RepoPath;

/// What a node is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum NodeKind {
    /// A namespace, package or file, whichever the language has.
    Module,
    /// A function, method, class or other named thing in a module.
    Definition,
}

/// Where something is defined. Lines are 1-based.
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
pub struct Location {
    pub file: RepoPath,
    pub line: u32,
    /// Left out when Leña does not say: its Tree-sitter adapter up to 0.3.0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_line: Option<u32>,
}

/// A module or a definition. Optional fields are left out when unknown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Node {
    pub id: NodeId,
    pub kind: NodeKind,
    /// With its class or type in front, e.g. `Cart.add`.
    pub name: String,
    /// The language, as Leña names it.
    pub lang: String,
    /// The name of the module a definition is in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub module: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loc: Option<Location>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    /// Modules: how many definitions they hold.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub members: Option<u64>,
}

impl Node {
    /// The node an ID names, with nothing else known about it.
    ///
    /// Example: `Node::new(id)` for `go:main/run` has name `run`, module `main`.
    pub fn new(id: NodeId) -> Node {
        let module = id.is_module();
        Node {
            kind: if module {
                NodeKind::Module
            } else {
                NodeKind::Definition
            },
            name: id.name().to_owned(),
            lang: id.lang().to_owned(),
            module: (!module).then(|| id.module_name().to_owned()),
            loc: None,
            doc: None,
            signature: None,
            members: None,
            id,
        }
    }
}

/// `from` calls `to`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Edge {
    pub from: NodeId,
    pub to: NodeId,
    /// Between modules: how many pairs of their definitions call each other
    /// this way. Between definitions: 1.
    pub count: u64,
}

/// Part of the graph, for the canvas. Both lists are sorted.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct GraphPayload {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    /// Whether nodes or calls were left out to keep it readable.
    pub truncated: bool,
}

/// A caller or callee.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Neighbor {
    pub id: NodeId,
    pub name: String,
}

/// One node with its direct callers and callees, sorted by ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ShowResult {
    pub node: Node,
    pub callers: Vec<Neighbor>,
    pub callees: Vec<Neighbor>,
    /// For a module, the definitions it calls outside any definition; else empty.
    pub top_level_callees: Vec<Neighbor>,
}

/// A definition that a change could affect; or a module, for its code outside
/// any definition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Affected {
    pub id: NodeId,
    pub name: String,
    /// How many calls away from the change: 1 for a direct caller.
    pub steps: u32,
    /// What it calls that is one step closer to the change.
    pub via: NodeId,
}

/// Everything that calls a definition, or anything in a module, directly or
/// through others, as far as the recorded calls tell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ImpactResult {
    pub node: Node,
    /// The nearest first, then by ID.
    pub affected: Vec<Affected>,
    /// How many definitions there are in all.
    pub definitions: usize,
    /// How many modules have affected code outside any definition.
    pub top_level: usize,
    /// How many modules all of these are in.
    pub modules: usize,
    /// Whether `affected` leaves out the furthest.
    pub truncated: bool,
}

/// Search matches, sorted by ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FindResult {
    pub matches: Vec<Node>,
    /// Whether more matched than the limit.
    pub truncated: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn unknown_fields_are_left_out() {
        let node = Node::new("go:main/run".parse().unwrap());
        assert_eq!(
            serde_json::to_value(&node).unwrap(),
            json!({"id": "go:main/run", "kind": "definition", "name": "run", "lang": "go", "module": "main"})
        );
        let module = Node::new("go:main".parse().unwrap());
        assert_eq!((module.kind, module.module), (NodeKind::Module, None));
    }
}
