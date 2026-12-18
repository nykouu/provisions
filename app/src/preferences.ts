// How someone likes the editor, kept on this computer.
import { useSyncExternalStore } from 'react';

export interface Preferences {
  /** What's behind the in-game HUD. */
  backdrop: 'room' | 'plain';
  /** What the scroll wheel does over the screen. */
  wheel: 'zoom' | 'ctrl';
}

const KEY = 'preferences';
const USUAL: Preferences = { backdrop: 'room', wheel: 'zoom' };
const listeners = new Set<() => void>();

const read = (): Preferences => {
  try {
    return { ...USUAL, ...(JSON.parse(localStorage.getItem(KEY) ?? '{}') as Partial<Preferences>) };
  } catch {
    return USUAL;
  }
};
let now = read();

export function setPreference<K extends keyof Preferences>(key: K, value: Preferences[K]) {
  now = { ...now, [key]: value };
  try {
    localStorage.setItem(KEY, JSON.stringify(now));
  } catch {
    // It still lasts until the app closes.
  }
  listeners.forEach((listener) => listener());
}

export const usePreferences = () =>
  useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => now,
  );
