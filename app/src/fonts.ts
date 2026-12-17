// Loads fonts from the player's own copy of TF2 and from the open HUD.
import * as api from './api';

const added = new Set<FontFace>();

async function add(name: string, load: () => Promise<ArrayBuffer>, temporary: boolean) {
  try {
    const face = await new FontFace(name, await load()).load();
    document.fonts.add(face);
    if (temporary) added.add(face);
  } catch {
    // The next font in the list is used instead.
  }
}

/** The fonts of TF2's menus, which the buttons and headings use. */
export const loadMenuFonts = (game: string) =>
  Promise.all([
    add('TF2 Build', () => api.menuFont(game, false), false),
    add('TF2 Secondary', () => api.menuFont(game, true), false),
  ]);

/** A HUD's font has its own name, so it can't change how the app looks. */
const hudName = (family: string) => `hud ${family}`;

const lines = new Map<string, api.Font['line']>();

export async function loadHudFonts(fonts: api.Font[]) {
  for (const face of added) document.fonts.delete(face);
  added.clear();
  measured.clear();
  lines.clear();
  for (const f of fonts) if (!lines.has(f.name.toLowerCase())) lines.set(f.name.toLowerCase(), f.line);
  await Promise.all(fonts.map((f) => add(hudName(f.name), () => api.font(f.name), true)));
}

const quoted = (name: string) => `"${name.replace(/["\\\n]/g, '')}"`;

export const familyOf = (name: string) =>
  `${quoted(hudName(name))}, ${quoted(name)}, "TF2 Secondary", Verdana, "DejaVu Sans", sans-serif`;

const measured = new Map<string, [above: number, below: number]>();
const pen = document.createElement('canvas').getContext('2d');

/** The line that this browser would make, at size 1. */
function measure(name: string, weight: number): [above: number, below: number] {
  const key = `${weight} ${name}`;
  let line = measured.get(key);
  if (!line) {
    line = [0.95, 0.25];
    if (pen) {
      pen.font = `${weight} 100px ${familyOf(name)}`;
      const m = pen.measureText('Hg');
      if (m.fontBoundingBoxAscent > 0) line = [m.fontBoundingBoxAscent / 100, m.fontBoundingBoxDescent / 100];
    }
    measured.set(key, line);
  }
  return line;
}

/**
 * Fits a font into a line of this many pixels the way TF2 does. The game and
 * the browser disagree about how tall a font's line is, so this gives the CSS
 * size and how far down to move the letters.
 */
export function fit(name: string, weight: number, pixels: number): { size: number; down: number } {
  const [above, below] = measure(name, weight);
  const [gameAbove, gameBelow] = lines.get(name.toLowerCase()) ?? [above, below];
  const size = Math.floor(pixels / (gameAbove + gameBelow));
  const browserTop = (pixels - (above + below) * size) / 2;
  return { size, down: gameAbove * size - (browserTop + above * size) };
}
