// What on the canvas is linked to something: what focus keeps.

import { moduleOf, type CanvasGraph } from './model';
import { lineBetween, ringLine } from './ringCalls';
import type { ShowResult } from './types';

export interface Reach {
  /** What stands for the thing itself: its node, its module's, or a ring and all in it. */
  self: ReadonlySet<string>;
  /** Nodes, or rings for modules that make the call themselves. */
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
  const rings = g.getAttribute('rings');

  if (!g.hasNode(id) && id !== module) {
    // The module's lines are for all its functions, so this one's own calls decide.
    if (!g.hasNode(module)) return found;
    self.add(module);
    const link = (other: string, far: Set<string>, way: 'in' | 'out') => {
      const end = g.hasNode(other) ? other : moduleOf(other);
      const line = way === 'in' ? lineBetween(g, end, module) : lineBetween(g, module, end);
      if (end === module || line === undefined) return;
      far.add(end);
      lines.set(line, way);
    };
    for (const c of d.callers) link(c.id, callers, 'in');
    for (const c of d.callees) link(c.id, callees, 'out');
    return found;
  }

  if (g.hasNode(id)) self.add(id);
  else if (rings.some((r) => r.id === id)) {
    self.add(id);
    for (const n of g.filterNodes((n) => moduleOf(n) === id)) self.add(n);
  }
  for (const ring of rings) {
    for (const { to } of ring.calls ?? []) {
      const [starts, ends] = [self.has(ring.id), self.has(to)];
      if (!starts && !ends) continue;
      lines.set(ringLine(ring.id, to), starts && ends ? 'within' : starts ? 'out' : 'in');
      if (!starts) callers.add(ring.id);
      if (!ends) callees.add(to);
    }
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
