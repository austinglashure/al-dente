import { expect, test } from 'vitest';
import { fill, newGraph } from './model';
import { lineBetween } from './ringCalls';
import { onImpact, onReach, STEPS } from './spotlight';
import type { Affected, GNode, Impact } from './types';

const node = (id: string): GNode => ({ id, kind: id.includes('/') ? 'definition' : 'module', name: id, lang: 'go' });
const row = (id: string, steps: number, via: string): Affected => ({ id, name: id, steps, via });
const impact = (id: string, affected: Affected[]): Impact => ({ node: node(id), affected, definitions: affected.length, top_level: 0, modules: 1, truncated: false });

/** `go:a` is opened in place; `go:b`, `go:c` and `go:d` are not. */
function map() {
  const g = newGraph();
  const edges = [
    ['go:a/f', 'go:a/g'],
    ['go:a/g', 'go:b'],
    ['go:c', 'go:a/f'],
    ['go:c', 'go:b'],
    ['go:d', 'go:b'],
  ];
  fill(g, { nodes: ['go:a/f', 'go:a/g', 'go:b', 'go:c', 'go:d'].map(node), edges: edges.map(([from = '', to = '']) => ({ from, to, count: 1 })), truncated: false });
  g.setAttribute('rings', [{ id: 'go:a', label: 'a', x: 0, y: 0, r: 1 }]);
  return g;
}

test('impact is shaded by distance, a closed module by what is nearest in it', () => {
  const g = map();
  const light = onImpact(g, impact('go:b/x', [row('go:a/g', 1, 'go:b/x'), row('go:a/f', 2, 'go:a/g'), row('go:c/far', 3, 'go:a/f'), row('go:c/further', 4, 'go:c/far')]));
  expect(light?.fills.get('go:a/g')).toBe(STEPS[0]);
  expect(light?.fills.get('go:a/f')).toBe(STEPS[1]);
  expect(light?.fills.get('go:c')).toBe(STEPS[2]);
  expect([...(light?.lit ?? [])].sort()).toEqual(['go:a/f', 'go:a/g', 'go:b', 'go:c']);
  // The lines it spread along, not every call between what is lit.
  expect([...(light?.lines.keys() ?? [])].sort()).toEqual([g.edge('go:a/g', 'go:b'), g.edge('go:a/f', 'go:a/g'), g.edge('go:c', 'go:a/f')].sort());
});

test('an opened module is lit itself when code outside its functions is affected', () => {
  const g = map();
  g.setAttribute('rings', [{ id: 'go:a', label: 'a', x: 0, y: 0, r: 1, calls: [{ to: 'go:b', count: 1 }] }]);
  const light = onImpact(g, impact('go:b/x', [row('go:a', 1, 'go:b/x')]));
  expect(light?.fills.get('go:a')).toBe(STEPS[0]);
  expect([...(light?.lines.keys() ?? [])]).toEqual([lineBetween(g, 'go:a', 'go:b')]);
  // A function that is not shown is not that code.
  expect(onImpact(g, impact('go:b/x', [row('go:a/hidden', 1, 'go:b/x')]))?.lit.has('go:a')).toBe(false);
});

test('far away is the last shade, however far', () => {
  const light = onImpact(map(), impact('go:b/x', [row('go:d/y', 40, 'go:b/x')]));
  expect(light?.fills.get('go:d')).toBe(STEPS.at(-1));
});

test('a changed module is lit as a whole', () => {
  expect([...(onImpact(map(), impact('go:a', []))?.lit ?? [])].sort()).toEqual(['go:a', 'go:a/f', 'go:a/g']);
});

test('nothing fades when nothing is lit', () => {
  expect(onImpact(map(), impact('go:gone/x', []))).toBeNull();
  expect(onImpact(map(), null)).toBeNull();
  expect(onReach(map(), null)).toBeNull();
});

test('focus tells callers and callees apart', () => {
  const light = onReach(map(), { node: node('go:a/g'), callers: [], callees: [], top_level_callees: [] });
  expect([...(light?.lit ?? [])].sort()).toEqual(['go:a/f', 'go:a/g', 'go:b']);
  expect(light?.halos.get('go:a/f')).not.toEqual(light?.halos.get('go:b'));
});
