// What is drawn under the nodes: the circles around modules opened in place,
// below the lines, and the halos of callers and callees, above them.

import type Sigma from 'sigma';
import { moduleOf, type CanvasGraph, type EdgeAttrs, type NodeAttrs } from './model';
import type { Reach } from './reach';

/** Lines and halos of what calls the thing in focus, and of what it calls. The
 *  headings in the right panel have the same colours, in `styles.css`. */
export const CALLER = '#d95f02';
export const CALLEE = '#08519c';
const HALO = 3;

type Canvas = Sigma<NodeAttrs, EdgeAttrs>;

/** Empties a layer, as large as the map, and returns what draws on it. */
function clean(sigma: Canvas, canvas: HTMLCanvasElement): CanvasRenderingContext2D | null {
  const { width, height } = sigma.getDimensions();
  const ratio = window.devicePixelRatio || 1;
  // Setting the size clears it too.
  canvas.width = width * ratio;
  canvas.height = height * ratio;
  const context = canvas.getContext('2d');
  context?.scale(ratio, ratio);
  return context;
}

function circle(context: CanvasRenderingContext2D, at: { x: number; y: number }, r: number): void {
  context.beginPath();
  context.arc(at.x, at.y, r, 0, 2 * Math.PI);
}

/** Draws the circles around modules opened in place.
 *  Example: `sigma.on('beforeRender', () => drawRings(sigma, graph, canvas, null, () => false))`. */
export function drawRings(sigma: Canvas, graph: CanvasGraph, canvas: HTMLCanvasElement, marked: string | null, faded: (id: string) => boolean): void {
  const context = clean(sigma, canvas);
  if (!context) return;
  context.textAlign = 'center';
  context.font = `12px ${sigma.getSetting('labelFont')}`;
  for (const ring of graph.getAttribute('rings')) {
    const at = sigma.graphToViewport(ring);
    const edge = sigma.graphToViewport({ x: ring.x + ring.r, y: ring.y });
    const radius = Math.hypot(edge.x - at.x, edge.y - at.y);
    const out = faded(ring.id) && !graph.someNode((id) => moduleOf(id) === ring.id && !faded(id));
    circle(context, at, radius);
    context.fillStyle = out ? '#00000005' : '#2171b50f';
    context.fill();
    context.lineWidth = ring.id === marked ? 2 : 1;
    context.strokeStyle = ring.id === marked ? '#08519c' : out ? '#dddddd' : '#2171b566';
    context.stroke();
    context.fillStyle = out ? '#aaaaaa' : '#08519c';
    context.fillText(ring.label, at.x, at.y - radius - 14);
  }
}

/** Draws the halos of callers and callees of what is in focus, if anything is.
 *  Example: `sigma.on('beforeRender', () => drawHalos(sigma, graph, canvas, focus))`. */
export function drawHalos(sigma: Canvas, graph: CanvasGraph, canvas: HTMLCanvasElement, focus: Reach | null): void {
  const context = clean(sigma, canvas);
  if (!context || !focus) return;
  // One that both calls and is called gets both halos, one around the other.
  const halo = (id: string, color: string, wider: number) => {
    const a = graph.getNodeAttributes(id);
    circle(context, sigma.graphToViewport(a), sigma.scaleSize(a.size) + HALO + wider);
    context.fillStyle = color;
    context.fill();
  };
  for (const id of focus.callers) halo(id, CALLER, focus.callees.has(id) ? HALO : 0);
  for (const id of focus.callees) halo(id, CALLEE, 0);
}
