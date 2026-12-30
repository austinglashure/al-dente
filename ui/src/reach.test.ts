import { expect, test } from 'vitest';
import { fill, newGraph } from './model';
import { lineBetween } from './ringCalls';
import { reach } from './reach';
import type { GNode, ShowResult } from './types';

const node = (id: string): GNode => ({ id, kind: id.includes('/') ? 'definition' : 'module', name: id, lang: 'go' });
const shown = (id: string, callers: string[] = [], callees: string[] = []): ShowResult => ({ node: node(id), callers: callers.map(node), callees: callees.map(node), top_level_callees: [] });

/** `go:a` is opened in place; `go:b`, `go:c` and `go:d` are not. */
function map() {
  const g = newGraph();
  const edges = [
    ['go:a/f', 'go:a/g'],
    ['go:a/f', 'go:b'],
    ['go:c', 'go:a/g'],
    ['go:c', 'go:b'],
    ['go:d', 'go:b'],
  ];
  fill(g, { nodes: ['go:a/f', 'go:a/g', 'go:b', 'go:c', 'go:d'].map(node), edges: edges.map(([from = '', to = '']) => ({ from, to, count: 1 })), truncated: false });
  g.setAttribute('rings', [{ id: 'go:a', label: 'a', x: 0, y: 0, r: 1 }]);
  return g;
}
const seen = (r: ReturnType<typeof reach>, g = map()) => ({
  self: [...r.self].sort(),
  callers: [...r.callers].sort(),
  callees: [...r.callees].sort(),
  lines: g.edges().length >= r.lines.size,
});

test('a node reaches what calls it and what it calls', () => {
  expect(seen(reach(map(), shown('go:a/f')))).toMatchObject({ self: ['go:a/f'], callers: [], callees: ['go:a/g', 'go:b'] });
  expect(seen(reach(map(), shown('go:b')))).toMatchObject({ self: ['go:b'], callers: ['go:a/f', 'go:c', 'go:d'], callees: [] });
});

test('a module opened in place reaches out from all its functions', () => {
  const g = map();
  const r = reach(g, shown('go:a'));
  expect(seen(r)).toMatchObject({ self: ['go:a', 'go:a/f', 'go:a/g'], callers: ['go:c'], callees: ['go:b'] });
  expect(r.lines.get(g.edge('go:a/f', 'go:b') ?? '')).toBe('out');
  expect(r.lines.get(g.edge('go:c', 'go:a/g') ?? '')).toBe('in');
  expect(r.lines.get(g.edge('go:a/f', 'go:a/g') ?? '')).toBe('within');
});

test("a function in a closed module reaches only its own calls, not all of its module's", () => {
  const g = map();
  const r = reach(g, shown('go:b/x', ['go:c/y', 'go:b/z'], ['go:gone/w']));
  expect(seen(r)).toMatchObject({ self: ['go:b'], callers: ['go:c'], callees: [] });
  expect([...r.lines.keys()]).toEqual([g.edge('go:c', 'go:b')]);
});

test('an opened module that makes calls itself is a caller, and has callees', () => {
  const g = map();
  g.setAttribute('rings', [{ id: 'go:a', label: 'a', x: 0, y: 0, r: 1, calls: [{ to: 'go:b', count: 1 }, { to: 'go:a/f', count: 1 }] }]);
  const line = lineBetween(g, 'go:a', 'go:b') ?? '';
  expect([...reach(g, shown('go:b/x', ['go:a'])).callers]).toEqual(['go:a']);
  expect(reach(g, shown('go:b')).lines.get(line)).toBe('in');
  expect([...reach(g, shown('go:a/f')).callers]).toEqual(['go:a']);
  const all = reach(g, shown('go:a'));
  expect([all.lines.get(line), all.lines.get(lineBetween(g, 'go:a', 'go:a/f') ?? '')]).toEqual(['out', 'within']);
});

test('what is not on the map reaches nothing', () => {
  expect(seen(reach(map(), shown('go:gone/x', ['go:b/y'])))).toMatchObject({ self: [], callers: [], callees: [] });
  expect(seen(reach(map(), null))).toMatchObject({ self: [], callers: [], callees: [] });
});
