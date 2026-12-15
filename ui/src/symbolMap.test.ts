import { describe, expect, it } from 'vitest';
import { symbolsOnly } from './symbolMap';
import type { GEdge, GNode, Payload } from './types';

const n = (id: string, kind: string) => ({ id, kind, name: id }) as GNode;
const e = (from: string, to: string, kind: string) => ({ from, to, kind }) as GEdge;

describe('symbolsOnly', () => {
  it('keeps symbols and externals and the edges between them', () => {
    const p: Payload = {
      nodes: [n('unit:a', 'unit'), n('clj:a//x', 'namespace'), n('clj:a//x/f', 'symbol'), n('ext:clj//clojure.core/map', 'external'), n('lib:m', 'library')],
      edges: [
        e('unit:a', 'clj:a//x', 'contains'),
        e('clj:a//x', 'clj:a//x/f', 'contains'),
        e('clj:a//x/f', 'ext:clj//clojure.core/map', 'calls'),
        e('lib:m', 'ext:clj//clojure.core/map', 'provides'),
      ],
      truncated: true,
      aggregated: null,
    };
    expect(symbolsOnly(p)).toEqual({
      nodes: [n('clj:a//x/f', 'symbol'), n('ext:clj//clojure.core/map', 'external')],
      edges: [e('clj:a//x/f', 'ext:clj//clojure.core/map', 'calls')],
      truncated: true,
      aggregated: null,
    });
  });
});
