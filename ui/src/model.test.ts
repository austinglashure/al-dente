import { expect, test } from 'vitest';
import { fill, moduleOf, newGraph } from './model';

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
