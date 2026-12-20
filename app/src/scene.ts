// Works out what can be seen, clicked and said about a screen. No drawing.
import type { Area, Colour, Element, View, When } from './api';
import type { Anchor } from './kit/kit';

/** What the person has switched on or off, by element id. */
export type Eyes = Readonly<Record<string, boolean>>;

export class Scene {
  readonly byId: ReadonlyMap<string, Element>;
  private readonly children = new Map<string, Element[]>();

  constructor(
    readonly view: View,
    /** The size of the screen, in the same pixels as the areas. */
    private readonly width: number,
    private readonly height: number,
    private readonly eyes: Eyes = {},
  ) {
    this.byId = new Map(view.elements.map((e) => [e.id, e]));
    for (const e of view.elements) {
      // Shadows and glows go along with what they're of.
      if (!e.parent || e.effect_of || e.sample) continue;
      const list = this.children.get(e.parent);
      if (list) list.push(e);
      else this.children.set(e.parent, [e]);
    }
  }

  /** Whether stand-ins show what the game draws here. */
  hasStandIns(e: Element): boolean {
    return this.view.elements.some((other) => other.sample && other.parent === e.id);
  }

  parts(id: string): readonly Element[] {
    return this.children.get(id) ?? [];
  }

  /** What's listed inside it: its parts, then the game's stand-ins in it. */
  listed(id: string): readonly Element[] {
    const standIns = this.view.elements.filter((e) => e.sample && e.parent === id && !e.effect_of);
    return [...this.parts(id), ...standIns];
  }

  /** Whether it can't be changed at all: the game makes it, or it's a stand-in. */
  fixed(e: Element): boolean {
    return e.sample || e.locked;
  }

  /** Whether it's switched on, whatever it's inside. */
  isOn(e: Element): boolean {
    // Stand-ins go along with what they're copies of, or what they're in.
    const original = e.sample ? this.byId.get(e.id.split('~')[0]!) : undefined;
    if (original && original !== e) return this.isOn(original);
    const of = e.effect_of && this.byId.get(e.effect_of);
    if (of) return this.isOn(of);
    return this.eyes[e.id] ?? e.shown;
  }

  /** Whether it can be seen: it and everything around it is on. */
  isVisible(e: Element): boolean {
    for (let at: Element | undefined = e; at; at = at.parent ? this.byId.get(at.parent) : undefined) {
      if (!this.isOn(at)) return false;
    }
    return true;
  }

  /**
   * How much TF2 trims off each side, because it only draws things inside
   * what they're part of. Sides it doesn't trim are zero or less.
   */
  trim(e: Element): [left: number, top: number, right: number, bottom: number] | null {
    const [x, y, w, h] = e.area;
    const sides: [number, number, number, number] = [-Infinity, -Infinity, -Infinity, -Infinity];
    for (let up = e.parent && this.byId.get(e.parent); up; up = up.parent && this.byId.get(up.parent)) {
      const [left, top, wide, tall] = up.area;
      const over = [left - x, top - y, x + w - left - wide, y + h - top - tall];
      over.forEach((amount, i) => (sides[i] = Math.max(sides[i]!, amount)));
    }
    return sides.some((side) => side > 0) ? sides : null;
  }

  /** Whether all of it is trimmed off. */
  isTrimmedAway(e: Element): boolean {
    const [left, top, right, bottom] = (this.trim(e) ?? [0, 0, 0, 0]).map((side) => Math.max(side, 0)) as Area;
    return hasSize(e.area) && (left + right >= e.area[2] || top + bottom >= e.area[3]);
  }

  /** The outermost thing around an element, which is what people think of. */
  groupOf(e: Element): Element {
    let at = e;
    for (let up = at.parent && this.byId.get(at.parent); up; up = up.parent && this.byId.get(up.parent)) at = up;
    return at;
  }

  /**
   * The area to show as selected. Many groups are as big as the screen, so a
   * group is as big as what can be seen in it.
   */
  extent(e: Element): Area {
    return this.ink(e) ?? e.area;
  }

