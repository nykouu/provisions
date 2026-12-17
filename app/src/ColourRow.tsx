// A colour that opens into a full picker: a square, sliders and exact numbers.
import { useEffect, useRef, useState, type CSSProperties, type PointerEvent } from 'react';
import type { Colour } from './api';
import { alike, fromHex, fromHsv, toCss, toHex, toHsv, type Hsv } from './colour';
import { chooseAll, NumberBox } from './NumberBox';

interface Props {
  label: string;
  /** `null` if it has none yet. */
  value: Colour | null;
  /** Colours that are already on this screen. */
  nearby: Colour[];
  /** Called often while something is dragged. Wait for it before more. */
  onChange: (colour: Colour) => Promise<void>;
}

export function ColourRow({ label, value, nearby, onChange }: Props) {
  const [open, setOpen] = useState(false);
  const shown = value ?? [0, 0, 0, 0];
  const [colour, setColour] = useState<Colour>(shown);
  // Kept apart, because black and grey would forget their hue.
  const [hsv, setHsv] = useState<Hsv>(() => toHsv(shown));
  const busy = useRef(false);
  const next = useRef<Colour | null>(null);

  // Undo and other changes show up here, unless one of ours is on its way.
  const key = shown.join();
  useEffect(() => {
    if (busy.current || next.current || alike(shown, colour)) return;
    setColour(shown);
    setHsv(toHsv(shown));
  }, [key]);

  const picker = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (open) picker.current?.scrollIntoView({ block: 'nearest' });
  }, [open]);

  const send = async () => {
    if (busy.current) return;
    busy.current = true;
    while (next.current) {
      const now = next.current;
      next.current = null;
      await onChange(now);
    }
    busy.current = false;
  };
  const set = (to: Colour, as: Hsv = toHsv(to)) => {
    setColour(to);
    setHsv(as);
    next.current = to;
    void send();
  };
  const visible = () => (colour[3] === 0 ? 255 : colour[3]);
  const pick = (as: Hsv) => set(fromHsv(as, visible()), as);

  return (
    <div className="colour">
      <button type="button" className="swatch-row" aria-expanded={open} onClick={() => setOpen(!open)}>
        <span className="swatch" style={{ '--colour': toCss(colour) } as CSSProperties} />
        <span>{label}</span>
        <span className="muted">
          {colour[3] === 0 ? 'None' : toHex(colour)}
          {colour[3] > 0 && colour[3] < 255 && `, ${Math.round((colour[3] / 255) * 100)}%`}
        </span>
      </button>
      {open && (
        <div ref={picker} className="picker">
          <Area
            label="Strength and brightness"
            className="square"
            style={{ '--hue': `hsl(${hsv[0]} 100% 50%)` }}
            at={[hsv[1], 1 - hsv[2]]}
            onMove={([x, y]) => pick([hsv[0], x, 1 - y])}
          />
          <Area
            label="Hue"
            className="strip hue"
            at={[hsv[0] / 360, 0.5]}
            onMove={([x]) => pick([Math.min(x * 360, 359.9), hsv[1], hsv[2]])}
          />
          <Area
            label="Opacity"
            className="strip opacity"
            style={{ '--solid': toCss([colour[0], colour[1], colour[2], 255]) }}
            at={[colour[3] / 255, 0.5]}
            onMove={([x]) => set([colour[0], colour[1], colour[2], Math.round(x * 255)], hsv)}
          />
          <div className="numbers four">
            {(['R', 'G', 'B', 'A'] as const).map((name, i) => (
              <NumberBox
                key={name}
                label={name}
                min={0}
                max={255}
                value={colour[i]!}
                onChange={(to) => {
                  const changed = [...colour] as Colour;
                  changed[i] = Math.round(to);
                  if (i < 3) changed[3] = visible();
                  set(changed, i === 3 ? hsv : undefined);
                }}
              />
            ))}
          </div>
          <Hex colour={colour} onChange={(text) => {
            const to = fromHex(text, visible());
            if (to) set(to);
          }} />
          {nearby.length > 0 && (
            <div className="nearby" role="group" aria-label="Colours on this screen">
              {nearby.map((c) => (
                <button
                  key={c.join()}
                  type="button"
                  className="swatch"
                  style={{ '--colour': toCss(c) } as CSSProperties}
                  title={toHex(c)}
                  aria-label={toHex(c)}
                  onClick={() => set(c)}
                />
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
}

function Hex({ colour, onChange }: { colour: Colour; onChange: (text: string) => void }) {
  const [typed, setTyped] = useState<string | null>(null);
  const finish = () => {
    if (typed !== null) onChange(typed);
    setTyped(null);
  };
  return (
    <label className="number">
      <span>Hex</span>
      <input
        type="text"
        spellCheck={false}
        value={typed ?? toHex(colour)}
        onFocus={chooseAll}
        onChange={(e) => setTyped(e.target.value)}
        onBlur={finish}
        onKeyDown={(e) => {
          if (e.key === 'Enter') finish();
          if (e.key === 'Escape') setTyped(null);
        }}
      />
    </label>
  );
}

interface AreaProps {
  label: string;
  className: string;
  style?: Record<string, string>;
  /** Where the knob is, from 0 to 1 across and down. */
  at: [x: number, y: number];
  onMove: (at: [x: number, y: number]) => void;
}

/** Somewhere to drag a knob around. */
function Area({ label, className, style, at, onMove }: AreaProps) {
  const within = (n: number) => Math.min(Math.max(n, 0), 1);
  const follow = (e: PointerEvent<HTMLDivElement>) => {
    const box = e.currentTarget.getBoundingClientRect();
    onMove([within((e.clientX - box.left) / box.width), within((e.clientY - box.top) / box.height)]);
  };
  return (
    <div
      className={`area ${className}`}
      style={style}
      role="slider"
      tabIndex={0}
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(at[0] * 100)}
      onPointerDown={(e) => {
        e.currentTarget.setPointerCapture(e.pointerId);
        follow(e);
      }}
      onPointerMove={(e) => e.currentTarget.hasPointerCapture(e.pointerId) && follow(e)}
      onKeyDown={(e) => {
        const step = e.shiftKey ? 0.1 : 0.01;
        const [x, y] = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[
          e.key
        ] ?? [0, 0];
        if (!x && !y) return;
        e.preventDefault();
        e.stopPropagation();
        onMove([within(at[0] + x!), within(at[1] + y!)]);
      }}
    >
      <span className="knob" style={{ left: `${at[0] * 100}%`, top: `${at[1] * 100}%` }} />
    </div>
  );
}
