// A number to type, with arrow keys for small steps.
import { useState, type FocusEvent } from 'react';

interface Props {
  label: string;
  value: number;
  /** How far an arrow key goes. Shift makes it ten times as far. */
  step?: number;
  min?: number;
  max?: number;
  unit?: string;
  onChange: (value: number) => void;
}

/** Chooses everything in a box, so that typing replaces it. */
export const chooseAll = ({ currentTarget }: FocusEvent<HTMLInputElement>) =>
  // A click puts the cursor somewhere right after this.
  void setTimeout(() => currentTarget.select());

export function NumberBox({ label, value, step = 1, min = -Infinity, max = Infinity, unit, onChange }: Props) {
  const [typed, setTyped] = useState<string | null>(null);
  const keep = (number: number) => {
    const kept = Math.min(Math.max(number, min), max);
    if (Number.isFinite(kept) && kept !== value) onChange(kept);
  };
  const finish = () => {
    // A comma is how some people write decimals.
    if (typed !== null && typed.trim() !== '') keep(Number(typed.replace(',', '.')));
    setTyped(null);
  };
  return (
    <label className="number">
      <span>{label}</span>
      <input
        type="text"
        inputMode="decimal"
        spellCheck={false}
        value={typed ?? String(value)}
        onFocus={chooseAll}
        onChange={(e) => setTyped(e.target.value)}
        onBlur={finish}
        onKeyDown={(e) => {
          if (e.key === 'Enter') finish();
          else if (e.key === 'Escape') setTyped(null);
          else if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
            const from = typed === null ? value : Number(typed.replace(',', '.')) || 0;
            setTyped(null);
            keep(from + step * (e.shiftKey ? 10 : 1) * (e.key === 'ArrowUp' ? 1 : -1));
            e.preventDefault();
          }
        }}
      />
      {unit && <i>{unit}</i>}
    </label>
  );
}
