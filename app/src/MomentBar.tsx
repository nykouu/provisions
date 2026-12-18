// Chooses what's going on in the match that the preview shows.
import type { Moment } from './api';
import { Checkbox, Segmented, Select, TextField } from './kit/kit';

export const USUAL: Moment = { class: 'soldier', red: false, health: null, ammo: null, mode: 'points' };

const CLASSES: Record<string, string> = {
  Scout: 'scout',
  Soldier: 'soldier',
  Pyro: 'pyro',
  Demoman: 'demoman',
  Heavy: 'heavy',
  Engineer: 'engineer',
  Medic: 'medic',
  Sniper: 'sniper',
  Spy: 'spy',
};
const MODES: Record<string, string> = {
  'Control points': 'points',
  'Capture the Flag': 'flag',
  Payload: 'payload',
  'Payload Race': 'payload-race',
  'King of the Hill': 'king-of-the-hill',
  'Waiting for a tournament': 'tournament',
  'Mann vs. Machine': 'mann-vs-machine',
  Arena: 'arena',
  'PASS Time': 'pass-time',
  Halloween: 'halloween',
  'Robot Destruction': 'robot-destruction',
  'Player Destruction': 'player-destruction',
};
/** What each class can hold that has a meter, as the game's code pairs them. */
const HOLDING: Record<string, Record<string, string>> = {
  scout: {
    'Bonk or Mad Milk': 'scout',
    'Sandman or Wrap Assassin': 'plain',
    'Soda Popper or Baby Face': 'soda-popper',
    'Flying Guillotine': 'cleaver',
  },
  soldier: { 'Buff Banner': 'plain', 'Cow Mangler': 'particle-cannon', 'Righteous Bison': 'ray-gun', 'Air Strike': 'demoman' },
  pyro: { Flamethrower: 'pyro', 'Thermal Thruster': 'rocket-pack', Manmelter: 'engineer' },
  demoman: { Eyelander: 'demoman', Shield: 'shield' },
  heavy: { Minigun: 'heavy' },
  engineer: { 'Frontier Justice': 'engineer', 'Pomson 6000': 'pomson' },
  medic: { 'Medi Gun': 'scout', 'Vita-Saw': 'organs' },
  sniper: { "Hitman's Heatmaker": 'sniper-focus', 'Bazaar Bargain': 'sniper', Jarate: 'plain' },
  spy: { 'Cloak watch': 'plain', Diamondback: 'spy', 'Spy-cicle': 'spy-knife', Sapper: 'sapper' },
};
const holdingFor = (cls: string): Record<string, string> => ({
  Nothing: 'nothing',
  ...HOLDING[cls],
  'A killstreak weapon': 'killstreak',
});

const nameOf = (names: Record<string, string>, value: string) =>
  Object.keys(names).find((name) => names[name] === value);

/** A whole number, or nothing for the usual one. */
const number = (typed: string) => {
  const digits = typed.replace(/\D/g, '').slice(0, 4);
  return digits ? Number(digits) : null;
};

export function MomentBar({ moment, onChange }: { moment: Moment; onChange: (moment: Moment) => void }) {
  const set = (part: Partial<Moment>) => onChange({ ...moment, ...part });
  return (
    <section aria-label="The match in the preview" className="moment hk-panel">
      <Select
        label="Class"
        options={Object.keys(CLASSES)}
        value={nameOf(CLASSES, moment.class)}
        onChange={(name) => set({ class: CLASSES[name]!, health: null, ammo: null, holding: 'nothing', disguised: false })}
      />
      <Segmented
        label="Team"
        items={['BLU', 'RED']}
        value={moment.red ? 'RED' : 'BLU'}
        onChange={(team) => set({ red: team === 'RED' })}
      />
      <TextField
        label="Health"
        placeholder="Full"
        value={moment.health?.toString() ?? ''}
        onChange={(typed) => set({ health: number(typed) })}
      />
      <TextField
        label="Ammo"
        placeholder="Full"
        value={moment.ammo?.toString() ?? ''}
        onChange={(typed) => set({ ammo: number(typed) })}
      />
      <Select
        label="Holding"
        options={Object.keys(holdingFor(moment.class))}
        value={nameOf(holdingFor(moment.class), moment.holding ?? 'nothing') ?? 'Nothing'}
        onChange={(name) => set({ holding: holdingFor(moment.class)[name]! })}
      />
      <Checkbox label="Aiming at someone" checked={!!moment.aiming} onChange={(aiming: boolean) => set({ aiming })} />
      {moment.class === 'spy' && (
        <Checkbox label="Disguised" checked={!!moment.disguised} onChange={(disguised: boolean) => set({ disguised })} />
      )}
      <Select
        label="Map"
        options={Object.keys(MODES)}
        value={nameOf(MODES, moment.mode)}
        onChange={(name) => set({ mode: MODES[name]! })}
      />
      <p className="muted">Only changes this preview.</p>
    </section>
  );
}
