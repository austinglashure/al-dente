// How node sizes and edge widths follow the camera zoom.

/** Sigma's `zoomToSizeRatioFunction`: drawn size = size / this(camera ratio).
 *  Zooming out (ratio > 1) keeps Sigma's default square root. Zooming in
 *  (ratio < 1) keeps items at their fitted-view size on screen: with the
 *  default, a wide rolled-up edge grows to tens of pixels deep in and the
 *  view turns into a black mass.
 *  Example: `zoomSizeRatio(4)` is `2`; `zoomSizeRatio(0.25)` is `1`. */
export function zoomSizeRatio(ratio: number): number {
  return ratio >= 1 ? Math.sqrt(ratio) : 1;
}
