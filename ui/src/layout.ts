// Runs the force layout in a worker.

import { fill, newGraph, positions, type Positions } from './model';
import type { LayoutRequest, LayoutResponse } from './layout.worker';
import type { Payload } from './types';

/** Finds a place for every node.
 *  Example: `(await layout(payload)).get('go:main')` is `{ x: 1.5, y: 7 }`. */
export function layout(p: Payload): Promise<Positions> {
  const g = newGraph();
  fill(g, p);
  const req: LayoutRequest = {
    nodes: [...positions(g)].map(([id, at]) => ({ id, ...at })),
    edges: g.mapEdges((_k, _a, from, to) => [from, to] as [string, string]),
    iterations: 200,
  };
  const worker = new Worker(new URL('./layout.worker.ts', import.meta.url), { type: 'module' });
  return new Promise<Positions>((resolve, reject) => {
    worker.onmessage = (ev: MessageEvent<LayoutResponse>) => resolve(new Map(Object.entries(ev.data)));
    worker.onerror = () => reject(new Error('the map could not be laid out'));
    worker.postMessage(req);
  }).finally(() => worker.terminate());
}
