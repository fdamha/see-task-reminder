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
  countActiveTasks,
  deleteTask,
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
  prefersReducedMotion,
  reloginGoogle,
  setPinned,
  setProjectColor,
  shouldPauseAutoClose,
  shouldRunSync,
  syncNow,
  toggleProjectExpanded,
  transitionMorphPhase,
  type MorphEvent,
  type MorphPhase,
  type SyncSource,
} from "./lib/tauriApi";
import type { AppCache, TaskItem } from "./types";
import "./App.css";

const HOVER_EXPAND_DELAY_MS = 300;
const MOUSE_LEAVE_CLOSE_DELAY_MS = 1500;
const MOUSE_LEAVE_TICK_MS = 150;
const AUTO_POPUP_TICK_MS = 250;
const TYPING_GRACE_MS = 1500;
const AUTO_REFRESH_INTERVAL_MS = 150_000;
const CLOSE_MORPH_DURATION_MS = 240;
const UNDO_DELETE_MS = 3000;
const RECENT_ADD_HIGHLIGHT_MS = 300;

export { transitionMorphPhase, type MorphEvent, type MorphPhase };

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
  const [morphPhase, setMorphPhase] = useState<MorphPhase>("closed");
  const [isNotchCharging, setIsNotchCharging] = useState<boolean>(false);
  const [isPinned, setIsPinned] = useState<boolean>(false);
  const [cache, setCache] = useState<AppCache | null>(null);
  const [isLoading, setIsLoading] = useState<boolean>(true);
  const [isSyncing, setIsSyncing] = useState<boolean>(false);
  const [isOffline, setIsOffline] = useState<boolean>(() => !navigator.onLine);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [selectedProjectId, setSelectedProjectId] = useState<string>("");
  const [pendingDelete, setPendingDelete] = useState<TaskItem | null>(null);
  const [recentAddedTaskId, setRecentAddedTaskId] = useState<string | null>(
    null
  );

  const morphPhaseRef = useRef<MorphPhase>("closed");
  const closeAnimTimerRef = useRef<number | null>(null);
  const cacheRef = useRef<AppCache | null>(null);
  const saveQueueRef = useRef<Promise<void>>(Promise.resolve());
  const isMountedRef = useRef<boolean>(true);
  const pendingDeleteRef = useRef<TaskItem | null>(null);
  const undoTimerRef = useRef<number | null>(null);
  const recentAddedTimerRef = useRef<number | null>(null);
  const syncInFlightRef = useRef<boolean>(false);
  const activeSyncSourceRef = useRef<SyncSource | null>(null);
  const pendingSyncRef = useRef<SyncSource | null>(null);
  const powerPausedRef = useRef<boolean>(false);
  const autoRefreshTimerRef = useRef<number | null>(null);
  const reloginInFlightRef = useRef<boolean>(false);
  const hoverTimerRef = useRef<number | null>(null);
  const mouseLeaveTimerRef = useRef<number | null>(null);
  const autoPopupTimerRef = useRef<number | null>(null);
  const isSidebarHoveredRef = useRef<boolean>(false);
  const isPinnedRef = useRef<boolean>(false);
  const lastKeystrokeAtRef = useRef<number>(0);

  const applyMorphEvent = useCallback((event: MorphEvent) => {
    const next = transitionMorphPhase(morphPhaseRef.current, event);
    morphPhaseRef.current = next;
    setMorphPhase(next);
  }, []);

  const clearCloseAnimTimer = useCallback(() => {
    if (closeAnimTimerRef.current !== null) {
      window.clearTimeout(closeAnimTimerRef.current);
      closeAnimTimerRef.current = null;
    }
  }, []);

  const cancelClosingMorph = useCallback(() => {
    clearCloseAnimTimer();
    if (morphPhaseRef.current === "closing") {
      applyMorphEvent("cancelClosing");
    }
  }, [applyMorphEvent, clearCloseAnimTimer]);

  const requestAnimatedCollapse = useCallback(() => {
    if (morphPhaseRef.current !== "open") {
      return;
    }
    if (prefersReducedMotion()) {
      clearCloseAnimTimer();
      collapseSidebar().catch(() => {});
      return;
    }

    // Shrink panel via CSS first so Win32 resize snaps only after morph finishes.
    applyMorphEvent("startClosing");
    clearCloseAnimTimer();
    closeAnimTimerRef.current = window.setTimeout(() => {
      closeAnimTimerRef.current = null;
      collapseSidebar()
        .then((stillOpen) => {
          if (!stillOpen && isMountedRef.current) {
            applyMorphEvent("rustClosed");
          }
        })
        .catch(() => {
          if (isMountedRef.current) {
            applyMorphEvent("collapseFailed");
          }
        });
    }, CLOSE_MORPH_DURATION_MS);
  }, [applyMorphEvent, clearCloseAnimTimer]);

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

      if (syncInFlightRef.current || pendingDeleteRef.current !== null) {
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
          if (pendingDeleteRef.current !== null) {
            pendingSyncRef.current = coalescePendingSync(
              null,
              pendingSyncRef.current,
              source
            );
            break;
          }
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
        if (!isMountedRef.current) {
          pendingSyncRef.current = null;
        }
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
      const prevTaskIds = new Set(cacheRef.current.tasks.map((t) => t.id));
      setErrorMessage(null);
      try {
        const result = await addTask(projectId, title);
        const addedTask = [...result.cache.tasks]
          .reverse()
          .find((t) => !prevTaskIds.has(t.id));
        if (addedTask) {
          if (recentAddedTimerRef.current !== null) {
            window.clearTimeout(recentAddedTimerRef.current);
          }
          setRecentAddedTaskId(addedTask.id);
          recentAddedTimerRef.current = window.setTimeout(() => {
            recentAddedTimerRef.current = null;
            if (isMountedRef.current) {
              setRecentAddedTaskId(null);
            }
          }, RECENT_ADD_HIGHLIGHT_MS);
        }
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

  const flushPendingSync = useCallback(() => {
    const queued = pendingSyncRef.current;
    if (queued && pendingDeleteRef.current === null && isMountedRef.current) {
      pendingSyncRef.current = null;
      void runSync(queued);
    }
  }, [runSync]);

  const commitPendingDelete = useCallback(() => {
    if (undoTimerRef.current !== null) {
      window.clearTimeout(undoTimerRef.current);
      undoTimerRef.current = null;
    }
    const pending = pendingDeleteRef.current;
    if (!pending) {
      return;
    }
    pendingDeleteRef.current = null;
    if (isMountedRef.current) {
      setPendingDelete(null);
      if (cacheRef.current) {
        applyCache({
          ...cacheRef.current,
          tasks: cacheRef.current.tasks.filter((t) => t.id !== pending.id),
        });
      }
    }

    const wasPendingOfflineCreate =
      cacheRef.current?.offlineQueue.some(
        (op) => op.type === "createTask" && op.tempId === pending.id
      ) ?? false;

    void deleteTask(pending.projectId, pending.id)
      .then((result) => {
        if (!isMountedRef.current) {
          return;
        }
        applyCache(result.cache);
        if (result.queuedOffline) {
          setIsOffline(true);
          setErrorMessage(null);
        } else if (!result.cache.authExpired && !wasPendingOfflineCreate) {
          setIsOffline(false);
        }
      })
      .catch((err) => {
        if (!isMountedRef.current) {
          return;
        }
        loadCache().then(applyCache).catch(() => {});
        handleApiError("Gagal menghapus tugas", err);
      })
      .finally(() => {
        flushPendingSync();
      });
  }, [applyCache, flushPendingSync, handleApiError]);

  const handleRequestDeleteTask = useCallback(
    (task: TaskItem) => {
      if (pendingDeleteRef.current) {
        commitPendingDelete();
      }
      pendingDeleteRef.current = task;
      if (morphPhaseRef.current !== "open") {
        commitPendingDelete();
        return;
      }
      setPendingDelete(task);
      undoTimerRef.current = window.setTimeout(() => {
        commitPendingDelete();
      }, UNDO_DELETE_MS);
    },
    [commitPendingDelete]
  );

  const handleUndoDelete = useCallback(() => {
    if (undoTimerRef.current !== null) {
      window.clearTimeout(undoTimerRef.current);
      undoTimerRef.current = null;
    }
    pendingDeleteRef.current = null;
    setPendingDelete(null);
    flushPendingSync();
  }, [flushPendingSync]);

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

  const handleSetProjectColor = useCallback(
    async (projectId: string, color: string | null) => {
      const prev = cacheRef.current;
      if (!prev) {
        return;
      }
      setErrorMessage(null);
      const nextColors = { ...(prev.projectColors ?? {}) };
      if (color) {
        nextColors[projectId] = color;
      } else {
        delete nextColors[projectId];
      }
      applyCache({ ...prev, projectColors: nextColors });

      const run = saveQueueRef.current
        .catch(() => {})
        .then(async () => {
          const updated = await setProjectColor(projectId, color);
          applyCache(updated);
        });
      saveQueueRef.current = run.catch(() => {});
      try {
        await run;
      } catch (err) {
        setErrorMessage(`Gagal menyimpan warna proyek: ${String(err)}`);
        loadCache().then(applyCache).catch(() => {});
      }
    },
    [applyCache]
  );

  const clearIntervalRef = useCallback((ref: { current: number | null }) => {
    if (ref.current !== null) {
      window.clearInterval(ref.current);
      ref.current = null;
    }
  }, []);

  const clearHoverTimer = useCallback(() => {
    if (hoverTimerRef.current !== null) {
      window.clearTimeout(hoverTimerRef.current);
      hoverTimerRef.current = null;
    }
    setIsNotchCharging(false);
  }, []);

  const startPausableCollapse = useCallback(
    (
      timerRef: { current: number | null },
      durationMs: number,
      tickMs: number,
      cancelWhenActive: boolean
    ) => {
      clearIntervalRef(timerRef);
      if (durationMs <= 0) {
        return;
      }
      let remainingMs = durationMs;
      let lastTickAt = Date.now();

      timerRef.current = window.setInterval(() => {
        if (
          cancelWhenActive &&
          (isPinnedRef.current || isSidebarHoveredRef.current)
        ) {
          clearIntervalRef(timerRef);
          return;
        }

        const now = Date.now();
        const elapsed = Math.min(now - lastTickAt, 1000);
        lastTickAt = now;

        const isTyping =
          isEditableElementFocused() ||
          now - lastKeystrokeAtRef.current < TYPING_GRACE_MS;

        if (
          shouldPauseAutoClose({
            isPinned: isPinnedRef.current,
            isHovered: isSidebarHoveredRef.current,
            isTyping,
            hasPendingUndo: pendingDeleteRef.current !== null,
          })
        ) {
          return;
        }

        remainingMs -= elapsed;
        if (remainingMs <= 0) {
          clearIntervalRef(timerRef);
          requestAnimatedCollapse();
        }
      }, tickMs);
    },
    [clearIntervalRef, requestAnimatedCollapse]
  );

  const cancelMouseLeaveClose = useCallback(() => {
    clearIntervalRef(mouseLeaveTimerRef);
  }, [clearIntervalRef]);

  const startMouseLeaveClose = useCallback(() => {
    if (isPinnedRef.current) {
      cancelMouseLeaveClose();
      return;
    }
    startPausableCollapse(
      mouseLeaveTimerRef,
      MOUSE_LEAVE_CLOSE_DELAY_MS,
      MOUSE_LEAVE_TICK_MS,
      true
    );
  }, [cancelMouseLeaveClose, startPausableCollapse]);

  const cancelAutoPopup = useCallback(() => {
    clearIntervalRef(autoPopupTimerRef);
  }, [clearIntervalRef]);

  const startAutoPopup = useCallback(
    (durationSeconds: number) => {
      startPausableCollapse(
        autoPopupTimerRef,
        durationSeconds * 1000,
        AUTO_POPUP_TICK_MS,
        false
      );
    },
    [startPausableCollapse]
  );

  const commitPendingDeleteRef = useRef(commitPendingDelete);
  commitPendingDeleteRef.current = commitPendingDelete;

  useEffect(() => {
    isMountedRef.current = true;
    return () => {
      isMountedRef.current = false;
      commitPendingDeleteRef.current();
      if (recentAddedTimerRef.current !== null) {
        window.clearTimeout(recentAddedTimerRef.current);
        recentAddedTimerRef.current = null;
      }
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
      .then((open) => {
        clearCloseAnimTimer();
        applyMorphEvent(open ? "rustOpen" : "rustClosed");
      })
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
        clearHoverTimer();
        clearCloseAnimTimer();
        applyMorphEvent(open ? "rustOpen" : "rustClosed");
        if (!open) {
          commitPendingDeleteRef.current();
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
      clearCloseAnimTimer();
      cancelMouseLeaveClose();
      cancelAutoPopup();
      clearHoverTimer();
    };
  }, [
    applyMorphEvent,
    cancelAutoPopup,
    cancelMouseLeaveClose,
    clearCloseAnimTimer,
    clearHoverTimer,
    handleRefresh,
    handleRelogin,
    runSync,
    startAutoPopup,
    startAutoRefresh,
    stopAutoRefresh,
  ]);

  const handleNotchEnter = () => {
    clearHoverTimer();
    setIsNotchCharging(true);
    hoverTimerRef.current = window.setTimeout(() => {
      hoverTimerRef.current = null;
      setIsNotchCharging(false);
      expandSidebar(false)
        .then((opened) => {
          if (
            opened &&
            isMountedRef.current &&
            !isPinnedRef.current &&
            !isSidebarHoveredRef.current
          ) {
            startMouseLeaveClose();
          }
        })
        .catch(() => {});
    }, HOVER_EXPAND_DELAY_MS);
  };

  const handleNotchLeave = () => {
    clearHoverTimer();
  };

  const handleNotchClick = () => {
    handleNotchLeave();
    expandSidebar(true).catch(() => {});
  };

  const handleTogglePin = () => {
    cancelClosingMorph();
    const next = !isPinnedRef.current;
    isPinnedRef.current = next;
    setIsPinned(next);
    if (next) {
      cancelMouseLeaveClose();
      cancelAutoPopup();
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
    commitPendingDelete();
    cancelMouseLeaveClose();
    cancelAutoPopup();
    requestAnimatedCollapse();
  };

  const visibleTasks = pendingDelete
    ? (cache?.tasks ?? []).filter((t) => t.id !== pendingDelete.id)
    : (cache?.tasks ?? []);
  const activeTaskCount = countActiveTasks(visibleTasks);

  if (morphPhase === "closed") {
    const badgeLabel =
      activeTaskCount > 99 ? "99+" : String(activeTaskCount).padStart(2, "0");
    const notchAriaLabel =
      activeTaskCount > 0
        ? `Buka panel catatan dan tugas (${activeTaskCount} aktif)`
        : "Buka panel catatan dan tugas";

    return (
      <div className="flex h-screen w-screen items-center justify-end bg-transparent">
        <button
          type="button"
          onMouseEnter={handleNotchEnter}
          onMouseLeave={handleNotchLeave}
          onClick={handleNotchClick}
          aria-label={notchAriaLabel}
          title="Buka panel catatan dan tugas (Hover, Klik, atau Alt+Shift+T)"
          className={`group relative flex h-[116px] w-[22px] flex-col items-center justify-between rounded-l-[14px] bg-[#16171a] py-3 text-[#ecece8] transition-colors hover:bg-[#1d1f23] active:bg-[#25282e] focus-visible:outline-2 focus-visible:outline-[#ecece8] focus-visible:outline-offset-[-2px] ${
            isNotchCharging ? "notch-charging" : ""
          }`}
        >
          <svg
            className="pointer-events-none absolute -top-[13px] right-0 h-3.5 w-3.5 text-[#16171a] transition-colors group-hover:text-[#1d1f23] group-active:text-[#25282e]"
            viewBox="0 0 16 16"
            fill="currentColor"
            aria-hidden="true"
          >
            <path d="M16 0 C16 8.837 8.837 16 0 16 L16 16 Z" />
          </svg>

          <span className="flex h-4 w-4 items-center justify-center text-[#ecece8]">
            <svg
              className="h-3.5 w-3.5"
              viewBox="0 0 16 16"
              fill="currentColor"
              aria-hidden="true"
            >
              <path d="M3 1h7l3 3v11H3V1zm6.5 1.5V5H12L9.5 2.5zM5 7v1.5h6V7H5zm0 3v1.5h4V10H5z" />
            </svg>
          </span>

          {activeTaskCount > 0 && (
            <span className="text-[11px] font-black leading-none tracking-tight tabular-nums text-[#f4d18c]">
              {badgeLabel}
            </span>
          )}

          <span
            className="h-1 w-2.5 rounded-full bg-[#ecece8]/35"
            aria-hidden="true"
          />

          <svg
            className="pointer-events-none absolute -bottom-[13px] right-0 h-3.5 w-3.5 text-[#16171a] transition-colors group-hover:text-[#1d1f23] group-active:text-[#25282e]"
            viewBox="0 0 16 16"
            fill="currentColor"
            aria-hidden="true"
          >
            <path d="M0 0 C8.837 0 16 7.163 16 16 L16 0 Z" />
          </svg>
        </button>
      </div>
    );
  }

  return (
    <div className="h-screen w-screen bg-transparent pr-[10px]">
      <main
        onMouseEnter={() => {
          isSidebarHoveredRef.current = true;
          cancelMouseLeaveClose();
          cancelClosingMorph();
        }}
        onMouseLeave={() => {
          isSidebarHoveredRef.current = false;
          startMouseLeaveClose();
        }}
        onKeyDownCapture={() => {
          lastKeystrokeAtRef.current = Date.now();
          cancelClosingMorph();
        }}
        onInputCapture={() => {
          lastKeystrokeAtRef.current = Date.now();
          cancelClosingMorph();
        }}
        className={`opaque-glass-panel flex h-full w-full flex-col gap-3 rounded-[24px] p-3 text-[#E6EDF3] ${
          morphPhase === "closing" ? "sidebar-morph-closing" : "sidebar-morph-open"
        }`}
      >
      <StatusBar
        authExpired={cache?.authExpired ?? false}
        offlineQueueCount={cache?.offlineQueue.length ?? 0}
        isOffline={isOffline}
        isSyncing={isSyncing}
        isPinned={isPinned}
        lastSyncedAt={cache?.lastSyncedAt ?? null}
        errorMessage={errorMessage}
        onRefresh={handleRefresh}
        onTogglePin={handleTogglePin}
        onClose={handleHideClick}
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
          <p className="py-4 text-xs text-[#B1BAC4]">Memuat daftar tugas...</p>
        ) : !cache ? (
          <div className="space-y-2 rounded-md border border-white/[0.12] bg-white/[0.05] p-3 text-xs text-[#B1BAC4]">
            <p>Data tugas tidak dapat dimuat dari penyimpanan lokal.</p>
            <button
              type="button"
              onClick={loadInitial}
              className="rounded border border-white/[0.16] bg-white/[0.08] px-2.5 py-1 text-xs font-medium text-[#E6EDF3] transition-colors hover:border-[#4EA8DE] hover:bg-white/[0.12]"
            >
              Coba lagi
            </button>
          </div>
        ) : (
          <ProjectList
            projects={cache.projects}
            tasks={visibleTasks}
            expandedProjects={cache.expandedProjects}
            projectColors={cache.projectColors ?? {}}
            recentAddedTaskId={recentAddedTaskId}
            onToggleProject={handleToggleProject}
            onSetProjectColor={handleSetProjectColor}
            onCompleteTask={handleCompleteTask}
            onRequestDeleteTask={handleRequestDeleteTask}
          />
        )}
      </div>

      {pendingDelete && (
        <div
          role="status"
          aria-live="polite"
          className="flex items-center justify-between gap-2 rounded-lg border border-white/[0.16] bg-[#1B2230] px-3 py-2 text-xs text-[#E6EDF3]"
        >
          <span className="truncate">Tugas dihapus</span>
          <button
            type="button"
            onClick={handleUndoDelete}
            className="shrink-0 rounded-md border border-[#4EA8DE]/60 bg-[#253347] px-2.5 py-1 text-xs font-medium text-[#E6EDF3] transition-colors hover:bg-[#2F415B] active:bg-[#1E2B3D]"
          >
            Urungkan
          </button>
        </div>
      )}

      <CalendarDrawer events={cache?.calendarEvents ?? []} />
      </main>
    </div>
  );
}

export default App;
