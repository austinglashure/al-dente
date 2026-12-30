import { expect, test } from 'vitest';
import type { Positions } from './model';
import { unpack } from './unpack';

/** Modules on a 11 × 11 grid, 10 apart. */
const base: Positions = new Map();
for (let i = 0; i < 121; i++) base.set(`go:m${i}`, { x: (i % 11) * 10, y: Math.floor(i / 11) * 10 });
const fns = (m: string, n: number) => Array.from({ length: n }, (_, i) => `${m}/f${i}`);
const middle = { id: 'go:m60', members: fns('go:m60', 8) };
const far = (a: { x: number; y: number }, b: { x: number; y: number }) => Math.hypot(a.x - b.x, a.y - b.y);
const get = (at: Positions, id: string) => at.get(id) ?? { x: NaN, y: NaN };

test('nothing opened leaves the map as it is', () => {
  expect(unpack(base, [], [])).toEqual({ at: base, rings: [] });
});

test("functions take their module's place, and only what is close moves", () => {
  const { at, rings } = unpack(base, [middle], []);
  expect(at.has('go:m60')).toBe(false);
  const [ring] = rings;
  if (!ring) throw new Error('no ring');
  expect(ring).toMatchObject({ id: 'go:m60', x: 50, y: 50 });
  for (const f of middle.members) expect(far(get(at, f), ring)).toBeLessThan(ring.r);
  for (const [id, was] of base) {
    if (id === 'go:m60') continue;
    expect(far(get(at, id), ring), id).toBeGreaterThan(ring.r);
    if (far(was, ring) > 3 * ring.r) expect(get(at, id), id).toEqual(was);
  }
  const spots = [...at.values()].map((p) => `${p.x.toFixed(3)} ${p.y.toFixed(3)}`);
  expect(new Set(spots).size).toBe(spots.length);
});

test('neighbours that are both opened do not overlap, and stay on the map', () => {
  const opened = ['go:m0', 'go:m1', 'go:m12'].map((id) => ({ id, members: fns(id, 20) }));
  const { at, rings } = unpack(base, opened, []);
  for (const a of rings) {
    for (const b of rings) if (a !== b) expect(far(a, b)).toBeGreaterThan(a.r + b.r);
    for (const [id, p] of at) if (!id.startsWith(`${a.id}/`)) expect(far(p, a), id).toBeGreaterThan(a.r);
    expect(Math.min(a.x, a.y) - a.r).toBeGreaterThanOrEqual(-0.001);
  }
});

test('a function is on the side of what it calls', () => {
  const { at } = unpack(base, [middle], [
    ['go:m60/f3', 'go:m65'],
    ['go:m55', 'go:m60/f5'],
  ]);
  expect(get(at, 'go:m60/f3').x).toBeGreaterThan(50);
  expect(get(at, 'go:m60/f5').x).toBeLessThan(50);
});

test('a module that is not among the busiest can be opened too', () => {
  const { at, rings } = unpack(base, [{ id: 'go:rare', members: ['go:rare/f'] }], []);
  expect(rings).toHaveLength(1);
  expect(Number.isFinite(get(at, 'go:rare/f').x)).toBe(true);
});
