// JSON shapes from the API. The Rust types in aldente-model are the source
// of truth; `aldente schema <name>` prints them.

export interface Loc {
  file: string;
  line: number;
}

export interface GNode {
  id: string;
  kind: string;
  name: string;
  /** The module a function is in. */
  namespace?: string;
  langs?: string[];
  loc?: Loc;
  doc?: string;
  signature?: string;
  /** Modules: how many definitions they hold. */
  members?: number;
}

export interface GEdge {
  from: string;
  to: string;
  kind: string;
  count?: number;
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
}

export interface FindResult {
  matches: GNode[];
}

export interface Envelope<T> {
  ok: boolean;
  data: T | null;
  error: { code: string; message: string } | null;
}
