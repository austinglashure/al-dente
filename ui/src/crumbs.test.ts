import { describe, expect, it } from 'vitest';
import { openStep } from './crumbs';

const c = (id?: string) => ({ id, label: id ?? 'Repository', load: () => Promise.reject(new Error('unused')) });

describe('openStep', () => {
  it('opens something not in the path as a new level', () => {
    expect(openStep([c(), c('a')], 'b')).toEqual({ kind: 'new' });
  });
  it('does nothing when it is already the open level', () => {
    expect(openStep([c(), c('a')], 'a')).toEqual({ kind: 'here' });
  });
  it('goes back to it when it is earlier in the path', () => {
    expect(openStep([c(), c('a'), c('b')], 'a')).toEqual({ kind: 'back', to: 1 });
  });
});
