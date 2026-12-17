// Draws a screen of the game, and turns clicks into a choice.
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type PointerEvent } from 'react';
import type { Area, Colour, Element, Kind, Shown, Words } from './api';
import { familyOf, fit } from './fonts';
import { Icon, SelectionFrame } from './kit/kit';
import { usePicture } from './pictures';
import { percent, snap, type Scene } from './scene';

/** Something being dragged: which area is going where. */
export interface Move {
  id: string;
  from: Area;
  to: Area;
}

interface Props {
  scene: Scene;
  kind: Kind;
  width: number;
  height: number;
  selected: string | null;
  /** A move that's being made or saved. */
  move: Move | null;
  onMove: (move: Move | null) => void;
  onDrop: (move: Move) => void;
  onSelect: (id: string | null) => void;
}

/** How far the pointer goes before it counts as a drag, in real pixels. */
const STEADY = 4;
/** How near something has to be to snap, in real pixels. */
const REACH = 7;

export function Stage(props: Props) {
  const { scene, kind, width, height, selected, move, onMove, onDrop, onSelect } = props;
  const room = useRef<HTMLDivElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const [scale, setScale] = useState(0.5);
  const [lines, setLines] = useState<[number | undefined, number | undefined]>([undefined, undefined]);
  useLayoutEffect(() => {
    const el = room.current;
    if (!el) return;
    const fit = () => setScale(Math.min(el.clientWidth / width, el.clientHeight / height));
    fit();
    const watch = new ResizeObserver(fit);
    watch.observe(el);
    return () => watch.disconnect();
  }, [width, height]);

  const movingId = move?.id;
  const [originX, originY] = move?.from ?? [0, 0];
  const things = useMemo(() => {
    const visible = scene.visible();
    const moved = movingId ? scene.byId.get(movingId) : undefined;
    const family = moved ? scene.family(moved) : undefined;
    // A part on its way somewhere shows whole, so it can be seen to land.
    const whole = moved?.parent ? family : undefined;
    // Places that the game fills in go behind, so they don't cover the rest.
    return [...visible.filter((e) => e.by_game), ...visible.filter((e) => !e.by_game)].map((e) => (
      <Thing
        key={e.id}
        e={e}
        trim={whole?.has(e.id) ? null : scene.trim(e)}
        label={e.by_game ? scene.label(e) : undefined}
        origin={family?.has(e.id) ? `${originX - e.area[0]}px ${originY - e.area[1]}px` : undefined}
      />
    ));
  }, [scene, movingId, originX, originY]);

  const choice = selected ? scene.byId.get(selected) : undefined;
  const extent = move && move.id === selected ? move.to : choice && scene.extent(choice);

  const start = (event: PointerEvent, how: 'move' | 'size') => {
    if (event.button !== 0 || !stage.current) return;
    event.stopPropagation();
    const box = stage.current.getBoundingClientRect();
    const at = (e: { clientX: number; clientY: number }) =>
      [(e.clientX - box.left) / scale, (e.clientY - box.top) / scale] as const;
    const [startX, startY] = at(event);

    // Pressing on what's already chosen moves it. Letting go without moving
    // goes one step deeper instead.
    const hit = how === 'size' ? choice : scene.pick(startX, startY, selected);
    const keep = !!choice && !!hit && scene.family(choice).has(hit.id);
    const target = keep ? choice : hit;
    if (!target) {
      onSelect(null);
      return;
    }
    if (!keep) onSelect(target.id);

    const from = scene.extent(target);
    const free = target.by_game || scene.parts(target.id).length === 0;
    const [across, down] = scene.guides(target);
    const reach = REACH / scale;
    let latest: Move | null = null;

    const drag = (e: globalThis.PointerEvent) => {
      const [x, y] = at(e);
      const [dx, dy] = [x - startX, y - startY];
      if (!latest && Math.hypot(dx, dy) * scale < STEADY) return;
      if (target.locked) return;
      const loose = e.altKey;
      let to: Area;
      let snapped: typeof lines = [undefined, undefined];
      if (how === 'move') {
        const h = loose ? { at: from[0] + dx, line: undefined } : snap(from[0] + dx, from[2], across, reach);
        const v = loose ? { at: from[1] + dy, line: undefined } : snap(from[1] + dy, from[3], down, reach);
        to = [h.at, v.at, from[2], from[3]];
        snapped = [h.line, v.line];
      } else {
        let wide = Math.max(from[2] + dx, 8);
        let tall = Math.max(from[3] + dy, 8);
        // Groups keep their shape, or what's in them would look squashed.
        if (!free || e.shiftKey) {
          const factor = Math.max(wide / from[2], tall / from[3], 0.2);
          [wide, tall] = [from[2] * factor, from[3] * factor];
        }
        to = [from[0], from[1], wide, tall];
      }
      latest = { id: target.id, from, to };
      setLines(snapped);
      onMove(latest);
    };
    const stop = (dropped: boolean) => {
      window.removeEventListener('pointermove', drag);
      window.removeEventListener('pointerup', drop);
      window.removeEventListener('pointercancel', cancel);
      window.removeEventListener('keydown', escape, true);
      setLines([undefined, undefined]);
      if (!dropped) onMove(null);
      else if (latest) onDrop(latest);
      else if (keep && how === 'move' && hit) onSelect(hit.id);
    };
    const drop = () => stop(true);
    const cancel = () => stop(false);
    const escape = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      e.stopPropagation();
      cancel();
    };
    window.addEventListener('pointermove', drag);
    window.addEventListener('pointerup', drop);
    window.addEventListener('pointercancel', cancel);
    window.addEventListener('keydown', escape, true);
  };

  const style: Record<string, string | number> = { width, height, transform: `scale(${scale})` };
  if (move) {
    style['--dx'] = `${move.to[0] - move.from[0]}px`;
    style['--dy'] = `${move.to[1] - move.from[1]}px`;
    style['--kx'] = move.to[2] / move.from[2];
    style['--ky'] = move.to[3] / move.from[3];
  }
  const line = (at: number | undefined, length: number) => (at === undefined ? undefined : (at / length) * 100);

  return (
    <div ref={room} className="room">
      <div
        ref={stage}
        className="stage"
        style={{ width: width * scale, height: height * scale }}
        onPointerDown={(e) => start(e, 'move')}
        role="img"
        aria-label={`Preview at ${width} by ${height}. Use the list to choose something with the keyboard, then the arrow keys to move it.`}
      >
        {kind === 'main-menu' ? <Menu picture={scene.view.backdrop} /> : <Match />}
        {/* Drawn at the game's real size, then shrunk, so sums stay exact. */}
        <div className="screen" style={style}>
          {things}
        </div>
        {choice && extent && (
          <div className="frame">
            <SelectionFrame
              box={percent(extent, width, height)}
              anchor={scene.anchor(choice)}
              locked={choice.locked}
              snapX={line(lines[0], width)}
              snapY={line(lines[1], height)}
            />
          </div>
        )}
        {choice && extent && !choice.locked && (
          <div
            className="grip-hit"
            style={{ left: (extent[0] + extent[2]) * scale, top: (extent[1] + extent[3]) * scale }}
            onPointerDown={(e) => start(e, 'size')}
          />
        )}
      </div>
    </div>
  );
}

