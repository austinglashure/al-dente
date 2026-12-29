import { expect, test } from 'vitest';
import { fill, moduleOf, newGraph } from './model';

test('the canvas shows modules, functions and calls, nothing else', () => {
  const g = newGraph();
  g.addNode('old', { label: '', x: 0, y: 0, size: 1, color: '' });
  fill(g, {
    nodes: [
      { id: 'unit:.', kind: 'unit', name: '.' },
      { id: 'go:.//a', kind: 'namespace', name: 'a', members: 3 },
      { id: 'go:.//a/f', kind: 'symbol', name: 'f' },
    ],
    edges: [
      { from: 'go:.//a', to: 'go:.//a/f', kind: 'contains' },
      { from: 'go:.//a/f', to: 'go:.//a', kind: 'calls' },
      { from: 'go:.//a/f', to: 'go:.//a/f', kind: 'calls' },
      { from: 'go:.//a/f', to: 'go:.//gone', kind: 'calls' },
    ],
    truncated: false,
  });
  expect(g.nodes()).toEqual(['go:.//a', 'go:.//a/f']);
  expect(g.size).toBe(1);
});

test('a function belongs to its module', () => {
  expect(moduleOf('clj:.//shop.core/checkout')).toBe('clj:.//shop.core');
  expect(moduleOf('clj:.//shop.core//')).toBe('clj:.//shop.core');
  expect(moduleOf('rust:.//till::tax')).toBe('rust:.//till::tax');
});
