import { describe, expect, it } from 'vitest';
import type { Area, Element } from './api';
import { anchorOf, grow, Scene, snap, warnings } from './scene';

const element = (id: string, parent: string | null, area: Area, more: Partial<Element> = {}): Element => ({
  id,
  parent,
  area,
  name: id,
  note: '',
  raw: id,
  control: null,
  shown: true,
  by_game: false,
  text: null,
  picture: null,
  border: null,
  lines: [[], [], [], []],
  fill: null,
  rounding: [0, 0, 0, 0],
  added: false,
  locked: false,
  follows: null,
  shared: [],
  source: null,
  settings: [],
  extras: { shadow: null, glow: null, outline: null },
  effect_of: null,
  sample: false,
  ...more,
});

const elements = [
  // As big as the screen, like the game's own health panel.
  element('health', null, [0, 0, 1000, 500]),
  element('cross', 'health', [10, 400, 60, 60]),
  element('number', 'health', [20, 410, 40, 20]),
  element('buff', 'health', [500, 10, 40, 40], { shown: false }),
  element('feed', null, [600, 0, 400, 500], { by_game: true }),
];
const view = { elements, main: ['health', 'feed'], backdrop: null };

describe('Scene', () => {
  it('picks a group first, then the part', () => {
    const scene = new Scene(view, 1000, 500);
    expect(scene.pick(30, 415, null)?.id).toBe('health');
    expect(scene.pick(30, 415, 'health')?.id).toBe('number');
    expect(scene.pick(12, 455, 'number')?.id).toBe('cross');
    // By its outline or its name, but not the space inside.
    expect(scene.pick(605, 100, 'number')?.id).toBe('feed');
    expect(scene.pick(980, 30, null)?.id).toBe('feed');
    expect(scene.pick(800, 250, null)).toBeNull();
  });

  it('ignores the empty parts of a big group', () => {
    expect(new Scene(view, 1000, 500).pick(300, 200, null)).toBeNull();
  });

  it('measures a group by what shows in it', () => {
    const scene = new Scene(view, 1000, 500);
    expect(scene.extent(elements[0]!)).toEqual([10, 400, 60, 60]);
    const withBuff = new Scene(view, 1000, 500, { buff: true });
    expect(withBuff.extent(elements[0]!)).toEqual([10, 10, 530, 450]);
  });

  it('hides everything inside something hidden', () => {
    const scene = new Scene(view, 1000, 500, { health: false });
    expect(scene.visible().map((e) => e.id)).toEqual(['feed']);
  });

  it('trims what sticks out of the thing around it', () => {
    const box = element('box', null, [100, 100, 200, 100]);
    const at = (area: Area) => {
      const part = element('part', 'box', area);
      const scene = new Scene({ elements: [box, part], main: ['box'], backdrop: null }, 1000, 500);
      return [scene.trim(part), scene.isTrimmedAway(part)];
    };
    expect(at([100, 100, 200, 100])).toEqual([null, false]);
    expect(at([70, 150, 100, 70])).toEqual([[30, -50, -130, 20], false]);
    expect(at([310, 120, 20, 20])[1]).toBe(true);
    expect(at([150, 20, 20, 80])[1]).toBe(true);
    expect(at([290, 120, 20, 20])[1]).toBe(false);
  });

  it('ignores parts that are parked off screen', () => {
    const parked = element('spare', 'health', [9000, 0, 64, 24]);
    const scene = new Scene({ elements: [...elements, parked], main: ['health'], backdrop: null }, 1000, 500);
    expect(scene.extent(elements[0]!)).toEqual([10, 400, 60, 60]);
  });

  it('notices when something important is off screen', () => {
    const words = { text: {} as Element['text'] };
    const parts = [elements[0]!, element('number', 'health', [20, 410, 40, 20], words)];
    const at = (height: number) => new Scene({ elements: parts, main: ['health'], backdrop: null }, 1000, height);
    expect(at(500).lost()).toEqual([]);
    expect(at(500).boxes()).toEqual([[2, 82, 4, 4]]);
    expect(warnings([at(500), at(400)])).toEqual([undefined, 'health is off screen']);
    // Off screen everywhere is on purpose.
    expect(warnings([at(400), at(300)])).toEqual([undefined, undefined]);
  });

  it('notices things that run into each other on some shapes', () => {
    const words = { text: {} as Element['text'] };
    // One sticks to the left and one to the right, so they meet when it's narrow.
    const at = (width: number) =>
      new Scene(
        {
          elements: [
            element('health', null, [10, 10, 100, 40], words),
            element('ammo', null, [width - 110, 10, 100, 40], words),
          ],
          main: ['health', 'ammo'],
          backdrop: null,
        },
        width,
        500,
      );
    expect(warnings([at(1000), at(150)])).toEqual([undefined, 'health runs into ammo']);
    // Together everywhere is on purpose.
    expect(warnings([at(150), at(160)])).toEqual([undefined, undefined]);
  });
});

it('reads anchors from positions', () => {
  const at = (xpos: string, ypos: string) =>
    anchorOf(
      element('a', null, [0, 0, 1, 1], {
        settings: [
          { key: 'XPos', value: xpos, source: { file: '', line: 1, owner: 'hud' } },
          { key: 'ypos', value: ypos, source: { file: '', line: 1, owner: 'hud' } },
        ],
      }),
    );
  expect(at('r95', 'r55')).toBe('bottom right');
  expect(at('c-50', 'C0')).toBe('centre');
  expect(at('cs-0.5', '10')).toBe('top centre');
  expect(at('', '')).toBe('top left');
});

it('snaps the nearest edge or middle', () => {
  expect(snap(96, 50, [0, 100, 500], 6)).toEqual({ at: 100, line: 100 });
  expect(snap(472, 50, [0, 100, 500], 6)).toEqual({ at: 475, line: 500 });
  expect(snap(447, 50, [0, 100, 500], 6)).toEqual({ at: 450, line: 500 });
  expect(snap(200, 50, [0, 100, 500], 6)).toEqual({ at: 200, line: undefined });
});

it('grows away from the side it sticks to', () => {
  expect(grow([900, 400, 100, 50], 2, 'bottom right')).toEqual([800, 350, 200, 100]);
  expect(grow([450, 0, 100, 50], 2, 'top centre')).toEqual([400, 0, 200, 100]);
  expect(grow([0, 0, 100, 50], 2, 'top left')).toEqual([0, 0, 200, 100]);
});

describe('what can’t be changed', () => {
  const view = {
    main: ['menu', 'shade'],
    elements: [
      element('menu', null, [0, 0, 400, 300]),
      element('row', 'menu', [10, 10, 100, 20]),
      element('row~box', 'row', [10, 10, 10, 10], { sample: true, locked: true }),
      element('shade', null, [0, 0, 1000, 500], { locked: true, fill: [0, 0, 0, 173] }),
    ],
    backdrop: null,
  } as unknown as ConstructorParameters<typeof Scene>[0];
  const scene = new Scene(view, 1000, 500);

  it('lists the game’s stand-ins, locked, but keeps them out of clicks', () => {
    expect(scene.listed('row').map((e) => e.id)).toEqual(['row~box']);
    expect(scene.parts('row')).toHaveLength(0);
    expect(scene.fixed(scene.byId.get('row~box')!)).toBe(true);
    expect(scene.fixed(scene.byId.get('row')!)).toBe(false);
  });

  it('clicks through a shade that the game puts over everything', () => {
    expect(scene.pick(900, 450, null)).toBeNull();
    expect(scene.pick(20, 15, null)?.id).toBe('menu');
  });
});
