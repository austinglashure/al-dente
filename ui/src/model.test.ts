import { expect, test } from 'vitest';
import { fill, markFor, moduleOf, newGraph, positions } from './model';

test('the canvas shows the nodes and calls it was given, and only those', () => {
  const g = newGraph();
  g.addNode('old', { label: '', x: 0, y: 0, size: 1, color: '' });
  fill(g, {
    nodes: [
      { id: 'go:a', kind: 'module', name: 'a', lang: 'go', members: 3 },
      { id: 'go:b', kind: 'module', name: 'b', lang: 'go', members: 1 },
    ],
    edges: [{ from: 'go:a', to: 'go:b', count: 4 }],
    truncated: false,
  });
  expect(g.nodes()).toEqual(['go:a', 'go:b']);
  expect(g.getNodeAttribute('go:a', 'size')).toBeGreaterThan(g.getNodeAttribute('go:b', 'size'));
  expect(g.size).toBe(1);
});

test('a function belongs to its module', () => {
  expect(moduleOf('clojure:shop.core/checkout')).toBe('clojure:shop.core');
  expect(moduleOf('clojure:shop.core//')).toBe('clojure:shop.core');
  expect(moduleOf('rust:till::tax')).toBe('rust:till::tax');
});

test('nodes come back to where they were', () => {
  const nodes = [{ id: 'go:a', kind: 'module' as const, name: 'a', lang: 'go' }];
  const g = newGraph();
  fill(g, { nodes, edges: [], truncated: false });
  const before = positions(g);
  fill(g, { nodes: [], edges: [], truncated: false });
  fill(g, { nodes, edges: [], truncated: false }, before);
  expect(positions(g)).toEqual(before);
});

test('what is selected is marked on the map, or else its module', () => {
  const g = newGraph();
  g.addNode('go:a', { label: '', x: 0, y: 0, size: 1, color: '' });
  g.addNode('go:b/run', { label: '', x: 0, y: 0, size: 1, color: '' });
  expect(markFor(g, 'go:b/run')).toBe('go:b/run');
  expect(markFor(g, 'go:a/run')).toBe('go:a');
  expect(markFor(g, 'go:c/run')).toBeNull();
  g.setAttribute('rings', [{ id: 'go:c', label: 'c', x: 0, y: 0, r: 1 }]);
  expect(markFor(g, 'go:c/run')).toBe('go:c');
  expect(markFor(g, null)).toBeNull();
});
