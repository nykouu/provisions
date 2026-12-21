// What's known about the chosen thing: plain words on top, raw values below.
import { useState } from 'react';
import type { Change, Colour, Element, Setting, Source, When } from './api';
import { ColourRow } from './ColourRow';
import { Effects } from './Effects';
import { Advanced, AnchorPad, Button, Notice, Segmented } from './kit/kit';
import { NumberBox } from './NumberBox';
import { grow, imageButton, momentPicture, sides, type Scene } from './scene';
import { turning } from './Stage';

interface Props {
  scene: Scene;
  /** Size of the screen that's being shown, in pixels. */
  screen: { width: number; height: number };
  choice: Element | undefined;
  onSelect: (id: string) => void;
  onOpenFile: (source: Source) => void;
  /** Changes with the same label are undone together. */
  onChange: (change: Change, label?: string) => Promise<void>;
  onPicture: (e: Element) => void;
  /** Gives an image button a picture for a moment, or takes it away. */
  onMomentPicture: (button: Element, when: When, remove: boolean) => void;
  /** Which moment an image button is shown at. */
  preview: When;
  onPreview: (button: string, when: When) => void;
  /** Adds to a group, or on its own if there's none. */
  onAddPicture: (e: Element | null) => void;
  onAddWords: (e: Element | null) => void;
  onAddShape: (e: Element | null) => void;
  onFont: (e: Element) => void;
  /** Whether it's someone's own HUD, not the default one. */
  custom: boolean;
  advanced: boolean;
  onAdvanced: (open: boolean) => void;
}

const names = (list: string[]) => new Intl.ListFormat('en', { type: 'conjunction' }).format(list);
const fileName = (path: string) => path.slice(path.lastIndexOf('/') + 1);

