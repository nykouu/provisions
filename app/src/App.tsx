import { useCallback, useEffect, useState } from 'react';
import * as api from './api';
import { loadHudFonts, loadMenuFonts } from './fonts';
import { forgetPictures } from './pictures';
import { Settings } from './Settings';
import { Start } from './Start';
import { TitleBar } from './TitleBar';
import { Viewer } from './Viewer';

const GAME = 'game folder';

/** Remembering the folder is only a convenience, so it's fine if it fails. */
const remembered = () => {
  try {
    return localStorage.getItem(GAME);
  } catch {
    return null;
  }
};
const remember = (folder: string) => {
  try {
    localStorage.setItem(GAME, folder);
  } catch {
    // It will be asked for again.
  }
};

export function App() {
  const [found, setFound] = useState<api.Found | null>(null);
  const [hud, setHud] = useState<api.Opened | null>(null);
  /** Goes up each time a HUD is opened, so nothing is left over from the last. */
  const [session, setSession] = useState(0);
  const [news, setNews] = useState<api.ChangedByAi | null>(null);
  const [settings, setSettings] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const ready = useCallback(async (result: api.Found) => {
    if (result.game) await loadMenuFonts(result.game);
    setFound(result);
  }, []);

  useEffect(() => {
    api
      .find(remembered())
      // TF2 may have moved since last time.
      .catch(() => api.find(null))
      .then(ready)
      .catch((e) => setError(api.explain(e)));
  }, [ready]);

  const chooseGame = async (folder: string) => {
    try {
      await ready(await api.find(folder));
      remember(folder);
      setError(null);
    } catch (e) {
      setError(api.explain(e));
    }
  };

  const show = useCallback(async (opened: api.Opened) => {
    forgetPictures();
    await loadHudFonts(opened.fonts);
    setNews(null);
    setHud(opened);
    setSession((n) => n + 1);
  }, []);

  // AI apps can open a HUD too, and then it's shown here.
  useEffect(() => {
    const stop = api.onChangedByAi((news) => {
      if (news.another) void show(news.hud).then(() => setNews(news));
      else setNews(news);
    });
    return () => void stop.then((f) => f());
  }, [show]);

  const game = found?.game;
  const open = useCallback(
    async (folder: string | null) => {
      if (!game) return;
      setBusy(true);
      try {
        await show(await api.open(game, folder));
        setError(null);
      } catch (e) {
        setError(api.explain(e));
      } finally {
        setBusy(false);
      }
    },
    [game, show],
  );

  const back = useCallback(() => {
    setHud(null);
    void api.close();
    // Saving or switching may have changed the lists.
    api.find(remembered()).then(setFound, () => undefined);
  }, []);

  return (
    <div className="hk frame-of-window">
      <TitleBar>
        <button type="button" className="settings-button" aria-haspopup="dialog" onClick={() => setSettings(true)}>
          <svg aria-hidden="true" width="18" height="18" viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="2">
            <circle cx="10" cy="10" r="2.6" />
            <path d="M10 1.5v3M10 15.5v3M1.5 10h3M15.5 10h3M4 4l2.1 2.1M13.9 13.9 16 16M4 16l2.1-2.1M13.9 6.1 16 4" />
          </svg>
          Settings
        </button>
      </TitleBar>
      <div className="inside">
        {hud ? (
          <Viewer key={session} hud={hud} news={news} onBack={back} />
        ) : (
          <Start found={found} busy={busy} error={error} onGame={chooseGame} onOpen={open} />
        )}
      </div>
      {settings && <Settings game={found?.game ?? null} onGame={chooseGame} onClose={() => setSettings(false)} />}
    </div>
  );
}
