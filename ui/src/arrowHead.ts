// Arrowhead proportions, which grow a little as the camera zooms in.

export interface ArrowHead {
  /** Head length per unit of line width (Sigma's default is 2.5). */
  length: number;
  /** Head half-width per unit of line width (Sigma's default is 2). */
  wideness: number;
}

const FITTED: ArrowHead = { length: 3.5, wideness: 2.75 };
/** Growth per doubling of zoom-in, and its cap. */
const GROWTH = 0.12;
const MAX_FACTOR = 1.75;

/** The arrowhead for a camera ratio. Zoomed out or fitted it is a fixed,
 *  larger-than-default head; zooming in grows it slightly, in half-doubling
 *  steps so the edge program is only rebuilt when a step is crossed.
 *  Example: `arrowHead(1)` is `{length: 3.5, wideness: 2.75}`; `arrowHead(0.25)`
 *  is about 1.24× that. */
export function arrowHead(ratio: number): ArrowHead {
  if (ratio >= 1) return FITTED;
  const steps = Math.floor(Math.log2(1 / ratio) * 2) / 2;
  const factor = Math.min(1 + GROWTH * steps, MAX_FACTOR);
  return { length: FITTED.length * factor, wideness: FITTED.wideness * factor };
}