  /** The area that has something in it, if any of it is on screen. */
  private ink(e: Element): Area | null {
    const parts = this.parts(e.id).filter((p) => this.isOn(p));
    const areas = parts.map((p) => this.ink(p)).filter((a): a is Area => !!a);
    if ((showsSomething(e) || parts.length === 0) && this.isOnScreen(e.area) && !this.isTrimmedAway(e)) {
      areas.push(e.area);
    }
    return areas.length ? areas.reduce(around) : null;
  }

  /** An element and everything inside it. */
  family(e: Element): Set<string> {
    const ids = new Set([e.id]);
    const add = (id: string) => {
      for (const part of this.parts(id)) {
        ids.add(part.id);
        add(part.id);
      }
    };
    add(e.id);
    return ids;
  }

  /**
   * Which part of the screen something is measured from. Some groups are a
   * see-through sheet over the whole screen, so for those it's what's on them.
   */
  anchor(e: Element): Anchor {
    const sheet = e.area[2] >= this.width && e.area[3] >= this.height * 0.9;
    const first = this.parts(e.id).find((p) => this.isOn(p) && this.isOnScreen(p.area));
    return anchorOf(sheet && first ? first : e);
  }

  /** Lines that something being moved can snap to, across and down. */
  guides(e: Element): [across: number[], down: number[]] {
    const near = e.parent ? this.parts(e.parent) : this.mainThings();
    const areas = near.filter((o) => o !== e && this.isOn(o) && !o.by_game).map((o) => this.clip(this.extent(o)));
    const screen: Area = [0, 0, this.width, this.height];
    const lines = (at: 0 | 1) =>
      [screen, ...areas.filter(hasSize)].flatMap((a) => [a[at], a[at] + a[at + 2]! / 2, a[at] + a[at + 2]!]);
    return [lines(0), lines(1)];
  }

  isOnScreen([x, y, w, h]: Area): boolean {
    return w > 0 && h > 0 && x < this.width && y < this.height && x + w > 0 && y + h > 0;
  }

  /** The main things that can be seen, as percentages, for a small preview. */
  boxes(): Area[] {
    return this.mainThings()
      .map((e) => this.clip(this.extent(e)))
      .filter((a) => hasSize(a) && size(a) < this.width * this.height * 0.5)
      .map((a) => percent(a, this.width, this.height));
  }

  /** Important things that should show at this shape but are off screen. */
  lost(): Element[] {
    return this.mainThings().filter((e) => hasSize(e.area) && !this.ink(e));
  }

  /** Pairs of the main things that run into each other, by id. */
  bumps(): Map<string, [Element, Element]> {
    const things = this.mainThings()
      // What the game puts where it likes, such as a panel that slides over
      // the menu, is meant to cover things.
      .filter((e) => !this.covers(e) && !this.isArt(e) && !e.locked)
      .map((e) => [e, this.ink(e)] as const)
      .filter((pair): pair is readonly [Element, Area] => !!pair[1]);
    const found = new Map<string, [Element, Element]>();
    for (const [i, [a, inA]] of things.entries()) {
      for (const [b, inB] of things.slice(i + 1)) {
        // A pixel or two is rounding, not a problem.
        const across = Math.min(inA[0] + inA[2], inB[0] + inB[2]) - Math.max(inA[0], inB[0]);
        const down = Math.min(inA[1] + inA[3], inB[1] + inB[3]) - Math.max(inA[1], inB[1]);
        if (across > 2 && down > 2) found.set([a.id, b.id].sort().join(' '), [a, b]);
      }
    }
    return found;
  }

  /** A big picture, like a menu's character art, that things sit on. */
  private isArt(e: Element): boolean {
    const [, , w, h] = this.extent(e);
    const words = (x: Element): boolean => !!x.text || this.parts(x.id).some(words);
    return !words(e) && w * h > 0.15 * this.width * this.height;
  }

  private mainThings(): Element[] {
    return this.view.main
      .map((id) => this.byId.get(id))
      .filter((e): e is Element => !!e && !e.by_game && this.isVisible(e) && this.draws(e));
  }

  private draws(e: Element): boolean {
    return showsSomething(e) || this.parts(e.id).some((p) => this.isOn(p) && this.draws(p));
  }

