// Quick effects: a shadow, a glow and an outline.
import type { Colour, Effect, Element, Extra } from './api';
import { ColourRow } from './ColourRow';
import { Checkbox } from './kit/kit';
import { NumberBox } from './NumberBox';

type Kind = Effect['kind'];

/** What each starts as when it's switched on. */
const USUAL: Record<Kind, [Colour, number]> = {
  shadow: [[0, 0, 0, 190], 5],
  glow: [[255, 196, 64, 255], 6],
  outline: [[0, 0, 0, 255], 2],
};

const NAMES: Record<Kind, [name: string, size: string]> = {
  shadow: ['Shadow', 'Distance'],
  glow: ['Glow', 'Size'],
  outline: ['Outline', 'Width'],
};

interface Props {
  e: Element;
  /** Whether glows and outlines are drawn into its image. */
  ownImage: boolean;
  nearby: Colour[];
  onChange: (effect: Effect) => Promise<void>;
}

export function Effects({ e, ownImage, nearby, onChange }: Props) {
  const isText = !!e.text;
  const kinds: Kind[] = isText || ownImage ? ['shadow', 'glow', 'outline'] : ['shadow'];
  const make = (kind: Kind, colour: Colour | null, size: number): Effect =>
    kind === 'shadow' ? { kind, colour, distance: size } : { kind, colour, size };
  return (
    <>
      {kinds.map((kind) => {
        const now: Extra = e.extras[kind];
        const [name, sizeName] = NAMES[kind];
        // TF2 draws outlines around letters by itself, and only one way.
        const fixed = kind === 'outline' && isText;
        return (
          <div key={kind} className="effect">
            <Checkbox
              label={name}
              checked={!!now}
              onChange={(on: boolean) => {
                const [colour, size] = USUAL[kind];
                void onChange(make(kind, on ? colour : null, size));
              }}
            />
            {now && fixed && <p className="muted">TF2 always outlines text in black, a pixel wide.</p>}
            {now && !fixed && (
              <div className="effect-settings">
                <ColourRow
                  key={`${kind} ${e.id}`}
                  label="Colour"
                  value={now[0]}
                  nearby={nearby}
                  onChange={(colour) => onChange(make(kind, colour, now[1]))}
                />
                <NumberBox
                  label={sizeName}
                  unit="px"
                  min={1}
                  max={64}
                  value={Math.round(now[1] * 10) / 10}
                  onChange={(size) => void onChange(make(kind, now[0], size))}
                />
              </div>
            )}
          </div>
        );
      })}
      {!isText && !ownImage && (
        <p className="muted">Glows and outlines can be drawn into images that you added.</p>
      )}
    </>
  );
}
