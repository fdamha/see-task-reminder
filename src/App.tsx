import { useEffect, useRef, useState } from "react";
import {
  collapseSidebar,
  expandSidebar,
  getSidebarOpen,
  onSidebarStateChanged,
  ping,
} from "./lib/tauriApi";
import "./App.css";

const HOVER_EXPAND_DELAY_MS = 300;

function App() {
  const [backendStatus, setBackendStatus] = useState<string>("checking...");
  const [isOpen, setIsOpen] = useState<boolean>(false);
  const hoverTimerRef = useRef<number | null>(null);

  useEffect(() => {
    ping()
      .then((res) => setBackendStatus(res))
      .catch((err) => setBackendStatus(`error: ${String(err)}`));

    getSidebarOpen()
      .then((open) => setIsOpen(open))
      .catch(() => {});

    let unlisten: (() => void) | undefined;
    let disposed = false;

    onSidebarStateChanged((open) => {
      if (!disposed) {
        setIsOpen(open);
      }
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlisten = fn;
      }
    });

    return () => {
      disposed = true;
      unlisten?.();
      if (hoverTimerRef.current !== null) {
        window.clearTimeout(hoverTimerRef.current);
      }
    };
  }, []);

  const handleStripEnter = () => {
    if (hoverTimerRef.current !== null) {
      window.clearTimeout(hoverTimerRef.current);
    }
    hoverTimerRef.current = window.setTimeout(() => {
      hoverTimerRef.current = null;
      expandSidebar().catch(() => {});
    }, HOVER_EXPAND_DELAY_MS);
  };

  const handleStripLeave = () => {
    if (hoverTimerRef.current !== null) {
      window.clearTimeout(hoverTimerRef.current);
      hoverTimerRef.current = null;
    }
  };

  if (!isOpen) {
    return (
      <div
        onMouseEnter={handleStripEnter}
        onMouseLeave={handleStripLeave}
        className="h-screen w-screen cursor-pointer rounded-l-full bg-zinc-400/50 transition-colors hover:bg-sky-400/80"
        title="Hover to open See - Task Reminder (Alt+Shift+T)"
      />
    );
  }

  return (
    <main className="flex h-screen w-screen flex-col justify-between rounded-l-xl border-y border-l border-zinc-800 bg-zinc-950/95 p-4 text-zinc-100">
      <header className="flex items-start justify-between gap-2">
        <div className="space-y-1">
          <h1 className="text-base font-semibold tracking-tight">
            See - Task Reminder
          </h1>
          <p className="text-xs text-zinc-400">
            Edge-docked sidebar active (Alt+Shift+T)
          </p>
        </div>
        <button
          type="button"
          onClick={() => collapseSidebar().catch(() => {})}
          className="rounded px-2 py-1 text-xs text-zinc-400 hover:bg-zinc-800 hover:text-zinc-100"
        >
          Hide
        </button>
      </header>

      <footer className="border-t border-zinc-800 pt-2 text-xs text-zinc-400">
        IPC status: <span className="font-mono text-emerald-400">{backendStatus}</span>
      </footer>
    </main>
  );
}

export default App;