  private clip([x, y, w, h]: Area): Area {
    const left = Math.max(x, 0);
    const top = Math.max(y, 0);
    return [left, top, Math.min(x + w, this.width) - left, Math.min(y + h, this.height) - top];
  }

  /** Everything visible, in the order it's drawn. */
  visible(): Element[] {
    return this.view.elements.filter((e) => this.isVisible(e) && hasSize(e.area));
  }

  /**
   * What a click lands on. The first click picks a whole group, and another
   * click inside it picks the part under the pointer.
   */
  pick(x: number, y: number, selected: string | null): Element | null {
    const hits = this.visible()
      .filter((e) => !e.effect_of && !e.sample)
      // A lone shade that the game puts over everything isn't what's meant.
      .filter((e) => !(e.locked && !e.parent && this.parts(e.id).length === 0))
      .filter((e) => (e.by_game ? this.onEdge(e, x, y) : e.parent || this.parts(e.id).length === 0) && contains(e.area, x, y))
      // The smallest is the most specific. On a tie, the one drawn last is on top.
      .sort(
        (a, b) =>
          size(a.area) - size(b.area) ||
          // For things over the whole screen, people mean the backdrop.
          (this.covers(a) && this.covers(b) ? this.order(a) - this.order(b) : this.order(b) - this.order(a)),
      );
    const hit = hits[0];
    if (!hit) return null;
    const group = this.groupOf(hit);
    const current = selected ? this.byId.get(selected) : undefined;
    return current && this.groupOf(current) === group ? hit : group;
  }

  /** Where the name goes on something that the game fills in. */
  label(e: Element): 'left' | 'center' | 'right' {
    const [x, , w] = e.area;
    if (w > this.width * 0.9) return 'center';
    return x + w / 2 > this.width / 2 ? 'right' : 'left';
  }

  /**
   * Places that the game fills in can cover half the screen, so they're only
   * picked by their outline or name.
   */
  private onEdge(e: Element, x: number, y: number): boolean {
    const [left, top, w, h] = e.area;
    const edge = 12;
    if (x < left + edge || x > left + w - edge || y < top + edge || y > top + h - edge) return true;
    const long = e.name.length * 13 + 28;
    const start = left + { left: 0, center: (w - long) / 2, right: w - long }[this.label(e)];
    return y < top + 46 && x >= start && x < start + long;
  }

  /** The colours that can be seen, most used first. */
  colours(): Colour[] {
    const found = new Map<string, { colour: Colour; count: number }>();
    for (const e of this.visible()) {
      for (const colour of [e.text?.colour, e.fill, e.picture?.tint]) {
        if (!colour || colour[3] === 0) continue;
        const one = found.get(colour.join());
        if (one) one.count += 1;
        else found.set(colour.join(), { colour, count: 1 });
      }
    }
    const sorted = [...found.values()].sort((a, b) => b.count - a.count);
    return sorted.slice(0, 14).map((one) => one.colour);
  }

  /** Whether it takes up the whole screen, like a backdrop. */
  covers({ area: [x, y, w, h] }: Element): boolean {
    return x <= 0 && y <= 0 && x + w >= this.width && y + h >= this.height;
  }

  private order(e: Element): number {
    return this.view.elements.indexOf(e);
  }
}

/**
 * What to say under each small preview. Something that's off screen at every
 * shape was put there on purpose, so it isn't mentioned.
 */
export function warnings(shapes: readonly Scene[]): (string | undefined)[] {
  const lost = shapes.map((scene) => scene.lost());
  const bumps = shapes.map((scene) => scene.bumps());
  return lost.map((here, i) => {
    const one = here.find((e) => lost.some((there) => !there.some((other) => other.id === e.id)));
    if (one) return `${one.name} is off screen`;
    // Things that are apart on another shape but meet on this one. Ones that
    // meet everywhere are meant to.
    const pair = [...bumps[i]!].find(([key]) => bumps.some((there) => !there.has(key)))?.[1];
    return pair && `${pair[0].name} runs into ${pair[1].name}`;
  });
}

