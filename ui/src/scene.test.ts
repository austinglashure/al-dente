import { expect, test } from 'vitest';
import { newGraph } from './model';
import { startingAt, withRings } from './scene';

const f = (id: string) => ({ id, kind: 'definition' as const, name: 'f', lang: 'go' });

test('a ring says when it does not hold every function', () => {
  const module = { id: 'go:a', kind: 'module' as const, name: 'a', lang: 'go' };
  const label = (members: number) => withRings(new Map([['go:a', { x: 0, y: 0 }]]), { nodes: [f('go:a/f')], edges: [], truncated: false }, [{ ...module, members }]).rings[0]?.label;
  expect(label(1)).toBe('a');
  expect(label(120)).toBe('a (1 of 120)');
});

test('functions come out of their module, and it returns to its ring', () => {
  const g = newGraph();
  g.addNode('go:a', { label: '', x: 1, y: 2, size: 1, color: '' });
  g.setAttribute('rings', [{ id: 'go:b', label: 'b', x: 3, y: 4, r: 1 }]);
  const target = { x: 9, y: 9 };
  const start = startingAt(g, new Map([['go:a/f', target], ['go:b', target], ['go:new', target]]));
  expect(Object.fromEntries(start)).toEqual({ 'go:a/f': { x: 1, y: 2 }, 'go:b': { x: 3, y: 4 }, 'go:new': target });
});
