import { expect, test } from 'vitest';
import { fill, markFor, moduleOf, newGraph, topLevelOf } from './model';
import { withRings } from './scene';
import { nodeFor, withTopLevel } from './topLevel';
import type { GNode } from './types';

const f: GNode = { id: 'go:a/f', kind: 'definition', name: 'f', lang: 'go' };
const module = (id: string): GNode => ({ id, kind: 'module', name: id, lang: 'go', members: 1 });
const payload = { nodes: [module('go:a'), f, module('go:b')], edges: [{ from: 'go:a', to: 'go:a/f', count: 1 }, { from: 'go:a', to: 'go:b', count: 1 }], truncated: false };

test('an opened module stands among its functions as its top-level code', () => {
  const dot = topLevelOf('go:a');
  const p = withTopLevel(payload, ['go:a']);
  expect(p.nodes.map((n) => [n.id, n.name])).toEqual([[dot, 'top-level code'], ['go:a/f', 'f'], ['go:b', 'go:b']]);
  expect(p.edges.map((e) => [e.from, e.to])).toEqual([[dot, 'go:a/f'], [dot, 'go:b']]);
  expect(moduleOf(dot)).toBe('go:a');
  expect([nodeFor(dot), nodeFor('go:a/f'), nodeFor('go:b')]).toEqual(['go:a', 'go:a/f', 'go:b']);
  expect(withTopLevel(payload, [])).toEqual(payload);
});

test('it is in the ring, but is not counted as a function', () => {
  const base = new Map([['go:a', { x: 0, y: 0 }], ['go:b', { x: 9, y: 9 }]]);
  const { at, rings } = withRings(base, withTopLevel(payload, ['go:a']), [{ ...module('go:a'), members: 1 }]);
  expect(at.has(topLevelOf('go:a'))).toBe(true);
  expect(rings[0]?.label).toBe('a');
  expect(withRings(base, withTopLevel(payload, ['go:a']), [{ ...module('go:a'), members: 2 }]).rings[0]?.label).toBe('a (1 of 2)');
});

test('it is marked for its module where nothing else stands for that', () => {
  const g = newGraph();
  fill(g, withTopLevel(payload, ['go:a']));
  expect(markFor(g, 'go:a')).toBe(topLevelOf('go:a'));
  expect(markFor(g, 'go:a/hidden')).toBeNull();
  g.setAttribute('rings', [{ id: 'go:a', label: 'a', x: 0, y: 0, r: 1 }]);
  expect(markFor(g, 'go:a')).toBe('go:a');
});
