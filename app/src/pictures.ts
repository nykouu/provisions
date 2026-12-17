// Keeps the open HUD's pictures, so each is only fetched once.
import { useEffect, useState } from 'react';
import * as api from './api';

const kept = new Map<string, Promise<string | null>>();

const fetchOne = (shown: api.Shown) =>
  api.picture(shown).then(
    (bytes) => URL.createObjectURL(new Blob([bytes], { type: 'image/png' })),
    () => null,
  );

/** Forgets every picture, because another HUD may use the same names. */
export function forgetPictures() {
  for (const one of kept.values()) void one.then((url) => url && URL.revokeObjectURL(url));
  kept.clear();
}

/** Looks again for the ones that weren't there, after an edit. */
export function retryPictures() {
  for (const [name, one] of kept) void one.then((url) => url === null && kept.get(name) === one && kept.delete(name));
}

/** The address of a picture, `null` if there isn't one, or `undefined` for now. */
export function usePicture(shown: api.Shown): string | null | undefined {
  const name = `${shown.name} ${shown.tint ?? ''}`;
  const [found, setFound] = useState<{ name: string; url: string | null }>();
  useEffect(() => {
    let wanted = true;
    let one = kept.get(name);
    if (!one) kept.set(name, (one = fetchOne(shown)));
    void one.then((url) => wanted && setFound({ name, url }));
    return () => {
      wanted = false;
    };
    // The name covers everything that matters about `shown`.
  }, [name]);
  return found?.name === name ? found.url : undefined;
}