export function Details(props: Props) {
  const { scene, choice, onSelect, onOpenFile, onChange, custom, advanced, onAdvanced } = props;
  if (!choice) {
    return (
      <div className="details">
        <p className="empty">Click anything on the screen to change it. Drag to move it, or right-click for more.</p>
        <section>
          <h2 className="hk-label">Add something new</h2>
          <div className="pair">
            <Button kind="plate" icon="image" onClick={() => props.onAddPicture(null)}>
              Image
            </Button>
            <Button kind="plate" icon="text" onClick={() => props.onAddWords(null)}>
              Text
            </Button>
          </div>
          <Button kind="plate" wide onClick={() => props.onAddShape(null)}>
            Shape
          </Button>
          <p className="muted">Images can move: GIF, APNG and WebP work too.</p>
        </section>
      </div>
    );
  }
  const { id, source } = choice;
  const button = imageButton(scene, choice);
  // What the game writes in it, like chat, is shown by stand-ins, but the
  // font is its own.
  const written =
    choice.settings.some((s) => s.key.toLowerCase() === 'font')
      ? scene.listed(choice.id).find((e) => e.sample && e.text)?.text
      : undefined;
  const group = scene.groupOf(choice);
  const everything = scene.parts(id);
  const parts = everything.filter((p) => scene.isOn(p));
  const extent = scene.extent(choice);
  const [x, y, width, height] = extent.map(Math.round);
  const leader = choice.follows ? scene.byId.get(choice.follows) : undefined;
  const anchor = scene.anchor(choice);
  const resize = (factor: number) =>
    onChange(
      { do: 'place', id, from: extent, to: grow(extent, factor, anchor), letters: everything.length > 0 },
      `size ${id}`,
    );
  const place = (side: 0 | 1 | 2 | 3, value: number) => {
    const to = [...extent] as typeof extent;
    to[side] = value;
    // What's in a group would look squashed, so groups keep their shape.
    if (side >= 2 && everything.length > 0) {
      const factor = value / extent[side];
      [to[2], to[3]] = [extent[2] * factor, extent[3] * factor];
    }
    void onChange({ do: 'place', id, from: extent, to, letters: side >= 2 && everything.length > 0 }, `type ${side} ${id}`);
  };
  // Files hold whole steps of 1/480 of the screen's height.
  const step = props.screen.height / 480;
  const letters = (pixels: number) => onChange({ do: 'letters', id, pixels }, `letters ${id}`);
  const paint = (part: 'letters' | 'background' | 'picture') => (colour: Colour) =>
    onChange({ do: 'colour', id, part, colour }, `colour ${part} ${id}`);
  const nearby = scene.colours();
  return (
    <div className="details">
      <div>
        {group !== choice && (
          <Button kind="link" onClick={() => onSelect(group.id)}>
            {group.name}
          </Button>
        )}
        <div className="title">
          <h1 className="hk-caps">{choice.name}</h1>
          {choice.added ? (
            <Button kind="link" onClick={() => onChange({ do: 'remove', id })}>
              Take out
            </Button>
          ) : (
            !choice.locked && (
              <Button kind="link" onClick={() => onChange({ do: 'reset', id })}>
                Reset
              </Button>
            )
          )}
        </div>
        {choice.note && <p className="muted">{choice.note}</p>}
      </div>

      {choice.locked && (
        <Notice kind="lock" title="TF2 decides where this goes">
          HUDs can&rsquo;t move it.
        </Notice>
      )}
      {scene.isTrimmedAway(choice) && (
        <Notice kind="warn" title="This won’t show in TF2">
          It&rsquo;s outside {group.name}, and TF2 hides what sticks out. Move it back in to see it.
        </Notice>
      )}
      {choice.by_game && !choice.locked && (
        <Notice kind="lock" title="TF2 fills this in">
          You choose where it goes. The game draws what&rsquo;s inside.
        </Notice>
      )}

      {!choice.locked && choice.parent === null && !choice.follows && (
        <AnchorPad
          value={anchor}
          onChange={(to) => {
            const [across, down] = sides(to);
            onChange({ do: 'anchor', id, across, down });
          }}
        />
      )}
      {choice.shared.length > 0 && (
        <p className="muted">TF2 uses the same file for {names(choice.shared)}, so they change together.</p>
      )}
      {leader && (
        <p>
          Follows{' '}
          <Button kind="link" onClick={() => onSelect(leader.id)}>
            {leader.name}
          </Button>
        </p>
      )}

      {!choice.locked && (
        <section>
          <h2 className="hk-label">Place and size</h2>
          <div className="numbers">
            <NumberBox label="X" unit="px" step={step} value={x!} onChange={(to) => place(0, to)} />
            <NumberBox label="Y" unit="px" step={step} value={y!} onChange={(to) => place(1, to)} />
            <NumberBox label="W" unit="px" step={step} min={1} value={width!} onChange={(to) => place(2, to)} />
            <NumberBox label="H" unit="px" step={step} min={1} value={height!} onChange={(to) => place(3, to)} />
          </div>
          <div className="pair">
            <Button kind="plate" onClick={() => resize(1 / 1.1)}>
              Smaller
            </Button>
            <Button kind="plate" onClick={() => resize(1.1)}>
              Bigger
            </Button>
          </div>
          <p className="muted">
            On a {props.screen.width} × {props.screen.height} screen. TF2 rounds these to steps of {step} pixels.
          </p>
        </section>
      )}
      {!choice.locked && !choice.text && written && (
        <section>
          <h2 className="hk-label">Letters</h2>
          <Button kind="plate" wide icon="text" align="left" onClick={() => props.onFont({ ...choice, text: written })}>
            {written.family}
          </Button>
          <div className="stepper">
            <Button kind="plate" onClick={() => letters(Math.max(1, written.pixels - 1))}>
              &minus;
            </Button>
            <NumberBox label="Size" unit="px" min={1} max={1000} value={written.pixels} onChange={letters} />
            <Button kind="plate" onClick={() => letters(written.pixels + 1)}>
              +
            </Button>
          </div>
          <p className="muted">The game writes these with its own colours.</p>
        </section>
      )}
      {!choice.locked && choice.text && everything.length === 0 && (
        <section>
          <h2 className="hk-label">Letters</h2>
          <Button kind="plate" wide icon="text" align="left" onClick={() => props.onFont(choice)}>
            {choice.text.family}
          </Button>
          <div className="stepper">
            <Button kind="plate" onClick={() => letters(Math.max(1, choice.text!.pixels - 1))}>
              &minus;
            </Button>
            <NumberBox label="Size" unit="px" min={1} max={1000} value={choice.text.pixels} onChange={letters} />
            <Button kind="plate" onClick={() => letters(choice.text!.pixels + 1)}>
              +
            </Button>
          </div>
          <Segmented
            wide
            label="Line up"
            items={ACROSS}
            value={ACROSS[choice.text.across]}
            onChange={(to) =>
              void onChange({ do: 'set', id, key: 'textAlignment', value: lineUp(ACROSS.indexOf(to), choice.text!.down) })
            }
          />
          <ColourRow key={`letters ${id}`} label="Colour" value={choice.text.colour} nearby={nearby} onChange={paint('letters')} />
        </section>
      )}
      {choice.picture && (choice.source || choice.settings.length > 0) && !choice.picture.name.startsWith('icon:') && (
        <section>
          <h2 className="hk-label">Image</h2>
          <Button kind="plate" wide icon="image" align="left" onClick={() => props.onPicture(choice)}>
            Use your own
          </Button>
          {!choice.locked && !choice.picture.name.startsWith('model:') && (
            <ColourRow
              key={`picture ${id}`}
              label="Tint"
              value={choice.picture.tint ?? [255, 255, 255, 255]}
              nearby={nearby}
              onChange={paint('picture')}
            />
          )}
        </section>
      )}
      {button && <Moments {...props} button={button} />}
      {!choice.locked && (choice.fill || (choice.text && everything.length === 0)) && (
        <section>
          <h2 className="hk-label">Background</h2>
          <ColourRow key={`background ${id}`} label="Colour" value={choice.fill} nearby={nearby} onChange={paint('background')} />
        </section>
      )}
      {!choice.locked && !choice.by_game && everything.length === 0 && (
        <section>
          <h2 className="hk-label">Effects</h2>
          <Effects
            e={choice}
            ownImage={turning(choice) === 'free'}
            nearby={nearby}
            onChange={(effect) => onChange({ do: 'effect', id, effect }, `effect ${effect.kind} ${id}`)}
          />
        </section>
      )}
      {!(group === choice && (choice.by_game || everything.length === 0)) && (
        <section>
          <h2 className="hk-label">Add to {group === choice && choice.parent === null ? choice.name : group.name}</h2>
          <div className="pair">
            <Button kind="plate" icon="image" onClick={() => props.onAddPicture(choice)}>
              Image
            </Button>
            <Button kind="plate" icon="text" onClick={() => props.onAddWords(choice)}>
              Text
            </Button>
          </div>
          <Button kind="plate" wide onClick={() => props.onAddShape(choice)}>
            Shape
          </Button>
        </section>
      )}

      {source && (
        <section>
          <h2 className="hk-label">Comes from</h2>
          <p className="file">
            {fileName(source.file)}
            <span className="muted">, line {source.line}</span>
          </p>
          <p className="muted">
            {source.owner === 'hud'
              ? 'This HUD has its own copy of the file.'
              : custom
                ? 'TF2’s own file. This HUD doesn’t change it.'
                : 'One of TF2’s own files.'}
          </p>
          <Button kind="plate" wide icon="text" align="left" onClick={() => onOpenFile(source)}>
            Show in file
          </Button>
        </section>
      )}

      {parts.length > 0 && (
        <section>
          <h2 className="hk-label">Made of</h2>
          <ul className="parts">
            {parts.map((p) => (
              <li key={p.id}>
                <Button kind="link" onClick={() => onSelect(p.id)}>
                  {p.name}
                </Button>
              </li>
            ))}
          </ul>
        </section>
      )}

      <Advanced open={advanced} onToggle={onAdvanced}>
        <div className="values code">
          <p>
            {choice.raw}
            {choice.control && <span className="muted"> ({choice.control})</span>}
          </p>
          {source && <p className="muted">{source.file}</p>}
          <table>
            <tbody>
              {choice.settings.map((s) => (
                <tr key={s.key}>
                  <th scope="row">{s.key}</th>
                  <td>
                    <Value setting={s} onChange={(value) => onChange({ do: 'set', id, key: s.key, value })} />
                  </td>
                  <td>
                    <button
                      type="button"
                      onClick={() => onOpenFile(s.source)}
                      title={`${s.source.file}, line ${s.source.line}`}
                      aria-label={`Show ${s.key} in its file, line ${s.source.line}`}
                    >
                      {s.source.line}
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </Advanced>
    </div>
  );
}

const ACROSS = ['Left', 'Centre', 'Right'];

/** What the files call a side and a height. */
const lineUp = (across: number, down: number) =>
  [
    ['north-west', 'north', 'north-east'],
    ['west', 'center', 'east'],
    ['south-west', 'south', 'south-east'],
  ][down]![across]!;

/** One raw value. Enter or leaving the box keeps it, and Escape doesn't. */
function Value({ setting, onChange }: { setting: Setting; onChange: (value: string) => void }) {
  const [typed, setTyped] = useState<string | null>(null);
  const finish = () => {
    if (typed !== null && typed !== setting.value) onChange(typed);
    setTyped(null);
  };
  return (
    <input
      type="text"
      spellCheck={false}
      aria-label={setting.key}
      value={typed ?? setting.value}
      onChange={(e) => setTyped(e.target.value)}
      onBlur={finish}
      onKeyDown={(e) => {
        if (e.key === 'Enter') finish();
        if (e.key === 'Escape') setTyped(null);
      }}
    />
  );
}

const MOMENTS: { when: Exclude<When, 'always'>; label: string }[] = [
  { when: 'hovered', label: 'When hovered' },
  { when: 'clicked', label: 'When clicked' },
];
const PREVIEWS = ['Usual', 'Hovered', 'Clicked'];
const PREVIEW_OF: When[] = ['always', 'hovered', 'clicked'];

/** Pictures an image button swaps to while the pointer's over it or it's held down. */
function Moments(props: Props & { button: Element }) {
  const { button, preview, onPreview, onMomentPicture } = props;
  const swaps = MOMENTS.map((m) => ({ ...m, name: momentPicture(button, m.when) }));
  return (
    <section>
      <h2 className="hk-label">Hover and click</h2>
      {swaps.map(({ when, label, name }) => (
        <div className="moment" key={when}>
          <span>{label}</span>
          <span className="muted">{name ? fileName(name) : 'Stays the same'}</span>
          <div className="pair">
            <Button kind="plate" icon="image" onClick={() => onMomentPicture(button, when, false)}>
              {name ? 'Change' : 'Choose'}
            </Button>
            {name && (
              <Button kind="plate" onClick={() => onMomentPicture(button, when, true)}>
                Remove
              </Button>
            )}
          </div>
        </div>
      ))}
      {swaps.some((s) => s.name) && (
        <Segmented
          label="Show it"
          items={PREVIEWS}
          value={PREVIEWS[PREVIEW_OF.indexOf(preview)]}
          onChange={(to: string) => onPreview(button.id, PREVIEW_OF[PREVIEWS.indexOf(to)]!)}
        />
      )}
      <p className="hint">This works in menus, where there's a pointer to hover with.</p>
    </section>
  );
}