const css = ([r, g, b, a]: Colour) => `rgba(${r},${g},${b},${a / 255})`;

interface ThingProps {
  e: Element;
  /** What's cut off on the left, top, right and bottom. */
  trim: ReturnType<Scene['trim']>;
  /** Which side its name goes, if the game fills it in. */
  label: 'left' | 'center' | 'right' | undefined;
  /** Where to grow from, if it's being moved or resized. */
  origin: string | undefined;
}

function Thing({ e, trim, label, origin }: ThingProps) {
  const [left, top, width, height] = e.area;
  const place: Place = { left, top, width, height, transformOrigin: origin, clipPath: trim ? clip(trim) : undefined };
  const thing = origin ? 'thing moving' : 'thing';
  if (e.by_game) {
    return (
      <div className={`${thing} by-game`} style={{ ...place, textAlign: label }}>
        <span>{e.name}</span>
      </div>
    );
  }
  const [topLeft, topRight, bottomLeft, bottomRight] = e.rounding;
  const rounding = `${topLeft}px ${topRight}px ${bottomRight}px ${bottomLeft}px`;
  return (
    <>
      {/* Panels with none of these are only there to hold other things. */}
      {e.border && <Picture place={place} picture={e.border} />}
      {e.picture && <Picture place={place} picture={e.picture} />}
      {e.text ? (
        <Label place={place} text={e.text} fill={e.fill} rounding={rounding} wrap={wraps(e)} />
      ) : (
        e.fill && <div className={thing} style={{ ...place, background: css(e.fill), borderRadius: rounding }} />
      )}
      {e.lines.some((side) => side.length > 0) && <div className={thing} style={{ ...place, boxShadow: lines(e) }} />}
    </>
  );
}

