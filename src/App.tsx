import { useEffect, useRef, useState } from "react";
import {
  collapseSidebar,
  expandSidebar,
  getSidebarOpen,
  onPowerAutoPopup,
  onSidebarStateChanged,
  ping,
} from "./lib/tauriApi";
import "./App.css";

const HOVER_EXPAND_DELAY_MS = 300;
const AUTO_POPUP_TICK_MS = 250;
const TYPING_GRACE_MS = 1500;

function isEditableElementFocused(): boolean {
  const el = document.activeElement;
  if (!(el instanceof HTMLElement)) {
    return false;
  }
  return (
    el.tagName === "INPUT" ||
    el.tagName === "TEXTAREA" ||
    el.tagName === "SELECT" ||
    el.isContentEditable
  );
}

function App() {
  const [backendStatus, setBackendStatus] = useState<string>("checking...");
  const [isOpen, setIsOpen] = useState<boolean>(false);
  const hoverTimerRef = useRef<number | null>(null);
  const autoPopupTimerRef = useRef<number | null>(null);
  const autoPopupRemainingMsRef = useRef<number>(0);
  const autoPopupLastTickRef = useRef<number>(0);
  const isSidebarHoveredRef = useRef<boolean>(false);
  const lastKeystrokeAtRef = useRef<number>(0);

  const cancelAutoPopup = () => {
    if (autoPopupTimerRef.current !== null) {
      window.clearInterval(autoPopupTimerRef.current);
      autoPopupTimerRef.current = null;
    }
    autoPopupRemainingMsRef.current = 0;
  };

  const startAutoPopup = (durationSeconds: number) => {
    cancelAutoPopup();
    if (durationSeconds <= 0) {
      return;
    }
    autoPopupRemainingMsRef.current = durationSeconds * 1000;
    autoPopupLastTickRef.current = Date.now();

    autoPopupTimerRef.current = window.setInterval(() => {
      const now = Date.now();
      const elapsed = Math.min(now - autoPopupLastTickRef.current, 1000);
      autoPopupLastTickRef.current = now;

      const isTyping =
        isEditableElementFocused() ||
        now - lastKeystrokeAtRef.current < TYPING_GRACE_MS;

      if (isSidebarHoveredRef.current || isTyping) {
        return;
      }

      autoPopupRemainingMsRef.current -= elapsed;
      if (autoPopupRemainingMsRef.current <= 0) {
        cancelAutoPopup();
        collapseSidebar().catch(() => {});
      }
    }, AUTO_POPUP_TICK_MS);
  };

  useEffect(() => {
    ping()
      .then((res) => setBackendStatus(res))
      .catch((err) => setBackendStatus(`error: ${String(err)}`));

    getSidebarOpen()
      .then((open) => setIsOpen(open))
      .catch(() => {});

    let unlistenSidebar: (() => void) | undefined;
    let unlistenAutoPopup: (() => void) | undefined;
    let disposed = false;

    onSidebarStateChanged((open) => {
      if (!disposed) {
        setIsOpen(open);
        if (!open) {
          isSidebarHoveredRef.current = false;
          cancelAutoPopup();
        }
      }
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenSidebar = fn;
      }
    });

    onPowerAutoPopup((durationSeconds) => {
      if (!disposed) {
        startAutoPopup(durationSeconds);
      }
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenAutoPopup = fn;
      }
    });

    return () => {
      disposed = true;
      unlistenSidebar?.();
      unlistenAutoPopup?.();
      cancelAutoPopup();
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

  const handleHideClick = () => {
    cancelAutoPopup();
    collapseSidebar().catch(() => {});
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
    <main
      onMouseEnter={() => {
        isSidebarHoveredRef.current = true;
      }}
      onMouseLeave={() => {
        isSidebarHoveredRef.current = false;
      }}
      onKeyDownCapture={() => {
        lastKeystrokeAtRef.current = Date.now();
      }}
      onInputCapture={() => {
        lastKeystrokeAtRef.current = Date.now();
      }}
      className="flex h-screen w-screen flex-col justify-between rounded-l-xl border-y border-l border-zinc-800 bg-zinc-950/95 p-4 text-zinc-100"
    >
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
          onClick={handleHideClick}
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
