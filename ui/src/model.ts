// The canvas graph: API payloads as a graphology graph. Pure functions,
// tested without a browser.

import Graph from 'graphology';
import type { GNode, Payload } from './types';

export interface NodeAttrs {
  label: string;
  x: number;
  y: number;
  size: number;
  color: string;
}

export interface EdgeAttrs {
  size: number;
  color: string;
}

export type CanvasGraph = Graph<NodeAttrs, EdgeAttrs>;

/** A new, empty canvas graph.
 *  Example: `newGraph().order` is 0. */
export function newGraph(): CanvasGraph {
  return new Graph<NodeAttrs, EdgeAttrs>({ type: 'directed' });
}

/** Whether a node is a module (a namespace, file or package).
 *  Example: `isModule({ id: 'go:.//main', kind: 'namespace', name: 'main' })` is `true`. */
export function isModule(n: GNode): boolean {
  return n.kind === 'namespace';
}

/** The ID of the module a node belongs to; a module's own ID for a module.
 *  Example: `moduleOf('clj:.//shop.core/checkout')` is `'clj:.//shop.core'`. */
export function moduleOf(id: string): string {
  const name = id.indexOf('//') + 2;
  const slash = id.indexOf('/', name);
  return slash < 0 ? id : id.slice(0, slash);
}

/** Replaces what is on the canvas: modules and functions with the calls
 *  between them. Everything else in the payload is left out.
 *  Example: `fill(g, { nodes: [a, b], edges: [a→b], truncated: false })` gives 2 nodes and 1 edge. */
export function fill(g: CanvasGraph, p: Payload, random: () => number = Math.random): void {
  g.clear();
  for (const n of p.nodes) {
    if (!isModule(n) && n.kind !== 'symbol') continue;
    g.mergeNode(n.id, {
      label: n.name,
      x: random() * 10,
      y: random() * 10,
      size: isModule(n) ? Math.min(5 + 1.5 * Math.log2(1 + (n.members ?? 0)), 20) : 5,
      color: isModule(n) ? '#2171b5' : '#238b45',
    });
  }
  for (const e of p.edges) {
    if (e.kind !== 'calls' || e.from === e.to || !g.hasNode(e.from) || !g.hasNode(e.to)) continue;
    g.mergeDirectedEdge(e.from, e.to, { size: Math.min(1 + Math.log2(e.count ?? 1) / 2, 4), color: '#bdbdbd' });
  }
}