const showsSomething = (e: Element) => e.by_game || !!(e.text || e.picture || e.border || e.fill);
const size = ([, , w, h]: Area) => w * h;
const hasSize = ([, , w, h]: Area) => w > 0 && h > 0;
const contains = ([ax, ay, w, h]: Area, x: number, y: number) =>
  x >= ax && y >= ay && x < ax + w && y < ay + h;

function around(a: Area, b: Area): Area {
  const x = Math.min(a[0], b[0]);
  const y = Math.min(a[1], b[1]);
  return [x, y, Math.max(a[0] + a[2], b[0] + b[2]) - x, Math.max(a[1] + a[3], b[1] + b[3]) - y];
}

const value = (e: Element, key: string) =>
  e.settings.find((s) => s.key.toLowerCase() === key)?.value.trim().toLowerCase() ?? '';

/** Which part of the screen something is measured from. */
export function anchorOf(e: Element): Anchor {
  const across = { r: 'right', c: 'centre' }[value(e, 'xpos')[0] ?? ''] ?? 'left';
  const down = { r: 'bottom', c: 'middle' }[value(e, 'ypos')[0] ?? ''] ?? 'top';
  if (across === 'centre' && down === 'middle') return 'centre';
  return `${down} ${across}` as Anchor;
}

/** Moves an edge or the middle onto a line if one is close enough. */
export function snap(
  at: number,
  length: number,
  lines: readonly number[],
  reach: number,
): { at: number; line: number | undefined } {
  let best = { at, line: undefined as number | undefined };
  let miss = reach;
  for (const line of lines) {
    for (const part of [0, length / 2, length]) {
      const away = Math.abs(at + part - line);
      if (away < miss) {
        miss = away;
        best = { at: line - part, line };
      }
    }
  }
  return best;
}

const SIDES = { left: 0, centre: 1, right: 2 } as const;
const ENDS = { top: 0, middle: 1, bottom: 2 } as const;

/** An anchor as numbers: 0, 1 or 2 across, then down. */
export function sides(anchor: Anchor): [across: 0 | 1 | 2, down: 0 | 1 | 2] {
  if (anchor === 'centre') return [1, 1];
  const [down, across] = anchor.split(' ') as [keyof typeof ENDS, keyof typeof SIDES];
  return [SIDES[across], ENDS[down]];
}

/** Grows an area without moving the side it's held by. */
export function grow([x, y, w, h]: Area, factor: number, anchor: Anchor): Area {
  const [across, down] = sides(anchor);
  return [x - (w * (factor - 1) * across) / 2, y - (h * (factor - 1) * down) / 2, w * factor, h * factor];
}

export const percent = ([x, y, w, h]: Area, width: number, height: number): Area => [
  (x / width) * 100,
  (y / height) * 100,
  (w / width) * 100,
  (h / height) * 100,
];

/** The image button that something is, or whose picture it is. */
export function imageButton(scene: Scene, e: Element): Element | undefined {
  const isButton = (x: Element | undefined) => x?.control?.toLowerCase() === 'ceximagebutton';
  if (isButton(e)) return e;
  const parent = e.parent ? scene.byId.get(e.parent) : undefined;
  return e.raw.toLowerCase() === 'subimage' && isButton(parent) ? parent : undefined;
}

/** The setting that holds an image button's picture for a moment. */
export const MOMENT_KEY: Record<When, string> = {
  always: 'image_default',
  hovered: 'image_armed',
  clicked: 'image_selected',
};

/** The picture an image button swaps to then, if it does. */
export function momentPicture(button: Element, when: When): string | null {
  const key = MOMENT_KEY[when];
  const value = button.settings.find((s) => s.key.toLowerCase() === key)?.value.trim();
  return value || null;
}

/** The screen as it looks while an image button is hovered or clicked. */
export function withMoment(view: View, buttonId: string, when: When): View {
  const button = view.elements.find((e) => e.id === buttonId);
  const name = button && momentPicture(button, when);
  if (!name) return view;
  const shows = (e: Element) =>
    e.picture && ((e.parent === buttonId && e.raw.toLowerCase() === 'subimage') || e.id === buttonId);
  return {
    ...view,
    elements: view.elements.map((e) => (shows(e) ? { ...e, picture: { ...e.picture!, name } } : e)),
  };
}
