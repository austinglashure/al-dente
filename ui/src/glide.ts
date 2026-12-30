// Moves what is on the canvas to its new place, so the eye can follow.

import type { CanvasGraph, Positions, Ring } from './model';

const MS = 350;

/** Moves nodes from where they are to `to`, and grows new rings; returns a
 *  function that stops it. At once if the reader asked for less motion.
 *  Example: `const stop = glide(g, target, rings)`. */
export function glide(g: CanvasGraph, to: Positions, rings: Ring[]): () => void {
  const from = new Map(g.mapNodes((id, { x, y }) => [id, { x, y }]));
  const before = new Map(g.getAttribute('rings').map((r) => [r.id, r]));
  const place = (t: number) => {
    const mix = (a: number, b: number) => a + (b - a) * t;
    g.setAttribute(
      'rings',
      rings.map((r) => {
        const was = before.get(r.id) ?? { ...r, r: 0 };
        return { ...r, x: mix(was.x, r.x), y: mix(was.y, r.y), r: mix(was.r, r.r) };
      }),
    );
    g.updateEachNodeAttributes(
      (id, a) => {
        const [a0, b0] = [from.get(id), to.get(id)];
        return a0 && b0 ? { ...a, x: mix(a0.x, b0.x), y: mix(a0.y, b0.y) } : a;
      },
      { attributes: ['x', 'y'] },
    );
  };
  if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
    place(1);
    return () => undefined;
  }
  const start = performance.now();
  let frame = 0;
  const next = () => {
    const t = Math.min((performance.now() - start) / MS, 1);
    place(1 - (1 - t) ** 3);
    if (t < 1) frame = requestAnimationFrame(next);
  };
  next();
  return () => cancelAnimationFrame(frame);
}
