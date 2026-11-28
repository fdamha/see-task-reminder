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
  countOverdueAndTodayTasks,
  expandSidebar,
  fetchInitialData,
  getPinned,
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
  setPinned,
  shouldPauseAutoClose,
  shouldRunSync,
  syncNow,
  toggleProjectExpanded,
  type SyncSource,
} from "./lib/tauriApi";
import type { AppCache } from "./types";
import "./App.css";

const HOVER_EXPAND_DELAY_MS = 300;
const MOUSE_LEAVE_CLOSE_DELAY_MS = 1500;
const MOUSE_LEAVE_TICK_MS = 150;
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
  const [isPinned, setIsPinned] = useState<boolean>(false);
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
  const mouseLeaveTimerRef = useRef<number | null>(null);
  const mouseLeaveRemainingMsRef = useRef<number>(0);
  const mouseLeaveLastTickRef = useRef<number>(0);
  const autoPopupTimerRef = useRef<number | null>(null);
  const autoPopupRemainingMsRef = useRef<number>(0);
  const autoPopupLastTickRef = useRef<number>(0);
  const isSidebarHoveredRef = useRef<boolean>(false);
  const isPinnedRef = useRef<boolean>(false);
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

  const cancelMouseLeaveClose = useCallback(() => {
    if (mouseLeaveTimerRef.current !== null) {
      window.clearInterval(mouseLeaveTimerRef.current);
      mouseLeaveTimerRef.current = null;
    }
    mouseLeaveRemainingMsRef.current = 0;
  }, []);

  const startMouseLeaveClose = useCallback(() => {
    cancelMouseLeaveClose();
    if (isPinnedRef.current) {
      return;
    }
    mouseLeaveRemainingMsRef.current = MOUSE_LEAVE_CLOSE_DELAY_MS;
    mouseLeaveLastTickRef.current = Date.now();

    mouseLeaveTimerRef.current = window.setInterval(() => {
      if (isPinnedRef.current || isSidebarHoveredRef.current) {
        cancelMouseLeaveClose();
        return;
      }

      const now = Date.now();
      const elapsed = Math.min(now - mouseLeaveLastTickRef.current, 1000);
      mouseLeaveLastTickRef.current = now;

      const isTyping =
        isEditableElementFocused() ||
        now - lastKeystrokeAtRef.current < TYPING_GRACE_MS;

      if (
        shouldPauseAutoClose({
          isPinned: isPinnedRef.current,
          isHovered: isSidebarHoveredRef.current,
          isTyping,
        })
      ) {
        return;
      }

      mouseLeaveRemainingMsRef.current -= elapsed;
      if (mouseLeaveRemainingMsRef.current <= 0) {
        cancelMouseLeaveClose();
        collapseSidebar().catch(() => {});
      }
    }, MOUSE_LEAVE_TICK_MS);
  }, [cancelMouseLeaveClose]);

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

        if (
          shouldPauseAutoClose({
            isPinned: isPinnedRef.current,
            isHovered: isSidebarHoveredRef.current,
            isTyping,
          })
        ) {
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
    getPinned()
      .then((pinned) => {
        isPinnedRef.current = pinned;
        setIsPinned(pinned);
      })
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
          isPinnedRef.current = false;
          setIsPinned(false);
          cancelMouseLeaveClose();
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
      cancelMouseLeaveClose();
      cancelAutoPopup();
      if (hoverTimerRef.current !== null) {
        window.clearTimeout(hoverTimerRef.current);
      }
    };
  }, [
    cancelAutoPopup,
    cancelMouseLeaveClose,
    handleRefresh,
    handleRelogin,
    runSync,
    startAutoPopup,
    startAutoRefresh,
    stopAutoRefresh,
  ]);

  const handleNotchEnter = () => {
    if (hoverTimerRef.current !== null) {
      window.clearTimeout(hoverTimerRef.current);
    }
    hoverTimerRef.current = window.setTimeout(() => {
      hoverTimerRef.current = null;
      expandSidebar(false).catch(() => {});
    }, HOVER_EXPAND_DELAY_MS);
  };

  const handleNotchLeave = () => {
    if (hoverTimerRef.current !== null) {
      window.clearTimeout(hoverTimerRef.current);
      hoverTimerRef.current = null;
    }
  };

  const handleNotchClick = () => {
    handleNotchLeave();
    expandSidebar(true).catch(() => {});
  };

  const handleTogglePin = () => {
    const next = !isPinnedRef.current;
    isPinnedRef.current = next;
    setIsPinned(next);
    if (next) {
      cancelMouseLeaveClose();
    }
    setPinned(next)
      .then((confirmed) => {
        isPinnedRef.current = confirmed;
        setIsPinned(confirmed);
      })
      .catch(() => {
        const reverted = !next;
        isPinnedRef.current = reverted;
        setIsPinned(reverted);
      });
  };

  const handleHideClick = () => {
    cancelMouseLeaveClose();
    cancelAutoPopup();
    collapseSidebar().catch(() => {});
  };

  const urgentTaskCount = countOverdueAndTodayTasks(cache?.tasks ?? []);

  if (!isOpen) {
    const badgeLabel = urgentTaskCount > 99 ? "99+" : String(urgentTaskCount);
    const notchAriaLabel =
      urgentTaskCount > 0
        ? `Buka sidebar tugas (${urgentTaskCount} tugas terlambat atau hari ini)`
        : "Buka sidebar tugas";

    return (
      <button
        type="button"
        onMouseEnter={handleNotchEnter}
        onMouseLeave={handleNotchLeave}
        onClick={handleNotchClick}
        aria-label={notchAriaLabel}
        title="Arahkan kursor atau klik untuk membuka sidebar (Alt+Shift+T)"
        className="flex h-screen w-screen flex-col items-center justify-center gap-1.5 rounded-l-xl border-y border-l border-[#636E7B]/80 bg-[#121417]/95 text-[#E6EDF3] transition-colors hover:border-[#4EA8DE] hover:bg-[#1B1F24] active:bg-[#232931] focus-visible:outline-offset-[-2px]"
      >
        <svg
          aria-hidden="true"
          viewBox="0 0 12 12"
          className="h-3 w-3 shrink-0 text-[#E6EDF3]"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.75"
          strokeLinecap="round"
          strokeLinejoin="round"
        >
          <path d="M7.5 2.5L4 6L7.5 9.5" />
        </svg>
        {urgentTaskCount > 0 && (
          <span className="min-w-[14px] rounded-full bg-[#4EA8DE] px-0.5 text-center text-[10px] font-semibold leading-tight tabular-nums text-[#121417]">
            {badgeLabel}
          </span>
        )}
      </button>
    );
  }

  return (
    <main
      onMouseEnter={() => {
        isSidebarHoveredRef.current = true;
        cancelMouseLeaveClose();
      }}
      onMouseLeave={() => {
        isSidebarHoveredRef.current = false;
        startMouseLeaveClose();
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
        <div className="flex items-center gap-1.5">
          <button
            type="button"
            onClick={handleTogglePin}
            aria-pressed={isPinned}
            aria-label={
              isPinned
                ? "Lepas pin sidebar"
                : "Pin sidebar agar tetap terbuka"
            }
            className={`rounded border px-2 py-0.5 text-xs transition-colors ${
              isPinned
                ? "border-[#4EA8DE] bg-[#1B3A4B] font-medium text-[#E6EDF3] hover:bg-[#23495E] active:bg-[#2A5770]"
                : "border-[#636E7B] bg-[#1B1F24] text-[#E6EDF3] hover:border-[#4EA8DE] hover:bg-[#232931] active:bg-[#2B333D]"
            }`}
          >
            {isPinned ? "Dipin" : "Pin"}
          </button>
          <button
            type="button"
            onClick={handleHideClick}
            aria-label="Sembunyikan sidebar"
            className="rounded border border-[#636E7B] bg-[#1B1F24] px-2 py-0.5 text-xs text-[#E6EDF3] transition-colors hover:border-[#4EA8DE] hover:bg-[#232931] active:bg-[#2B333D]"
          >
            Tutup
          </button>
        </div>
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
