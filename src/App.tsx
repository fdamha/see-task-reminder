import { useCallback, useEffect, useRef, useState } from "react";
import { CalendarDrawer } from "./components/CalendarDrawer";
import { ProjectList } from "./components/ProjectList";
import { QuickAdd } from "./components/QuickAdd";
import { StatusBar } from "./components/StatusBar";
import {
  collapseSidebar,
  expandSidebar,
  fetchInitialData,
  getLocalDateString,
  getSidebarOpen,
  googleLogin,
  loadCache,
  onPowerAutoPopup,
  onPowerSyncResume,
  onSidebarStateChanged,
  onTrayReloginGoogle,
  onTraySyncNow,
  reloginGoogle,
  saveCache,
} from "./lib/tauriApi";
import type { AppCache, TaskItem } from "./types";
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
  const saveQueueRef = useRef<Promise<void>>(Promise.resolve());
  const reloginInFlightRef = useRef<boolean>(false);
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

  const enqueueSave = useCallback((next: AppCache): Promise<void> => {
    const task = saveQueueRef.current.catch(() => {}).then(() => saveCache(next));
    saveQueueRef.current = task.catch(() => {});
    return task;
  }, []);

  const commitCache = useCallback(
    async (
      prev: AppCache,
      next: AppCache,
      errorPrefix: string
    ): Promise<boolean> => {
      setErrorMessage(null);
      applyCache(next);
      try {
        await enqueueSave(next);
        return true;
      } catch (err) {
        setErrorMessage(`${errorPrefix}: ${String(err)}`);
        if (cacheRef.current === next) {
          applyCache(prev);
        } else {
          loadCache().then(applyCache).catch(() => {});
        }
        return false;
      }
    },
    [applyCache, enqueueSave]
  );

  const handleRefresh = useCallback(async () => {
    const prev = cacheRef.current;
    if (!prev) {
      await loadInitial();
      return;
    }
    setIsSyncing(true);
    try {
      const next: AppCache = {
        ...prev,
        lastSyncedAt: new Date().toISOString(),
      };
      await commitCache(prev, next, "Gagal menyinkronkan data");
    } finally {
      setIsSyncing(false);
    }
  }, [commitCache, loadInitial]);

  const handleRelogin = useCallback(async () => {
    if (reloginInFlightRef.current) {
      return;
    }
    reloginInFlightRef.current = true;
    setIsSyncing(true);
    setErrorMessage(null);
    try {
      const current = cacheRef.current;
      if (current) {
        const updated = await reloginGoogle(current);
        const latest = cacheRef.current ?? updated;
        applyCache({ ...latest, authExpired: updated.authExpired });
      } else {
        await googleLogin();
        await loadInitial();
      }
    } catch (err) {
      setErrorMessage(`Gagal login ulang Google: ${String(err)}`);
    } finally {
      reloginInFlightRef.current = false;
      setIsSyncing(false);
    }
  }, [applyCache, loadInitial]);

  const handleAddTask = useCallback(
    async (projectId: string, rawTitle: string): Promise<boolean> => {
      const prev = cacheRef.current;
      const title = rawTitle.trim();
      if (!prev || !title) {
        return false;
      }
      const newTask: TaskItem = {
        id: `local-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`,
        projectId,
        title,
        notes: null,
        dueDate: getLocalDateString(0),
        parentId: null,
        completed: false,
      };
      const next: AppCache = {
        ...prev,
        tasks: [...prev.tasks, newTask],
        lastUsedProjectId: projectId,
        expandedProjects: {
          ...prev.expandedProjects,
          [projectId]: true,
        },
      };
      return commitCache(prev, next, "Gagal menyimpan tugas baru");
    },
    [commitCache]
  );

  const handleCompleteTask = useCallback(
    async (taskId: string) => {
      const prev = cacheRef.current;
      if (!prev) {
        return;
      }
      const next: AppCache = {
        ...prev,
        tasks: prev.tasks.map((task) =>
          task.id === taskId ? { ...task, completed: true } : task
        ),
      };
      await commitCache(prev, next, "Gagal menandai tugas selesai");
    },
    [commitCache]
  );

  const handleToggleProject = useCallback(
    async (projectId: string) => {
      const prev = cacheRef.current;
      if (!prev) {
        return;
      }
      const currentlyOpen = prev.expandedProjects[projectId] ?? true;
      const next: AppCache = {
        ...prev,
        expandedProjects: {
          ...prev.expandedProjects,
          [projectId]: !currentlyOpen,
        },
      };
      await commitCache(prev, next, "Gagal menyimpan status proyek");
    },
    [commitCache]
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
    let unlistenPowerResume: (() => void) | undefined;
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

    onPowerSyncResume(() => {
      if (!disposed) {
        void handleRefresh();
      }
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenPowerResume = fn;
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
      unlistenPowerResume?.();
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

  const handleStripClick = () => {
    handleStripLeave();
    expandSidebar().catch(() => {});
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
        onClick={handleStripClick}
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
