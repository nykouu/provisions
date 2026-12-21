// The editor's window: what's on the screen, the screen itself, and details.
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import * as api from './api';
import { Ask, AskName, AskWords } from './Ask';
import { ContextMenu, type Item } from './ContextMenu';
import { Details } from './Details';
import { FileView } from './FileView';
import { FontPicker } from './FontPicker';
import { loadHudFonts } from './fonts';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { Button, Checkbox, IconButton, Notice, RatioPreview } from './kit/kit';
import { Scene, warnings, withMoment, type Eyes } from './scene';
import { MomentBar, USUAL } from './MomentBar';
import { AskShape } from './Shapes';
import { SideList } from './SideList';
import { chosenTogether, Preview, Snapshot, Stage, type Move, type Playing, type Spot } from './Stage';
import { SHAPES, useEditor } from './useEditor';

/** Every screen, in groups. The two that people change most come first. */
const GROUPS: Record<string, Record<string, api.Kind>> = {
  'Most used': { 'In-game': 'main-hud', 'Main menu': 'main-menu' },
  'Match screens': {
    Scoreboard: 'scoreboard',
    'Class select': 'class-select',
    'Team select': 'team-select',
    Spectating: 'spectating',
    'Spectating a tournament': 'tournament',
    'After dying': 'freeze-cam',
    'Round results': 'round-end',
    'Waiting for players': 'waiting',
    'Round goal': 'team-goal',
    'Sudden death': 'stalemate',
    'Teams switching sides': 'team-switch',
    'Match summary': 'match-summary',
  },
  'In-game menus': {
    'Build menu': 'build-menu',
    'Destroy menu': 'destroy-menu',
    'Disguise menu': 'disguise-menu',
    'Taunt menu': 'taunt-menu',
    Vote: 'vote',
  },
  'Joining a server': {
    'Map info': 'map-info',
    'Server message': 'server-message',
    'Loading screen': 'loading',
  },
  Items: {
    Items: 'items',
    Loadout: 'loadout',
    Stats: 'stats',
    Backpack: 'backpack',
    Crafting: 'crafting',
    'Mann Co. Store': 'store',
    Trading: 'trading',
    'New item': 'new-item',
    'Item picker': 'item-picker',
  },
  Menus: {
    'Find a game': 'find-game',
    'Casual queue': 'casual-queue',
    'Competitive queue': 'competitive-queue',
    'Mann vs. Machine queue': 'mvm-queue',
    'Advanced options': 'advanced-options',
    Contracts: 'contracts',
  },
};
/** How tall the small view of each screen shape is, so all five fit in a row. */
const THUMB = 76;

const SCREENS: Record<string, api.Kind> = Object.assign({}, ...Object.values(GROUPS));

/** What a tab remembers about its view while another tab is looked at. */
export interface Keep {
  screen: string;
  shape: number;
  compact: boolean;
}

/** How a tab starts. */
export const firstKeep = (hud: api.Opened): Keep => ({ screen: 'In-game', shape: 2, compact: hud.plays_compact });

const sceneFor = (view: api.View, shape: number, eyes: Eyes) =>
  new Scene(view, SHAPES[shape]!.width, SHAPES[shape]!.height, eyes);

/** A question that's open, and what happens after it. */
type Asking =
  | { what: 'name'; error: string | null; then: () => void }
  | { what: 'conflict'; files: string[]; then: () => void }
  | { what: 'leave'; then: () => void }
  | { what: 'switch'; rivals: string[] }
  | { what: 'ready'; restart: boolean }
  | { what: 'words'; of: api.Element | null; at: [number, number] | null; title: string }
  | { what: 'shape'; of: api.Element | null; at: [number, number] | null }
  | { what: 'reword'; id: string; old: string }
  | { what: 'font'; id: string; words: string; family: string };

interface Props {
  hud: api.Opened;
  /** The last thing an AI app did to this HUD. */
  news: api.ChangedByAi | null;
  keep: Keep;
  onKeep: (keep: Keep) => void;
  /** The HUD's name or fonts changed, or whether it has unsaved changes. */
  onHud: (hud: api.Opened, unsaved: boolean) => void;
  /** Asks to close the tab, so changes can be saved first. Goes up each time. */
  closing: { asked: number; then: () => void } | null;
  /** How many things are copied, from any tab. */
  copied: number;
  onCopied: (count: number) => void;
}

