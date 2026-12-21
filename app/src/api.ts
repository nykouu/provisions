// What the window asks the Rust side for.
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { open as chooseFolder } from '@tauri-apps/plugin-dialog';

export type Area = [x: number, y: number, width: number, height: number];
export type Colour = [red: number, green: number, blue: number, opacity: number];
export type Owner = 'hud' | 'game';
export type Kind =
  | 'main-hud'
  | 'main-menu'
  | 'find-game'
  | 'casual-queue'
  | 'competitive-queue'
  | 'mvm-queue'
  | 'scoreboard'
  | 'class-select'
  | 'team-select'
  | 'spectating'
  | 'tournament'
  | 'freeze-cam'
  | 'round-end'
  | 'items'
  | 'loadout'
  | 'backpack'
  | 'crafting'
  | 'store'
  | 'waiting'
  | 'team-goal'
  | 'stalemate'
  | 'team-switch'
  | 'vote'
  | 'build-menu'
  | 'destroy-menu'
  | 'disguise-menu'
  | 'taunt-menu'
  | 'match-summary'
  | 'map-info'
  | 'server-message'
  | 'loading'
  | 'advanced-options'
  | 'stats'
  | 'contracts'
  | 'trading'
  | 'new-item'
  | 'item-picker';

/** What's going on in the game that the preview shows. */
export interface Moment {
  class: string;
  red: boolean;
  health: number | null;
  ammo: number | null;
  mode: string;
  /** What they're holding that has a meter. */
  holding?: string;
  /** Whether they're aiming at someone. */
  aiming?: boolean;
  /** Whether they're a Spy in disguise. */
  disguised?: boolean;
}

export interface Source {
  file: string;
  line: number;
  owner: Owner;
}

/** When an image button shows a picture: most of the time, while the pointer's over it, or while it's clicked. */
export type When = 'always' | 'hovered' | 'clicked';

export interface Setting {
  key: string;
  value: string;
  source: Source;
}

export interface Words {
  words: string;
  family: string;
  pixels: number;
  weight: number;
  colour: Colour;
  inset: number;
  /** 0 for left, 1 for the middle, 2 for right. */
  across: 0 | 1 | 2;
  /** 0 for top, 1 for the middle, 2 for the bottom. */
  down: 0 | 1 | 2;
  /** What the font does to the letters. */
  effects: { outline: boolean; shadow: boolean; blur: number; additive: boolean };
}

/** A colour and a size in pixels. */
export type Extra = [Colour, number] | null;

export interface Shown {
  name: string;
  tint: Colour | null;
  stretched: boolean;
  tiled: boolean;
  /** Corners that don't stretch: size in the picture, then on screen. */
  corners: [number, number, number, number] | null;
  /** Clockwise quarter turns that the game gives it. */
  turns: number;
  /** How far one of the HUD's own images was turned, clockwise. */
  degrees: number;
  /** The part of a sheet of pictures to show: left, top, width and height. */
  crop: Area | null;
}

export interface Element {
  id: string;
  parent: string | null;
  name: string;
  note: string;
  raw: string;
  control: string | null;
  area: Area;
  shown: boolean;
  by_game: boolean;
  text: Words | null;
  picture: Shown | null;
  border: Shown | null;
  /** From the outside in: left, right, top, bottom. */
  lines: [Colour[], Colour[], Colour[], Colour[]];
  fill: Colour | null;
  /** Top left, top right, bottom left, bottom right. */
  rounding: [number, number, number, number];
  /** This HUD added it, so it can be taken out again. */
  added: boolean;
  /** TF2 places it, so a HUD can't. */
  locked: boolean;
  /** What it's pinned to, if it follows something around. */
  follows: string | null;
  /** Other things that read the same lines, so they change along with it. */
  shared: string[];
  source: Source | null;
  settings: Setting[];
  /** Quick effects on it. */
  extras: { shadow: Extra; glow: Extra; outline: Extra };
  /** What it's a shadow or glow of, if it's one of those copies. */
  effect_of: string | null;
  /** A stand-in for what the game draws while it's played, such as a kill in the kill feed. */
  sample: boolean;
  /** How it looks under the pointer and while held down, for a preview. */
  states?: { hover: StateLook[]; press: StateLook[] };
  /** The screen it opens when clicked, for a preview. */
  goes?: Kind;
  /** Whether what's inside it scrolls, for a preview. */
  scrolls?: boolean;
}

/** How one element looks in a state: only what changes is given. */
export interface StateLook {
  id: string;
  fill?: Colour;
  colour?: Colour;
  picture?: Shown;
  border?: Shown;
}

/** One change an animation makes to an element over time. */
export interface Motion {
  id: string;
  property: 'x' | 'y' | 'w' | 'h' | 'alpha' | 'fg' | 'bg' | 'visible';
  to: number;
  colour?: Colour;
  curve: string;
  param: number;
  start: number;
  duration: number;
}

export interface View {
  elements: Element[];
  main: string[];
  backdrop: string | null;
}

export interface Request {
  kind: Kind;
  width: number;
  height: number;
  compact: boolean;
  moment: Moment;
  brief?: boolean;
}

export interface Installed {
  name: string;
  folder: string;
}

export interface Found {
  game: string | null;
  huds: Installed[];
  /** Moved out of the way to make room for another. */
  off: Installed[];
}

export interface Font {
  name: string;
  file: string;
  /** How far a line reaches above and below the baseline, at size 1. */
  line: [above: number, below: number] | null;
}

export interface Opened {
  /** The tab it's open in. */
  tab: number;
  name: string;
  folder: string | null;
  fonts: Font[];
  /** Whether the player's TF2 shows the compact layout. */
  plays_compact: boolean;
}

