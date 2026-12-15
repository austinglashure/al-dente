// Whether a workspace step changed what is on screen, so undo only records
// steps that did something (opening what is already open records nothing).

/** The parts of a workspace snapshot that a step can change. */
export interface Keyed {
  graph: { nodes: { key: string; attributes?: object }[]; edges: { key?: string; source: string; target: string }[] };
  expansions: Map<string, unknown>;
  extra: unknown;
}

/** A string that differs exactly when what is on screen differs: the nodes
 *  (and which are pinned), the edges, the expansions and the app state
 *  outside the graph. Positions are left out, since layout moves nodes
 *  after a step without the step having done anything more; functions in
 *  the app state (breadcrumb loaders) are dropped by `JSON.stringify`.
 *  Example: two snapshots that differ only in node positions give the same key. */
export function viewKey(s: Keyed): string {
  const pinned = (a?: object) => (a as { pinned?: unknown } | undefined)?.pinned === true;
  const nodes = s.graph.nodes.map((n) => `${n.key}${pinned(n.attributes) ? '*' : ''}`).sort();
  const edges = s.graph.edges.map((e) => e.key ?? `${e.source}->${e.target}`).sort();
  const expansions = [...s.expansions].sort(([a], [b]) => a.localeCompare(b));
  return JSON.stringify([nodes, edges, expansions, s.extra]);
}
