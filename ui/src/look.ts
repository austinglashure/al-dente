// What stands out on the canvas and what fades, as colours of lines.

import type { Spotlight } from './spotlight';

export interface Look {
  /** The node or ring that stands out. */
  marked: string | null;
  /** What stays bright while the rest fades; null if nothing fades. */
  light: Spotlight | null;
}

export const LINE = '#bdbdbd';
export const FADED_LINE = '#f2f2f2';
const MARKED_LINE = '#08519c';

/** A line's colour, if it is not its usual one: in the light, out of it, or at what is marked.
 *  Example: `lineColor({ marked: 'go:a', light: null }, key, ['go:a', 'go:b'])` is the colour of marked lines. */
export function lineColor({ marked, light }: Look, key: string, ends: string[]): string | undefined {
  if (light) return light.lines.get(key) ?? FADED_LINE;
  return marked !== null && ends.includes(marked) ? MARKED_LINE : undefined;
}
