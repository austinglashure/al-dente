import { expect, test } from 'vitest';
import { apiPath, tokenFrom } from './api';

test('the token in the URL wins over the stored one', () => {
  expect(tokenFrom('?token=new', 'old')).toBe('new');
  expect(tokenFrom('', 'old')).toBe('old');
  expect(tokenFrom('', null)).toBe('');
});

test('parameters are escaped', () => {
  expect(apiPath('node', { id: 'clj:.//a/b&c' })).toBe('/api/v1/node?id=clj%3A.%2F%2Fa%2Fb%26c');
  expect(apiPath('snapshot')).toBe('/api/v1/snapshot');
});
