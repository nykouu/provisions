// Draws a screen of the game, and turns clicks into a choice.
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type MouseEvent, type PointerEvent, type RefObject } from 'react';
import { createPortal } from 'react-dom';
import type { Area, Colour, Element, Kind, Motion, Shown, Words } from './api';
import { familyOf, fit } from './fonts';
import roomPicture from './assets/room.webp';
import { usePreferences } from './preferences';
import { Icon, SelectionFrame } from './kit/kit';
import { usePicture } from './pictures';
import { percent, snap, Scene, type Eyes } from './scene';

/** The main menu, with or without something open beside it. */
const isMenu = (kind: string) =>
  ['main-menu', 'find-game', 'casual-queue', 'competitive-queue', 'mvm-queue', 'contracts'].includes(kind);

/** Something being dragged: which area is going where. */
export interface Move {
  id: string;
  from: Area;
  to: Area;
  /** Clockwise degrees, if it's being turned instead. */
  turn?: number;
}

/** Which handle: -1, 0 or 1 across and down, from the middle. */
type Handle = [across: -1 | 0 | 1, down: -1 | 0 | 1];
const CORNERS: Handle[] = [
  [-1, -1],
  [1, -1],
  [1, 1],
  [-1, 1],
];
const SIDES: Handle[] = [
  [0, -1],
  [1, 0],
  [0, 1],
  [-1, 0],
];
const CURSORS: Record<string, string> = {
  '-1,-1': 'nwse-resize',
  '1,1': 'nwse-resize',
  '1,-1': 'nesw-resize',
  '-1,1': 'nesw-resize',
  '0,-1': 'ns-resize',
  '0,1': 'ns-resize',
  '-1,0': 'ew-resize',
  '1,0': 'ew-resize',
};
/** How far above the top the rotation handle is, in real pixels. */
const STALK = 26;

/** Whether the game can turn its image, and whether to any angle. */
export function turning(e: Element): 'free' | 'quarters' | null {
  const control = e.control?.toLowerCase();
  if (!e.picture || e.locked || e.by_game || (control !== 'imagepanel' && control !== 'ctfimagepanel')) return null;
  return e.picture.name.startsWith('replay/thumbnails/') ? 'free' : 'quarters';
}

/** How far it's turned now, clockwise. */
const angleOf = (e: Element) => (e.picture ? e.picture.degrees || e.picture.turns * 90 : 0);

interface Props {
  scene: Scene;
  kind: Kind;
  width: number;
  height: number;
  selected: string | null;
  /** Others chosen along with it, which move with it. */
  also: ReadonlySet<string>;
  /** Shift and a click choose one more, or one fewer. */
  onToggle: (id: string) => void;
  /** A move that's being made or saved. */
  move: Move | null;
  onMove: (move: Move | null) => void;
  onDrop: (move: Move) => void;
  onRotate: (id: string, degrees: number) => void;
  onSelect: (id: string | null) => void;
  /** A right click on something, or on nothing, at a place on the screen. */
  onMenu: (id: string | null, spot: Spot) => void;
  /** Where the zoom buttons go. */
  tools: HTMLElement | null;
  /** Gets a way to find a place in the window on the game's screen. */
  locate: RefObject<((x: number, y: number) => [x: number, y: number] | null) | null>;
}

/** A place in the window, and the same one on the game's screen. */
export interface Spot {
  window: [x: number, y: number];
  screen: [x: number, y: number];
}

/** How far the pointer goes before it counts as a drag, in real pixels. */
const STEADY = 4;
/** How near something has to be to snap, in real pixels. */
const REACH = 7;
/** How far in and out people can go, where 1 shows the whole screen. */
const CLOSEST = 12;
const FARTHEST = 0.5;

/** How close the view is, and how far it's moved from the middle. */
interface Look {
  zoom: number;
  x: number;
  y: number;
}
const WHOLE: Look = { zoom: 1, x: 0, y: 0 };