export type ShapeKind = 'rectangle' | 'rounded' | 'ellipse' | 'triangle' | 'star' | 'diamond';

/** A quick effect. Without a colour, it's taken away. */
export type Effect =
  | { kind: 'shadow'; colour: Colour | null; distance: number }
  | { kind: 'glow'; colour: Colour | null; size: number }
  | { kind: 'outline'; colour: Colour | null; size: number };

export type Change =
  | { do: 'place'; id: string; from: Area; to: Area; letters: boolean }
  | { do: 'anchor'; id: string; across: number; down: number }
  | { do: 'letters'; id: string; pixels: number }
  | { do: 'colour'; id: string; part: 'letters' | 'background' | 'picture'; colour: Colour }
  | { do: 'set'; id: string; key: string; value: string }
  | { do: 'reset'; id: string }
  | { do: 'picture'; id: string; name: string; when?: When }
  | { do: 'add'; id: string; area: Area; words: string; shape?: ShapeKind }
  | { do: 'stack'; id: string; front: boolean }
  | { do: 'rotate'; id: string; degrees: number }
  | { do: 'effect'; id: string; effect: Effect }
  | { do: 'remove'; id: string }
  | { do: 'font'; id: string; family: string; everywhere: boolean }
  | { do: 'file'; path: string; text: string };

/** A font on this computer. */
export interface Typeface {
  family: string;
  /** The font itself says that it mustn't be shared. */
  restricted: boolean;
}

export interface Ai {
  on: boolean;
  program: string;
  arguments: string[];
}

export interface ChangedByAi {
  hud: Opened;
  status: Status;
  another: boolean;
}

export interface Status {
  can_undo: boolean;
  can_redo: boolean;
  unsaved: boolean;
}

export type Saving =
  | { result: 'saved'; hud: Opened; status: Status; backup: string | null; restart: boolean }
  | { result: 'needs-name' }
  | { result: 'changed-outside'; files: string[] };

export interface Plan {
  copy: boolean;
  rivals: string[];
}

export const find = (chosen: string | null) => invoke<Found>('find', { chosen });
export const open = (game: string, folder: string | null) =>
  invoke<Opened>('open', { game, folder });
export const describe = (request: Request) => invoke<View>('describe', { request });
export const font = (name: string) => invoke<ArrayBuffer>('font', { name });
export const picture = ({ name, tint }: Shown) => invoke<ArrayBuffer>('picture', { name, tint });
export const menuFont = (game: string, secondary: boolean) =>
  invoke<ArrayBuffer>('menu_font', { game, secondary });
export const fileText = (file: string) => invoke<string>('file_text', { file });
export const showFile = (file: string) => invoke<void>('show_file', { file });
/** Adding something with an empty id makes it stand on its own. `file` is a picture on this computer, for changes that need one. */
export const change = (request: Request, change: Change, label: string, file: string | null) =>
  invoke<Status>('change', { request, change, label, file });
export const typefaces = () => invoke<Typeface[]>('typefaces');
export const fonts = () => invoke<Font[]>('fonts');
export const close = (tab: number) => invoke<void>('close', { tab });
/** Looks at another tab's HUD, which everything then works on. */
export const focus = (tab: number) => invoke<void>('focus', { tab });
/** Copies elements, with what's inside them. Says how many things that was. */
export const copy = (request: Request, ids: string[]) => invoke<number>('copy', { request, ids });
/** Puts what was copied last into this tab's HUD. */
export const paste = (request: Request, label: string) =>
  invoke<{ status: Status; made: string[] }>('paste', { request, label });
export const textFiles = () => invoke<[path: string, owner: Owner][]>('text_files');
/** Says whether AI apps can connect, after changing that if asked. */
export const ai = (on: boolean | null) => invoke<Ai>('ai', { on });
export const onChangedByAi = (then: (news: ChangedByAi) => void) =>
  listen<ChangedByAi>('changed-by-ai', ({ payload }) => then(payload));
export const status = () => invoke<Status>('status');
/** The animations that change something on a screen. */
export const animations = (request: Request) => invoke<string[]>('animations', { request });
/** What an animation does to a screen over time. */
export const animate = (request: Request, event: string) => invoke<Motion[]>('animate', { request, event });
export const undo = () => invoke<Status>('undo');
export const redo = () => invoke<Status>('redo');
export const save = (name: string | null, anyway: boolean) =>
  invoke<Saving>('save', { name, anyway, when: now() });
export const plan = () => invoke<Plan>('plan');
/** Says whether TF2 has to restart to notice. */
export const putInGame = () => invoke<boolean>('put_in_game', { when: now() });
export const startGame = () => invoke<void>('start_game');
export const showBackups = () => invoke<void>('show_backups');
export const PICTURES = ['png', 'apng', 'jpg', 'jpeg', 'webp', 'gif'];
let picking = false;
/** Asks for an image. A second ask while the first is open gets nothing. */
export async function pickPicture(): Promise<string | null> {
  if (picking) return null;
  picking = true;
  try {
    return await chooseFolder({ title: 'Choose an image', filters: [{ name: 'Images', extensions: PICTURES }] });
  } finally {
    picking = false;
  }
}
export const pickFolder = (title: string) => chooseFolder({ directory: true, title });

/** Errors from Rust are plain sentences already. */
export const explain = (error: unknown) =>
  typeof error === 'string' ? error : error instanceof Error ? error.message : String(error);

/** The date and time here, in an order that sorts well. */
function now(): string {
  const d = new Date();
  const two = (n: number) => String(n).padStart(2, '0');
  const day = [d.getFullYear(), two(d.getMonth() + 1), two(d.getDate())].join('-');
  return `${day} ${[d.getHours(), d.getMinutes(), d.getSeconds()].map(two).join('.')}`;
}
