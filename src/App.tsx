import { useCallback, useEffect, useRef, useState } from "react";
import { CalendarDrawer } from "./components/CalendarDrawer";
import { ProjectList } from "./components/ProjectList";
import { QuickAdd } from "./components/QuickAdd";
import { StatusBar } from "./components/StatusBar";
import {
  addTask,
  collapseSidebar,
  completeTask,
  expandSidebar,
  fetchInitialData,
  getSidebarOpen,
  onPowerAutoPopup,
  onSidebarStateChanged,
  onTrayReloginGoogle,
  onTraySyncNow,
  reloginGoogle,
  syncNow,
  toggleProjectExpanded,
} from "./lib/tauriApi";
import type { AppCache } from "./types";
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
  const [isOpen, setIsOpen] = useState<boolean>(false);
  const [cache, setCache] = useState<AppCache | null>(null);
  const [isLoading, setIsLoading] = useState<boolean>(true);
  const [isSyncing, setIsSyncing] = useState<boolean>(false);
  const [isOffline, setIsOffline] = useState<boolean>(() => !navigator.onLine);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [selectedProjectId, setSelectedProjectId] = useState<string>("");

  const cacheRef = useRef<AppCache | null>(null);
  const hoverTimerRef = useRef<number | null>(null);
  const autoPopupTimerRef = useRef<number | null>(null);
  const autoPopupRemainingMsRef = useRef<number>(0);
  const autoPopupLastTickRef = useRef<number>(0);
  const isSidebarHoveredRef = useRef<boolean>(false);
  const lastKeystrokeAtRef = useRef<number>(0);

  const applyCache = useCallback((next: AppCache) => {
    cacheRef.current = next;
    setCache(next);
    setSelectedProjectId((prev) => {
      if (prev && next.projects.some((p) => p.id === prev)) {
        return prev;
      }
      if (
        next.lastUsedProjectId &&
        next.projects.some((p) => p.id === next.lastUsedProjectId)
      ) {
        return next.lastUsedProjectId;
      }
      return next.projects[0]?.id ?? "";
    });
  }, []);

  const loadInitial = useCallback(async () => {
    setIsLoading(true);
    setErrorMessage(null);
    try {
      const data = await fetchInitialData();
      applyCache(data);
    } catch (err) {
      setErrorMessage(`Gagal membaca cache lokal: ${String(err)}`);
    } finally {
      setIsLoading(false);
    }
  }, [applyCache]);

  const handleRefresh = useCallback(async () => {
    const current = cacheRef.current;
    if (!current) {
      await loadInitial();
      return;
    }
    setIsSyncing(true);
    setErrorMessage(null);
    try {
      const updated = await syncNow(current);
      applyCache(updated);
    } catch (err) {
      setErrorMessage(`Gagal menyinkronkan data: ${String(err)}`);
    } finally {
      setIsSyncing(false);
    }
  }, [applyCache, loadInitial]);

  const handleRelogin = useCallback(async () => {
    const current = cacheRef.current;
    if (!current) {
      return;
    }
    setErrorMessage(null);
    try {
      const updated = await reloginGoogle(current);
      applyCache(updated);
    } catch (err) {
      setErrorMessage(`Gagal login ulang Google: ${String(err)}`);
    }
  }, [applyCache]);

  const handleAddTask = useCallback(
    async (projectId: string, title: string) => {
      const current = cacheRef.current;
      if (!current) {
        return;
      }
      setErrorMessage(null);
      try {
        const updated = await addTask(current, projectId, title);
        applyCache(updated);
      } catch (err) {
        setErrorMessage(`Gagal menyimpan tugas baru: ${String(err)}`);
      }
    },
    [applyCache]
  );

  const handleCompleteTask = useCallback(
    async (taskId: string) => {
      const current = cacheRef.current;
      if (!current) {
        return;
      }
      setErrorMessage(null);
      try {
        const updated = await completeTask(current, taskId);
        applyCache(updated);
      } catch (err) {
        setErrorMessage(`Gagal menandai tugas selesai: ${String(err)}`);
      }
    },
    [applyCache]
  );

  const handleToggleProject = useCallback(
    async (projectId: string) => {
      const current = cacheRef.current;
      if (!current) {
        return;
      }
      try {
        const updated = await toggleProjectExpanded(current, projectId);
        applyCache(updated);
      } catch (err) {
        setErrorMessage(`Gagal menyimpan status proyek: ${String(err)}`);
      }
    },
    [applyCache]
  );

  const cancelAutoPopup = useCallback(() => {
    if (autoPopupTimerRef.current !== null) {
      window.clearInterval(autoPopupTimerRef.current);
      autoPopupTimerRef.current = null;
    }
    autoPopupRemainingMsRef.current = 0;
  }, []);

  const startAutoPopup = useCallback(
    (durationSeconds: number) => {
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
    },
    [cancelAutoPopup]
  );

  useEffect(() => {
    loadInitial();
  }, [loadInitial]);

  useEffect(() => {
    const onOnline = () => setIsOffline(false);
    const onOffline = () => setIsOffline(true);
    window.addEventListener("online", onOnline);
    window.addEventListener("offline", onOffline);
    return () => {
      window.removeEventListener("online", onOnline);
      window.removeEventListener("offline", onOffline);
    };
  }, []);

  useEffect(() => {
    getSidebarOpen()
      .then((open) => setIsOpen(open))
      .catch(() => {});

    let unlistenSidebar: (() => void) | undefined;
    let unlistenAutoPopup: (() => void) | undefined;
    let unlistenTraySync: (() => void) | undefined;
    let unlistenTrayRelogin: (() => void) | undefined;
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

    onTraySyncNow(() => {
      if (!disposed) {
        handleRefresh();
      }
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenTraySync = fn;
      }
    });

    onTrayReloginGoogle(() => {
      if (!disposed) {
        handleRelogin();
      }
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenTrayRelogin = fn;
      }
    });

    return () => {
      disposed = true;
      unlistenSidebar?.();
      unlistenAutoPopup?.();
      unlistenTraySync?.();
      unlistenTrayRelogin?.();
      cancelAutoPopup();
      if (hoverTimerRef.current !== null) {
        window.clearTimeout(hoverTimerRef.current);
      }
    };
  }, [cancelAutoPopup, handleRefresh, handleRelogin, startAutoPopup]);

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
        className="h-screen w-screen cursor-pointer rounded-l-full bg-[#9AA4B2]/60 transition-colors hover:bg-[#4EA8DE]"
        title="Arahkan kursor untuk membuka See Task (Alt+Shift+T)"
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
      className="flex h-screen w-screen flex-col gap-3 rounded-l-xl border-y border-l border-[#2D333B] bg-[#121417] p-3.5 text-[#E6EDF3]"
    >
      <header className="flex items-center justify-between gap-2">
        <h1 className="text-sm font-semibold tracking-tight text-[#E6EDF3]">
          See Task
        </h1>
        <button
          type="button"
          onClick={handleHideClick}
          aria-label="Sembunyikan sidebar"
          className="rounded border border-[#636E7B] bg-[#1B1F24] px-2 py-0.5 text-xs text-[#E6EDF3] transition-colors hover:border-[#4EA8DE] hover:bg-[#232931] active:bg-[#2B333D]"
        >
          Tutup
        </button>
      </header>

      <StatusBar
        authExpired={cache?.authExpired ?? false}
        offlineQueueCount={cache?.offlineQueue.length ?? 0}
        isOffline={isOffline}
        isSyncing={isSyncing}
        lastSyncedAt={cache?.lastSyncedAt ?? null}
        errorMessage={errorMessage}
        onRefresh={handleRefresh}
        onRelogin={handleRelogin}
        onDismissError={() => setErrorMessage(null)}
      />

      <QuickAdd
        projects={cache?.projects ?? []}
        selectedProjectId={selectedProjectId}
        onSelectProject={setSelectedProjectId}
        onAddTask={handleAddTask}
        disabled={isLoading || !cache}
      />

      <div className="min-h-0 flex-1 overflow-y-auto pr-1">
        {isLoading ? (
          <p className="py-4 text-xs text-[#9AA4B2]">Memuat daftar tugas...</p>
        ) : !cache ? (
          <div className="space-y-2 rounded-md border border-[#2D333B] bg-[#1B1F24] p-3 text-xs text-[#9AA4B2]">
            <p>Data tugas tidak dapat dimuat dari penyimpanan lokal.</p>
            <button
              type="button"
              onClick={loadInitial}
              className="rounded border border-[#636E7B] bg-[#121417] px-2.5 py-1 text-xs font-medium text-[#E6EDF3] hover:border-[#4EA8DE]"
            >
              Coba lagi
            </button>
          </div>
        ) : (
          <ProjectList
            projects={cache.projects}
            tasks={cache.tasks}
            expandedProjects={cache.expandedProjects}
            onToggleProject={handleToggleProject}
            onCompleteTask={handleCompleteTask}
          />
        )}
      </div>

      <CalendarDrawer events={cache?.calendarEvents ?? []} />
    </main>
  );
}

export default App;
