// Chooses what's going on in the match that the preview shows.
import type { Moment } from './api';
import { Segmented, Select, TextField } from './kit/kit';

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
};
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
        onChange={(name) => set({ class: CLASSES[name]!, health: null, ammo: null })}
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
        label="Map"
        options={Object.keys(MODES)}
        value={nameOf(MODES, moment.mode)}
        onChange={(name) => set({ mode: MODES[name]! })}
      />
      <p className="muted">Only changes this preview.</p>
    </section>
  );
}
