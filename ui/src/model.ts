// The canvas graph: API payloads as a graphology graph. Pure functions,
// tested without a browser.

import Graph from 'graphology';
import { LINE } from './look';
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

/** A call that a module makes outside any function. */
export interface RingCall {
  to: string;
  /** Between modules: how many functions it calls there. */
  count: number;
}

/** The circle around a module that is opened in place. */
export interface Ring {
  id: string;
  label: string;
  x: number;
  y: number;
  r: number;
  calls?: RingCall[];
}

export interface GraphAttrs {
  rings: Ring[];
  /** What the canvas is scaled to; null for all that is on it. */
  frame: { x: [number, number]; y: [number, number] } | null;
}

export type CanvasGraph = Graph<NodeAttrs, EdgeAttrs, GraphAttrs>;

/** A new, empty canvas graph.
 *  Example: `newGraph().order` is 0. */
export function newGraph(): CanvasGraph {
  const g = new Graph<NodeAttrs, EdgeAttrs, GraphAttrs>({ type: 'directed' });
  g.replaceAttributes({ rings: [], frame: null });
  return g;
}

/** Whether a node is a module (a namespace, file or package).
 *  Example: `isModule({ id: 'go:main', kind: 'module', name: 'main', lang: 'go' })` is `true`. */
export function isModule(n: GNode): boolean {
  return n.kind === 'module';
}

/** The ID of the module a node belongs to; a module's own ID for a module.
 *  Example: `moduleOf('clojure:shop.core/checkout')` is `'clojure:shop.core'`. */
export function moduleOf(id: string): string {
  const slash = id.indexOf('/');
  return slash < 0 ? id : id.slice(0, slash);
}

/** What to mark for what is selected: itself, or else its module (a node, or the ring around it), or null if neither is there.
 *  Example: on the map of all modules, `markFor(g, 'go:main/run')` is `'go:main'`. */
export function markFor(g: CanvasGraph, selected: string | null): string | null {
  if (selected === null) return null;
  return [selected, moduleOf(selected)].find((id) => g.hasNode(id) || g.getAttribute('rings').some((r) => r.id === id)) ?? null;
}

/** Where nodes are on the canvas, by ID. */
export type Positions = Map<string, { x: number; y: number }>;

/** Where every node is now, for `fill` later.
 *  Example: `positions(g).get('go:main')` is `{ x: 1.5, y: 7 }`. */
export function positions(g: CanvasGraph): Positions {
  return new Map(g.mapNodes((id, { x, y }) => [id, { x, y }]));
}

/** How thick a line for `count` calls is.
 *  Example: `lineSize(1)` is 1. */
export const lineSize = (count: number): number => Math.min(1 + Math.log2(count) / 2, 4);

/** Replaces what is on the canvas: modules or functions with the calls
 *  between them. Nodes missing from `at` get a random position.
 *  Example: `fill(g, { nodes: [a, b], edges: [a→b], truncated: false })` gives 2 nodes and 1 edge. */
export function fill(g: CanvasGraph, p: Payload, at: Positions = new Map()): void {
  g.clear();
  g.replaceAttributes({ rings: [], frame: null });
  for (const n of p.nodes) {
    g.mergeNode(n.id, {
      label: n.name,
      x: Math.random() * 10,
      y: Math.random() * 10,
      ...at.get(n.id),
      size: isModule(n) ? Math.min(5 + 1.5 * Math.log2(1 + (n.members ?? 0)), 20) : 5,
      color: isModule(n) ? '#2171b5' : '#238b45',
    });
  }
  for (const e of p.edges) {
    g.mergeDirectedEdge(e.from, e.to, { size: lineSize(e.count), color: LINE });
  }
}
