// Sums for choosing colours. No drawing.
import type { Colour } from './api';

/** Hue from 0 to 360, then how strong and how bright, from 0 to 1. */
export type Hsv = [hue: number, strength: number, brightness: number];

export function toHsv([r, g, b]: Colour): Hsv {
  const most = Math.max(r, g, b);
  const range = most - Math.min(r, g, b);
  let hue = 0;
  if (range > 0) {
    if (most === r) hue = ((g - b) / range + 6) % 6;
    else if (most === g) hue = (b - r) / range + 2;
    else hue = (r - g) / range + 4;
  }
  return [hue * 60, most === 0 ? 0 : range / most, most / 255];
}

export function fromHsv([hue, strength, brightness]: Hsv, opacity: number): Colour {
  const channel = (offset: number) => {
    const at = (offset + hue / 60) % 6;
    return Math.round(255 * brightness * (1 - strength * Math.max(0, Math.min(at, 4 - at, 1))));
  };
  return [channel(5), channel(3), channel(1), opacity];
}

export const toHex = ([r, g, b]: Colour) =>
  `#${[r, g, b].map((c) => c.toString(16).padStart(2, '0')).join('')}`.toUpperCase();

/** Reads `#F80`, `FF8800` or `#FF8800CC`. The last two digits are opacity. */
export function fromHex(text: string, opacity: number): Colour | null {
  let digits = text.trim().replace(/^#/, '');
  if (/^[0-9a-f]{3}$/i.test(digits)) digits = [...digits].map((d) => d + d).join('');
  if (!/^([0-9a-f]{6}|[0-9a-f]{8})$/i.test(digits)) return null;
  const at = (i: number) => parseInt(digits.slice(i, i + 2), 16);
  return [at(0), at(2), at(4), digits.length === 8 ? at(6) : opacity];
}

export const toCss = ([r, g, b, a]: Colour) => `rgba(${r},${g},${b},${a / 255})`;
export const alike = (a: Colour, b: Colour) => a.every((c, i) => c === b[i]);
