import { useCallback, useEffect, useRef, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import * as api from './api';
import { loadHudFonts, loadMenuFonts } from './fonts';
import { forgetPictures } from './pictures';
import { Settings } from './Settings';
import { Start } from './Start';
import { TitleBar } from './TitleBar';
import { firstKeep, Viewer, type Keep } from './Viewer';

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

/** A HUD open in a tab. */
interface Tab {
  hud: api.Opened;
  keep: Keep;
  unsaved: boolean;
  news: api.ChangedByAi | null;
}

export function App() {
  const [found, setFound] = useState<api.Found | null>(null);
  const [tabs, setTabs] = useState<Tab[]>([]);
  /** The tab being looked at, or `null` for the start screen. */
  const [active, setActive] = useState<number | null>(null);
  /** A tab that's been asked to close, and what happens after. */
  const [closing, setClosing] = useState<{ tab: number; asked: number; then: () => void } | null>(null);
  const [copied, setCopied] = useState(0);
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

  /** Shows a tab, once its pictures and fonts are ready. */
  const look = useCallback(async (hud: api.Opened | null) => {
    if (hud) {
      await api.focus(hud.tab);
      forgetPictures();
      await loadHudFonts(hud.fonts);
    }
    setActive(hud?.tab ?? null);
  }, []);
  const lookAt = (tab: number | null) => {
    if (tab === active) return;
    setClosing(null);
    const hud = tabs.find((t) => t.hud.tab === tab)?.hud ?? null;
    look(hud).catch((e) => setError(api.explain(e)));
  };

  /** Puts a newly opened HUD in a tab of its own. */
  const add = useCallback(
    async (hud: api.Opened, news: api.ChangedByAi | null = null) => {
      setTabs((tabs) => [
        ...tabs.filter((t) => t.hud.tab !== hud.tab),
        { hud, keep: firstKeep(hud), unsaved: news?.status.unsaved ?? false, news },
      ]);
      await look(hud);
    },
    [look],
  );

  // AI apps can open a HUD too, and then it gets a tab.
  useEffect(() => {
    const stop = api.onChangedByAi((news) => {
      if (news.another) void add(news.hud, news);
      else setTabs((tabs) => tabs.map((t) => (t.hud.tab === news.hud.tab ? { ...t, news } : t)));
    });
    return () => void stop.then((f) => f());
  }, [add]);

  const game = found?.game;
  const open = useCallback(
    async (folder: string | null) => {
      if (!game) return;
      setBusy(true);
      try {
        await add(await api.open(game, folder));
        setError(null);
      } catch (e) {
        setError(api.explain(e));
      } finally {
        setBusy(false);
      }
    },
    [game, add],
  );

  /** Takes a tab away, after its changes are saved or let go. */
  const shut = (tab: number) => {
    setClosing(null);
    void api.close(tab);
    const left = tabs.filter((t) => t.hud.tab !== tab);
    setTabs(left);
    if (active === tab) {
      // The one beside it is shown next, or the start screen.
      const at = tabs.findIndex((t) => t.hud.tab === tab);
      const next = left[Math.min(at, left.length - 1)]?.hud ?? null;
      look(next).catch((e) => setError(api.explain(e)));
    }
    // Saving may have changed the lists.
    api.find(remembered()).then(setFound, () => undefined);
  };
  /** Asks the tab itself, since only it can save. */
  const askToClose = async (tab: number, then: () => void) => {
    const hud = tabs.find((t) => t.hud.tab === tab)?.hud ?? null;
    if (active !== tab) await look(hud);
    setClosing({ tab, asked: Date.now(), then });
  };
  const closeTab = (tab: number) => {
    const unsaved = tabs.find((t) => t.hud.tab === tab)?.unsaved;
    if (!unsaved) shut(tab);
    else void askToClose(tab, () => shut(tab));
  };

  // Closing the window asks about each tab with changes, one at a time.
  const tabsNow = useRef(tabs);
  tabsNow.current = tabs;
  useEffect(() => {
    const appWindow = getCurrentWindow();
    const stop = appWindow.onCloseRequested((event) => {
      const waiting = tabsNow.current.filter((t) => t.unsaved).map((t) => t.hud.tab);
      if (!waiting.length) return;
      event.preventDefault();
      const next = () => {
        const tab = waiting.shift();
        if (tab === undefined) void appWindow.destroy();
        else void askToClose(tab, next);
      };
      next();
    });
    return () => void stop.then((f) => f());
  });

  const keepFor = (tab: number) => (keep: Keep) =>
    setTabs((tabs) => tabs.map((t) => (t.hud.tab === tab ? { ...t, keep } : t)));
  const hudFor = (tab: number) => (hud: api.Opened, unsaved: boolean) =>
    setTabs((tabs) => tabs.map((t) => (t.hud.tab === tab ? { ...t, hud: { ...hud, tab }, unsaved } : t)));
  const shown = tabs.find((t) => t.hud.tab === active);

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
      <nav className="hk app-tabs" aria-label="Open HUDs">
        <div role="tablist">
          <div className="app-tab start" aria-selected={active === null}>
            <button type="button" role="tab" aria-selected={active === null} onClick={() => lookAt(null)}>
              Start
            </button>
          </div>
          {tabs.map(({ hud, unsaved }) => (
            <div key={hud.tab} className="app-tab" aria-selected={active === hud.tab}>
              <button
                type="button"
                role="tab"
                aria-selected={active === hud.tab}
                title={hud.folder ?? 'Not saved yet'}
                onClick={() => lookAt(hud.tab)}
                onAuxClick={(e) => e.button === 1 && closeTab(hud.tab)}
              >
                {hud.name}
                {unsaved && (
                  <span className="dot" aria-label="Not saved">
                    {' '}
                    •
                  </span>
                )}
              </button>
              <button type="button" className="close" aria-label={`Close ${hud.name}`} onClick={() => closeTab(hud.tab)}>
                <svg aria-hidden="true" width="12" height="12" viewBox="0 0 12 12" stroke="currentColor" strokeWidth="1.8">
                  <path d="M2.5 2.5l7 7M9.5 2.5l-7 7" />
                </svg>
              </button>
            </div>
          ))}
        </div>
      </nav>
      <div className="inside">
        {shown ? (
          <Viewer
            key={shown.hud.tab}
            hud={shown.hud}
            news={shown.news}
            keep={shown.keep}
            onKeep={keepFor(shown.hud.tab)}
            onHud={hudFor(shown.hud.tab)}
            closing={closing?.tab === shown.hud.tab ? closing : null}
            copied={copied}
            onCopied={setCopied}
          />
        ) : (
          <Start found={found} busy={busy} error={error} onGame={chooseGame} onOpen={open} />
        )}
      </div>
      {settings && <Settings game={found?.game ?? null} onGame={chooseGame} onClose={() => setSettings(false)} />}
    </div>
  );
}
