// The questions the app asks, each in its own small window.
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { Button, TextField } from './kit/kit';

interface Props {
  title: string;
  children: ReactNode;
  /** Whether Enter should back out, because going ahead loses something. */
  careful?: boolean;
  /** The button that does it. */
  action: string;
  onAction: () => void;
  /** Another way to go ahead. */
  other?: { label: string; onClick: () => void };
  /** What the button that backs out says. */
  cancel?: string;
  onCancel: () => void;
}

export function Ask({ title, children, careful, action, onAction, other, cancel = 'Cancel', onCancel }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const go = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    dialog.current?.showModal();
    // A box to type in gets to go first.
    if (!careful && !dialog.current?.querySelector('input')) go.current?.focus();
  }, [careful]);
  return (
    <dialog
      ref={dialog}
      className="ask hk-panel"
      aria-labelledby="ask-title"
      onCancel={(e) => {
        e.preventDefault();
        onCancel();
      }}
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          onAction();
        }}
      >
        <h2 id="ask-title" className="hk-caps">
          {title}
        </h2>
        {children}
        <div className="buttons">
          <Button kind="plate" onClick={onCancel}>
            {cancel}
          </Button>
          {other && (
            <Button kind="plate" onClick={other.onClick}>
              {other.label}
            </Button>
          )}
          {/* Enter presses this one. */}
          <button ref={go} type="submit" className="hk-btn tan">
            <span>{action}</span>
          </button>
        </div>
      </form>
    </dialog>
  );
}

interface AskWordsProps {
  title: string;
  /** What it says already, if this changes something. */
  old?: string;
  onWords: (words: string) => void;
  onCancel: () => void;
}

/** Asks for something short to show on screen. */
export function AskWords({ title, old = '', onWords, onCancel }: AskWordsProps) {
  const [words, setWords] = useState(old);
  return (
    <Ask title={title} action={old ? 'Change' : 'Add'} onAction={() => words.trim() && onWords(words.trim())} onCancel={onCancel}>
      <TextField label="Words" placeholder="Good luck!" value={words} onChange={setWords} />
    </Ask>
  );
}

export function AskName(props: { error: string | null; onName: (name: string) => void; onCancel: () => void }) {
  const [name, setName] = useState('');
  return (
    <Ask title="Name your HUD" action="Save" onAction={() => props.onName(name)} onCancel={props.onCancel}>
      <TextField label="Name" placeholder="My first HUD" value={name} onChange={setName} />
      {props.error && <p role="alert">{props.error}</p>}
      <p className="muted">It&rsquo;s saved in TF2&rsquo;s custom folder, ready to use.</p>
    </Ask>
  );
}
