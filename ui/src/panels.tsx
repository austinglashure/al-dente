// The side panels' widths, changed by dragging their borders.

import { useRef, useState, type PointerEvent } from 'react';

export type Side = 'left' | 'right';
export type Widths = Record<Side, number>;

const DEFAULT: Widths = { left: 260, right: 380 };
const MIN_PANEL = 150;
/** Always left for the map. */
const MIN_MAP = 200;
/** A cookie, because every launch may use another port: browsers share
 *  cookies between ports, but no other storage. */
const COOKIE = 'aldente-panels';
const YEAR_S = 365 * 24 * 60 * 60;

/** Changes one panel's width, keeping both panels and the map usable.
 *  Example: `resized({ left: 260, right: 380 }, 'left', 9999, 1000)` is `{ left: 420, right: 380 }`. */
export function resized(widths: Widths, side: Side, width: number, page: number): Widths {
  const other = widths[side === 'left' ? 'right' : 'left'];
  const most = Math.max(MIN_PANEL, page - other - MIN_MAP);
  return { ...widths, [side]: Math.min(Math.max(width, MIN_PANEL), most) };
}

/** Reads the widths from the page's cookies, or gives the defaults.
 *  Example: `widthsFrom('aldente-panels=300-200')` is `{ left: 300, right: 200 }`. */
export function widthsFrom(cookies: string): Widths {
  const stored = cookies.split('; ').find((c) => c.startsWith(`${COOKIE}=`));
  const [left, right] = (stored?.slice(COOKIE.length + 1) ?? '').split('-').map(Number);
  return left && right ? { left, right } : DEFAULT;
}

/** The panels' widths, remembered between launches.
 *  Example: `setWidth('left', 300)`. */
export function usePanels() {
  const [widths, setWidths] = useState(() => widthsFrom(document.cookie));
  const setWidth = (side: Side, width: number) => {
    const next = resized(widths, side, width, window.innerWidth);
    document.cookie = `${COOKIE}=${Math.round(next.left)}-${Math.round(next.right)}; path=/; max-age=${YEAR_S}; samesite=strict`;
    setWidths(next);
  };
  return { widths, setWidth };
}

/** The draggable border of a side panel; it sits on the map's edge.
 *  Example: `<Border side="left" label="Resize the list" onResize={(w) => setWidth('left', w)} />`. */
export function Border({ side, label, onResize }: { side: Side; label: string; onResize: (width: number) => void }) {
  /** How far from the edge it was grabbed, so that it does not jump to the pointer. */
  const grabbed = useRef(0);
  const drag = (e: PointerEvent) => {
    if (!e.currentTarget.hasPointerCapture(e.pointerId)) return;
    const edge = e.clientX - grabbed.current;
    onResize(side === 'left' ? edge : window.innerWidth - edge);
  };
  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={label}
      className={`border ${side}-border`}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        e.preventDefault(); // no text selection
        const map = e.currentTarget.parentElement?.getBoundingClientRect();
        grabbed.current = map ? e.clientX - map[side] : 0;
        e.currentTarget.setPointerCapture(e.pointerId);
      }}
      onPointerMove={drag}
    />
  );
}
