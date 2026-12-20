// The list of what's on a screen, sorted into kinds, with what's inside each
// thing a click away.
import { useEffect, useMemo, useState, type ReactNode } from 'react';
import type { Element, Kind } from './api';
import { ElementRow } from './kit/kit';
import type { Scene } from './scene';

/** Kinds of things, tried in order. The first that a name fits wins. */
type Rules = [name: string, pattern: RegExp][];

const IN_GAME: Rules = [
  [
    'You',
    /^(HudPlayer|HudWeapon|HudMedic|HudDemoman|HudItemEffect|HudBowCharge|HudScope|HudFlameRocket|CHudAccount|CDamageAccount|CHealthAccount|BuildingStatus|DisguiseStatus|HudCrosshair|HudTFCrosshair|HudSpellMenu|CurrencyStatus|HudMenu)/i,
  ],
  [
    'The match',
    /^(ObjectiveStatus|HudControlPoint|HudKoth|HudStopWatch|HudTournament|HudRoundTimer|HudArena|HudMannVsMachine|HudCapturePanel|HudTeamGoal|HudStalemate|HudTrain|HudBossHealth|HudMiniGame|ScorePanel|WinPanel|ArenaWinPanel|PVEWinPanel|WaitingForPlayers|HudMatchStatus|CTFFlag|HudScenario)/i,
  ],
  [
    'Messages',
    /^(HudChat|HudDeathNotice|CHudVote|HudVoice|CMainTargetID|CSecondaryTargetID|CSpectatorTargetID|HudAlert|HudHint|HudMessage|HudTraining|Notification|Annotations|HudCloseCaption|AchievementNotification|QuestNotification|CTFStreakNotice|ItemAttribute|HudAchievement)/i,
  ],
];

const MENU: Rules = [
  ['Buttons and links', /(Button|Link|Quit|Disconnect|Settings|Store|Items|Workshop|Servers|Quickplay|Vote|Create|Replay|Advanced|Toggle)/i],
  ['Friends and party', /(Friend|Party|Chat|Coach|Mute)/i],
  ['News and rank', /(Rank|MOTD|News|Notification|Event|Promo|Contracker|Quest|Version|Achievement)/i],
  ['Background', /(Background|BG|Logo|Character|Footer|Separator|Line|Shadow|Dimmer|Image)/i],
];

/** For screens with nothing more fitting. */
const ANY: Rules = [
  ['Pages', /^(CharInfoLoadoutSubPanel|StorePage|backpack_panel|crafting_panel|class_loadout_panel|armory_panel|Sheet)$/i],
  ['Buttons', /(Button|door|Key|Shortcut)/i],
  ['Teams and players', /(Blue|Red|Team|Player|Class|Leader|Avatar|Spectator|Scout|Soldier|Pyro|Demo|Heavy|Engineer|Medic|Sniper|Spy|Random|Count)/i],
  ['Background', /(Background|BG|Border|Bar|Line|Backdrop|Shade|Shadow|Image|Panel|Dimmer)/i],
  ['Text', /(Label|Name|Title|Text|Tip|Value|Score|Time)/i],
];

const RULES: Partial<Record<Kind, Rules>> = {
  'main-hud': IN_GAME,
  'main-menu': MENU,
  'find-game': MENU,
  'casual-queue': MENU,
  'competitive-queue': MENU,
  'mvm-queue': MENU,
};

function kindOf(e: Element, kind: Kind): string {
  // What Provisions added, not what the HUD's maker did.
  if (e.added && /^My(Image|Text|Picture|Words|Shape)\d+$/i.test(e.raw)) return 'Your own';
  for (const [name, pattern] of RULES[kind] ?? ANY) if (pattern.test(e.raw)) return name;
  return 'Other';
}

interface Props {
  scene: Scene;
  kind: Kind;
  /** What's shown first, at the moment the preview shows. */
  main: Element[];
  /** Things that aren't on screen at this moment. */
  others: Element[];
  selected: string | null;
  /** Others chosen along with it. */
  also: ReadonlySet<string>;
  /** `adding` is when Shift was held, to choose this as well. */
  onSelect: (id: string, adding: boolean) => void;
  onMenu: (id: string, at: [x: number, y: number]) => void;
  onVisible: (id: string, on: boolean) => void;
}

