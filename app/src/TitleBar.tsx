// The app draws its own window frame, so it looks the same everywhere.
import { useEffect, useRef, useState, type MouseEvent, type ReactNode } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';

const appWindow = getCurrentWindow();

export function TitleBar({ children }: { children?: ReactNode }) {
  const [big, setBig] = useState(false);
  useEffect(() => {
    const look = () => void appWindow.isMaximized().then(setBig);
    look();
    const stop = appWindow.onResized(look);
    return () => void stop.then((f) => f());
  }, []);
  // Some systems start a drag on the first press, and then the browser doesn't
  // count the second one as a double-click.
  const last = useRef({ time: 0, x: 0, y: 0 });
  const press = (e: MouseEvent) => {
    const on = e.target instanceof HTMLElement && e.target.hasAttribute('data-tauri-drag-region');
    if (!on || e.button !== 0) return;
    const { time, x, y } = last.current;
    const again = e.timeStamp - time < 400 && Math.hypot(e.screenX - x, e.screenY - y) < 5;
    last.current = again ? { time: 0, x: 0, y: 0 } : { time: e.timeStamp, x: e.screenX, y: e.screenY };
    if (again && e.detail !== 2) void appWindow.toggleMaximize();
  };
  // Dragging this moves the window, and double-clicking makes it bigger.
  return (
    <div className="hk title-bar" data-tauri-drag-region onMouseDown={press}>
      <div className="extra">{children}</div>
      <span className="hk-caps" data-tauri-drag-region>
        Provisions HUD Editor
      </span>
      <div className="window-buttons">
        <Control label="Minimise" path="M4 13h10" onClick={() => appWindow.minimize()} />
        <Control
          label={big ? 'Make smaller' : 'Maximise'}
          path={big ? 'M4 7h7v7H4zM7 7V4h7v7h-3' : 'M4.5 4.5h9v9h-9z'}
          onClick={() => appWindow.toggleMaximize()}
        />
        <Control label="Close" path="M4.5 4.5l9 9M13.5 4.5l-9 9" onClick={() => appWindow.close()} />
      </div>
    </div>
  );
}

function Control({ label, path, onClick }: { label: string; path: string; onClick: () => void }) {
  return (
    <button type="button" aria-label={label} title={label} className={label.toLowerCase()} onClick={onClick}>
      <svg aria-hidden="true" width="18" height="18" viewBox="0 0 18 18" fill="none" stroke="currentColor" strokeWidth="2">
        <path d={path} />
      </svg>
    </button>
  );
}
