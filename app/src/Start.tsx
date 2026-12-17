// The first thing people see: find TF2, then pick a HUD.
import { useEffect, useState } from 'react';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import * as api from './api';
import { Button, Icon, Notice } from './kit/kit';

interface Props {
  found: api.Found | null;
  busy: boolean;
  error: string | null;
  onGame: (folder: string) => void;
  onOpen: (folder: string | null) => void;
}

export function Start({ found, busy, error, onGame, onOpen }: Props) {
  const ready = !!found?.game && !busy;
  const [over, setOver] = useState(false);

  useEffect(() => {
    if (!ready) return;
    const stop = getCurrentWebview().onDragDropEvent(({ payload }) => {
      setOver(payload.type === 'enter' || payload.type === 'over');
      if (payload.type === 'drop' && payload.paths[0]) onOpen(payload.paths[0]);
    });
    return () => void stop.then((f) => f());
  }, [ready, onOpen]);

  const chooseGame = async () => {
    const folder = await api.pickFolder('Choose your “Team Fortress 2” folder');
    if (folder) onGame(folder);
  };
  const chooseHud = async () => {
    const folder = await api.pickFolder('Choose a HUD’s folder');
    if (folder) onOpen(folder);
  };

  return (
    <div className="hk start">
      <header className="hk-bar">
        <h1 className="hk-caps">Make a HUD for TF2</h1>
        {found && (
          <div className="game">
            {found.game ? (
              <>
                <span className="ok">
                  <Icon name="check" />
                </span>
                <span>Found TF2</span>
                <Button kind="link" onClick={chooseGame}>
                  Change folder
                </Button>
              </>
            ) : (
              <>
                <span className="bad">
                  <Icon name="warn" />
                </span>
                <span>TF2 isn&rsquo;t in your Steam library</span>
                <Button onClick={chooseGame}>Choose its folder</Button>
              </>
            )}
          </div>
        )}
      </header>
      <main>
        {error && <Notice kind="error" title="That didn’t open">{error}</Notice>}
        <div className="picks">
          <button type="button" className="pick tan" disabled={!ready} onClick={() => onOpen(null)}>
            <svg aria-hidden="true" viewBox="97 0 266 150">
              <path d="M97 0h266v150H97z" fill="#7b8c8b" />
              <path d="M218 3h24v10h-24zM106 122h22v24h-22zM335 132h26v14h-26zM212 135h11v11h-11z" fill="#3d6580" />
              <path d="M300 6h59v5h-59zM312 14h47v5h-47zM100 86h62v4h-62zM100 93h48v4h-48zM100 100h56v4h-56z" fill="#2d2a24" />
              <path d="M126 123h6v5h5v6h-5v5h-6v-5h-5v-6h5zM225 135h11v11h-11z" fill="#ece4cc" />
              <path d="M238 135h11v11h-11z" fill="#9c3d36" />
            </svg>
            <span className="sign-lg">Start from the default HUD</span>
            <span>Everything is already in place. Move things around until you like it.</span>
          </button>
          <button type="button" className={`pick ${over ? 'over' : ''}`} disabled={!ready} onClick={chooseHud}>
            <svg aria-hidden="true" viewBox="97 0 266 150" fill="none" stroke="#84756b" strokeWidth="5">
              <path d="M140 26h62l14 18h104v96H140z" />
              <path d="M230 124V72M208 92l22-22 22 22" stroke="#ece4cc" strokeWidth="7" />
            </svg>
            <span className="sign-lg">Open a HUD you have</span>
            <span className="muted">Choose its folder, or drop it here. Your original is backed up first.</span>
          </button>
        </div>
        {found && <Installed title="In your custom folder" huds={found.huds} ready={ready} onOpen={onOpen} />}
        {found && <Installed title="Turned off" huds={found.off} ready={ready} onOpen={onOpen} />}
        <p className="small muted">A fan project. Not made or endorsed by Valve.</p>
      </main>
    </div>
  );
}

interface InstalledProps {
  title: string;
  huds: api.Installed[];
  ready: boolean;
  onOpen: (folder: string) => void;
}

function Installed({ title, huds, ready, onOpen }: InstalledProps) {
  if (huds.length === 0) return null;
  return (
    <section>
      <h2 className="sign-md">{title}</h2>
      <div className="installed">
        {huds.map((hud) => (
          <button type="button" key={hud.folder} disabled={!ready} onClick={() => onOpen(hud.folder)}>
            <Icon name="folder" />
            <span className="hk-name">{hud.name}</span>
          </button>
        ))}
      </div>
    </section>
  );
}
