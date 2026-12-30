// JSON shapes from the API. The Rust types in aldente-model are the source
// of truth; `aldente schema <name>` prints them.

export interface Loc {
  file: string;
  line: number;
}

export interface GNode {
  id: string;
  kind: 'module' | 'definition';
  name: string;
  lang: string;
  /** The module a definition is in. */
  module?: string;
  loc?: Loc;
  doc?: string;
  signature?: string;
  /** Modules: how many definitions they hold. */
  members?: number;
}

export interface GEdge {
  from: string;
  to: string;
  /** Between modules: how many pairs of definitions call each other. */
  count: number;
}

export interface Payload {
  nodes: GNode[];
  edges: GEdge[];
  truncated: boolean;
}

export interface Neighbor {
  id: string;
  name: string;
}

export interface ShowResult {
  node: GNode;
  callers: Neighbor[];
  callees: Neighbor[];
  /** Modules: the functions called outside any function. */
  top_level_callees: Neighbor[];
}

/** A function that a change could affect; or a module, for its code outside any function. */
export interface Affected extends Neighbor {
  /** How many calls away from the change. */
  steps: number;
  /** What it calls that is one step closer to the change. */
  via: string;
}

export interface Impact {
  node: GNode;
  /** The nearest first. */
  affected: Affected[];
  definitions: number;
  /** Modules with affected code outside any function. */
  top_level: number;
  modules: number;
  truncated: boolean;
}

export interface FindResult {
  matches: GNode[];
}

export interface Envelope<T> {
  ok: boolean;
  data: T | null;
  error: { code: string; message: string } | null;
}
