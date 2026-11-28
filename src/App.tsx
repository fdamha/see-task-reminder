import { useCallback, useEffect, useRef, useState } from "react";
import { CalendarDrawer } from "./components/CalendarDrawer";
import { ProjectList } from "./components/ProjectList";
import { QuickAdd } from "./components/QuickAdd";
import { StatusBar } from "./components/StatusBar";
import {
  addTask,
  coalescePendingSync,
  collapseSidebar,
  completeTask,
  expandSidebar,
  fetchInitialData,
  getSidebarOpen,
  googleLogin,
  isAuthExpiredError,
  isNetworkError,
  loadCache,
  onPowerAutoPopup,
  onPowerSyncPause,
  onPowerSyncResume,
  onSidebarStateChanged,
  onTrayReloginGoogle,
  onTraySyncNow,
  reloginGoogle,
  shouldRunSync,
  syncNow,
  toggleProjectExpanded,
  type SyncSource,
} from "./lib/tauriApi";
import type { AppCache } from "./types";
import "./App.css";

const HOVER_EXPAND_DELAY_MS = 300;
const AUTO_POPUP_TICK_MS = 250;
const TYPING_GRACE_MS = 1500;
const AUTO_REFRESH_INTERVAL_MS = 150_000;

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
  const isMountedRef = useRef<boolean>(true);
  const syncInFlightRef = useRef<boolean>(false);
  const activeSyncSourceRef = useRef<SyncSource | null>(null);
  const pendingSyncRef = useRef<SyncSource | null>(null);
  const powerPausedRef = useRef<boolean>(false);
  const autoRefreshTimerRef = useRef<number | null>(null);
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

  const handleApiError = useCallback(
    (prefix: string, err: unknown) => {
      if (isAuthExpiredError(err)) {
        loadCache().then(applyCache).catch(() => {});
        setErrorMessage(null);
        return;
      }
      if (isNetworkError(err)) {
        setIsOffline(true);
        setErrorMessage(`${prefix}: Tidak dapat terhubung ke Google.`);
        return;
      }
      setErrorMessage(`${prefix}: ${String(err)}`);
    },
    [applyCache]
  );

  const runSync = useCallback(
    async (initialSource: SyncSource) => {
      if (reloginInFlightRef.current) {
        return;
      }

      if (syncInFlightRef.current) {
        pendingSyncRef.current = coalescePendingSync(
          activeSyncSourceRef.current,
          pendingSyncRef.current,
          initialSource
        );
        return;
      }

      syncInFlightRef.current = true;
      setIsSyncing(true);

      let source: SyncSource | null = initialSource;
      try {
        while (source !== null) {
          activeSyncSourceRef.current = source;

          if (
            !shouldRunSync(source, {
              powerPaused: powerPausedRef.current,
              isOnline: navigator.onLine,
              authExpired: cacheRef.current?.authExpired ?? false,
            })
          ) {
            source = pendingSyncRef.current;
            pendingSyncRef.current = null;
            continue;
          }

          if (source === "manual") {
            setErrorMessage(null);
          }

          try {
            const updated = await syncNow();
            if (!isMountedRef.current) {
              return;
            }
            applyCache(updated);
            setIsOffline(false);
            setErrorMessage(null);
          } catch (err) {
            if (!isMountedRef.current) {
              return;
            }
            if (isAuthExpiredError(err)) {
              try {
                const reloaded = await loadCache();
                if (isMountedRef.current) {
                  applyCache(reloaded);
                }
              } catch {
                // Keep current cached view if reload fails.
              }
              if (isMountedRef.current) {
                setErrorMessage(null);
              }
              pendingSyncRef.current = null;
              break;
            }
            try {
              const reloaded = await loadCache();
              if (isMountedRef.current) {
                applyCache(reloaded);
              }
            } catch {
              // Keep current cached view if reload fails.
            }
            if (!isMountedRef.current) {
              return;
            }
            if (isNetworkError(err)) {
              setIsOffline(true);
              if (source === "manual") {
                setErrorMessage(
                  "Tidak dapat terhubung ke Google. Memakai data lokal."
                );
              }
            } else if (source === "manual") {
              setErrorMessage(`Gagal menyinkronkan data: ${String(err)}`);
            }
          }

          source = pendingSyncRef.current;
          pendingSyncRef.current = null;
        }
      } finally {
        activeSyncSourceRef.current = null;
        pendingSyncRef.current = null;
        syncInFlightRef.current = false;
        if (isMountedRef.current) {
          setIsSyncing(false);
        }
      }
    },
    [applyCache]
  );

  const loadInitial = useCallback(async () => {
    setIsLoading(true);
    setErrorMessage(null);
    let loaded: AppCache | null = null;
    try {
      loaded = await fetchInitialData();
      applyCache(loaded);
    } catch (err) {
      setErrorMessage(`Gagal membaca cache lokal: ${String(err)}`);
    } finally {
      setIsLoading(false);
    }

    if (
      loaded &&
      isMountedRef.current &&
      shouldRunSync("background", {
        powerPaused: powerPausedRef.current,
        isOnline: navigator.onLine,
        authExpired: loaded.authExpired,
      })
    ) {
      void runSync("background");
    }
  }, [applyCache, runSync]);

  const stopAutoRefresh = useCallback(() => {
    if (autoRefreshTimerRef.current !== null) {
      window.clearInterval(autoRefreshTimerRef.current);
      autoRefreshTimerRef.current = null;
    }
  }, []);

  const startAutoRefresh = useCallback(() => {
    stopAutoRefresh();
    if (powerPausedRef.current) {
      return;
    }
    autoRefreshTimerRef.current = window.setInterval(() => {
      if (
        !shouldRunSync("periodic", {
          powerPaused: powerPausedRef.current,
          isOnline: navigator.onLine,
          authExpired: cacheRef.current?.authExpired ?? false,
        })
      ) {
        return;
      }
      void runSync("periodic");
    }, AUTO_REFRESH_INTERVAL_MS);
  }, [runSync, stopAutoRefresh]);

  const handleRefresh = useCallback(() => {
    void runSync("manual");
  }, [runSync]);

  const handleRelogin = useCallback(async () => {
    if (reloginInFlightRef.current) {
      return;
    }
    reloginInFlightRef.current = true;
    setIsSyncing(true);
    setErrorMessage(null);
    let shouldSync = false;
    try {
      const current = cacheRef.current;
      if (current) {
        const updated = await reloginGoogle(current);
        const latest = cacheRef.current ?? updated;
        applyCache({ ...latest, authExpired: updated.authExpired });
        shouldSync = !updated.authExpired;
      } else {
        const status = await googleLogin();
        const loaded = await fetchInitialData();
        applyCache(loaded);
        shouldSync = !status.authExpired;
      }
    } catch (err) {
      setErrorMessage(`Gagal login ulang Google: ${String(err)}`);
    } finally {
      reloginInFlightRef.current = false;
      setIsSyncing(false);
    }
    if (shouldSync && isMountedRef.current) {
      await runSync("manual");
    }
  }, [applyCache, runSync]);

  const handleAddTask = useCallback(
    async (projectId: string, rawTitle: string): Promise<boolean> => {
      const title = rawTitle.trim();
      if (!cacheRef.current || !title) {
        return false;
      }
      setErrorMessage(null);
      try {
        const result = await addTask(projectId, title);
        applyCache(result.cache);
        if (result.queuedOffline) {
          setIsOffline(true);
          setErrorMessage(null);
        } else if (!result.cache.authExpired) {
          setIsOffline(false);
        }
        return true;
      } catch (err) {
        handleApiError("Gagal menyimpan tugas baru", err);
        return false;
      }
    },
    [applyCache, handleApiError]
  );

  const handleCompleteTask = useCallback(
    async (taskId: string) => {
      const current = cacheRef.current;
      const task = current?.tasks.find((t) => t.id === taskId);
      if (!task) {
        return;
      }
      const wasPendingOfflineCreate =
        current?.offlineQueue.some(
          (op) => op.type === "createTask" && op.tempId === taskId
        ) ?? false;
      setErrorMessage(null);
      try {
        const result = await completeTask(task.projectId, taskId);
        applyCache(result.cache);
        if (result.queuedOffline) {
          setIsOffline(true);
          setErrorMessage(null);
        } else if (!result.cache.authExpired && !wasPendingOfflineCreate) {
          setIsOffline(false);
        }
      } catch (err) {
        handleApiError("Gagal menandai tugas selesai", err);
      }
    },
    [applyCache, handleApiError]
  );

  const handleToggleProject = useCallback(
    async (projectId: string) => {
      const prev = cacheRef.current;
      if (!prev) {
        return;
      }
      setErrorMessage(null);
      const run = saveQueueRef.current
        .catch(() => {})
        .then(async () => {
          const base = cacheRef.current ?? prev;
          const updated = await toggleProjectExpanded(base, projectId);
          applyCache(updated);
        });
      saveQueueRef.current = run.catch(() => {});
      try {
        await run;
      } catch (err) {
        setErrorMessage(`Gagal menyimpan status proyek: ${String(err)}`);
        loadCache().then(applyCache).catch(() => {});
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
    isMountedRef.current = true;
    return () => {
      isMountedRef.current = false;
    };
  }, []);

  useEffect(() => {
    loadInitial();
  }, [loadInitial]);

  useEffect(() => {
    startAutoRefresh();
    return () => {
      stopAutoRefresh();
    };
  }, [startAutoRefresh, stopAutoRefresh]);

  useEffect(() => {
    const onOnline = () => {
      setIsOffline(false);
      if (!powerPausedRef.current && !cacheRef.current?.authExpired) {
        void runSync("background");
      }
    };
    const onOffline = () => setIsOffline(true);
    window.addEventListener("online", onOnline);
    window.addEventListener("offline", onOffline);
    return () => {
      window.removeEventListener("online", onOnline);
      window.removeEventListener("offline", onOffline);
    };
  }, [runSync]);

  useEffect(() => {
    getSidebarOpen()
      .then((open) => setIsOpen(open))
      .catch(() => {});

    let unlistenSidebar: (() => void) | undefined;
    let unlistenAutoPopup: (() => void) | undefined;
    let unlistenPowerPause: (() => void) | undefined;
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

    onPowerSyncPause(() => {
      if (!disposed) {
        powerPausedRef.current = true;
        stopAutoRefresh();
        if (pendingSyncRef.current === "background") {
          pendingSyncRef.current = null;
        }
      }
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenPowerPause = fn;
      }
    });

    onPowerSyncResume(() => {
      if (!disposed) {
        powerPausedRef.current = false;
        startAutoRefresh();
        void runSync("background");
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
      unlistenPowerPause?.();
      unlistenPowerResume?.();
      unlistenTraySync?.();
      unlistenTrayRelogin?.();
      cancelAutoPopup();
      if (hoverTimerRef.current !== null) {
        window.clearTimeout(hoverTimerRef.current);
      }
    };
  }, [
    cancelAutoPopup,
    handleRefresh,
    handleRelogin,
    runSync,
    startAutoPopup,
    startAutoRefresh,
    stopAutoRefresh,
  ]);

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