function Picture({ place, picture }: { place: Place; picture: Shown }) {
  const url = usePicture(picture);
  if (url === undefined) return null;
  if (url === null) {
    // The HUD names a picture that nobody has, so show where it would go.
    return (
      <div className={`${classOf(place)} missing`} style={place}>
        {Math.min(place.width, place.height) >= 60 && <Icon name="image" size={36} />}
      </div>
    );
  }
  if (picture.corners) return <Sliced place={place} url={url} corners={picture.corners} />;
  return (
    <div
      className={classOf(place)}
      style={{
        ...place,
        backgroundImage: `url(${url})`,
        backgroundSize: picture.stretched ? '100% 100%' : 'auto',
        backgroundRepeat: picture.tiled ? 'repeat' : 'no-repeat',
      }}
    />
  );
}

/**
 * A picture whose corners keep their size while the rest stretches. CSS can do
 * this too, but leaves faint lines between the pieces when it's shrunk.
 */
function Sliced({ place, url, corners }: { place: Place; url: string; corners: [number, number, number, number] }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const { width, height } = place;
  const [w, h, drawnWidth, drawnHeight] = corners;
  useEffect(() => {
    let wanted = true;
    const image = new Image();
    image.src = url;
    void image.decode().then(
      () => {
        const pen = canvas.current?.getContext('2d');
        if (!wanted || !pen) return;
        pen.clearRect(0, 0, width, height);
        const cuts = (size: number, corner: number) => [0, corner, Math.max(size - corner, corner), size] as const;
        const [fromX, fromY] = [cuts(image.width, w), cuts(image.height, h)];
        const [toX, toY] = [cuts(width, drawnWidth), cuts(height, drawnHeight)];
        for (const row of [0, 1, 2] as const) {
          for (const column of [0, 1, 2] as const) {
            const [sx, sy] = [fromX[column], fromY[row]];
            const [dx, dy] = [toX[column], toY[row]];
            const [sw, sh] = [fromX[column + 1]! - sx, fromY[row + 1]! - sy];
            const [dw, dh] = [toX[column + 1]! - dx, toY[row + 1]! - dy];
            if (sw > 0 && sh > 0 && dw > 0 && dh > 0) pen.drawImage(image, sx, sy, sw, sh, dx, dy, dw, dh);
          }
        }
      },
      () => undefined,
    );
    return () => {
      wanted = false;
    };
  }, [url, width, height, w, h, drawnWidth, drawnHeight]);
  return <canvas ref={canvas} className={classOf(place)} style={place} width={width} height={height} />;
}

/** Left, right, top, bottom, as directions for a shadow to point. */
const INWARD = [
  [1, 0],
  [-1, 0],
  [0, 1],
  [0, -1],
] as const;

