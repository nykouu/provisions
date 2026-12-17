// Picks a font for some letters, from the computer or the HUD.
import { useEffect, useMemo, useRef, useState } from 'react';
import * as api from './api';
import { familyOf } from './fonts';
import { Button, Checkbox, Notice, TextField } from './kit/kit';

interface Props {
  /** What the letters say now. */
  words: string;
  family: string;
  /** Fonts that the HUD or TF2 already has. */
  known: api.Font[];
  onPick: (family: string, everywhere: boolean) => void;
  onClose: () => void;
}

/** Enough to scroll through. Typing finds the rest. */
const MOST = 200;

export function FontPicker({ words, family, known, onPick, onClose }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [found, setFound] = useState<api.Typeface[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [search, setSearch] = useState('');
  const [picked, setPicked] = useState(family);
  const [everywhere, setEverywhere] = useState(false);
  useEffect(() => {
    dialog.current?.showModal();
    api.typefaces().then(setFound, (e) => setError(api.explain(e)));
  }, []);

  const mine = useMemo(() => [...new Set(known.map((f) => f.name))].sort(), [known]);
  const fits = (name: string) => name.toLowerCase().includes(search.trim().toLowerCase());
  const others = (found ?? []).filter((f) => fits(f.family) && !mine.includes(f.family));
  const choice = found?.find((f) => f.family === picked);
  const added = !!choice && !mine.includes(picked);
  const row = (name: string, css: string) => (
    <button type="button" key={name} aria-pressed={name === picked} onClick={() => setPicked(name)}>
      <span>{name}</span>
      <span className="sample" style={{ fontFamily: css }}>
        {words}
      </span>
    </button>
  );
  return (
    <dialog ref={dialog} className="ask wide fonts hk-panel" aria-labelledby="font-title" onClose={onClose}>
      <h2 id="font-title" className="hk-caps">
        Choose a font
      </h2>
      <TextField label="Search" value={search} onChange={setSearch} />
      {error && <Notice kind="error" title={error} />}
      <div className="font-list hk-well">
        {mine.some(fits) && <h3 className="hk-label">In your HUD or TF2</h3>}
        {mine.filter(fits).map((name) => row(name, familyOf(name)))}
        <h3 className="hk-label">On this computer</h3>
        {!found && !error && <p className="muted">Looking for fonts…</p>}
        {others.slice(0, MOST).map((f) => row(f.family, `"${f.family.replace(/["\\\n]/g, '')}", sans-serif`))}
        {others.length > MOST && <p className="muted">Search to see {others.length - MOST} more.</p>}
        {found && others.length === 0 && <p className="muted">Nothing else found.</p>}
      </div>
      {added &&
        (choice.restricted ? (
          <Notice kind="warn" title="This font’s licence doesn’t allow sharing it">
            Use it for yourself only, or pick another if you want to give your HUD to other people.
          </Notice>
        ) : (
          <p className="muted">
            The font is copied into your HUD. Check that its licence allows that before you share the HUD.
          </p>
        ))}
      <Checkbox label="Change it everywhere this font is used" checked={everywhere} onChange={setEverywhere} />
      <div className="buttons">
        <Button kind="plate" onClick={() => dialog.current?.close()}>
          Cancel
        </Button>
        <Button
          disabled={picked === family}
          onClick={() => {
            onPick(picked, everywhere);
            dialog.current?.close();
          }}
        >
          Use this font
        </Button>
      </div>
    </dialog>
  );
}
