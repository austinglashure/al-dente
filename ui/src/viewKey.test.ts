import { describe, expect, it } from 'vitest';
import { viewKey } from './viewKey';

const snap = (over: Partial<Parameters<typeof viewKey>[0]> = {}) => ({
  graph: {
    nodes: [
      { key: 'a', attributes: { x: 1, y: 2 } },
      { key: 'b', attributes: { x: 3, y: 4 } },
    ],
    edges: [{ key: 'a->b', source: 'a', target: 'b' }],
  },
  expansions: new Map<string, { loaded: string[] }>(),
  extra: { crumbs: [{ id: 'ns', label: 'ns', load: () => 0 }], view: 'units' },
  ...over,
});

describe('viewKey', () => {
  it('ignores positions and node order', () => {
    const moved = snap({
      graph: {
        nodes: [
          { key: 'b', attributes: { x: 99, y: 0 } },
          { key: 'a', attributes: { x: -5, y: 7 } },
        ],
        edges: [{ key: 'a->b', source: 'a', target: 'b' }],
      },
    });
    expect(viewKey(moved)).toBe(viewKey(snap()));
  });

  it('changes with the nodes, edges, pins, expansions and app state', () => {
    const base = viewKey(snap());
    expect(viewKey(snap({ graph: { nodes: [{ key: 'a', attributes: { x: 1, y: 2 } }], edges: [] } }))).not.toBe(base);
    expect(viewKey(snap({ graph: { ...snap().graph, edges: [] } }))).not.toBe(base);
    expect(
      viewKey(snap({ graph: { ...snap().graph, nodes: [{ key: 'a', attributes: { x: 1, y: 2, pinned: true } }, { key: 'b', attributes: { x: 3, y: 4 } }] } })),
    ).not.toBe(base);
    expect(viewKey(snap({ expansions: new Map([['a', { loaded: ['a1'] }]]) }))).not.toBe(base);
    expect(viewKey(snap({ extra: { crumbs: [], view: 'units' } }))).not.toBe(base);
    expect(viewKey(snap({ extra: { crumbs: [{ id: 'ns', label: 'ns', load: () => 0 }], view: 'symbols' } }))).not.toBe(base);
  });
});