export function Viewer({ hud: opened, news, keep, onKeep, onHud, closing, copied, onCopied }: Props) {
  const [hud, setHud] = useState(opened);
  const [tab, setTab] = useState(keep.screen in SCREENS ? keep.screen : 'In-game');
  const [shape, setShape] = useState(keep.shape);
  const [compact, setCompact] = useState(keep.compact);
  useEffect(() => onKeep({ screen: tab, shape, compact }), [tab, shape, compact]);
  const [eyes, setEyes] = useState<Eyes>({});
  const [selected, choose] = useState<string | null>(null);
  /** Others chosen along with it, with Shift. */
  const [also, setAlso] = useState<ReadonlySet<string>>(new Set());
  /** An image button shown as it looks while hovered or clicked. */
  const [preview, setPreview] = useState<{ button: string; when: api.When } | null>(null);
  /** Chooses one thing on its own. */
  const setSelected = useCallback((id: string | null) => {
    choose(id);
    setAlso(new Set());
    setPreview(null);
  }, []);
  /** Adds one more to what's chosen, or takes it away again. */
  const toggleChosen = (id: string) => {
    if (!selected) return setSelected(id);
    if (id === selected) {
      // The next one along takes its place.
      const [next, ...rest] = [...also];
      choose(next ?? null);
      setAlso(new Set(rest));
      return;
    }
    const next = new Set(also);
    if (!next.delete(id)) next.add(id);
    setAlso(next);
  };
  const [big, setBig] = useState(false);
  /** Whether the screen works the way it does in the game, instead of being edited. */
  const [trying, setTrying] = useState(false);
  const [playing, setPlaying] = useState<Playing | null>(null);
  const [events, setEvents] = useState<string[]>([]);
  const [event, setEvent] = useState('');
  const [advanced, setAdvanced] = useState(false);
  const [file, setFile] = useState<{ file: string; line: number } | null>(null);
  const [moment, setMoment] = useState(USUAL);
  const [pretending, setPretending] = useState(false);
  const [asking, setAsking] = useState<Asking | null>(null);
  const [menu, setMenu] = useState<{ id: string | null; spot: Spot } | null>(null);
  const [zoomTools, setZoomTools] = useState<HTMLElement | null>(null);
  const locate = useRef<((x: number, y: number) => [number, number] | null) | null>(null);
  const [toast, setToast] = useState<ReactNode>(null);
  /** Whether something was saved that TF2 only reads when it starts. */
  const restart = useRef(false);

  const editor = useEditor(SCREENS[tab]!, compact, shape, moment);
  const { loaded, version, refresh, status, move, setMove, change, undo, redo, settled, setError } = editor;

  const scene = useMemo(
    () =>
      loaded &&
      sceneFor(preview ? withMoment(loaded.view, preview.button, preview.when) : loaded.view, loaded.shape, eyes),
    [loaded, eyes, preview],
  );
  const small = useMemo(() => loaded?.small.map((view, i) => sceneFor(view, i, eyes)), [loaded, eyes]);
  const problems = useMemo(() => warnings(small ?? []), [small]);
  const choice = selected ? scene?.byId.get(selected) : undefined;

  // Something new is chosen right away, ready to be put in its place.
  const before = useRef<ReadonlySet<string> | null>(null);
  const expectNew = () => (before.current = new Set(loaded?.view.elements.map((e) => e.id)));
  const add = (e: api.Element | null, area: api.Area, words: string, path: string | null, shape?: api.ShapeKind) => {
    expectNew();
    void change({ do: 'add', id: e?.id ?? '', area, words, shape }, '', path);
  };
  useEffect(() => {
    const known = before.current;
    const made = known && loaded?.view.elements.find((e) => e.added && !known.has(e.id));
    if (!made) return;
    before.current = null;
    setSelected(made.id);
  }, [loaded]);

  const drop = (to: Move) => {
    setMove(to);
    if (!scene) return;
    const main = scene.byId.get(to.id);
    const together = main && also.size && to.id === selected ? chosenTogether(scene, main, also) : null;
    if (!together || together.length < 2) {
      const letters = scene.parts(to.id).length > 0;
      void change({ do: 'place', id: to.id, from: to.from, to: to.to, letters });
      return;
    }
    // The box went round all of them, so each one keeps its place in it.
    const [sx, sy] = [to.to[2] / to.from[2] || 1, to.to[3] / to.from[3] || 1];
    const label = `together ${Date.now()}`;
    for (const e of together) {
      const from = scene.extent(e);
      const there: api.Area = [
        to.to[0] + (from[0] - to.from[0]) * sx,
        to.to[1] + (from[1] - to.from[1]) * sy,
        from[2] * sx,
        from[3] * sy,
      ];
      void change({ do: 'place', id: e.id, from, to: there, letters: scene.parts(e.id).length > 0 }, label);
    }
  };


  /** Saves, asking whatever needs asking, then carries on. */
  const save = useCallback(
    async (then: () => void, name: string | null = null, anyway = false) => {
      await settled();
      try {
        const saving = await api.save(name, anyway);
        if (saving.result === 'needs-name') {
          setAsking({ what: 'name', error: null, then });
        } else if (saving.result === 'changed-outside') {
          setAsking({ what: 'conflict', files: saving.files, then });
        } else {
          setAsking(null);
          setHud(saving.hud);
          editor.setStatus(saving.status);
          restart.current ||= saving.restart;
          setToast(
            saving.backup ? (
              <Notice kind="ok" title="Saved">
                The original is in your backups.{' '}
                <Button kind="link" onClick={() => api.showBackups().catch((e) => setError(api.explain(e)))}>
                  Show backups
                </Button>
              </Notice>
            ) : null,
          );
          then();
        }
      } catch (e) {
        if (name === null) setError(api.explain(e));
        else setAsking({ what: 'name', error: api.explain(e), then });
      }
    },
    [settled, setError, editor.setStatus],
  );

  const putInGame = useCallback(async () => {
    try {
      const noticed = await api.putInGame();
      setAsking({ what: 'ready', restart: noticed || restart.current });
      restart.current = false;
    } catch (e) {
      setAsking(null);
      setError(api.explain(e));
    }
  }, [setError]);

  const tryIt = useCallback(
    () =>
      save(async () => {
        try {
          const { rivals } = await api.plan();
          if (rivals.length) setAsking({ what: 'switch', rivals });
          else await putInGame();
        } catch (e) {
          setError(api.explain(e));
        }
      }),
    [save, putInGame, setError],
  );

  useEffect(() => {
    if (!toast) return;
    const timer = setTimeout(() => setToast(null), 8000);
    return () => clearTimeout(timer);
  }, [toast]);

  // Fonts made for a new letter size are the same files, but a saved HUD can
  // bring its own.
  useEffect(() => void loadHudFonts(hud.fonts), [hud.fonts]);
  useEffect(() => {
    let wanted = true;
    api.fonts().then(
      (fonts) =>
        wanted && setHud((hud) => (JSON.stringify(hud.fonts) === JSON.stringify(fonts) ? hud : { ...hud, fonts })),
      () => undefined,
    );
    return () => {
      wanted = false;
    };
  }, [version]);

  useEffect(() => {
    if (!news) return;
    setHud(news.hud);
    editor.setStatus(news.status);
    refresh();
  }, [news, refresh, editor.setStatus]);

  /**
   * Where something new goes: in the middle of its group or of the screen, or
   * around a place on it.
   */
  const spotIn = (e: api.Element | null, width: number, height: number, at?: [number, number] | null): api.Area => {
    const screen = SHAPES[shape]!;
    const [x, y, w, h] = at ? [...at, 0, 0] : e ? scene!.extent(e) : [0, 0, screen.width, screen.height];
    const unit = screen.height / 480;
    const [wide, tall] = [width * unit, height * unit];
    return [x + (w - wide) / 2, y + (h - tall) / 2, wide, tall];
  };
  const newPicture = (e: api.Element | null, path: string, at?: [number, number] | null) => {
    const size = e ? 40 : 90;
    add(e, spotIn(e, size, size, at), '', path);
  };
  const addPicture = async (e: api.Element | null, at?: [number, number]) => {
    const path = await api.pickPicture();
    if (path) newPicture(e, path, at);
  };
  const addWords = (e: api.Element | null, at: [number, number] | null = null) =>
    setAsking({ what: 'words', of: e, at, title: e ? `Add text to ${scene!.groupOf(e).name}` : 'Add text' });
  const addShape = (e: api.Element | null, at: [number, number] | null = null) => setAsking({ what: 'shape', of: e, at });
  const usePicture = (e: api.Element, path: string) => {
    // A picture takes the place of a 3D backdrop, as something new.
    if (e.picture?.name.startsWith('model:')) expectNew();
    void change({ do: 'picture', id: e.id, name: '' }, '', path);
  };
  const changePicture = async (e: api.Element) => {
    const path = await api.pickPicture();
    if (path) usePicture(e, path);
  };
  /** Gives an image button a picture for while it's hovered or clicked, or takes it away. */
  const momentPicture = async (e: api.Element, when: api.When, remove = false) => {
    const path = remove ? null : await api.pickPicture();
    if (!remove && !path) return;
    await change({ do: 'picture', id: e.id, name: '', when }, '', path);
    setPreview(remove ? null : { button: e.id, when });
  };
  const openFont = (e: api.Element) =>
    e.text && setAsking({ what: 'font', id: e.id, words: e.text.words, family: e.text.family });

  /** What a right click offers. */
  const menuFor = (e: api.Element | undefined, spot: Spot['screen'] | null): Item[][] => {
    const fresh: Item[] = [
      { label: spot ? 'Add an image here' : 'Add an image', onPick: () => void addPicture(null, spot ?? undefined) },
      { label: spot ? 'Add text here' : 'Add text', onPick: () => addWords(null, spot) },
      { label: spot ? 'Add a shape here' : 'Add a shape', onPick: () => addShape(null, spot) },
    ];
    const history: Item[] = [
      { label: 'Undo', keys: 'Ctrl Z', disabled: !status.can_undo, onPick: () => void undo() },
      { label: 'Redo', keys: 'Ctrl Y', disabled: !status.can_redo, onPick: () => void redo() },
    ];
    const clip: Item[] = [
      ...(e ? [{ label: 'Copy', keys: 'Ctrl C', onPick: () => void copy() }] : []),
      { label: 'Paste', keys: 'Ctrl V', disabled: !copied, onPick: () => void paste() },
    ];
    if (!e || !scene) return [fresh, clip, history];
    const group = scene.groupOf(e);
    const written = e.settings.find((s) => s.key.toLowerCase() === 'labeltext')?.value ?? '';
    const own: Item[] = [];
    if (canChangePicture(e)) {
      own.push({ label: e.added ? 'Change the image' : 'Use your own image', onPick: () => void changePicture(e) });
    };
    if (e.text && !e.locked && scene.parts(e.id).length === 0) {
      // Where the game writes something, words of your own wouldn't last.
      if (written && !written.includes('%')) {
        own.push({ label: 'Change the text', onPick: () => setAsking({ what: 'reword', id: e.id, old: e.text!.words }) });
      }
      own.push({ label: 'Change the font', onPick: () => openFont(e) });
    }
    const order: Item[] = e.locked
      ? []
      : [
          { label: 'Bring to front', onPick: () => void change({ do: 'stack', id: e.id, front: true }) },
          { label: 'Send to back', onPick: () => void change({ do: 'stack', id: e.id, front: false }) },
        ];
    const find: Item[] = [];
    if (group !== e) find.push({ label: `Choose all of ${group.name}`, onPick: () => setSelected(group.id) });
    if (e.source) find.push({ label: 'Show in file', onPick: () => setFile(e.source) });
    find.push({
      label: scene.isOn(e) ? 'Hide in this preview' : 'Show in this preview',
      onPick: () => setEyes({ ...eyes, [e.id]: !scene.isOn(e) }),
    });
    const last: Item[] = e.added
      ? [{ label: 'Take out', keys: 'Delete', onPick: () => void change({ do: 'remove', id: e.id }) }]
      : e.locked
        ? []
        : [{ label: 'Reset', onPick: () => void change({ do: 'reset', id: e.id }) }];
    return [own, order, clip, fresh, find, last];
  };

  // A picture dropped on the chosen picture replaces it. Anywhere else, it
  // becomes something new.
  const dropped = useRef((_paths: string[], _x: number, _y: number) => undefined as void);
  dropped.current = (paths, x, y) => {
    const path = paths.find((p) => api.PICTURES.includes(p.slice(p.lastIndexOf('.') + 1).toLowerCase()));
    if (asking) return;
    const at = locate.current?.(x, y) ?? null;
    if (!path) setError('Only images can be dropped here: PNG, JPEG, WebP or GIF.');
    else if (choice && at && canChangePicture(choice) && isIn(at, choice.area)) usePicture(choice, path);
    else newPicture(null, path, at);
  };
  useEffect(() => {
    const stop = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type !== 'drop' || !payload.paths.length) return;
      const { x, y } = payload.position;
      dropped.current(payload.paths, x / window.devicePixelRatio, y / window.devicePixelRatio);
    });
    return () => void stop.then((f) => f());
  }, []);

  useEffect(() => onHud(hud, status.unsaved), [hud, status.unsaved]);
  // The animations that do something on this screen, for the preview.
  const request = (): api.Request => {
    const size = SHAPES[shape]!;
    return { kind: SCREENS[tab]!, compact, moment, width: size.width, height: size.height };
  };
  useEffect(() => {
    setPlaying(null);
    if (!trying) return;
    let wanted = true;
    api.animations(request()).then(
      (found) => {
        if (!wanted) return;
        setEvents(found);
        setEvent((old) => (found.includes(old) ? old : (found[0] ?? '')));
      },
      () => wanted && setEvents([]),
    );
    return () => {
      wanted = false;
    };
  }, [trying, tab, shape, compact, version]);
  const play = async (name: string) => {
    if (!name) return;
    try {
      const motions = await api.animate(request(), name);
      setPlaying({ motions, began: performance.now() });
    } catch (e) {
      setError(api.explain(e));
    }
  };
  // An animation that ends stays where it ended, as in the game.
  const stopPlaying = useCallback(() => undefined, []);
  // Nothing stays chosen while trying it out, and Escape goes back to editing.
  useEffect(() => {
    if (!trying) return;
    setSelected(null);
    const onKey = (e: KeyboardEvent) => e.key === 'Escape' && setTrying(false);
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [trying]);
  /** Opens the screen a button leads to, staying in the preview. */
  const go = (kind: api.Kind) => {
    const name = Object.keys(SCREENS).find((n) => SCREENS[n] === kind);
    if (name) changeTab(name);
  };
  // The app asks before a tab closes, or the window does.
  useEffect(() => {
    if (!closing) return;
    // What's on screen may not have caught up with the HUD yet.
    api.status().then(
      (now) => (now.unsaved ? setAsking({ what: 'leave', then: closing.then }) : closing.then()),
      () => closing.then(),
    );
  }, [closing?.asked]);

  /** Copies what's chosen, for this tab or another. */
  const copy = useCallback(async () => {
    if (!choice) return;
    const ids = [choice.id, ...also];
    const size = SHAPES[shape]!;
    try {
      const count = await api.copy({ kind: SCREENS[tab]!, compact, moment, width: size.width, height: size.height }, ids);
      if (count) onCopied(count);
      else setError('There’s nothing there that can be copied.');
    } catch (e) {
      setError(api.explain(e));
    }
  }, [choice, also, shape, tab, compact, moment, onCopied, setError]);
  /** Puts what was copied here, where it was on its own screen. */
  const paste = useCallback(async () => {
    await settled();
    const size = SHAPES[shape]!;
    try {
      const pasted = await api.paste(
        { kind: SCREENS[tab]!, compact, moment, width: size.width, height: size.height },
        `paste ${Date.now()}`,
      );
      editor.setStatus(pasted.status);
      refresh();
      const [first, ...rest] = pasted.made;
      if (first) {
        choose(first);
        setAlso(new Set(rest));
      }
    } catch (e) {
      setError(api.explain(e));
    }
  }, [settled, shape, tab, compact, moment, refresh, setError, editor.setStatus]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (asking) return;
      const ctrl = e.ctrlKey || e.metaKey;
      const key = e.key.toLowerCase();
      if (ctrl && key === 's') void save(() => undefined);
      // A preview only looks; editing waits until it's over.
      else if (trying) return;
      else if (
        (e.target instanceof HTMLInputElement && e.target.type !== 'checkbox') ||
        e.target instanceof HTMLTextAreaElement ||
        e.target instanceof HTMLSelectElement
      )
        return;
      else if (ctrl && key === 'c' && choice) void copy();
      else if (ctrl && key === 'v' && copied) void paste();
      else if (ctrl && key === 'z' && !e.shiftKey) void undo();
      else if (ctrl && (key === 'y' || key === 'z')) void redo();
      else if (key === 'escape') setSelected(null);
      else if (key === 'delete' && choice?.added) void change({ do: 'remove', id: choice.id });
      else if (key.startsWith('arrow') && choice && scene && !choice.locked && !ctrl && !e.altKey) {
        if (e.target instanceof HTMLElement && e.target.role === 'tab') return;
        // The smallest step that the files can hold.
        const step = (SHAPES[shape]!.height / 480) * (e.shiftKey ? 10 : 1);
        const [dx, dy] = { arrowleft: [-step, 0], arrowright: [step, 0], arrowup: [0, -step], arrowdown: [0, step] }[
          key
        ] as [number, number];
        const chosen = [choice, ...[...also].map((id) => scene.byId.get(id))].filter(
          (e): e is api.Element => !!e && !e.locked && !e.sample,
        );
        const label = `nudge ${chosen.map((e) => e.id).join(' ')}`;
        for (const e of chosen) {
          const from = scene.extent(e);
          const to: api.Area = [from[0] + dx, from[1] + dy, from[2], from[3]];
          void change({ do: 'place', id: e.id, from, to, letters: false }, label);
        }
      } else return;
      e.preventDefault();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [asking, choice, also, scene, shape, change, undo, redo, save, setSelected, copy, paste, copied, trying]);

  const changeTab = (name: string) => {
    setTab(name);
    setSelected(null);
  };
  const main = scene?.view.main.map((id) => scene.byId.get(id)!).filter((e) => !e.effect_of) ?? [];
  const others =
    scene?.view.elements.filter((e) => !e.parent && !e.effect_of && !scene.view.main.includes(e.id)) ?? [];
  // A HUD has two layouts, and TF2 only shows one of them.
  const unseen =
    compact === hud.plays_compact
      ? null
      : `Your TF2 won’t show this layout, because its minimal HUD is turned ${compact ? 'off' : 'on'}`;
  const at = loaded && SHAPES[loaded.shape]!;

  return (
    <div className="hk viewer">
      <header className="hk-bar">
        <div>
          <span className="hk-name">{hud.name}</span>
          <span className="muted saved" role="status">
            {status.unsaved ? 'Not saved yet' : hud.folder ? 'Saved' : ''}
          </span>
        </div>
        <div className="screens">
          <span className="hk-select" data-on>
            <select aria-label="Screen" value={tab} onChange={(e) => changeTab(e.target.value)}>
              {Object.entries(GROUPS).map(([group, list]) => (
                <optgroup key={group} label={group}>
                  {Object.keys(list).map((name) => (
                    <option key={name}>{name}</option>
                  ))}
                </optgroup>
              ))}
            </select>
          </span>
        </div>
        <div className="end">
          <IconButton icon="undo" label="Undo" bare disabled={!status.can_undo} onClick={undo} />
          <IconButton icon="redo" label="Redo" bare disabled={!status.can_redo} onClick={redo} />
          <Button disabled={!status.unsaved} onClick={() => save(() => undefined)}>
            Save
          </Button>
          <Button kind="primary" icon="play" onClick={tryIt}>
            Try it in TF2
          </Button>
        </div>
      </header>

      <div className="columns">
        {!big && !file && (
          <aside aria-label="On this screen" className="hk-panel list">
            <h2 className="hk-caps">On this screen</h2>
            <p className="hint">The eyes only change this preview.</p>
            {scene && (
              <SideList
                scene={scene}
                kind={SCREENS[tab]!}
                main={main}
                others={others}
                selected={selected}
                also={also}
                onSelect={(id, adding) => (adding ? toggleChosen(id) : setSelected(id))}
                onMenu={(id, at) => setMenu({ id, spot: { window: at, screen: [-1, -1] } })}
                onVisible={(id, on) => setEyes({ ...eyes, [id]: on })}
              />
            )}
          </aside>
        )}

        <main>
          <div className="tools">
            <Checkbox label="Compact" checked={compact} onChange={setCompact} />
            <span ref={setZoomTools} className="zooming" />
            {unseen && (
              <span className="unseen" role="status">
                {unseen}
              </span>
            )}
            {tab === 'In-game' && (
              <Button kind="plate" onClick={() => setPretending(!pretending)}>
                {pretending ? 'Hide the match' : 'Change the match'}
              </Button>
            )}
            <Button kind="plate" onClick={() => setFile(file ? null : { file: 'scripts/hudlayout.res', line: 1 })}>
              {file ? 'Close files' : 'Files'}
            </Button>
            {!file && (
              <Button kind="plate" onClick={() => setBig(!big)}>
                {big ? 'Show everything' : 'Bigger view'}
              </Button>
            )}
            <Button kind={trying ? 'primary' : 'plate'} aria-pressed={trying} onClick={() => setTrying(!trying)}>
              {trying ? 'Stop preview' : 'Preview'}
            </Button>
          </div>
          {trying && (
            <div className="tools preview-bar" role="toolbar" aria-label="Preview">
              <span className="muted">Hover, click and scroll as you would in the game.</span>
              {events.length > 0 && (
                <>
                  <span className="hk-select">
                    <select aria-label="Animation" value={event} onChange={(e) => setEvent(e.target.value)}>
                      {events.map((name) => (
                        <option key={name} value={name}>
                          {name}
                        </option>
                      ))}
                    </select>
                  </span>
                  <Button kind="plate" onClick={() => void play(event)}>
                    {playing ? 'Play again' : 'Play'}
                  </Button>
                </>
              )}
            </div>
          )}
          {pretending && tab === 'In-game' && <MomentBar moment={moment} onChange={setMoment} />}
          {scene && at && trying && (
            <Preview
              scene={scene}
              kind={loaded.kind}
              width={at.width}
              height={at.height}
              playing={playing}
              eyes={eyes}
              onDone={stopPlaying}
              onGo={go}
            />
          )}
          {scene && at && !trying && (
            <Stage
              scene={scene}
              kind={loaded.kind}
              width={at.width}
              height={at.height}
              selected={selected}
              also={also}
              onToggle={toggleChosen}
              move={move}
              onMove={setMove}
              onDrop={drop}
              onRotate={(id, degrees) => void change({ do: 'rotate', id, degrees }, `rotate ${id}`)}
              onMenu={(id, spot) => setMenu({ id, spot })}
              tools={zoomTools}
              locate={locate}
              onSelect={(id) => {
                setSelected(id);
                // The file follows along.
                const source = file && id ? scene.byId.get(id)?.source : null;
                if (source) setFile(source);
              }}
            />
          )}
          {!big && small && (
            <section aria-label="Screen shapes" className="shapes">
              {problems.some(Boolean) && (
                <ul className="shape-problems" aria-label="Problems found">
                  {SHAPES.map((s, i) =>
                    problems[i] ? (
                      <li key={s.name}>
                        <button type="button" onClick={() => setShape(i)}>
                          <b>{s.name}</b> {problems[i]}
                        </button>
                      </li>
                    ) : null,
                  )}
                </ul>
              )}
              {SHAPES.map((s, i) => (
                <RatioPreview
                  key={s.name}
                  ratio={s.name}
                  tall={THUMB}
                  selected={i === shape}
                  problem={problems[i] && 'Problems Found'}
                  note="No problems found"
                  onClick={() => setShape(i)}
                >
                  <Snapshot scene={small[i]!} kind={loaded!.kind} width={s.width} height={s.height} tall={THUMB} />
                </RatioPreview>
              ))}
            </section>
          )}
        </main>

        <aside aria-label={file ? 'File' : 'Details'} className={`hk-panel side ${file ? 'files' : ''}`}>
          {file && (
            <FileView
              source={file}
              version={version}
              onOpen={(path) => setFile({ file: path, line: 1 })}
              onChange={change}
              onClose={() => setFile(null)}
            />
          )}
          {scene && !file && (
            <Details
              scene={scene}
              screen={SHAPES[loaded!.shape]!}
              choice={choice}
              onSelect={setSelected}
              onOpenFile={setFile}
              onChange={change}
              onPicture={changePicture}
              onMomentPicture={(e, when, remove) => void momentPicture(e, when, remove)}
              preview={preview?.when ?? 'always'}
              onPreview={(button, when) => setPreview(when === 'always' ? null : { button, when })}
              onAddPicture={addPicture}
              onAddWords={addWords}
              onAddShape={addShape}
              onFont={openFont}
              custom={hud.folder !== null}
              advanced={advanced}
              onAdvanced={setAdvanced}
            />
          )}
        </aside>
      </div>

      {editor.error ? (
        <div className="toast" role="alert">
          <Notice kind="error" title="That didn’t work">
            {editor.error}{' '}
            <Button kind="link" onClick={() => setError(null)}>
              Close
            </Button>
          </Notice>
        </div>
      ) : (
        toast && <div className="toast">{toast}</div>
      )}

      {menu && !asking && (
        <ContextMenu
          key={menu.spot.window.join()}
          title={(menu.id && scene?.byId.get(menu.id)?.name) || 'This screen'}
          at={menu.spot.window}
          groups={menuFor(menu.id ? scene?.byId.get(menu.id) : undefined, menu.spot.screen[0] < 0 ? null : menu.spot.screen)}
          onClose={() => setMenu(null)}
        />
      )}
      {asking?.what === 'shape' && (
        <AskShape
          onPick={(shape) => {
            const wide = shape === 'rectangle' || shape === 'rounded';
            add(asking.of, spotIn(asking.of, wide ? 120 : 60, 60, asking.at), '', null, shape);
            setAsking(null);
          }}
          onCancel={() => setAsking(null)}
        />
      )}
      {asking?.what === 'words' && (
        <AskWords
          title={asking.title}
          onWords={(words) => {
            // Long enough for most fonts. Boxes cut off what doesn't fit.
            add(asking.of, spotIn(asking.of, Math.min(Math.max(words.length * 13 + 10, 40), 600), 24, asking.at), words, null);
            setAsking(null);
          }}
          onCancel={() => setAsking(null)}
        />
      )}
      {asking?.what === 'reword' && (
        <AskWords
          title="Change the text"
          old={asking.old}
          onWords={(value) => {
            void change({ do: 'set', id: asking.id, key: 'labelText', value });
            setAsking(null);
          }}
          onCancel={() => setAsking(null)}
        />
      )}
      {asking?.what === 'font' && (
        <FontPicker
          words={asking.words}
          family={asking.family}
          known={hud.fonts}
          onPick={(family, everywhere) => void change({ do: 'font', id: asking.id, family, everywhere })}
          onClose={() => setAsking(null)}
        />
      )}
      {asking?.what === 'name' && (
        <AskName
          error={asking.error}
          onName={(name) => save(asking.then, name)}
          onCancel={() => setAsking(null)}
        />
      )}
      {asking?.what === 'conflict' && (
        <Ask
          careful
          title="Someone else changed this"
          action="Save mine anyway"
          onAction={() => save(asking.then, null, true)}
          onCancel={() => setAsking(null)}
        >
          <p>Another program changed {asking.files.join(', ')} since you opened this HUD.</p>
          <p className="muted">
            Saving replaces those changes with yours. To keep them, cancel, go back to the start and open the HUD again.
          </p>
        </Ask>
      )}
      {asking?.what === 'leave' && (
        <Ask
          title="Save your changes?"
          action="Save"
          onAction={() => save(asking.then)}
          other={{ label: 'Don’t save', onClick: asking.then }}
          cancel="Keep editing"
          onCancel={() => setAsking(null)}
        >
          <p>{hud.folder ? `${hud.name} has changes that aren’t saved.` : 'Your new HUD isn’t saved yet.'}</p>
        </Ask>
      )}
      {asking?.what === 'switch' && (
        <Ask
          title="Use this HUD?"
          action="Use this HUD"
          onAction={putInGame}
          onCancel={() => setAsking(null)}
        >
          <p>TF2 uses one HUD at a time, so {list(asking.rivals)} will be turned off.</p>
          <p className="muted">
            Nothing is deleted. To switch back, open it from the start screen and choose Try it in TF2. Close TF2 first
            if it&rsquo;s open.
          </p>
        </Ask>
      )}
      {asking?.what === 'ready' && (
        <Ask
          title="It’s in TF2"
          action="Start TF2"
          onAction={() =>
            api.startGame().then(
              () => setAsking(null),
              (e) => {
                setAsking(null);
                setError(api.explain(e));
              },
            )
          }
          cancel="Close"
          onCancel={() => setAsking(null)}
        >
          {unseen && (
            <p className="unseen">
              {unseen}. To change what you see in the game, {compact ? 'untick' : 'tick'} Compact and edit that layout,
              or turn the minimal HUD {compact ? 'on' : 'off'} in TF2&rsquo;s advanced options.
            </p>
          )}
          {asking.restart ? (
            <p>If TF2 is already open, close it and start it again. It only notices this kind of change when it starts.</p>
          ) : (
            <>
              <p>If TF2 is already open, type this in its console to see your changes:</p>
              <p className="hk-well code command">hud_reloadscheme</p>
            </>
          )}
        </Ask>
      )}
    </div>
  );
}

/** Whether someone can put their own picture there. */
const canChangePicture = (e: api.Element) =>
  !!e.picture && (!!e.source || e.settings.length > 0) && !e.picture.name.startsWith('icon:');

const isIn = ([x, y]: [number, number], [left, top, width, height]: api.Area) =>
  x >= left && y >= top && x < left + width && y < top + height;

/** “A”, “A and B”, or “A, B and C”. */
const list = (names: string[]) =>
  names.length < 2 ? names.join('') : `${names.slice(0, -1).join(', ')} and ${names[names.length - 1]}`;
