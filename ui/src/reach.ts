// What on the canvas is linked to something: what a click highlights and
// focus keeps.

import { moduleOf, type CanvasGraph } from './model';
import type { ShowResult } from './types';

export interface Reach {
  /** What stands for the thing itself: its node, its module's, or a ring and all in it. */
  self: ReadonlySet<string>;
  callers: ReadonlySet<string>;
  callees: ReadonlySet<string>;
  /** Edges: calls to it, calls it makes, and calls inside a module opened in place. */
  lines: ReadonlyMap<string, 'in' | 'out' | 'within'>;
}

/** Finds `d`, its direct callers and its direct callees on the canvas.
 *  Example: on the map, `reach(g, d)` for a function in a closed module has
 *  that module as `self`, and as `callers` the modules that call the function. */
export function reach(g: CanvasGraph, d: ShowResult | null): Reach {
  const [self, callers, callees] = [new Set<string>(), new Set<string>(), new Set<string>()];
  const lines = new Map<string, 'in' | 'out' | 'within'>();
  const found = { self, callers, callees, lines };
  if (!d) return found;
  const { id } = d.node;
  const module = moduleOf(id);

  if (!g.hasNode(id) && id !== module) {
    // The module's lines are for all its functions, so this one's own calls decide.
    if (!g.hasNode(module)) return found;
    self.add(module);
    const link = (other: string, far: Set<string>, way: 'in' | 'out') => {
      const end = g.hasNode(other) ? other : moduleOf(other);
      const line = g.hasNode(end) ? (way === 'in' ? g.edge(end, module) : g.edge(module, end)) : undefined;
      if (end === module || line === undefined) return;
      far.add(end);
      lines.set(line, way);
    };
    for (const c of d.callers) link(c.id, callers, 'in');
    for (const c of d.callees) link(c.id, callees, 'out');
    return found;
  }

  if (g.hasNode(id)) self.add(id);
  else if (g.getAttribute('rings').some((r) => r.id === id)) {
    self.add(id);
    for (const n of g.filterNodes((n) => moduleOf(n) === id)) self.add(n);
  }
  for (const n of self) {
    if (!g.hasNode(n)) continue;
    g.forEachInEdge(n, (line, _a, from) => {
      lines.set(line, self.has(from) ? 'within' : 'in');
      if (!self.has(from)) callers.add(from);
    });
    g.forEachOutEdge(n, (line, _a, _from, to) => {
      lines.set(line, self.has(to) ? 'within' : 'out');
      if (!self.has(to)) callees.add(to);
    });
  }
  return found;
}

/** Whether a node or ring is part of it.
 *  Example: `includes(reach(g, d), d.node.id)` is `true` if it is on the canvas. */
export function includes(r: Reach, id: string): boolean {
  return r.self.has(id) || r.callers.has(id) || r.callees.has(id);
}
