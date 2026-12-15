import { describe, expect, it } from 'vitest';
import { DEFAULT_SIZES, parseSizePrefs, scaled } from './sizePrefs';

describe('parseSizePrefs', () => {
  it('reads saved scales', () => {
    expect(parseSizePrefs('{"node":2,"edge":0.5}')).toEqual({ node: 2, edge: 0.5 });
  });

  it('falls back to ×1 for anything missing, invalid or unreadable', () => {
    expect(DEFAULT_SIZES).toEqual({ node: 1, edge: 1 });
    expect(parseSizePrefs(null)).toEqual(DEFAULT_SIZES);
    expect(parseSizePrefs('{"node":"big"}')).toEqual(DEFAULT_SIZES);
    expect(parseSizePrefs('{"edge":3}')).toEqual({ node: 1, edge: 3 });
    expect(parseSizePrefs('not json')).toEqual(DEFAULT_SIZES);
  });

  it('clamps to the slider range', () => {
    expect(parseSizePrefs('{"node":100,"edge":0}')).toEqual({ node: 4, edge: 0.25 });
  });
});

describe('scaled', () => {
  it('multiplies a size by a scale', () => {
    expect(scaled(3, 2)).toBe(6);
    expect(scaled(3, 1)).toBe(3);
  });
});
