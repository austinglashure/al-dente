// Undo and redo. Every view is an entry in the browser's own history, so its
// back and forward buttons, ours and the keyboard all do the same thing.

import { useCallback, useEffect, useRef, useState } from 'react';

/** What is on screen. */
export interface View {
  /** The open module, or null on the map of all modules. */
  module: string | null;
  selected: string | null;
  /** The modules opened in place on the map, the first opened first. */
  unpacked: string[];
  /** What is in focus while the rest fades. */
  focus: string | null;
  /** What the impact of a change is shown for; not together with focus. */
  impact: string | null;
}

/** A view and its position in the browser's history. */
export interface Step {
  view: View;
  at: number;
}

const START: Step = { view: { module: null, selected: null, unpacked: [], focus: null, impact: null }, at: 0 };
/** Where the newest step's position is kept: the browser does not tell. */
const LAST_KEY = 'aldente-last-step';
/** How long to ignore undo while the browser is still doing the previous one,
 *  so that holding the key cannot run past the first view and off the page. */
const BUSY_MS = 300;

/** Selects a node, or nothing, and leaves the map as it is.
 *  Example: `selectIn(view, 'go:main/run')` stays on the map of all modules. */
export function selectIn(view: View, id: string | null): View {
  return { ...view, selected: id };
}

/** Opens a module, or the map for null, and keeps the selection.
 *  Example: `openIn(view, 'go:main')`. */
export function openIn(view: View, module: string | null): View {
  return { ...view, module };
}

/** Goes to the map with a module opened in place, or closed again.
 *  Example: `placeIn(view, 'go:main', true).unpacked` ends with `'go:main'`. */
export function placeIn(view: View, id: string, open: boolean): View {
  if (open && view.unpacked.includes(id)) return { ...view, module: null };
  const others = view.unpacked.filter((u) => u !== id);
  return { ...view, module: null, unpacked: open ? [...others, id] : others };
}

/** Focuses on a node, or on nothing.
 *  Example: `focusIn(view, 'go:main/run')`. */
export function focusIn(view: View, focus: string | null): View {
  return { ...view, focus, impact: null };
}

/** Shows the impact of changing a node, or stops.
 *  Example: `impactIn(view, 'go:main/run')`. */
export function impactIn(view: View, impact: string | null): View {
  return { ...view, impact, focus: null };
}

/** Reads a step back from a browser history entry; null if it is not one of ours.
 *  Example: `stepOf(null)` is `null`. */
export function stepOf(state: unknown): Step | null {
  const { view, at } = (state ?? {}) as Partial<Step>;
  const id = (v: unknown) => v === null || typeof v === 'string';
  return typeof at === 'number' && view && id(view.module) && id(view.selected) && id(view.focus) && id(view.impact) && Array.isArray(view.unpacked) && view.unpacked.every((u) => typeof u === 'string') ? { view, at } : null;
}

const same = (a: View, b: View) => a.module === b.module && a.selected === b.selected && a.focus === b.focus && a.impact === b.impact && a.unpacked.join('\n') === b.unpacked.join('\n');

/** Keeps the views in the browser's history and calls `show` for each one to
 *  display, the first included. After a reload it continues where it was.
 *  Example: `go((v) => openIn(v, 'go:main'))`, then `undo()`. */
export function useViewHistory(show: (view: View) => void) {
  const [step, setStep] = useState<Step>(() => stepOf(history.state) ?? START);
  const [last, setLast] = useState(() => (stepOf(history.state) ? Math.max(step.at, Number(sessionStorage.getItem(LAST_KEY))) : 0));
  /** The latest undo (-1) or redo (1), however it was made; `n` tells one from the next. */
  const [moved, setMoved] = useState<{ by: -1 | 1; n: number } | null>(null);
  // Clicks can come faster than renders, so the current step is not read from state.
  const now = useRef(step);
  const busySince = useRef(-BUSY_MS);
  const started = useRef(false);

  useEffect(() => {
    const onPop = (e: PopStateEvent) => {
      const to = stepOf(e.state);
      if (!to) return;
      busySince.current = -BUSY_MS;
      const by = to.at < now.current.at ? -1 : 1;
      setMoved((m) => ({ by, n: (m?.n ?? 0) + 1 }));
      now.current = to;
      setStep(to);
      show(to.view);
    };
    window.addEventListener('popstate', onPop);
    if (!started.current) {
      started.current = true;
      history.replaceState(now.current, '');
      show(now.current.view);
    }
    return () => window.removeEventListener('popstate', onPop);
  }, [show]);

  const go = useCallback(
    (change: (view: View) => View) => {
      const view = change(now.current.view);
      if (!same(view, now.current.view)) {
        const next = { view, at: now.current.at + 1 };
        history.pushState(next, '');
        sessionStorage.setItem(LAST_KEY, String(next.at));
        now.current = next;
        setStep(next);
        setLast(next.at);
      }
      show(view);
    },
    [show],
  );

  const canUndo = step.at > 0;
  const canRedo = step.at < last;
  const move = useCallback((by: -1 | 1) => {
    if (performance.now() - busySince.current < BUSY_MS) return;
    busySince.current = performance.now();
    history.go(by);
  }, []);
  const undo = useCallback(() => canUndo && move(-1), [canUndo, move]);
  const redo = useCallback(() => canRedo && move(1), [canRedo, move]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      // Text fields have an undo of their own.
      if (!(e.ctrlKey || e.metaKey) || e.altKey || e.target instanceof HTMLInputElement) return;
      const key = e.key.toLowerCase();
      if (key !== 'z' && key !== 'y') return;
      e.preventDefault();
      if (key === 'y' || e.shiftKey) redo();
      else undo();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [undo, redo]);

  return { go, undo, redo, canUndo, canRedo, moved };
}
