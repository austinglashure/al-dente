// What is drawn under the nodes: the circles around modules opened in place,
// below the lines, and the halos of callers and callees, above them.

import type Sigma from 'sigma';
import { lineColor, LINE, type Look } from './look';
import { lineSize, moduleOf, type CanvasGraph, type EdgeAttrs, type NodeAttrs } from './model';
import { lineFrom, ringLine } from './ringCalls';
import type { Spotlight } from './spotlight';

const HALO = 3;
/** The length of the line to a function on the border, in pixels. */
const SHORTEST = 28;
/** Of an arrow's head, in pixels. */
const HEAD = 7;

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

/** Draws a line that ends in an arrow at the border of what is at `to`. */
function arrow(context: CanvasRenderingContext2D, from: { x: number; y: number }, to: { x: number; y: number; size: number }, width: number, color: string): void {
  const angle = Math.atan2(to.y - from.y, to.x - from.x);
  const length = Math.hypot(to.x - from.x, to.y - from.y) - to.size;
  if (length <= 0) return;
  const at = (along: number, aside = 0) => [from.x + Math.cos(angle) * along - Math.sin(angle) * aside, from.y + Math.sin(angle) * along + Math.cos(angle) * aside] as const;
  const neck = Math.max(length - HEAD, 0);
  context.beginPath();
  context.moveTo(from.x, from.y);
  context.lineTo(...at(neck));
  context.lineWidth = width;
  context.strokeStyle = color;
  context.stroke();
  context.beginPath();
  context.moveTo(...at(length));
  context.lineTo(...at(neck, HEAD / 2));
  context.lineTo(...at(neck, -HEAD / 2));
  context.fillStyle = color;
  context.fill();
}

/** Draws the circles around modules opened in place, and the calls those
 *  modules make outside any function.
 *  Example: `sigma.on('beforeRender', () => drawRings(sigma, graph, canvas, look, () => false))`. */
export function drawRings(sigma: Canvas, graph: CanvasGraph, canvas: HTMLCanvasElement, look: Look, faded: (id: string) => boolean): void {
  const { marked, light } = look;
  const context = clean(sigma, canvas);
  if (!context) return;
  context.textAlign = 'center';
  context.font = `12px ${sigma.getSetting('labelFont')}`;
  const rings = graph.getAttribute('rings').map((ring) => {
    const at = sigma.graphToViewport(ring);
    const edge = sigma.graphToViewport({ x: ring.x + ring.r, y: ring.y });
    return { ring, at, radius: Math.hypot(edge.x - at.x, edge.y - at.y) };
  });
  for (const { ring, at, radius } of rings) {
    const out = faded(ring.id) && !graph.someNode((id) => moduleOf(id) === ring.id && !faded(id));
    circle(context, at, radius);
    context.fillStyle = out ? '#00000005' : '#2171b50f';
    context.fill();
    const lit = light?.fills.get(ring.id) ?? light?.halos.get(ring.id)?.[0];
    context.lineWidth = lit || ring.id === marked ? 2 : 1;
    context.strokeStyle = lit ?? (ring.id === marked ? '#08519c' : out ? '#dddddd' : '#2171b566');
    context.stroke();
    context.fillStyle = out ? '#aaaaaa' : '#08519c';
    context.fillText(ring.label, at.x, at.y - radius - 14);
  }
  for (const { ring, at, radius } of rings) {
    for (const { to, count } of ring.calls ?? []) {
      if (!graph.hasNode(to)) continue;
      const a = graph.getNodeAttributes(to);
      const end = { ...sigma.graphToViewport(a), size: sigma.scaleSize(a.size) };
      arrow(context, lineFrom({ ...at, r: radius }, end, SHORTEST), end, lineSize(count), lineColor(look, ringLine(ring.id, to), [ring.id, to]) ?? LINE);
    }
  }
}

/** Draws the halos of callers and callees of what is in focus, if anything is.
 *  Example: `sigma.on('beforeRender', () => drawHalos(sigma, graph, canvas, light))`. */
export function drawHalos(sigma: Canvas, graph: CanvasGraph, canvas: HTMLCanvasElement, light: Spotlight | null): void {
  const context = clean(sigma, canvas);
  if (!context || !light) return;
  for (const [id, colors] of light.halos) {
    // A ring's border is coloured instead.
    if (!graph.hasNode(id)) continue;
    const a = graph.getNodeAttributes(id);
    // The outermost first, so that the others are on top of it.
    [...colors].reverse().forEach((color, i) => {
      circle(context, sigma.graphToViewport(a), sigma.scaleSize(a.size) + HALO * (colors.length - i));
      context.fillStyle = color;
      context.fill();
    });
  }
}
