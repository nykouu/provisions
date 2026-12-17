import { expect, test } from 'vitest';
import type { Colour } from './api';
import { fromHex, fromHsv, toHex, toHsv } from './colour';

test('colours survive being taken apart', () => {
  for (const colour of [
    [255, 0, 0, 255],
    [1, 2, 3, 40],
    [200, 120, 250, 255],
    [17, 240, 90, 0],
    [128, 128, 128, 255],
    [0, 0, 0, 255],
  ] as Colour[]) {
    expect(fromHsv(toHsv(colour), colour[3])).toEqual(colour);
    expect(fromHex(toHex(colour), colour[3])).toEqual(colour);
  }
});

test('hex can be written in a few ways', () => {
  expect(fromHex('f80', 9)).toEqual([255, 136, 0, 9]);
  expect(fromHex(' #FF880080 ', 9)).toEqual([255, 136, 0, 128]);
  expect(fromHex('orange', 9)).toBeNull();
  expect(fromHex('#12345', 9)).toBeNull();
});