export function Stage(props: Props) {
  const { scene, kind, width, height, selected, also, onToggle, move, onMove, onDrop, onRotate, onSelect, onMenu, tools, locate } = props;
  const room = useRef<HTMLDivElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const [space, setSpace] = useState<[width: number, height: number]>([width / 2, height / 2]);
  const [look, setLook] = useState(WHOLE);
  const [holding, setHolding] = useState(false);
  const { backdrop, wheel } = usePreferences();
  const usual = Math.min(space[0] / width, space[1] / height);
  const scale = usual * look.zoom;
  const [lines, setLines] = useState<[number | undefined, number | undefined]>([undefined, undefined]);
  useLayoutEffect(() => {
    const el = room.current;
    if (!el) return;
    const measure = () => setSpace([el.clientWidth, el.clientHeight]);
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(el);
    return () => watch.disconnect();
  }, []);
  useEffect(() => setLook(WHOLE), [width, height]);

  /** Keeps some of the screen in view. */
  const keepIn = useCallback(
    ({ zoom, x, y }: Look): Look => {
      const side = (at: number, length: number, room: number) => {
        const spare = Math.max(0, (length * usual * zoom - room) / 2) + (zoom > 1 ? room * 0.2 : 0);
        return Math.min(Math.max(at, -spare), spare);
      };
      return { zoom, x: side(x, width, space[0]), y: side(y, height, space[1]) };
    },
    [usual, width, height, space],
  );
  /** Zooms around a place in the window, or the middle of the view. */
  const zoomBy = useCallback(
    (factor: number, at?: { clientX: number; clientY: number }) =>
      setLook((old) => {
        const box = room.current?.getBoundingClientRect();
        const zoom = Math.min(Math.max(old.zoom * factor, FARTHEST), CLOSEST);
        const by = zoom / old.zoom;
        const x = at && box ? at.clientX - box.left - box.width / 2 : 0;
        const y = at && box ? at.clientY - box.top - box.height / 2 : 0;
        return keepIn({ zoom, x: x - (x - old.x) * by, y: y - (y - old.y) * by });
      }),
    [keepIn],
  );
  useEffect(() => {
    const el = room.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      // Some mice count in lines and some in pixels.
      const lines = e.deltaMode === 1 ? 33 : 1;
      if (wheel === 'ctrl' && !e.ctrlKey) {
        // Some mice turn Shift into sideways scrolling by themselves.
        const [across, down] = e.shiftKey && !e.deltaX ? [e.deltaY, 0] : [e.deltaX, e.deltaY];
        setLook((old) => keepIn({ zoom: old.zoom, x: old.x - across * lines, y: old.y - down * lines }));
        return;
      }
      const pixels = e.deltaY * lines;
      zoomBy(Math.exp(-Math.min(Math.max(pixels, -240), 240) * (e.ctrlKey ? 0.006 : 0.0016)), e);
    };
    // React's own wheel events can't stop the page from moving.
    el.addEventListener('wheel', onWheel, { passive: false });
    return () => el.removeEventListener('wheel', onWheel);
  }, [zoomBy, wheel, keepIn]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === ' ' && e.target === document.body) {
        setHolding(e.type === 'keydown');
        e.preventDefault();
        return;
      }
      if (e.type !== 'keydown' || !(e.ctrlKey || e.metaKey) || document.querySelector('dialog[open]')) return;
      if (e.key === '+' || e.key === '=') zoomBy(1.25);
      else if (e.key === '-' || e.key === '_') zoomBy(1 / 1.25);
      else if (e.key === '0') setLook(WHOLE);
      else return;
      e.preventDefault();
    };
    window.addEventListener('keydown', onKey);
    window.addEventListener('keyup', onKey);
    return () => {
      window.removeEventListener('keydown', onKey);
      window.removeEventListener('keyup', onKey);
    };
  }, [zoomBy]);

  const placeOf = (e: { clientX: number; clientY: number }): [number, number] => {
    const box = stage.current!.getBoundingClientRect();
    return [(e.clientX - box.left) / scale, (e.clientY - box.top) / scale];
  };
  locate.current = (clientX, clientY) => {
    if (!stage.current) return null;
    const [x, y] = placeOf({ clientX, clientY });
    return x >= 0 && y >= 0 && x <= width && y <= height ? [x, y] : null;
  };

  /** Moves the view while the middle button or the space bar is held. */
  const pan = (event: PointerEvent) => {
    if (event.button !== 1 && !(event.button === 0 && holding)) return;
    event.preventDefault();
    event.stopPropagation();
    const from = { x: event.clientX - look.x, y: event.clientY - look.y };
    const drag = (e: globalThis.PointerEvent) =>
      setLook((old) => keepIn({ zoom: old.zoom, x: e.clientX - from.x, y: e.clientY - from.y }));
    const stop = () => {
      window.removeEventListener('pointermove', drag);
      window.removeEventListener('pointerup', stop);
      window.removeEventListener('pointercancel', stop);
    };
    window.addEventListener('pointermove', drag);
    window.addEventListener('pointerup', stop);
    window.addEventListener('pointercancel', stop);
  };

  const movingId = move?.turn === undefined ? move?.id : undefined;
  const spinning = move?.turn !== undefined ? move : null;
  const [originX, originY] = move?.from ?? [0, 0];
  const things = useMemo(() => {
    const visible = scene.visible();
    const moved = movingId ? scene.byId.get(movingId) : undefined;
    const family = moved ? new Set(scene.family(moved)) : undefined;
    // Everything else chosen goes along, as one.
    if (family) {
      for (const id of also) {
        const other = scene.byId.get(id);
        if (other && !other.locked && !other.sample) for (const part of scene.family(other)) family.add(part);
      }
    }
    // A part on its way somewhere shows whole, so it can be seen to land.
    const whole = moved?.parent ? family : undefined;
    // Places that the game fills in go behind, so they don't cover the rest.
    return [...visible.filter((e) => e.by_game), ...visible.filter((e) => !e.by_game)].map((e) => (
      <Thing
        key={e.id}
        e={e}
        trim={whole?.has(e.id) ? null : scene.trim(e)}
        label={e.by_game ? scene.label(e) : undefined}
        quiet={e.by_game && scene.hasStandIns(e)}
        origin={family?.has(e.id) ? `${originX - e.area[0]}px ${originY - e.area[1]}px` : undefined}
        spin={spinning?.id === e.id ? spinning.turn! - angleOf(e) : undefined}
      />
    ));
  }, [scene, movingId, originX, originY, spinning?.id, spinning?.turn, also]);

  const choice = selected ? scene.byId.get(selected) : undefined;
  // With others chosen too, the box goes round all of them.
  const together = choice && also.size ? chosenTogether(scene, choice, also) : null;
  const extent =
    move && move.id === selected
      ? move.to
      : together
        ? around(together.map((e) => scene.extent(e)))
        : choice && scene.extent(choice);

  const start = (event: PointerEvent, how: 'move' | Handle | 'turn') => {
    if (event.button !== 0 || !stage.current) return;
    event.stopPropagation();
    const at = placeOf;
    const [startX, startY] = at(event);

    // Pressing on what's already chosen moves it. Letting go without moving
    // goes one step deeper instead.
    // Shift and a click choose one more, or one fewer, without moving.
    if (how === 'move' && event.shiftKey) {
      const hit = scene.pick(startX, startY, null);
      if (hit) onToggle(hit.id);
      return;
    }
    const hit = how !== 'move' ? choice : scene.pick(startX, startY, selected);
    const keep = !!choice && !!hit && scene.family(choice).has(hit.id);
    const target = keep ? choice : hit;
    if (!target) {
      onSelect(null);
      return;
    }
    if (!keep) onSelect(target.id);

    const group = target === choice ? together : null;
    const from = group ? around(group.map((e) => scene.extent(e))) : scene.extent(target);
    // Several together keep their shape, like a group.
    const free = !group && (target.by_game || scene.parts(target.id).length === 0);
    const [across, down] = scene.guides(target);
    const reach = REACH / scale;
    let latest: Move | null = null;

    const drag = (e: globalThis.PointerEvent) => {
      const [x, y] = at(e);
      const [dx, dy] = [x - startX, y - startY];
      if (!latest && Math.hypot(dx, dy) * scale < STEADY) return;
      // A backdrop has to be chosen first, or it would move by accident.
      if (target.locked || (!keep && scene.covers(target))) return;
      const loose = e.altKey;
      let to: Area = from;
      let snapped: typeof lines = [undefined, undefined];
      let turn: number | undefined;
      if (how === 'turn') {
        // The handle starts straight above the middle.
        const [cx, cy] = [from[0] + from[2] / 2, from[1] + from[3] / 2];
        const pointing = (Math.atan2(y - cy, x - cx) * 180) / Math.PI + 90;
        const step = turning(target) !== 'free' ? 90 : e.shiftKey ? 15 : 1;
        turn = (((Math.round(pointing / step) * step) % 360) + 360) % 360;
      } else if (how === 'move') {
        const h = loose ? { at: from[0] + dx, line: undefined } : snap(from[0] + dx, from[2], across, reach);
        const v = loose ? { at: from[1] + dy, line: undefined } : snap(from[1] + dy, from[3], down, reach);
        to = [h.at, v.at, from[2], from[3]];
        snapped = [h.line, v.line];
      } else {
        const [across, down] = how;
        // Alt grows both ways from the middle, like in image editors.
        const both = e.altKey ? 2 : 1;
        let wide = Math.max(from[2] + dx * across * both, 4);
        let tall = Math.max(from[3] + dy * down * both, 4);
        // Groups keep their shape, or what's in them would look squashed,
        // and Shift lets them go. For anything else, Shift keeps the shape.
        if (!free !== e.shiftKey && across !== 0 && down !== 0) {
          const factor = Math.max(wide / from[2], tall / from[3], 0.05);
          [wide, tall] = [from[2] * factor, from[3] * factor];
        }
        const side = (start: number, size: number, now: number, way: number) =>
          e.altKey ? start + (size - now) / 2 : way < 0 ? start + size - now : start;
        to = [side(from[0], from[2], wide, across), side(from[1], from[3], tall, down), wide, tall];
      }
      latest = { id: target.id, from, to, turn };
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
      else if (latest?.turn !== undefined) {
        onMove(null);
        if (latest.turn !== angleOf(target)) onRotate(target.id, latest.turn);
      } else if (latest) onDrop(latest);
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

  const menu = (event: MouseEvent) => {
    event.preventDefault();
    const [x, y] = placeOf(event);
    const hit = scene.pick(x, y, selected);
    const target = choice && hit && scene.family(choice).has(hit.id) ? choice : hit;
    onSelect(target?.id ?? null);
    onMenu(target?.id ?? null, { window: [event.clientX, event.clientY], screen: [x, y] });
  };

  const style: Record<string, string | number> = { width, height, transform: `scale(${scale})` };
  if (move && move.turn === undefined) {
    style['--dx'] = `${move.to[0] - move.from[0]}px`;
    style['--dy'] = `${move.to[1] - move.from[1]}px`;
    style['--kx'] = move.to[2] / move.from[2];
    style['--ky'] = move.to[3] / move.from[3];
  }
  const line = (at: number | undefined, length: number) => (at === undefined ? undefined : (at / length) * 100);

  return (
    <div ref={room} className="room" data-holding={holding || undefined} onPointerDownCapture={pan}>
      {tools &&
        createPortal(
          <>
            <button type="button" className="zoom" title="Zoom out (Ctrl −)" aria-label="Zoom out" onClick={() => zoomBy(1 / 1.25)}>
              &minus;
            </button>
            <button type="button" className="zoom level" title="Show the whole screen (Ctrl 0)" onClick={() => setLook(WHOLE)}>
              {Math.round(look.zoom * 100)}%
            </button>
            <button type="button" className="zoom" title="Zoom in (Ctrl +)" aria-label="Zoom in" onClick={() => zoomBy(1.25)}>
              +
            </button>
          </>,
          tools,
        )}
      <div
        ref={stage}
        className="stage"
        style={{ width: width * scale, height: height * scale, transform: `translate(${look.x}px, ${look.y}px)` }}
        onPointerDown={(e) => start(e, 'move')}
        onContextMenu={menu}
        role="img"
        aria-label={`Preview at ${width} by ${height}. Use the list to choose something with the keyboard, then the arrow keys to move it.`}
      >
        {isMenu(kind) ? <Menu picture={scene.view.backdrop} /> : backdrop === 'room' && <img src={roomPicture} alt="" draggable={false} />}
        {/* Drawn at the game's real size, then shrunk, so sums stay exact. */}
        <div className="screen" style={style}>
          {things}
        </div>
        {/* Each one chosen has an outline, until they're on the move. */}
        {together &&
          !(move && move.id === selected) &&
          together.map((e) => (
            <div key={e.id} className="frame also">
              <SelectionFrame box={percent(scene.extent(e), width, height)} locked />
            </div>
          ))}
        {choice && extent && move?.turn === undefined && (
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
        {choice && extent && (
          <Handles
            box={extent.map((n) => n * scale) as Area}
            handles={
              choice.locked
                ? []
                : !together && (choice.by_game || scene.parts(choice.id).length === 0)
                  ? [...CORNERS, ...SIDES]
                  : CORNERS
            }
            turn={!together && turning(choice) ? (move?.turn ?? angleOf(choice)) : null}
            turning={move?.turn !== undefined}
            onGrab={start}
          />
        )}
      </div>
    </div>
  );
}

/** The game's screen, small and still, for the screen-shape previews. */
export function Snapshot({ scene, kind, width, height, tall }: { scene: Scene; kind: Kind; width: number; height: number; tall: number }) {
  const { backdrop } = usePreferences();
  const scale = tall / height;
  const things = useMemo(() => {
    const visible = scene.visible();
    return [...visible.filter((e) => e.by_game), ...visible.filter((e) => !e.by_game)].map((e) => (
      <Thing key={e.id} e={e} trim={scene.trim(e)} label={undefined} origin={undefined} spin={undefined} quiet={e.by_game && scene.hasStandIns(e)} />
    ));
  }, [scene]);
  return (
    <span className="stage snapshot" style={{ width: width * scale, height: tall }}>
      {isMenu(kind) ? <Menu picture={scene.view.backdrop} /> : backdrop === 'room' && <img src={roomPicture} alt="" draggable={false} />}
      <span className="screen" style={{ width, height, transform: `scale(${scale})` }}>
        {things}
      </span>
    </span>
  );
}

const css = ([r, g, b, a]: Colour) => `rgba(${r},${g},${b},${a / 255})`;

interface HandlesProps {
  /** Where the outline goes, in real pixels on the stage. */
  box: Area;
  handles: Handle[];
  /** How far the image is turned, if it can be. */
  turn: number | null;
  /** Whether it's being turned now. */
  turning: boolean;
  onGrab: (event: PointerEvent, how: Handle | 'turn') => void;
}

/**
 * An outline with handles of the same size at any zoom. Each handle is the
 * thing that's pressed, so what's seen and what's grabbed can't drift apart.
 */
function Handles({ box: [x, y, w, h], handles, turn, turning, onGrab }: HandlesProps) {
  const [cx, cy] = [x + w / 2, y + h / 2];
  return (
    <div className="handles">
      <div
        className="outline"
        style={{ left: x, top: y, width: w, height: h, rotate: turning ? `${turn}deg` : undefined }}
      />
      {!turning &&
        handles.map(([across, down]) => (
          <span
            key={`${across},${down}`}
            className={across && down ? 'handle corner' : 'handle'}
            style={{ left: cx + (across * w) / 2, top: cy + (down * h) / 2, cursor: CURSORS[`${across},${down}`] }}
            onPointerDown={(e) => onGrab(e, [across, down])}
          />
        ))}
      {turn !== null && (
        // Turns with the image while it's dragged.
        <div className="spinner" style={{ left: cx, top: cy, rotate: `${turning ? turn : 0}deg` }}>
          <span className="stalk" style={{ height: STALK, bottom: h / 2 }} />
          <span
            className="turn"
            style={{ top: -(h / 2 + STALK) }}
            title="Turn it. Hold Shift for steps of 15°."
            onPointerDown={(e) => onGrab(e, 'turn')}
          />
          {turning && (
            <span className="degrees" style={{ top: -(h / 2 + STALK + 30), rotate: `${-turn}deg` }}>
              {Math.round(turn)}°
            </span>
          )}
        </div>
      )}
    </div>
  );
}

interface ThingProps {
  e: Element;
  /** What's cut off on the left, top, right and bottom. */
  trim: ReturnType<Scene['trim']>;
  /** Which side its name goes, if the game fills it in. */
  label: 'left' | 'center' | 'right' | undefined;
  /** Where to grow from, if it's being moved or resized. */
  origin: string | undefined;
  /** How much more it's being turned, clockwise. */
  spin: number | undefined;
  /** Whether stand-ins already show what the game draws here. */
  quiet?: boolean;
}

function Thing({ e, trim, label, origin, spin, quiet }: ThingProps) {
  const [left, top, width, height] = e.area;
  const place: Place = {
    left,
    top,
    width,
    height,
    transformOrigin: origin,
    clipPath: trim && spin === undefined ? clip(trim) : undefined,
    rotate: spin === undefined ? undefined : `${spin}deg`,
  };
  const thing = origin ? 'thing moving' : 'thing';
  if (e.by_game && quiet) return <div className={`${thing} by-game quiet`} style={place} />;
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
  if (picture.crop) return <Cropped place={place} url={url} crop={picture.crop} />;
  if (picture.turns % 4) {
    // The game turns the image inside its place, so it still fills it.
    const side = picture.turns % 2 === 1;
    const [w, h] = side ? [place.height, place.width] : [place.width, place.height];
    return (
      <div className={classOf(place)} style={{ ...place, overflow: 'hidden' }}>
        <div
          style={{
            position: 'absolute',
            left: (place.width - w) / 2,
            top: (place.height - h) / 2,
            width: w,
            height: h,
            rotate: `${picture.turns * 90}deg`,
            backgroundImage: `url(${url})`,
            backgroundSize: picture.stretched ? '100% 100%' : 'auto',
            backgroundRepeat: picture.tiled ? 'repeat' : 'no-repeat',
          }}
        />
      </div>
    );
  }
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

/** One picture from a sheet of them, such as a kill icon. */
function Cropped({ place, url, crop: [x, y, w, h] }: { place: Place; url: string; crop: Area }) {
  const [size, setSize] = useState<[number, number] | null>(null);
  useEffect(() => {
    let wanted = true;
    const image = new Image();
    image.src = url;
    void image.decode().then(
      () => wanted && setSize([image.naturalWidth, image.naturalHeight]),
      () => {},
    );
    return () => {
      wanted = false;
    };
  }, [url]);
  if (!size) return null;
  const [across, down] = [place.width / w, place.height / h];
  return (
    <div
      className={classOf(place)}
      style={{
        ...place,
        backgroundImage: `url(${url})`,
        backgroundSize: `${size[0] * across}px ${size[1] * down}px`,
        backgroundPosition: `${-x * across}px ${-y * down}px`,
        backgroundRepeat: 'no-repeat',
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
  rotate?: string;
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
        ...fontEffects(text),
      }}
    >
      <span style={{ position: 'relative', top: down }}>{text.words}</span>
    </div>
  );
}

/** What TF2 does to letters, as CSS. */
function fontEffects({ effects, colour }: Words): React.CSSProperties {
  const shadows: string[] = [];
  if (effects.outline) {
    for (const [x, y] of [[-1, -1], [0, -1], [1, -1], [-1, 0], [1, 0], [-1, 1], [0, 1], [1, 1]]) {
      shadows.push(`${x}px ${y}px 0 #000`);
    }
  }
  if (effects.shadow) shadows.push('1px 1px 0 #000');
  if (effects.blur > 0) {
    // Blurred letters glow: the letters themselves go soft.
    const c = css(colour);
    const b = effects.blur;
    return {
      color: 'transparent',
      textShadow: `0 0 ${b / 3}px ${c}, 0 0 ${b / 2}px ${c}, 0 0 ${b}px ${c}`,
      mixBlendMode: effects.additive ? 'plus-lighter' : undefined,
    };
  }
  return {
    textShadow: shadows.length ? shadows.join(', ') : undefined,
    mixBlendMode: effects.additive ? 'plus-lighter' : undefined,
  };
}

const PLAIN = { tint: null, stretched: true, tiled: false, corners: null, turns: 0, degrees: 0, crop: null };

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

/** What's chosen, the main one first, leaving out what can't be moved. */
export function chosenTogether(scene: Scene, choice: Element, also: ReadonlySet<string>): Element[] {
  const others = [...also]
    .map((id) => scene.byId.get(id))
    .filter((e): e is Element => !!e && !e.locked && !e.sample);
  return [choice, ...others];
}

/** The smallest box round all of these. */
export function around(areas: Area[]): Area {
  const left = Math.min(...areas.map((a) => a[0]));
  const top = Math.min(...areas.map((a) => a[1]));
  const right = Math.max(...areas.map((a) => a[0] + a[2]));
  const bottom = Math.max(...areas.map((a) => a[1] + a[3]));
  return [left, top, right - left, bottom - top];
}

/** How far along a curve the game's animations are, from 0 to 1. */
function along(curve: string, param: number, p: number): number {
  switch (curve) {
    case 'accel':
      return p * p;
    case 'deaccel':
      return Math.sqrt(p);
    case 'spline':
      return p * p * (3 - 2 * p);
    case 'pulse':
      // Back and forth, as many times a second as it says.
      return 0.5 - 0.5 * Math.cos(p * Math.PI * 2 * (param || 1));
    case 'flicker':
      return Math.random() < (param || 0.5) ? 1 - p : p;
    case 'gain': {
      const g = Math.min(Math.max(param || 0.5, 0.001), 0.999);
      const bias = (x: number, b: number) => x / ((1 / b - 2) * (1 - x) + 1);
      return p < 0.5 ? bias(2 * p, 1 - g) / 2 : 1 - bias(2 - 2 * p, 1 - g) / 2;
    }
    case 'bias': {
      const b = Math.min(Math.max(param || 0.5, 0.001), 0.999);
      return p / ((1 / b - 2) * (1 - p) + 1);
    }
    case 'bounce': {
      // Overshoots, then settles.
      const n = 1 - p;
      return 1 - Math.abs(Math.cos(p * Math.PI * 2.5)) * n * n;
    }
    default:
      return p;
  }
}

/** An animation that's playing, and when it began. */
export interface Playing {
  motions: Motion[];
  /** `performance.now()` when it started. */
  began: number;
}

interface PreviewProps {
  scene: Scene;
  kind: Kind;
  width: number;
  height: number;
  playing: Playing | null;
  /** What the person has switched off. */
  eyes: Eyes;
  /** The animation came to an end. */
  onDone: () => void;
  /** A click on something that opens another screen. */
  onGo: (kind: Kind) => void;
}

/**
 * The screen as it works in the game: buttons light up under the pointer and
 * open other screens, lists scroll, and animations play. Nothing is chosen.
 */
export function Preview({ scene, kind, width, height, playing, eyes, onDone, onGo }: PreviewProps) {
  const room = useRef<HTMLDivElement>(null);
  const [space, setSpace] = useState<[number, number]>([width / 2, height / 2]);
  const { backdrop } = usePreferences();
  const [hover, setHover] = useState<string | null>(null);
  const [pressed, setPressed] = useState<string | null>(null);
  const [scrolled, setScrolled] = useState<Record<string, number>>({});
  const [now, setNow] = useState(0);
  useLayoutEffect(() => {
    const el = room.current;
    if (!el) return;
    const measure = () => setSpace([el.clientWidth, el.clientHeight]);
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(el);
    return () => watch.disconnect();
  }, []);
  // A new screen starts at rest.
  useEffect(() => {
    setHover(null);
    setPressed(null);
    setScrolled({});
  }, [scene.view]);
  const scale = Math.min(space[0] / width, space[1] / height);

  // The clock runs while something plays.
  const end = useMemo(
    () => (playing ? Math.max(0, ...playing.motions.map((m) => m.start + m.duration)) : 0),
    [playing],
  );
  useEffect(() => {
    if (!playing) return;
    let frame = 0;
    const tick = () => {
      const t = (performance.now() - playing.began) / 1000;
      setNow(t);
      if (t > end + 0.1) onDone();
      else frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  }, [playing, end, onDone]);

  // The screen as it is right now.
  const { shown, opacity } = useMemo(() => {
    const byId = scene.byId;
    const changed = new Map<string, Element>();
    const get = (id: string) => changed.get(id) ?? byId.get(id);
    const set = (e: Element) => changed.set(e.id, e);
    const opacity = new Map<string, number>();
    // Animations, each starting from where the last left it.
    const moved = new Map<string, [number, number]>();
    if (playing) {
      const t = now;
      for (const m of playing.motions) {
        if (m.start > t) continue;
        const e = get(m.id);
        if (!e) continue;
        const p = m.duration > 0 ? Math.min(1, (t - m.start) / m.duration) : 1;
        const k = along(m.curve, m.param, p);
        const mix = (from: number, to: number) => from + (to - from) * k;
        const mixColour = (from: Colour | null | undefined, to: Colour) =>
          (from ? from.map((n, i) => Math.round(mix(n, to[i]!))) : to) as Colour;
        const [x, y, w, h] = e.area;
        switch (m.property) {
          case 'x':
          case 'y': {
            const was = m.property === 'x' ? x : y;
            const now = mix(was, m.to);
            const [dx, dy] = moved.get(e.id) ?? [0, 0];
            moved.set(e.id, m.property === 'x' ? [dx + now - was, dy] : [dx, dy + now - was]);
            set({ ...e, area: m.property === 'x' ? [now, y, w, h] : [x, now, w, h] });
            break;
          }
          case 'w':
            set({ ...e, area: [x, y, Math.max(0, mix(w, m.to)), h] });
            break;
          case 'h':
            set({ ...e, area: [x, y, w, Math.max(0, mix(h, m.to))] });
            break;
          case 'alpha': {
            const was = opacity.get(e.id) ?? (e.shown ? 255 : 0);
            const a = mix(was, m.to);
            opacity.set(e.id, a);
            if (a > 0 && !e.shown) set({ ...e, shown: true });
            break;
          }
          case 'visible':
            if (p >= 1) set({ ...e, shown: m.to !== 0 });
            break;
          case 'fg':
            if (e.text && m.colour) set({ ...e, text: { ...e.text, colour: mixColour(e.text.colour, m.colour) } });
            break;
          case 'bg':
            if (m.colour) set({ ...e, fill: mixColour(e.fill, m.colour) });
            break;
        }
      }
    }
    // Under the pointer, or held down.
    const looks = (id: string | null, which: 'hover' | 'press') => {
      const states = id ? byId.get(id)?.states : undefined;
      for (const look of states?.[which] ?? []) {
        const e = get(look.id);
        if (!e) continue;
        set({
          ...e,
          fill: look.fill ?? e.fill,
          text: e.text && look.colour ? { ...e.text, colour: look.colour } : e.text,
          picture: look.picture ?? e.picture,
          border: look.border ?? e.border,
        });
      }
    };
    looks(hover, 'hover');
    if (pressed && pressed === hover) looks(pressed, 'press');
    // What's inside a moved or scrolled panel goes along with it.
    const shift = new Map<string, [number, number]>();
    const shiftOf = (e: Element): [number, number] => {
      const known = shift.get(e.id);
      if (known) return known;
      const up = e.parent ? get(e.parent) : undefined;
      if (!up) {
        shift.set(e.id, [0, 0]);
        return [0, 0];
      }
      const [ux, uy] = shiftOf(up);
      const [mx, my] = moved.get(up.id) ?? [0, 0];
      const scroll = up.scrolls ? -(scrolled[up.id] ?? 0) : 0;
      const total: [number, number] = [ux + mx, uy + my + scroll];
      shift.set(e.id, total);
      return total;
    };
    const fade = (e: Element): number => {
      const own = (opacity.get(e.id) ?? 255) / 255;
      const up = e.parent ? get(e.parent) : undefined;
      return own * (up ? fade(up) : 1);
    };
    const elements = scene.view.elements.map((original) => {
      const e = get(original.id)!;
      const [dx, dy] = shiftOf(e);
      return dx || dy ? { ...e, area: [e.area[0] + dx, e.area[1] + dy, e.area[2], e.area[3]] as Area } : e;
    });
    const faded = new Map<string, number>();
    for (const e of elements) {
      const f = fade(e);
      if (f < 1) faded.set(e.id, f);
    }
    return { shown: new Scene({ ...scene.view, elements }, width, height, eyes), opacity: faded };
  }, [scene, playing, now, hover, pressed, scrolled, width, height, eyes]);

  const things = useMemo(() => {
    const visible = shown.visible();
    return [...visible.filter((e) => e.by_game), ...visible.filter((e) => !e.by_game)].map((e) => {
      const thing = (
        <Thing key={e.id} e={e} trim={shown.trim(e)} label={e.by_game ? shown.label(e) : undefined} origin={undefined} spin={undefined} quiet={e.by_game && shown.hasStandIns(e)} />
      );
      const f = opacity.get(e.id);
      return f === undefined ? thing : (
        <div key={e.id} style={{ opacity: f }}>
          {thing}
        </div>
      );
    });
  }, [shown, opacity]);

  /** Where the pointer is, on the game's screen. */
  const at = (e: { clientX: number; clientY: number }, box: HTMLElement) => {
    const rect = box.getBoundingClientRect();
    return [(e.clientX - rect.left) / scale, (e.clientY - rect.top) / scale] as const;
  };
  /** The topmost thing at a place that reacts to the pointer. */
  const reacting = (x: number, y: number): Element | null => {
    const hits = shown.visible().filter((e) => {
      const [ex, ey, w, h] = e.area;
      return x >= ex && y >= ey && x < ex + w && y < ey + h;
    });
    for (let i = hits.length - 1; i >= 0; i--) {
      for (let e: Element | undefined = hits[i]; e; e = e.parent ? shown.byId.get(e.parent) : undefined) {
        if (e.states || e.goes) return e;
      }
    }
    return null;
  };
  const scroller = (x: number, y: number): Element | null => {
    const hits = shown.visible().filter((e) => {
      const [ex, ey, w, h] = e.area;
      return e.scrolls && x >= ex && y >= ey && x < ex + w && y < ey + h;
    });
    return hits[hits.length - 1] ?? null;
  };
  const target = hover ? shown.byId.get(hover) : undefined;

  return (
    <div ref={room} className="room preview-room">
      <div
        className="stage previewing"
        style={{ width: width * scale, height: height * scale, cursor: target?.goes || target?.states ? 'pointer' : 'default' }}
        onPointerMove={(e) => {
          const [x, y] = at(e, e.currentTarget);
          setHover(reacting(x, y)?.id ?? null);
        }}
        onPointerLeave={() => {
          setHover(null);
          setPressed(null);
        }}
        onPointerDown={(e) => {
          const [x, y] = at(e, e.currentTarget);
          setPressed(reacting(x, y)?.id ?? null);
        }}
        onPointerUp={(e) => {
          const [x, y] = at(e, e.currentTarget);
          const under = reacting(x, y);
          if (under && under.id === pressed && under.goes) onGo(under.goes);
          setPressed(null);
        }}
        onWheel={(e) => {
          const [x, y] = at(e, e.currentTarget);
          const list = scroller(x, y);
          if (!list) return;
          // As far as the bottom of what's inside, and no further.
          const inside = shown.view.elements.filter((other) => {
            for (let up = other.parent; up; up = shown.byId.get(up)?.parent ?? null) if (up === list.id) return true;
            return false;
          });
          const was = scrolled[list.id] ?? 0;
          const bottom = Math.max(...inside.map((other) => other.area[1] + other.area[3] + was), list.area[1] + list.area[3]);
          const most = Math.max(0, bottom - (list.area[1] + list.area[3]));
          const lines = e.deltaMode === 1 ? 33 : 1;
          setScrolled({ ...scrolled, [list.id]: Math.min(most, Math.max(0, was + e.deltaY * lines)) });
        }}
        role="img"
        aria-label={`Preview at ${width} by ${height}, working the way it does in the game.`}
      >
        {isMenu(kind) ? <Menu picture={scene.view.backdrop} /> : backdrop === 'room' && <img src={roomPicture} alt="" draggable={false} />}
        <div className="screen" style={{ width, height, transform: `scale(${scale})`, transformOrigin: '0 0' }}>
          {things}
        </div>
      </div>
    </div>
  );
}
