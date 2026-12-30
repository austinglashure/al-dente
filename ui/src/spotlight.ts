// What stays bright on the canvas while the rest fades: what focus or impact
// is about, in the colours that say how.

import { moduleOf, type CanvasGraph } from './model';
import { reach } from './reach';
import { lineBetween } from './ringCalls';
import type { Impact, ShowResult } from './types';

export interface Spotlight {
  /** Nodes and rings that do not fade. */
  lit: ReadonlySet<string>;
  /** Nodes, and borders of rings, in another colour than their own. */
  fills: ReadonlyMap<string, string>;
  /** Circles around nodes, from the inside out; a ring's border has the first colour. */
  halos: ReadonlyMap<string, string[]>;
  /** Edges that do not fade. */
  lines: ReadonlyMap<string, string>;
}

/** What calls the thing in focus, and what it calls. The headings in the
 *  right panel have the same colours, in `styles.css`, and so do the steps. */
const CALLER = '#d95f02';
const CALLEE = '#08519c';
const LINES = { in: CALLER, out: CALLEE, within: CALLEE };
/** What could be affected, by how many steps away it is; the last is for all beyond. */
export const STEPS = ['#a63603', '#e6550d', '#fd8d3c', '#fdbe85'] as const;
/** What the change is in. */
const CHANGED = '#54278f';

/** Lights a node with its direct callers and callees; null if it is not on the canvas.
 *  Example: `onReach(graph, d)?.halos.get('go:main')`. */
export function onReach(g: CanvasGraph, d: ShowResult | null): Spotlight | null {
  const { self, callers, callees, lines } = reach(g, d);
  if (self.size === 0) return null;
  const halos = new Map([...callees].map((id) => [id, [CALLEE]]));
  for (const id of callers) halos.set(id, [...(halos.get(id) ?? []), CALLER]);
  return { lit: new Set([...self, ...callers, ...callees]), fills: new Map(), halos, lines: new Map([...lines].map(([line, way]) => [line, LINES[way]])) };
}

/** Lights a change and all it could affect, the nearer the darker; null if
 *  none of it is on the canvas. A module that is closed has the shade of the
 *  nearest function in it.
 *  Example: `onImpact(graph, impact)?.fills.get('go:main')` is `STEPS[0]` if it calls it directly. */
export function onImpact(g: CanvasGraph, impact: Impact | null): Spotlight | null {
  if (!impact) return null;
  const [lit, fills, lines] = [new Set<string>(), new Map<string, string>(), new Map<string, string>()];
  const rings = new Set(g.getAttribute('rings').map((r) => r.id));
  /** What stands for a function, or a module itself, on the canvas. */
  const shown = (id: string) => (rings.has(id) ? id : [id, moduleOf(id)].find((i) => g.hasNode(i)));

  const { id } = impact.node;
  const own = g.filterNodes((n) => n !== id && moduleOf(n) === id);
  const changed = own.length > 0 ? [id, ...own] : [shown(id)];
  for (const c of changed) {
    if (c === undefined) continue;
    lit.add(c);
    fills.set(c, CHANGED);
  }
  // The nearest come first, so the first shade is the one to keep.
  for (const { id, steps, via } of impact.affected) {
    const [from, to] = [shown(id), shown(via)];
    if (from === undefined) continue;
    const shade = STEPS[Math.min(steps, STEPS.length) - 1] ?? STEPS[0];
    lit.add(from);
    if (!fills.has(from)) fills.set(from, shade);
    const line = to === undefined || to === from ? undefined : lineBetween(g, from, to);
    if (line !== undefined && !lines.has(line)) lines.set(line, shade);
  }
  return lit.size > 0 ? { lit, fills, halos: new Map(), lines } : null;
}
