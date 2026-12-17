// Helps someone connect an AI app to the HUD that's open.
import { useEffect, useRef, useState } from 'react';
import * as api from './api';
import { Button, Checkbox, Notice } from './kit/kit';

export function AskAi({ onClose }: { onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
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
  useEffect(() => {
    dialog.current?.showModal();
    void ask(null);
  }, []);
  const server = ai && { command: ai.program, args: ai.arguments };
  return (
    <dialog ref={dialog} className="ask wide hk-panel" aria-labelledby="ai-title" onClose={onClose}>
      <h2 id="ai-title" className="hk-caps">
        Connect an AI app
      </h2>
      <p>
        Apps like Claude can look at your HUD and change it for you. You see every change as it happens, and you can undo
        it.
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
      <div className="buttons">
        <Button onClick={() => dialog.current?.close()}>Done</Button>
      </div>
    </dialog>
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
