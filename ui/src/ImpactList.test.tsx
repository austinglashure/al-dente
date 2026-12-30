import { cleanup, render, screen } from '@testing-library/react';
import { afterEach, expect, test } from 'vitest';
import { chainTo, ImpactList } from './ImpactList';
import type { Affected, Impact } from './types';

afterEach(cleanup);
const row = (id: string, steps: number, via: string): Affected => ({ id, name: id.slice(id.indexOf('/') + 1), steps, via });
const request = { id: 'go:api/request', kind: 'definition' as const, name: 'request', lang: 'go', module: 'api' };
const impact: Impact = {
  node: request,
  affected: [row('go:api/getPlace', 1, 'go:api/request'), row('go:main/openPlace', 2, 'go:api/getPlace'), row('go:main/onClick', 3, 'go:main/openPlace')],
  definitions: 3,
  modules: 2,
  truncated: false,
};
const show = (of: Impact, selected: string | null) => {
  render(<ImpactList impact={of} selected={selected} onSelect={() => undefined} />);
  return screen.getByTestId('impact');
};

test('what is affected is listed by distance, with a total', () => {
  const list = show(impact, 'go:api/request');
  expect(list.textContent).toContain('3 functions in 2 modules could be affected');
  expect([...list.querySelectorAll('h3')].map((h) => h.textContent)).toEqual(['Calls it directly (1)', '2 steps away (1)', '3 steps away (1)']);
});

test('one that is affected says why', () => {
  expect(chainTo(impact, 'go:main/onClick').map((c) => c.name)).toEqual(['onClick', 'openPlace', 'getPlace', 'request']);
  const why = show(impact, 'go:main/onClick');
  expect(why.textContent).toContain('3 steps away');
  expect([...why.querySelectorAll('li button')].map((b) => b.textContent)).toEqual(['onClick', 'openPlace', 'getPlace', 'request']);
});

test('no callers is not the same as safe', () => {
  const none = show({ ...impact, affected: [], definitions: 0, modules: 0 }, null);
  expect(none.textContent).toContain('No callers recorded');
  expect(none.textContent).toContain('may be missing');
});

test('one that is not affected says so carefully', () => {
  expect(show(impact, 'go:zoo/feed').textContent).toContain('No recorded calls lead from here to request');
});

test('a module lists which of its functions are affected', () => {
  expect([...show(impact, 'go:main').querySelectorAll('li button')].map((b) => b.textContent)).toEqual(['openPlace', 'onClick']);
});
