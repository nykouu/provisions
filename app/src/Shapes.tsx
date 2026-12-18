// A small window for picking a shape to add.
import { useEffect, useRef } from 'react';
import type { ShapeKind } from './api';
import { Button } from './kit/kit';

const SHAPES: [ShapeKind, string, string][] = [
  ['rectangle', 'Rectangle', 'M4 8h32v24H4z'],
  ['rounded', 'Rounded rectangle', 'M10 8h20a6 6 0 0 1 6 6v12a6 6 0 0 1-6 6H10a6 6 0 0 1-6-6V14a6 6 0 0 1 6-6z'],
  ['ellipse', 'Circle', 'M20 4a16 16 0 1 1 0 32a16 16 0 1 1 0-32z'],
  ['triangle', 'Triangle', 'M20 5l16 30H4z'],
  ['diamond', 'Diamond', 'M20 3l17 17-17 17L3 20z'],
  ['star', 'Star', 'M20 3l4.7 11.5 12.3.7-9.5 7.9 3.1 12L20 28.5 9.4 35.1l3.1-12L3 15.2l12.3-.7z'],
];

interface Props {
  onPick: (shape: ShapeKind) => void;
  onCancel: () => void;
}

export function AskShape({ onPick, onCancel }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    dialog.current?.showModal();
    dialog.current?.querySelector('button')?.focus();
  }, []);
  return (
    <dialog
      ref={dialog}
      className="ask hk-panel"
      aria-labelledby="shape-title"
      onCancel={(e) => {
        e.preventDefault();
        onCancel();
      }}
    >
      <h2 id="shape-title" className="hk-caps">
        Add a shape
      </h2>
      <div className="shapes-grid">
        {SHAPES.map(([kind, name, path]) => (
          <button key={kind} type="button" className="shape-choice" onClick={() => onPick(kind)}>
            <svg viewBox="0 0 40 40" aria-hidden="true">
              <path d={path} />
            </svg>
            {name}
          </button>
        ))}
      </div>
      <p className="muted">
        Rectangles are drawn by TF2 itself, so they stay sharp at any size. The rest are images that you can colour with a
        tint.
      </p>
      <div className="buttons">
        <Button kind="plate" onClick={onCancel}>
          Cancel
        </Button>
      </div>
    </dialog>
  );
}