export function SideList({ scene, kind, main, others, selected, also, onSelect, onMenu, onVisible }: Props) {
  const [open, setOpen] = useState<Set<string>>(new Set());
  const [query, setQuery] = useState('');
  const wanted = query.trim().toLowerCase();
  // While searching, what fits and everything around it.
  const fits = useMemo(() => {
    if (!wanted) return null;
    const found = new Set<string>();
    const look = (e: Element): boolean => {
      let any = `${e.name} ${e.raw}`.toLowerCase().includes(wanted);
      for (const part of scene.listed(e.id)) if (look(part)) any = true;
      if (any) found.add(e.id);
      return any;
    };
    for (const e of [...main, ...others]) look(e);
    return found;
  }, [wanted, scene, main, others]);
  const [closedKinds, setClosedKinds] = useState<Set<string>>(new Set(['Not on screen now']));

  // What's chosen is always in view, with everything around it opened.
  useEffect(() => {
    if (!selected) return;
    const chosen = scene.byId.get(selected);
    const around: string[] = [];
    for (let up = chosen?.parent; up; up = scene.byId.get(up)?.parent) around.push(up);
    if (around.some((id) => !open.has(id))) setOpen(new Set([...open, ...around]));
    // Only when something new is chosen.
  }, [selected]);
  useEffect(() => {
    document.querySelector('.list .hk-row.on')?.scrollIntoView({ block: 'nearest' });
  }, [selected, open]);

  const toggle = (set: Set<string>, id: string) => {
    const next = new Set(set);
    if (!next.delete(id)) next.add(id);
    return next;
  };

  const row = (e: Element, depth: number): ReactNode => {
    if (fits && !fits.has(e.id)) return null;
    const parts = scene.listed(e.id);
    const opened = open.has(e.id) || (!!fits && parts.some((part) => fits.has(part.id)));
    const chosen = e.id === selected || also.has(e.id);
    return (
      <div key={e.id} role="treeitem" aria-expanded={parts.length ? opened : undefined} aria-selected={chosen}>
        <div
          className="tree-row"
          style={{ paddingLeft: depth * 14 }}
          onContextMenu={(event) => {
            event.preventDefault();
            onSelect(e.id, false);
            // The keyboard can open this too, and then there's no pointer.
            const box = event.currentTarget.getBoundingClientRect();
            onMenu(e.id, event.clientX || event.clientY ? [event.clientX, event.clientY] : [box.left + 20, box.bottom]);
          }}
        >
          {parts.length > 0 ? (
            <button
              type="button"
              className="opener"
              aria-label={`${opened ? 'Close' : 'Open'} ${e.name}`}
              onClick={() => setOpen(toggle(open, e.id))}
            >
              <span data-open={opened || undefined} />
            </button>
          ) : (
            <span className="opener" />
          )}
          <ElementRow
            name={e.name}
            note={e.note || undefined}
            selected={chosen}
            visible={scene.isOn(e)}
            locked={scene.fixed(e)}
            lockNote={e.sample ? 'Drawn by the game, so it can’t be changed' : 'Placed by the game, so it can’t be changed'}
            onSelect={(event) => onSelect(e.id, event.shiftKey)}
            onVisible={(on: boolean) => onVisible(e.id, on)}
          />
        </div>
        {opened && <div role="group">{parts.map((part) => row(part, depth + 1))}</div>}
      </div>
    );
  };

  // Kinds keep the order of the rules, with the HUD's own first.
  const order = ['Your own', ...(RULES[kind] ?? ANY).map(([name]) => name), 'Other'];
  const sorted = new Map<string, Element[]>(order.map((name) => [name, []]));
  for (const e of main) sorted.get(kindOf(e, kind))!.push(e);
  if (others.length) sorted.set('Not on screen now', others);

  return (
    <div role="tree" aria-label="On this screen">
      <input
        type="search"
        className="hk-input search"
        placeholder="Search"
        aria-label="Search what's on this screen"
        value={query}
        onChange={(e) => setQuery(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Escape') setQuery('');
        }}
      />
      {fits && fits.size === 0 && <p className="hint">Nothing here is called that.</p>}
      {[...sorted]
        .map(([name, list]) => [name, fits ? list.filter((e) => fits.has(e.id)) : list] as const)
        .filter(([, list]) => list.length > 0)
        .map(([name, list]) => {
          const closed = !fits && closedKinds.has(name);
          return (
            <section key={name} className="kind">
              <button
                type="button"
                className="kind-name hk-label"
                aria-expanded={!closed}
                onClick={() => setClosedKinds(toggle(closedKinds, name))}
              >
                <span className="opener-mark" data-open={!closed || undefined} />
                {name}
                <span className="count">{list.length}</span>
              </button>
              {!closed && list.map((e) => row(e, 0))}
            </section>
          );
        })}
    </div>
  );
}
