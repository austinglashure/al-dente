import { expect, test } from 'vitest';
import { LabelRoom } from './labelRoom';

test('a label is refused where it would cover another, until the next drawing', () => {
  const room = new LabelRoom();
  expect(room.take(0, 0, 50, 14)).toBe(true);
  expect(room.take(40, 5, 50, 14)).toBe(false);
  expect(room.take(51, 0, 50, 14)).toBe(true);
  expect(room.take(0, 15, 50, 14)).toBe(true);
  room.clear();
  expect(room.take(40, 5, 50, 14)).toBe(true);
});

test('an empty label takes no room', () => {
  const room = new LabelRoom();
  expect(room.take(20, 0, 0, 14)).toBe(false);
  expect(room.take(0, 0, 50, 14)).toBe(true);
});
