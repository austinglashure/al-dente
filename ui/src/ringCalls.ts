// The calls a file makes outside any function. Where the file is opened in
// place its circle stands for it, so their lines start at the circle's border.

import { isModule, type CanvasGraph, type RingCall } from './model';
import type { GNode, Payload } from './types';

interface Spot {
  x: number;
  y: number;
}

/** The functions in what the API has for a module, which can have the module itself.
 *  Example: the outline in the tree lists `functionsIn(payload)`. */
export const functionsIn = (p: Payload): GNode[] => p.nodes.filter((n) => !isModule(n));

/** What is drawn as nodes and the lines between them: not the modules `opened`.
 *  Example: `withoutOpened(p, ['go:main'])` has the functions of `go:main`, but not it. */
export function withoutOpened(p: Payload, opened: string[]): Payload {
  return { ...p, nodes: p.nodes.filter((n) => !opened.includes(n.id)), edges: p.edges.filter((e) => !opened.includes(e.from)) };
}

/** The calls an opened module makes itself.
 *  Example: `callsOf(p, 'go:main')` is `[{ to: 'go:main/run', count: 1 }]`. */
export const callsOf = (p: Payload, module: string): RingCall[] => p.edges.filter((e) => e.from === module).map(({ to, count }) => ({ to, count }));

/** What a line from a ring is known by; no edge has a space in its key.
 *  Example: `ringLine('go:main', 'go:api')`. */
export const ringLine = (ring: string, to: string): string => `${ring} ${to}`;

/** The key of the line between two things on the canvas, nodes or a ring and a node, if there is one.
 *  Example: `lineBetween(g, 'go:main', 'go:api')`. */
export function lineBetween(g: CanvasGraph, from: string, to: string): string | undefined {
  if (g.hasNode(from)) return g.hasNode(to) ? g.edge(from, to) : undefined;
  const ring = g.getAttribute('rings').find((r) => r.id === from);
  return ring?.calls?.some((c) => c.to === to) ? ringLine(from, to) : undefined;
}

/** Where on a ring's border a line to `to` starts: at the closest point, or
 *  `least` away along the border if `to` is closer to it than that.
 *  Example: `lineFrom({ x: 0, y: 0, r: 100 }, { x: 300, y: 0 }, 30)` is `{ x: 100, y: 0 }`. */
export function lineFrom({ x, y, r }: Spot & { r: number }, to: Spot, least: number): Spot {
  const near = Math.abs(Math.hypot(to.x - x, to.y - y) - r) < least;
  const along = near && r > 0 ? 2 * Math.asin(Math.min(least / (2 * r), 1)) : 0;
  const angle = Math.atan2(to.y - y, to.x - x) - along;
  return { x: x + Math.cos(angle) * r, y: y + Math.sin(angle) * r };
}
