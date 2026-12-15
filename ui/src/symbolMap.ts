// The Symbols overview: the busiest functions and vars in the repository.

import type { Payload } from './types';

/** The symbol level without its containers: the server's symbol payload also
 *  carries units, namespaces and libraries (with `contains` and `provides`
 *  edges), which the Symbols overview leaves out.
 *  Example: unit `a` › namespace `a.x` › symbol `a.x/f` → `map` gives just
 *  `a.x/f`, `map` and the call between them. */
export function symbolsOnly(p: Payload): Payload {
  const nodes = p.nodes.filter((n) => n.kind === 'symbol' || n.kind === 'external');
  const kept = new Set(nodes.map((n) => n.id));
  return { ...p, nodes, edges: p.edges.filter((e) => kept.has(e.from) && kept.has(e.to)) };
}
