import { expect, test } from 'vitest';
import { openIn, selectIn, stepOf } from './viewHistory';

const map = { module: null, selected: null };

test('selecting leaves the map as it is', () => {
  expect(selectIn(map, 'go:main/run')).toEqual({ module: null, selected: 'go:main/run' });
  expect(selectIn({ module: 'go:main', selected: 'go:main/run' }, 'go:util')).toEqual({ module: 'go:main', selected: 'go:util' });
});

test('opening a module keeps the selection', () => {
  expect(openIn({ module: null, selected: 'go:main' }, 'go:main')).toEqual({ module: 'go:main', selected: 'go:main' });
  expect(openIn({ module: 'go:main', selected: 'go:main/run' }, null)).toEqual({ module: null, selected: 'go:main/run' });
});

test('only steps we wrote are read back from the browser', () => {
  const step = { view: { module: 'go:main', selected: null }, at: 3 };
  expect(stepOf(step)).toEqual(step);
  for (const other of [null, undefined, 'x', {}, { view: map }, { view: { module: 1, selected: null }, at: 0 }, { view: null, at: 0 }]) {
    expect(stepOf(other)).toBeNull();
  }
});
