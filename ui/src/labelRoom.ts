// Keeps names on the canvas from covering each other.

/** The places taken by labels in one drawing.
 *  Example: after `take(0, 0, 50, 14)`, `take(40, 5, 50, 14)` is `false`. */
export class LabelRoom {
  private taken: [number, number, number, number][] = [];

  /** Forgets everything, for the next drawing. */
  clear(): void {
    this.taken = [];
  }

  /** Takes the box at (x, y) if it is free and not empty. */
  take(x: number, y: number, width: number, height: number): boolean {
    if (width === 0) return false;
    if (this.taken.some(([l, t, w, h]) => x < l + w && l < x + width && y < t + h && t < y + height)) return false;
    this.taken.push([x, y, width, height]);
    return true;
  }
}
