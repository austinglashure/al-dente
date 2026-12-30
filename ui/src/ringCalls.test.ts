import { expect, test } from 'vitest';
import { fill, newGraph } from './model';
import { lineBetween, lineFrom, withoutOpened } from './ringCalls';
import { withRings } from './scene';
import type { GNode } from './types';

const f: GNode = { id: 'go:a/f', kind: 'definition', name: 'f', lang: 'go' };
const module = (id: string, members = 1): GNode => ({ id, kind: 'module', name: id, lang: 'go', members });
/** `go:a` is opened, and calls `f` and `go:b` outside any function. */
const payload = {
  nodes: [module('go:a'), f, module('go:b')],
  edges: [
    { from: 'go:a', to: 'go:a/f', count: 1 },
    { from: 'go:a', to: 'go:b', count: 4 },
    { from: 'go:a/f', to: 'go:b', count: 1 },
  ],
  truncated: false,
};
const base = new Map([
  ['go:a', { x: 0, y: 0 }],
  ['go:b', { x: 9, y: 9 }],
]);

test('an opened module is no node; its own calls belong to its ring', () => {
  const scene = withRings(base, payload, [module('go:a')]);
  expect(scene.payload.nodes.map((n) => n.id)).toEqual(['go:a/f', 'go:b']);
  expect(scene.payload.edges.map((e) => e.from)).toEqual(['go:a/f']);
  expect([...scene.at.keys()].sort()).toEqual(['go:a/f', 'go:b']);
  expect(scene.rings.map((r) => [r.label, r.calls])).toEqual([['a', [{ to: 'go:a/f', count: 1 }, { to: 'go:b', count: 4 }]]]);
  expect(withoutOpened(payload, [])).toEqual(payload);
});

test('a line is found between nodes, and from a ring', () => {
  const g = newGraph();
  const { payload: p, rings } = withRings(base, payload, [module('go:a')]);
  fill(g, p);
  g.setAttribute('rings', rings);
  expect(lineBetween(g, 'go:a/f', 'go:b')).toBe(g.edge('go:a/f', 'go:b'));
  expect(lineBetween(g, 'go:a', 'go:b')).toBeDefined();
  expect(lineBetween(g, 'go:a', 'go:b')).not.toBe(lineBetween(g, 'go:a', 'go:a/f'));
  expect(lineBetween(g, 'go:b', 'go:a')).toBeUndefined();
});

test('a line starts where the border is closest', () => {
  const ring = { x: 0, y: 0, r: 100 };
  expect(lineFrom(ring, { x: 300, y: 0 }, 30)).toEqual({ x: 100, y: 0 });
  expect(lineFrom(ring, { x: 0, y: 40 }, 30).y).toBeCloseTo(100);
  // On the border there would be no line to see, so it starts a little further along.
  const start = lineFrom(ring, { x: 100, y: 0 }, 30);
  expect(Math.hypot(start.x, start.y)).toBeCloseTo(100);
  expect(Math.hypot(start.x - 100, start.y)).toBeCloseTo(30);
});
