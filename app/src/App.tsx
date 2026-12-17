import { useCallback, useEffect, useState } from 'react';
import * as api from './api';
import { loadHudFonts, loadMenuFonts } from './fonts';
import { AskAi } from './AskAi';
import { Button } from './kit/kit';
import { forgetPictures } from './pictures';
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
  const [connecting, setConnecting] = useState(false);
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
        <Button kind="link" onClick={() => setConnecting(true)}>
          Connect an AI app
        </Button>
      </TitleBar>
      <div className="inside">
        {hud ? (
          <Viewer key={session} hud={hud} news={news} onBack={back} />
        ) : (
          <Start found={found} busy={busy} error={error} onGame={chooseGame} onOpen={open} />
        )}
      </div>
      {connecting && <AskAi onClose={() => setConnecting(false)} />}
    </div>
  );
}
