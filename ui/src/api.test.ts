import { expect, test } from 'vitest';
import { apiPath, tokenFrom } from './api';

test('the token in the URL wins over the stored one', () => {
  expect(tokenFrom('?token=new', 'old')).toBe('new');
  expect(tokenFrom('', 'old')).toBe('old');
  expect(tokenFrom('', null)).toBe('');
});

test('parameters are escaped', () => {
  expect(apiPath('node', { id: 'go:a/b&c' })).toBe('/api/v1/node?id=go%3Aa%2Fb%26c');
  expect(apiPath('graph')).toBe('/api/v1/graph');
});
