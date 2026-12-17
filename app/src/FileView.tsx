// Edits one of the HUD's files as text, beside the preview.
import { useEffect, useRef, useState } from 'react';
import * as api from './api';
import { Button, IconButton, Notice } from './kit/kit';

interface Props {
  /** Which file, and the line to start at. */
  source: { file: string; line: number };
  /** Goes up whenever anything in the HUD changes. */
  version: number;
  onOpen: (file: string) => void;
  onChange: (change: api.Change, label: string) => Promise<void>;
  onClose: () => void;
}

/** Long enough to finish a word before the preview catches up. */
const PAUSE = 350;

export function FileView({ source, version, onOpen, onChange, onClose }: Props) {
  const { file, line } = source;
  const [text, setText] = useState<string | null>(null);
  const [files, setFiles] = useState<[string, api.Owner][]>([]);
  const [error, setError] = useState<string | null>(null);
  const [scroll, setScroll] = useState(0);
  const box = useRef<HTMLTextAreaElement>(null);
  /** What's been typed but not handed over yet. */
  const waiting = useRef<{ file: string; text: string; timer: ReturnType<typeof setTimeout> } | null>(null);

  const hand = useRef(() => Promise.resolve());
  hand.current = async () => {
    const typed = waiting.current;
    if (!typed) return;
    clearTimeout(typed.timer);
    waiting.current = null;
    await onChange({ do: 'file', path: typed.file, text: typed.text }, `typing ${typed.file}`);
  };
  // Nothing that was typed gets lost by closing this or opening another file.
  useEffect(() => () => void hand.current(), [file]);

  useEffect(() => {
    api.textFiles().then(setFiles, () => undefined);
  }, [version]);

  const crlf = useRef(false);
  const shown = useRef('');
  useEffect(() => {
    if (waiting.current) return;
    let wanted = true;
    api.fileText(file).then(
      (t) => {
        if (!wanted || waiting.current) return;
        // The box only knows one kind of line ending.
        setText(t.replace(/\r\n?/g, '\n'));
        crlf.current = t.includes('\r\n');
        setError(null);
      },
      (e) => wanted && setError(api.explain(e)),
    );
    return () => {
      wanted = false;
    };
  }, [file, version]);
  // Goes to the line once the file is there, but not again while typing.
  useEffect(() => {
    const at = `${file}:${line}`;
    if (text === null || !box.current || shown.current === at) return;
    shown.current = at;
    const start = text.split('\n', line - 1).join('\n').length + (line > 1 ? 1 : 0);
    const end = text.indexOf('\n', start);
    box.current.focus();
    box.current.setSelectionRange(start, end < 0 ? text.length : end);
    const height = parseFloat(getComputedStyle(box.current).lineHeight);
    box.current.scrollTop = Math.max(0, (line - 6) * height);
  }, [text, file, line]);

  const type = (typed: string) => {
    setText(typed);
    if (waiting.current) clearTimeout(waiting.current.timer);
    const whole = crlf.current ? typed.replace(/\n/g, '\r\n') : typed;
    waiting.current = { file, text: whole, timer: setTimeout(() => void hand.current(), PAUSE) };
  };

  const owner = files.find(([path]) => path === file)?.[1];
  const count = text?.split('\n').length ?? 0;
  const group = (label: string, of: api.Owner) => (
    <optgroup label={label}>
      {files
        .filter(([, o]) => o === of)
        .map(([path]) => (
          <option key={path}>{path}</option>
        ))}
    </optgroup>
  );
  return (
    <div className="file-view">
      <header>
        <span className="hk-select">
          <select aria-label="File" value={file} onChange={(e) => onOpen(e.target.value)}>
          {!files.some(([path]) => path === file) && <option>{file}</option>}
          {group('Your HUD', 'hud')}
          {group('TF2', 'game')}
        </select>
        </span>
        <IconButton icon="error" label="Close the file" bare onClick={onClose} />
      </header>
      {error && <Notice kind="error" title={error} />}
      {owner === 'game' && <p className="muted">This is TF2&rsquo;s own file. Typing here makes a copy for your HUD.</p>}
      <div className="hk-well code editor">
        <div className="lines" aria-hidden="true">
          <pre style={{ transform: `translateY(${-scroll}px)` }}>
            {Array.from({ length: count }, (_, i) => i + 1).join('\n')}
          </pre>
        </div>
        <textarea
          ref={box}
          aria-label={`Text of ${file}`}
          spellCheck={false}
          wrap="off"
          value={text ?? ''}
          onChange={(e) => type(e.target.value)}
          onScroll={(e) => setScroll(e.currentTarget.scrollTop)}
          onKeyDown={(e) => {
            if (e.key !== 'Tab' || e.shiftKey || e.ctrlKey || e.altKey) return;
            e.preventDefault();
            const { selectionStart: start, selectionEnd: end, value } = e.currentTarget;
            type(`${value.slice(0, start)}\t${value.slice(end)}`);
            requestAnimationFrame(() => box.current?.setSelectionRange(start + 1, start + 1));
          }}
        />
      </div>
      {owner === 'hud' && (
        <Button kind="plate" icon="folder" onClick={() => api.showFile(file).catch((e) => setError(api.explain(e)))}>
          Show in folder
        </Button>
      )}
    </div>
  );
}
