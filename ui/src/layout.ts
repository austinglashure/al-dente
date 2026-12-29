// Runs the force layout in a worker and applies the positions.

import type { CanvasGraph } from './model';
import type { LayoutRequest, LayoutResponse } from './layout.worker';

let worker: Worker | null = null;

/** Lays out `g`, then calls `done`. A layout still running is dropped.
 *  Example: `layout(graph, () => sigma.refresh())`. */
export function layout(g: CanvasGraph, done: () => void): void {
  worker?.terminate();
  worker = new Worker(new URL('./layout.worker.ts', import.meta.url), { type: 'module' });
  const req: LayoutRequest = {
    nodes: g.mapNodes((id, a) => ({ id, x: a.x, y: a.y, fixed: false })),
    edges: g.mapEdges((_k, _a, from, to) => [from, to] as [string, string]),
    iterations: 200,
  };
  worker.onmessage = (ev: MessageEvent<LayoutResponse>) => {
    const at = ev.data;
    g.updateEachNodeAttributes((id, a) => (at[id] ? { ...a, x: at[id].x, y: at[id].y } : a), { attributes: ['x', 'y'] });
    worker?.terminate();
    worker = null;
    done();
  };
  worker.postMessage(req);
}
