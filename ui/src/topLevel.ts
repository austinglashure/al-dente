// A file's code outside any function. The API has the file's module as the
// caller; where the module is opened, a node among its functions stands for it.

import { isModule, moduleOf, topLevelOf } from './model';
import type { GNode, Payload } from './types';

export const TOP_LEVEL = 'top-level code';

/** The ID the API knows something on the canvas by.
 *  Example: `nodeFor('go:main/')` is `'go:main'`. */
export const nodeFor = (id: string): string => (id === topLevelOf(moduleOf(id)) ? moduleOf(id) : id);

/** A payload for the canvas, on which the `opened` modules in it are their top-level code.
 *  Example: `withTopLevel(p, ['go:main'])` has `go:main/` where `p` has `go:main`. */
export function withTopLevel(p: Payload, opened: string[]): Payload {
  const canvasId = (id: string) => (opened.includes(id) ? topLevelOf(id) : id);
  const node = (n: GNode): GNode => (opened.includes(n.id) ? { ...n, id: topLevelOf(n.id), name: TOP_LEVEL, members: 0 } : n);
  return { ...p, nodes: p.nodes.map(node), edges: p.edges.map((e) => ({ ...e, from: canvasId(e.from), to: canvasId(e.to) })) };
}

/** The functions in what the API has for a module.
 *  Example: the outline in the tree lists `functionsIn(payload)`. */
export const functionsIn = (p: Payload): GNode[] => p.nodes.filter((n) => !isModule(n));
