// The menu that a right click opens.
import { useEffect, useLayoutEffect, useRef, useState } from 'react';

export interface Item {
  label: string;
  /** The keys that do the same. */
  keys?: string;
  disabled?: boolean;
  onPick: () => void;
}

interface Props {
  /** What it's about. */
  title: string;
  at: [x: number, y: number];
  /** Groups of things to do, with a line between them. */
  groups: Item[][];
  onClose: () => void;
}

export function ContextMenu({ title, at, groups, onClose }: Props) {
  const menu = useRef<HTMLDivElement>(null);
  const [[left, top], setPlace] = useState(at);
  useLayoutEffect(() => {
    // Opens the other way when there's no room.
    const { offsetWidth: width, offsetHeight: height } = menu.current!;
    const fit = (at: number, size: number, room: number) =>
      Math.max(4, at + size + 4 > room ? Math.min(at - size, room - size - 4) : at);
    const fitDown = Math.max(4, Math.min(at[1], window.innerHeight - height - 4));
    setPlace([fit(at[0], width, window.innerWidth), fitDown]);
  }, [at, groups.length]);
  useEffect(() => {
    const before = document.activeElement;
    menu.current?.focus();
    const away = (e: Event) => {
      if (!(e.target instanceof Node && menu.current?.contains(e.target))) onClose();
    };
    window.addEventListener('pointerdown', away, true);
    window.addEventListener('wheel', away, true);
    window.addEventListener('blur', onClose);
    return () => {
      window.removeEventListener('pointerdown', away, true);
      window.removeEventListener('wheel', away, true);
      window.removeEventListener('blur', onClose);
      if (before instanceof HTMLElement) before.focus();
    };
    // Only when it opens and closes.
  }, []);
  const step = (by: 1 | -1) => {
    const items = [...menu.current!.querySelectorAll<HTMLButtonElement>('button:not(:disabled)')];
    const now = items.indexOf(document.activeElement as HTMLButtonElement);
    const next = now < 0 ? (by > 0 ? 0 : items.length - 1) : (now + by + items.length) % items.length;
    items[next]?.focus();
  };
  return (
    <div
      ref={menu}
      className="context-menu"
      role="menu"
      aria-label={title}
      tabIndex={-1}
      style={{ left, top }}
      onContextMenu={(e) => e.preventDefault()}
      onKeyDown={(e) => {
        if (e.key === 'ArrowDown') step(1);
        else if (e.key === 'ArrowUp') step(-1);
        else if (e.key === 'Escape' || e.key === 'Tab') onClose();
        else if (e.key !== 'Enter' && e.key !== ' ') return;
        e.stopPropagation();
        if (e.key !== 'Enter' && e.key !== ' ') e.preventDefault();
      }}
    >
      <p className="hk-label">{title}</p>
      {groups
        .filter((group) => group.length > 0)
        .map((group, i) => (
          <div key={i} role="group">
            {group.map(({ label, keys, disabled, onPick }) => (
              <button
                key={label}
                type="button"
                role="menuitem"
                disabled={disabled}
                onClick={() => {
                  onClose();
                  onPick();
                }}
              >
                {label}
                {keys && <kbd>{keys}</kbd>}
              </button>
            ))}
          </div>
        ))}
    </div>
  );
}
