// Node size and line width scales, remembered per browser like the panels.

/** Multipliers on every node's size and every edge's width. */
export interface SizePrefs {
  node: number;
  edge: number;
}

export const DEFAULT_SIZES: SizePrefs = { node: 1, edge: 1 };
export const MIN_SCALE = 0.25;
export const MAX_SCALE = 4;

const KEY = 'aldente-sizes';

/** A saved scale clamped to the slider range, or `fallback` when it is not a number.
 *  Example: `scale(100, 1)` is `4`; `scale('big', 1)` is `1`. */
function scale(v: unknown, fallback: number): number {
  return typeof v === 'number' && Number.isFinite(v) ? Math.min(MAX_SCALE, Math.max(MIN_SCALE, v)) : fallback;
}

/** Reads saved scales, using ×1 for anything missing or invalid.
 *  Example: `parseSizePrefs('{"edge":3}')` is `{node: 1, edge: 3}`. */
export function parseSizePrefs(raw: string | null): SizePrefs {
  try {
    const p = JSON.parse(raw ?? '{}') as Record<string, unknown>;
    return { node: scale(p.node, DEFAULT_SIZES.node), edge: scale(p.edge, DEFAULT_SIZES.edge) };
  } catch {
    return DEFAULT_SIZES;
  }
}

/** The saved scales, or the defaults when storage is unavailable.
 *  Example: on a first visit gives `{node: 1, edge: 1}`. */
export function loadSizePrefs(): SizePrefs {
  try {
    return parseSizePrefs(window.localStorage.getItem(KEY));
  } catch {
    return DEFAULT_SIZES;
  }
}

/** Saves the scales when storage is available.
 *  Example: `saveSizePrefs({node: 2, edge: 1})`. */
export function saveSizePrefs(prefs: SizePrefs): void {
  try {
    window.localStorage.setItem(KEY, JSON.stringify(prefs));
  } catch {
    // Not saved; the sliders still work for this visit.
  }
}

/** A drawn size under a scale.
 *  Example: `scaled(3, 2)` is `6`. */
export function scaled(size: number, factor: number): number {
  return size * factor;
}
