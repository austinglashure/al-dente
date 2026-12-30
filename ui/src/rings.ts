// The circles around modules that are opened in place.

import type Sigma from 'sigma';
import type { CanvasGraph, EdgeAttrs, NodeAttrs } from './model';

/** Draws the graph's rings on `canvas`, a layer under the graph.
 *  Example: `sigma.on('beforeRender', () => drawRings(sigma, graph, canvas, null))`. */
export function drawRings(sigma: Sigma<NodeAttrs, EdgeAttrs>, graph: CanvasGraph, canvas: HTMLCanvasElement, marked: string | null): void {
  const { width, height } = sigma.getDimensions();
  const ratio = window.devicePixelRatio || 1;
  // Setting the size clears it too.
  canvas.width = width * ratio;
  canvas.height = height * ratio;
  const context = canvas.getContext('2d');
  if (!context) return;
  context.scale(ratio, ratio);
  context.textAlign = 'center';
  context.font = `12px ${sigma.getSetting('labelFont')}`;
  for (const ring of graph.getAttribute('rings')) {
    const at = sigma.graphToViewport(ring);
    const edge = sigma.graphToViewport({ x: ring.x + ring.r, y: ring.y });
    const radius = Math.hypot(edge.x - at.x, edge.y - at.y);
    context.beginPath();
    context.arc(at.x, at.y, radius, 0, 2 * Math.PI);
    context.fillStyle = '#2171b50f';
    context.fill();
    context.lineWidth = ring.id === marked ? 2 : 1;
    context.strokeStyle = ring.id === marked ? '#08519c' : '#2171b566';
    context.stroke();
    context.fillStyle = '#08519c';
    context.fillText(ring.label, at.x, at.y - radius - 14);
  }
}
