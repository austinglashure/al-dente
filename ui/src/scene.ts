// What is on the canvas for a view: the nodes, where they go, and the rings.

import { isModule, moduleOf, type CanvasGraph, type GraphAttrs, type Positions } from './model';
import { callsOf, withoutOpened } from './ringCalls';
import type { GNode, Payload } from './types';
import { unpack } from './unpack';

export interface Scene extends GraphAttrs {
  payload: Payload;
  at: Positions;
}

/** Places a map on which the modules `opened` are replaced by functions. The
 *  calls such a module makes itself go with its ring, which
 *  says so when it does not hold all functions.
 *  Example: 50 of the 120 functions of `till` are in a ring labelled `till (50 of 120)`. */
export function withRings(base: Positions, payload: Payload, opened: GNode[]): Omit<Scene, 'frame'> {
  const members = new Map<string, string[]>(opened.map((o) => [o.id, []]));
  for (const n of payload.nodes) if (!isModule(n)) members.get(moduleOf(n.id))?.push(n.id);
  const { at, rings } = unpack(
    base,
    [...members].map(([id, ids]) => ({ id, members: ids })),
    payload.edges.map((e) => [e.from, e.to]),
  );
  const label = (id: string) => {
    const name = id.slice(id.indexOf(':') + 1);
    const [shown, all] = [members.get(id)?.length ?? 0, opened.find((o) => o.id === id)?.members ?? 0];
    return shown < all ? `${name} (${shown} of ${all})` : name;
  };
  return { payload: withoutOpened(payload, [...members.keys()]), at, rings: rings.map((r) => ({ ...r, label: label(r.id), calls: callsOf(payload, r.id) })) };
}

/** Where nodes set out from on their way to `to`: where they are, or where
 *  their module is, so functions come out of it and it returns to its ring.
 *  Example: with `go:a` on the canvas at (1, 2), `go:a/f` starts at (1, 2). */
export function startingAt(g: CanvasGraph, to: Positions): Positions {
  const rings = new Map(g.getAttribute('rings').map((r) => [r.id, r]));
  const now = (id: string) => (g.hasNode(id) ? g.getNodeAttributes(id) : rings.get(id));
  return new Map(
    [...to].map(([id, target]) => {
      const { x, y } = now(id) ?? now(moduleOf(id)) ?? target;
      return [id, { x, y }];
    }),
  );
}
