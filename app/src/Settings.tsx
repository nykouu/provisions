// Settings for the whole app, from the top left of the window.
import { useEffect, useRef, useState } from 'react';
import * as api from './api';
import { Button, Checkbox, Notice, Segmented } from './kit/kit';
import { setPreference, usePreferences } from './preferences';

const SECTIONS = ['AI apps', 'TF2', 'Editor'] as const;
type Section = (typeof SECTIONS)[number];

interface Props {
  /** Where TF2 is, if it's been found. */
  game: string | null;
  onGame: (folder: string) => Promise<void>;
  first?: Section;
  onClose: () => void;
}

export function Settings({ game, onGame, first = 'AI apps', onClose }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [section, setSection] = useState<Section>(first);
  useEffect(() => dialog.current?.showModal(), []);
  return (
    <dialog ref={dialog} className="ask settings hk-panel" aria-labelledby="settings-title" onClose={onClose}>
      <h2 id="settings-title" className="hk-caps">
        Settings
      </h2>
      <div className="settings-body">
        <nav aria-label="Settings">
          {SECTIONS.map((name) => (
            <button key={name} type="button" aria-current={name === section} onClick={() => setSection(name)}>
              {name}
            </button>
          ))}
        </nav>
        <div className="settings-page">
          {section === 'AI apps' && <AiApps />}
          {section === 'TF2' && <Game game={game} onGame={onGame} />}
          {section === 'Editor' && <Editor />}
        </div>
      </div>
      <div className="buttons">
        <Button onClick={() => dialog.current?.close()}>Done</Button>
      </div>
    </dialog>
  );
}

function AiApps() {
  const [ai, setAi] = useState<api.Ai | null>(null);
  const [error, setError] = useState<string | null>(null);
  const ask = (on: boolean | null) =>
    api.ai(on).then(
      (ai) => {
        setAi(ai);
        setError(null);
      },
      (e) => setError(api.explain(e)),
    );
  useEffect(() => void ask(null), []);
  const server = ai && { command: ai.program, args: ai.arguments };
  return (
    <>
      <h3 className="hk-label">Connect an AI app</h3>
      <p>
        Apps like Claude can look at your HUD and change it for you, through MCP. You see every change as it happens, and
        you can undo it.
      </p>
      {error && <Notice kind="error" title={error} />}
      {ai && server && (
        <>
          <Checkbox label="Let AI apps on this computer work in this window" checked={ai.on} onChange={ask} />
          <div>
            <h3 className="hk-label">Claude Code</h3>
            <Copy text={`claude mcp add provisions -- ${quoted(ai.program)} ${ai.arguments.join(' ')}`} />
          </div>
          <div>
            <h3 className="hk-label">Other apps that use MCP</h3>
            <Copy text={JSON.stringify({ mcpServers: { provisions: server } }, null, 2)} />
          </div>
          <p className="muted">
            An app you connect can also open, save and switch HUDs when this window is closed. Saving always makes a backup
            first.
          </p>
        </>
      )}
    </>
  );
}

function Game({ game, onGame }: Pick<Props, 'game' | 'onGame'>) {
  const choose = async () => {
    const folder = await api.pickFolder('Choose your “Team Fortress 2” folder');
    if (folder) await onGame(folder);
  };
  return (
    <>
      <h3 className="hk-label">Team Fortress 2 folder</h3>
      {game ? <pre className="hk-well code">{game}</pre> : <p>TF2 hasn&rsquo;t been found yet.</p>}
      <div>
        <Button kind="plate" onClick={() => void choose()}>
          Choose another folder
        </Button>
      </div>
      <p className="muted">
        The app reads the game&rsquo;s own files from here, and never changes them. A HUD that&rsquo;s open already keeps
        using the folder it was opened with.
      </p>
    </>
  );
}

function Editor() {
  const preferences = usePreferences();
  const BACKDROPS = { 'A room in TF2': 'room', 'Plain colour': 'plain' } as const;
  const WHEELS = { Zooms: 'zoom', 'Moves around': 'ctrl' } as const;
  const name = <T extends string>(names: Record<string, T>, value: T) =>
    Object.keys(names).find((key) => names[key] === value)!;
  return (
    <>
      <h3 className="hk-label">Behind the in-game HUD</h3>
      <Segmented
        wide
        label="Behind the in-game HUD"
        items={Object.keys(BACKDROPS)}
        value={name(BACKDROPS, preferences.backdrop)}
        onChange={(to) => setPreference('backdrop', BACKDROPS[to as keyof typeof BACKDROPS])}
      />
      <h3 className="hk-label">The scroll wheel</h3>
      <Segmented
        wide
        label="The scroll wheel"
        items={Object.keys(WHEELS)}
        value={name(WHEELS, preferences.wheel)}
        onChange={(to) => setPreference('wheel', WHEELS[to as keyof typeof WHEELS])}
      />
      <p className="muted">
        {preferences.wheel === 'zoom'
          ? 'Scrolling zooms in on the pointer.'
          : 'Scrolling moves the screen around, and Shift moves it sideways. Hold Ctrl to zoom.'}
      </p>
    </>
  );
}

const quoted = (path: string) => (/^[\w./:\\-]+$/.test(path) ? path : `"${path}"`);

function Copy({ text }: { text: string }) {
  const [copied, setCopied] = useState(false);
  const copy = () =>
    navigator.clipboard.writeText(text).then(
      () => {
        setCopied(true);
        setTimeout(() => setCopied(false), 2000);
      },
      // It can still be selected by hand.
      () => undefined,
    );
  return (
    <div className="copy">
      <pre className="hk-well code">{text}</pre>
      <Button kind="plate" onClick={copy}>
        {copied ? 'Copied' : 'Copy'}
      </Button>
    </div>
  );
}
