// Keeps the open HUD, its edits and what's on screen in step.
import { useCallback, useEffect, useRef, useState } from 'react';
import * as api from './api';
import { retryPictures } from './pictures';
import type { Move } from './Stage';

export const SHAPES = [
  { name: '4:3', width: 1440, height: 1080 },
  { name: '16:10', width: 1728, height: 1080 },
  { name: '16:9', width: 1920, height: 1080 },
  { name: '21:9', width: 2560, height: 1080 },
  { name: '32:9', width: 3840, height: 1080 },
] as const;

/** A small view for each shape and one full one, kept together so they always agree. */
interface Loaded {
  /** Which screen and version the small ones are of. */
  key: string;
  kind: api.Kind;
  shape: number;
  view: api.View;
  small: api.View[];
}

const CLEAN: api.Status = { can_undo: false, can_redo: false, unsaved: false };

export function useEditor(kind: api.Kind, compact: boolean, shape: number, moment: api.Moment) {
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const [status, setStatus] = useState(CLEAN);
  const [version, setVersion] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const [move, setMove] = useState<Move | null>(null);

  // A tab that was open before may have changes already.
  useEffect(() => {
    api.status().then(setStatus, () => undefined);
  }, []);

  const key = `${kind} ${compact} ${version} ${JSON.stringify(moment)}`;
  useEffect(() => {
    let wanted = true;
    const small = loaded?.key === key ? loaded.small : null;
    const ask = (s: (typeof SHAPES)[number], brief: boolean) =>
      api.describe({ kind, compact, moment, brief, width: s.width, height: s.height });
    Promise.all([ask(SHAPES[shape]!, false), small ?? Promise.all(SHAPES.map((s) => ask(s, true)))]).then(
      ([view, small]) => {
        if (!wanted) return;
        setLoaded({ key, kind, shape, view, small });
        // The real result takes over from the preview of it.
        setMove(null);
      },
      (e) => wanted && setError(api.explain(e)),
    );
    return () => {
      wanted = false;
    };
    // `loaded` is only a shortcut here, so it doesn't start this again.
  }, [key, shape]);

  /** Looks at the HUD again, because something in it changed. */
  const refresh = useCallback(() => {
    retryPictures();
    setVersion((v) => v + 1);
  }, []);

  // One at a time and in order, however fast they're asked for.
  const queue = useRef(Promise.resolve());
  const run = useCallback((work: () => Promise<api.Status>) => {
    const next = queue.current.then(async () => {
      try {
        setStatus(await work());
        setError(null);
        refresh();
      } catch (e) {
        setError(api.explain(e));
        setMove(null);
      }
    });
    queue.current = next;
    return next;
  }, []);

  const size = SHAPES[shape]!;
  const change = useCallback(
    (what: api.Change, label = '', file: string | null = null) =>
      run(() => api.change({ kind, compact, moment, width: size.width, height: size.height }, what, label, file)),
    [run, kind, compact, moment, size],
  );
  const undo = useCallback(() => run(api.undo), [run]);
  const redo = useCallback(() => run(api.redo), [run]);
  /** Waits for every change so far to be made. */
  const settled = useCallback(() => queue.current, []);

  return { loaded, version, refresh, status, setStatus, error, setError, move, setMove, change, undo, redo, settled };
}
