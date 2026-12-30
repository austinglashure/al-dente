import { expect, test } from 'vitest';
import { resized, widthsFrom } from './panels';

const start = { left: 260, right: 380 };

test('a panel takes the width it is dragged to, within limits', () => {
  expect(resized(start, 'left', 300, 1300)).toEqual({ left: 300, right: 380 });
  expect(resized(start, 'right', 10, 1300)).toEqual({ left: 260, right: 150 });
  expect(resized(start, 'left', 9999, 1300)).toEqual({ left: 720, right: 380 });
  expect(resized(start, 'left', 300, 500)).toEqual({ left: 150, right: 380 });
});

test('stored widths come back, anything else gives the defaults', () => {
  expect(widthsFrom('other=1; aldente-panels=300-200')).toEqual({ left: 300, right: 200 });
  for (const bad of ['', 'x=1', 'aldente-panels=300', 'aldente-panels=300-x', 'not-aldente-panels=300-200']) expect(widthsFrom(bad)).toEqual(start);
});