const lines = (e: Element) =>
  e.lines
    .flatMap((side, i) =>
      side.map((colour, j) => `inset ${INWARD[i]![0] * (j + 1)}px ${INWARD[i]![1] * (j + 1)}px 0 ${css(colour)}`),
    )
    .join(', ');

const wraps = (e: Element) => e.settings.some((s) => s.key.toLowerCase() === 'wrap' && s.value.trim() === '1');

const EDGE = ['flex-start', 'center', 'flex-end'] as const;
const SIDE = ['left', 'center', 'right'] as const;

const classOf = (place: Place) => (place.transformOrigin ? 'thing moving' : 'thing');

/** Sides that aren't trimmed get some room, for letters that stick out. */
const clip = ([left, top, right, bottom]: [number, number, number, number]) =>
  `inset(${[top, right, bottom, left].map((side) => `${side > 0 ? side : -99}px`).join(' ')})`;

interface Place {
  left: number;
  top: number;
  width: number;
  height: number;
  transformOrigin: string | undefined;
  clipPath: string | undefined;
}

function Label(props: {
  place: Place;
  text: Words;
  fill: Colour | null;
  rounding: string;
  wrap: boolean;
}) {
  const { place, text, fill, rounding, wrap } = props;
  const { size, down } = fit(text.family, text.weight, text.pixels);
  return (
    <div
      className={`${classOf(place)} label`}
      style={{
        ...place,
        background: fill ? css(fill) : undefined,
        color: css(text.colour),
        paddingLeft: text.across === 0 ? text.inset : 0,
        paddingRight: text.across === 2 ? text.inset : 0,
        justifyContent: EDGE[text.across],
        alignItems: EDGE[text.down],
        textAlign: SIDE[text.across],
        fontFamily: familyOf(text.family),
        fontWeight: text.weight,
        fontSize: size,
        borderRadius: rounding,
        lineHeight: `${text.pixels}px`,
        whiteSpace: wrap ? 'pre-wrap' : 'pre',
      }}
    >
      <span style={{ position: 'relative', top: down }}>{text.words}</span>
    </div>
  );
}

/** Something to stand behind the HUD, so light and dark parts both show. */
const Match = () => (
  <svg aria-hidden="true" viewBox="0 0 1120 480" preserveAspectRatio="xMidYMid slice">
    <path d="M0 0h1120v480H0z" fill="#98a6a2" />
    <path d="M0 250L150 190 260 205 380 150 520 215 700 170 830 200 960 160 1120 220V480H0z" fill="#7f8e89" />
    <path d="M0 290h1120v190H0z" fill="#77705c" />
    <path d="M420 480L530 290h60l150 190z" fill="#878068" />
    <path d="M160 130h210v190H160z" fill="#6d5c4c" />
    <path d="M145 132L265 70l120 62z" fill="#4f443a" />
    <path d="M215 210h90v110h-90z" fill="#39322b" />
    <path d="M740 160h230v170H740z" fill="#62706f" />
    <path d="M740 160h230v16H740z" fill="#4a5654" />
    <path d="M765 205h46v34h-46zM832 205h46v34h-46zM899 205h46v34h-46z" fill="#343a39" />
  </svg>
);

const PLAIN = { tint: null, stretched: true, tiled: false, corners: null };

/** One of the pictures TF2 puts behind its menu, or something plain. */
function Menu({ picture }: { picture: string | null }) {
  const url = usePicture({ ...PLAIN, name: picture ?? '' });
  if (url) return <img src={url} alt="" draggable={false} />;
  return (
    <svg aria-hidden="true" viewBox="0 0 1120 480" preserveAspectRatio="xMidYMid slice">
      <path d="M0 0h1120v480H0z" fill="#6f685c" />
      <path d="M640 0h480v480H820z" fill="#7d7567" />
    </svg>
  );
}
