import { expect, test } from 'vitest';
import { focusIn, impactIn, openIn, placeIn, selectIn, stepOf } from './viewHistory';

const map = { module: null, selected: null, unpacked: [], focus: null, impact: null };

test('selecting leaves the map as it is', () => {
  expect(selectIn(map, 'go:main/run')).toEqual({ ...map, selected: 'go:main/run' });
  expect(selectIn({ ...map, module: 'go:main', selected: 'go:main/run' }, 'go:util')).toEqual({ ...map, module: 'go:main', selected: 'go:util' });
});

test('opening a module keeps the selection', () => {
  expect(openIn({ ...map, selected: 'go:main' }, 'go:main')).toEqual({ ...map, module: 'go:main', selected: 'go:main' });
  expect(openIn({ ...map, module: 'go:main', selected: 'go:main/run' }, null)).toEqual({ ...map, selected: 'go:main/run' });
});

test('only steps we wrote are read back from the browser', () => {
  const step = { view: { module: 'go:main', selected: null, unpacked: ['go:util'], focus: 'go:main', impact: null }, at: 3 };
  expect(stepOf(step)).toEqual(step);
  for (const other of [null, undefined, 'x', {}, { view: map }, { view: { module: 1, selected: null }, at: 0 }, { view: null, at: 0 }, { view: { ...map, unpacked: [1] }, at: 0 }, { view: { ...map, focus: 1 }, at: 0 }]) {
    expect(stepOf(other)).toBeNull();
  }
});

test('modules are opened and closed in place on the map, in the order they were opened', () => {
  const one = placeIn({ ...map, module: 'go:main' }, 'go:main', true);
  expect(one).toEqual({ ...map, unpacked: ['go:main'] });
  const two = placeIn(one, 'go:cart', true);
  expect(two.unpacked).toEqual(['go:main', 'go:cart']);
  expect(placeIn(two, 'go:main', true)).toEqual(two);
  expect(placeIn(two, 'go:main', false).unpacked).toEqual(['go:cart']);
  // Another way to look at the map does not close them.
  expect(openIn(openIn(two, 'go:main'), null)).toEqual(two);
});

test('focus stays on what it was put on until it is moved or stopped', () => {
  const on = focusIn({ ...map, selected: 'go:main' }, 'go:main');
  expect(on.focus).toBe('go:main');
  expect(selectIn(on, 'go:util').focus).toBe('go:main');
  expect(selectIn(on, null)).toEqual({ ...on, selected: null });
  expect(focusIn(on, null)).toEqual({ ...map, selected: 'go:main' });
});

test('either focus or impact is shown, not both', () => {
  const on = impactIn(focusIn(map, 'go:main'), 'go:util');
  expect(on).toEqual({ ...map, impact: 'go:util' });
  expect(focusIn(on, 'go:main')).toEqual({ ...map, focus: 'go:main' });
});
