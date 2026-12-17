import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  CommandPalette,
  type PaletteActionItem,
} from "./components/CommandPalette";
import { ProjectList } from "./components/ProjectList";
import { QuickAdd, type QuickAddSubmitOptions } from "./components/QuickAdd";
import { StatusBar } from "./components/StatusBar";
import {
  applyMoveTaskToList,
  cancelAnimatedCollapse,
  checkForUpdate,
  closeQuickCapture,
  coalescePendingSync,
  collapseSidebar,
  completeTask,
  computeSnoozeDueDate,
  confirmAnimatedCollapse,
  countActiveTasks,
  countCompletedStats,
  createProject,
  createTask,
  deleteProject,
  deleteTask,
  detectExternalTaskChanges,
  didExternalLayoutChange,
  discardFailedOps,
  downloadUpdate,
  exceededPointerSlop,
  expandSidebar,
  fetchInitialData,
  formatPickedDateToastLabel,
  getFailedTaskIds,
  getFocusMode,
  getLocalDateString,
  getNotchUrgency,
  getPinned,
  getSidebarOpen,
  getTaskCurrentPreviousId,
  getUpdateState,
  googleLogin,
  hasActiveDraftOrTyping,
  installUpdate,
  isAuthExpiredError,
  isNetworkError,
  isNotFoundError,
  loadCache,
  MAX_STARRED_TASKS,
  MAX_TITLE_LENGTH,
  moveNotchToCursor,
  moveTask,
  nextPlayOpenMorph,
  normalizeThemeMode,
  onFocusModeChanged,
  onPowerAutoPopup,
  onPowerSyncPause,
  onPowerSyncResume,
  onQuickCaptureClosed,
  onQuickCaptureOpened,
  onSidebarStateChanged,
  onSidebarWillClose,
  onThemeModeChanged,
  onTrayInstallUpdate,
  onTrayReloginGoogle,
  onTraySyncNow,
  onUpdateStatus,
  onWakeToastClicked,
  openDataFolder,
  openExternalUrl,
  parseNoteQuickAdd,
  parseTodoDateToken,
  parseTodoQuickAdd,
  prefersReducedMotion,
  PROJECT_COLOR_HEX,
  reloginGoogle,
  resolveEscapeAction,
  resolvePanelMorphClass,
  resolvePanelShortcut,
  resolveProjectColorId,
  resolveRestartAction,
  resolveTheme,
  retryFailedOps,
  revealFileInExplorer,
  setBentoLayoutState,
  setCardLayout,
  setFocusMode,
  setPanelHeight,
  setPinned,
  setProjectColor,
  setStarredTaskIds,
  setThemeMode,
  shouldAnimatePanelHeight,
  shouldHoverCancelClosing,
  shouldPauseAutoClose,
  shouldRunSync,
  syncNow,
  THEME_STORAGE_KEY,
  toggleStarTaskIds,
  transitionMorphPhase,
  TYPING_GRACE_MS,
  uncompleteTask,
  updateTask,
  type ActiveCloseReason,
  type ComposeMode,
  type EditingDraft,
  type FocusModeSetting,
  type MorphEvent,
  type MorphPhase,
  type NotchUrgency,
  type SnoozeChoice,
  type SyncSource,
  type ThemeMode,
  type UpdateStatus,
} from "./lib/tauriApi";
import type { AppCache, CardLayout, TaskItem, UpdateTaskPatch } from "./types";
import "./App.css";

const NOTCH_LONG_PRESS_MS = 400;
const GAP_CLICK_GUARD_MS = 350;
const MOUSE_LEAVE_CLOSE_DELAY_MS = 1500;
const MOUSE_LEAVE_TICK_MS = 150;
const AUTO_POPUP_TICK_MS = 250;
const AUTO_REFRESH_INTERVAL_MS = 150_000;
const CLOSE_MORPH_DURATION_MS = 160;
const UNDO_TOAST_MS = 4000;
const ALL_DONE_CHECK_MS = 280;
const RECENT_ADD_HIGHLIGHT_MS = 350;
const EXTERNAL_HIGHLIGHT_MS = 1800;
const COPY_TOAST_MS = 1400;
const UPDATE_ERROR_MAX_CHARS = 80;

function formatUpdateErrorToast(prefix: string, rawMessage?: string): string {
  const normalized = (rawMessage ?? "").replace(/\s+/g, " ").trim();
  if (!normalized) {
    return prefix;
  }
  const chars = Array.from(normalized);
  if (chars.length <= UPDATE_ERROR_MAX_CHARS) {
    return `${prefix}: ${normalized}`;
  }
  const truncated = chars
    .slice(0, UPDATE_ERROR_MAX_CHARS - 3)
    .join("")
    .trimEnd();
  return `${prefix}: ${truncated}...`;
}

type UndoToastKind =
  | "complete"
  | "delete"
  | "snooze"
  | "edit"
  | "move"
  | "star"
  | "layout";

interface ArrangeSessionSnapshot {
  tabKey: string;
  cardLayouts: Record<string, CardLayout>;
  allTabOrder: string[];
}

function cloneTabCardLayouts(
  tabLayouts?: Record<string, CardLayout>
): Record<string, CardLayout> {
  const copy: Record<string, CardLayout> = {};
  if (!tabLayouts) {
    return copy;
  }
  for (const [taskId, layout] of Object.entries(tabLayouts)) {
    copy[taskId] = { colSpan: layout.colSpan, rowSpan: layout.rowSpan };
  }
  return copy;
}

function didTabLayoutChange(
  snapshot: ArrangeSessionSnapshot,
  cache: AppCache | null
): boolean {
  const currentLayouts = cache?.cardLayouts?.[snapshot.tabKey] ?? {};
  const prevKeys = Object.keys(snapshot.cardLayouts);
  const currKeys = Object.keys(currentLayouts);
  if (prevKeys.length !== currKeys.length) {
    return true;
  }
  for (const key of prevKeys) {
    const a = snapshot.cardLayouts[key];
    const b = currentLayouts[key];
    if (!b || a.colSpan !== b.colSpan || a.rowSpan !== b.rowSpan) {
      return true;
    }
  }
  if (snapshot.tabKey === "all") {
    const currentOrder = cache?.allTabOrder ?? [];
    if (snapshot.allTabOrder.length !== currentOrder.length) {
      return true;
    }
    for (let i = 0; i < snapshot.allTabOrder.length; i += 1) {
      if (snapshot.allTabOrder[i] !== currentOrder[i]) {
        return true;
      }
    }
  }
  return false;
}

interface ActiveUndoToast {
  id: number;
  kind: UndoToastKind;
  label: string;
  deferredTask?: TaskItem;
  deferredCompletedAt?: string;
  onCommit?: () => void;
  onUndo: () => void | Promise<void>;
}

const NOTCH_URGENCY_COLOR: Record<NotchUrgency, string> = {
  overdue: "#f87171",
  today: "#facc15",
  neutral: "#f5f1e8",
};

function readThemeHint(): ThemeMode {
  try {
    return normalizeThemeMode(window.localStorage.getItem(THEME_STORAGE_KEY));
  } catch {
    return "system";
  }
}

function writeThemeHint(mode: ThemeMode): void {
  try {
    window.localStorage.setItem(THEME_STORAGE_KEY, mode);
  } catch {
    // Ignore storage failures in restricted WebView contexts.
  }
}

export { transitionMorphPhase, type MorphEvent, type MorphPhase };

function App() {
  const [morphPhase, setMorphPhase] = useState<MorphPhase>("closed");
  const [shouldPlayOpenMorph, setShouldPlayOpenMorph] = useState<boolean>(false);
  const [isNotchLaunching, setIsNotchLaunching] = useState<boolean>(false);
  const [panelOpenSeq, setPanelOpenSeq] = useState<number>(0);
  const [externalSyncSeq, setExternalSyncSeq] = useState<number>(0);
  const [closeOverlaysSignal, setCloseOverlaysSignal] = useState<number>(0);
  const [isPinned, setIsPinned] = useState<boolean>(false);
  const [isFocusMode, setIsFocusMode] = useState<boolean>(false);
  const [themeMode, setThemeModeState] = useState<ThemeMode>(readThemeHint);
  const [quickAddMode, setQuickAddMode] = useState<ComposeMode>("note");
  const [quickAddText, setQuickAddText] = useState<string>("");
  const [editingDraft, setEditingDraft] = useState<EditingDraft | null>(null);
  const [cache, setCache] = useState<AppCache | null>(null);
  const [isLoading, setIsLoading] = useState<boolean>(true);
  const [isSyncing, setIsSyncing] = useState<boolean>(false);
  const [isOffline, setIsOffline] = useState<boolean>(() => !navigator.onLine);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [activeCategory, setActiveCategory] = useState<string>("all");
  const [selectedProjectId, setSelectedProjectId] = useState<string>("");
  const [activeUndoToast, setActiveUndoToast] =
    useState<ActiveUndoToast | null>(null);
  const [showAllDoneCheck, setShowAllDoneCheck] = useState<boolean>(false);
  const [recentAddedTaskId, setRecentAddedTaskId] = useState<string | null>(
    null
  );
  const [externalChangedIds, setExternalChangedIds] = useState<string[]>([]);
  const [highlightedTaskIds, setHighlightedTaskIds] = useState<Set<string>>(
    () => new Set()
  );
  const [isNotchDragging, setIsNotchDragging] = useState<boolean>(false);
  const [wakeSecondsLeft, setWakeSecondsLeft] = useState<number | null>(null);
  const [updateStatus, setUpdateStatus] = useState<UpdateStatus>({
    status: "idle",
  });
  const [restartConfirmPending, setRestartConfirmPending] =
    useState<boolean>(false);
  const [toastMessage, setToastMessage] = useState<string | null>(null);
  const [isQuickCaptureOpen, setIsQuickCaptureOpen] = useState<boolean>(false);
  const [isCommandPaletteOpen, setIsCommandPaletteOpen] =
    useState<boolean>(false);
  const [isArranging, setIsArranging] = useState<boolean>(false);
  const [layoutVersion, setLayoutVersion] = useState<number>(0);
  const [qcText, setQcText] = useState<string>("");
  const [qcDismissedDateKey, setQcDismissedDateKey] = useState<string | null>(
    null
  );
  const [qcSubmitting, setQcSubmitting] = useState<boolean>(false);
  const [qcPrefillSeq, setQcPrefillSeq] = useState<number>(0);

  const morphPhaseRef = useRef<MorphPhase>("closed");
  const shouldPlayOpenMorphRef = useRef<boolean>(false);
  const isNotchLaunchingRef = useRef<boolean>(false);
  const notchLaunchFrameRef = useRef<number | null>(null);
  const commitActiveUndoToastRef = useRef<() => void>(() => {});
  const isQuickCaptureOpenRef = useRef<boolean>(false);
  isQuickCaptureOpenRef.current = isQuickCaptureOpen;
  const isCommandPaletteOpenRef = useRef<boolean>(false);
  isCommandPaletteOpenRef.current = isCommandPaletteOpen;
  const isArrangingRef = useRef<boolean>(false);
  isArrangingRef.current = isArranging;
  const activeCategoryRef = useRef<string>(activeCategory);
  activeCategoryRef.current = activeCategory;
  const arrangeSnapshotRef = useRef<ArrangeSessionSnapshot | null>(null);
  const arrangeResetDoneRef = useRef<boolean>(false);
  const layoutSaveSeqRef = useRef<number>(0);
  const exitArrangeModeRef = useRef<
    (options?: { showSessionUndo?: boolean }) => void
  >(() => {});
  const qcInputRef = useRef<HTMLInputElement | null>(null);
  const quickAddInputRef = useRef<HTMLTextAreaElement | null>(null);
  const panelMainRef = useRef<HTMLElement | null>(null);
  const notchButtonRef = useRef<HTMLButtonElement | null>(null);
  const externalChangedIdsRef = useRef<string[]>([]);
  const highlightTimerRef = useRef<number | null>(null);
  const isNotchDraggingRef = useRef<boolean>(false);
  const longPressTimerRef = useRef<number | null>(null);
  const notchPointerDownPosRef = useRef<{ x: number; y: number } | null>(null);
  const suppressNextNotchClickRef = useRef<boolean>(false);
  const openedAtRef = useRef<number>(0);
  const dragPointerIdRef = useRef<number | null>(null);
  const dragMoveInFlightRef = useRef<boolean>(false);
  const dragMoveQueuedRef = useRef<boolean>(false);
  const closeAnimTimerRef = useRef<number | null>(null);
  const activeCloseSeqRef = useRef<number | null>(null);
  const activeCloseReasonRef = useRef<ActiveCloseReason | null>(null);
  const cacheRef = useRef<AppCache | null>(null);
  const saveQueueRef = useRef<Promise<void>>(Promise.resolve());
  const isMountedRef = useRef<boolean>(true);
  const activeUndoToastRef = useRef<ActiveUndoToast | null>(null);
  const undoToastSeqRef = useRef<number>(0);
  const allDoneCheckTimerRef = useRef<number | null>(null);
  const hasOpenMenuRef = useRef<boolean>(false);
  const hasOpenQuickAddMenuRef = useRef<boolean>(false);
  const handleToggleStarTaskRef = useRef<(taskId: string) => void>(() => {});
  const undoTimerRef = useRef<number | null>(null);
  const recentAddedTimerRef = useRef<number | null>(null);
  const toastTimerRef = useRef<number | null>(null);
  const syncInFlightRef = useRef<boolean>(false);
  const activeSyncSourceRef = useRef<SyncSource | null>(null);
  const pendingSyncRef = useRef<SyncSource | null>(null);
  const powerPausedRef = useRef<boolean>(false);
  const autoRefreshTimerRef = useRef<number | null>(null);
  const reloginInFlightRef = useRef<boolean>(false);
  const clearCompletedInFlightRef = useRef<boolean>(false);
  const mouseLeaveTimerRef = useRef<number | null>(null);
  const autoPopupTimerRef = useRef<number | null>(null);
  const isSidebarHoveredRef = useRef<boolean>(false);
  const isPinnedRef = useRef<boolean>(false);
  const isFocusModeRef = useRef<boolean>(false);
  isFocusModeRef.current = isFocusMode;
  const lastSentPanelHeightRef = useRef<number | null>(null);
  const lastMeasuredOpenSeqRef = useRef<number>(0);
  const quickAddTextRef = useRef<string>("");
  quickAddTextRef.current = quickAddText;
  const editingDraftRef = useRef<EditingDraft | null>(null);
  editingDraftRef.current = editingDraft;
  const lastKeystrokeAtRef = useRef<number>(0);

  const showToast = useCallback((message: string) => {
    if (toastTimerRef.current !== null) {
      window.clearTimeout(toastTimerRef.current);
    }
    setToastMessage(message);
    toastTimerRef.current = window.setTimeout(() => {
      toastTimerRef.current = null;
      if (isMountedRef.current) {
        setToastMessage(null);
      }
    }, COPY_TOAST_MS);
  }, []);

  const triggerExternalHighlight = useCallback((ids: string[]) => {
    if (ids.length === 0) {
      return;
    }
    if (highlightTimerRef.current !== null) {
      window.clearTimeout(highlightTimerRef.current);
    }
    setHighlightedTaskIds(new Set(ids));
    highlightTimerRef.current = window.setTimeout(() => {
      highlightTimerRef.current = null;
      if (isMountedRef.current) {
        setHighlightedTaskIds(new Set());
      }
    }, EXTERNAL_HIGHLIGHT_MS);
  }, []);

  const cancelNotchLaunch = useCallback(() => {
    if (notchLaunchFrameRef.current !== null) {
      window.cancelAnimationFrame(notchLaunchFrameRef.current);
      notchLaunchFrameRef.current = null;
    }
    isNotchLaunchingRef.current = false;
    setIsNotchLaunching(false);
  }, []);

  const applyMorphEvent = useCallback(
    (event: MorphEvent) => {
      const prev = morphPhaseRef.current;
      const next = transitionMorphPhase(prev, event);
      const nextPlay = nextPlayOpenMorph(
        prev,
        next,
        shouldPlayOpenMorphRef.current
      );
      morphPhaseRef.current = next;
      shouldPlayOpenMorphRef.current = nextPlay;
      setMorphPhase(next);
      setShouldPlayOpenMorph(nextPlay);
      if (prev === "closed" && next === "open") {
        openedAtRef.current = Date.now();
        setPanelOpenSeq((seq) => seq + 1);
        if (externalChangedIdsRef.current.length > 0) {
          const pendingIds = externalChangedIdsRef.current;
          externalChangedIdsRef.current = [];
          setExternalChangedIds([]);
          triggerExternalHighlight(pendingIds);
        }
      } else if (prev !== "closed" && next === "closed") {
        // Commit undo toast and reset UI overlays only once collapse is confirmed, never on cancellable will-close.
        commitActiveUndoToastRef.current();
        hasOpenMenuRef.current = false;
        hasOpenQuickAddMenuRef.current = false;
        isCommandPaletteOpenRef.current = false;
        setIsCommandPaletteOpen(false);
        exitArrangeModeRef.current({ showSessionUndo: false });
        setCloseOverlaysSignal((n) => n + 1);
      }
    },
    [triggerExternalHighlight]
  );

  const clearCloseAnimTimer = useCallback(() => {
    if (closeAnimTimerRef.current !== null) {
      window.clearTimeout(closeAnimTimerRef.current);
      closeAnimTimerRef.current = null;
    }
  }, []);

  const finishRustAnimatedClose = useCallback(
    (seq: number) => {
      if (
        morphPhaseRef.current !== "closing" ||
        activeCloseSeqRef.current !== seq
      ) {
        return;
      }
      clearCloseAnimTimer();
      activeCloseSeqRef.current = null;
      activeCloseReasonRef.current = null;
      confirmAnimatedCollapse(seq)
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
    },
    [applyMorphEvent, clearCloseAnimTimer]
  );

  const finishLocalAnimatedClose = useCallback(() => {
    if (
      morphPhaseRef.current !== "closing" ||
      activeCloseSeqRef.current !== null
    ) {
      return;
    }
    clearCloseAnimTimer();
    activeCloseReasonRef.current = null;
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
  }, [applyMorphEvent, clearCloseAnimTimer]);

  const cancelClosingMorph = useCallback(() => {
    clearCloseAnimTimer();
    const pendingSeq = activeCloseSeqRef.current;
    activeCloseSeqRef.current = null;
    activeCloseReasonRef.current = null;
    if (pendingSeq !== null) {
      cancelAnimatedCollapse(pendingSeq).catch(() => {});
    }
    if (morphPhaseRef.current === "closing") {
      applyMorphEvent("cancelClosing");
    }
  }, [applyMorphEvent, clearCloseAnimTimer]);

  const requestAnimatedCollapse = useCallback(
    (reason: "mouse-leave" | "manual" = "manual") => {
      if (morphPhaseRef.current !== "open") {
        return;
      }
      commitActiveUndoToastRef.current();
      if (prefersReducedMotion()) {
        clearCloseAnimTimer();
        activeCloseSeqRef.current = null;
        activeCloseReasonRef.current = null;
        collapseSidebar().catch(() => {});
        return;
      }

      activeCloseSeqRef.current = null;
      activeCloseReasonRef.current = reason;
      // Shrink panel via CSS first so Win32 resize snaps only after morph finishes.
      applyMorphEvent("startClosing");
      clearCloseAnimTimer();
      // Fallback if animationend is throttled; tracks CLOSE_MORPH_DURATION_MS + 20ms margin.
      closeAnimTimerRef.current = window.setTimeout(() => {
        closeAnimTimerRef.current = null;
        finishLocalAnimatedClose();
      }, CLOSE_MORPH_DURATION_MS + 20);
    },
    [applyMorphEvent, clearCloseAnimTimer, finishLocalAnimatedClose]
  );

  const applyThemeMode = useCallback((mode: ThemeMode) => {
    setThemeModeState(mode);
    writeThemeHint(mode);
    if (cacheRef.current && cacheRef.current.themeMode !== mode) {
      const updated = { ...cacheRef.current, themeMode: mode };
      cacheRef.current = updated;
      setCache(updated);
    }
  }, []);

  const applyCache = useCallback(
    (next: AppCache) => {
      cacheRef.current = next;
      setCache(next);
      if (next.themeMode !== undefined) {
        const nextTheme = normalizeThemeMode(next.themeMode);
        setThemeModeState(nextTheme);
        writeThemeHint(nextTheme);
      }
      if (
        editingDraftRef.current &&
        !next.tasks.some((t) => t.id === editingDraftRef.current?.taskId)
      ) {
        editingDraftRef.current = null;
        setEditingDraft(null);
        showToast("Item yang diedit sudah dihapus");
      }
      setActiveCategory((prev) => {
        if (prev === "all" || prev === "completed") {
          return prev;
        }
        return next.projects.some((p) => p.id === prev) ? prev : "all";
      });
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
    },
    [showToast]
  );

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

      if (
        syncInFlightRef.current ||
        activeUndoToastRef.current !== null ||
        editingDraftRef.current !== null ||
        isArrangingRef.current
      ) {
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
          if (
            activeUndoToastRef.current !== null ||
            editingDraftRef.current !== null ||
            isArrangingRef.current
          ) {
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
            const prevSnapshot = cacheRef.current;
            const layoutSeqBeforeSync = layoutSaveSeqRef.current;
            const updated = await syncNow();
            if (!isMountedRef.current) {
              return;
            }
            if (
              prevSnapshot &&
              (prevSnapshot.lastSyncedAt !== null ||
                prevSnapshot.tasks.length > 0)
            ) {
              const remainingTempIds = new Set<string>();
              for (const op of updated.offlineQueue) {
                if (op.type === "createTask") {
                  remainingTempIds.add(op.tempId);
                }
              }
              for (const failed of updated.failedOps ?? []) {
                if (failed.op.type === "createTask") {
                  remainingTempIds.add(failed.op.tempId);
                }
              }
              const flushedCreates = prevSnapshot.offlineQueue
                .filter(
                  (op) =>
                    op.type === "createTask" && !remainingTempIds.has(op.tempId)
                )
                .map((op) => {
                  if (op.type !== "createTask") {
                    return op;
                  }
                  const localTask = prevSnapshot.tasks.find(
                    (t) => t.id === op.tempId
                  );
                  return localTask
                    ? { ...op, projectId: localTask.projectId }
                    : op;
                });
              const changed = detectExternalTaskChanges(
                prevSnapshot.tasks,
                updated.tasks,
                flushedCreates
              );
              const layoutChanged =
                changed.length > 0 ||
                didExternalLayoutChange(prevSnapshot.tasks, updated.tasks);
              if (changed.length > 0) {
                if (morphPhaseRef.current === "open") {
                  triggerExternalHighlight(changed);
                } else {
                  const merged = Array.from(
                    new Set([...externalChangedIdsRef.current, ...changed])
                  );
                  externalChangedIdsRef.current = merged;
                  setExternalChangedIds(merged);
                }
              }
              if (layoutChanged && morphPhaseRef.current === "open") {
                setExternalSyncSeq((seq) => seq + 1);
              }
            }
            const latestBeforeApply = cacheRef.current;
            const cacheToApply =
              layoutSaveSeqRef.current !== layoutSeqBeforeSync &&
              latestBeforeApply
                ? {
                    ...updated,
                    cardLayouts: latestBeforeApply.cardLayouts,
                    allTabOrder: latestBeforeApply.allTabOrder,
                  }
                : updated;
            applyCache(cacheToApply);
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
    [applyCache, triggerExternalHighlight]
  );

  const flushPendingSync = useCallback(() => {
    const queued = pendingSyncRef.current;
    if (
      queued &&
      activeUndoToastRef.current === null &&
      editingDraftRef.current === null &&
      !isArrangingRef.current &&
      isMountedRef.current
    ) {
      pendingSyncRef.current = null;
      void runSync(queued);
    }
  }, [runSync]);

  const flushPendingSyncRef = useRef(flushPendingSync);
  flushPendingSyncRef.current = flushPendingSync;

  const handleEditingDraftChange = useCallback(
    (next: EditingDraft | null) => {
      const wasEditing = editingDraftRef.current !== null;
      editingDraftRef.current = next;
      setEditingDraft(next);
      if (wasEditing && next === null) {
        flushPendingSync();
      }
    },
    [flushPendingSync]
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

  const handleRetryFailedOps = useCallback(async () => {
    if (syncInFlightRef.current || reloginInFlightRef.current) {
      return;
    }
    syncInFlightRef.current = true;
    setIsSyncing(true);
    setErrorMessage(null);
    try {
      const updated = await retryFailedOps();
      if (!isMountedRef.current) {
        return;
      }
      applyCache(updated);
      setIsOffline(false);
      showToast(
        (updated.failedOps?.length ?? 0) === 0
          ? "Perubahan berhasil disinkronkan"
          : "Sebagian perubahan masih gagal"
      );
    } catch (err) {
      if (!isMountedRef.current) {
        return;
      }
      loadCache().then(applyCache).catch(() => {});
      handleApiError("Gagal mencoba ulang perubahan", err);
    } finally {
      syncInFlightRef.current = false;
      if (isMountedRef.current) {
        setIsSyncing(false);
      }
    }
  }, [applyCache, handleApiError, showToast]);

  const handleDiscardFailedOps = useCallback(async () => {
    if (syncInFlightRef.current || reloginInFlightRef.current) {
      return;
    }
    setErrorMessage(null);
    try {
      const updated = await discardFailedOps();
      if (!isMountedRef.current) {
        return;
      }
      applyCache(updated);
      showToast("Perubahan gagal dibuang");
      if (
        shouldRunSync("background", {
          powerPaused: powerPausedRef.current,
          isOnline: navigator.onLine,
          authExpired: updated.authExpired,
        })
      ) {
        void runSync("background");
      }
    } catch (err) {
      if (isMountedRef.current) {
        setErrorMessage(`Gagal membuang perubahan: ${String(err)}`);
      }
    }
  }, [applyCache, runSync, showToast]);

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

  const highlightRecentTask = useCallback((taskId: string) => {
    if (recentAddedTimerRef.current !== null) {
      window.clearTimeout(recentAddedTimerRef.current);
    }
    setRecentAddedTaskId(taskId);
    recentAddedTimerRef.current = window.setTimeout(() => {
      recentAddedTimerRef.current = null;
      if (isMountedRef.current) {
        setRecentAddedTaskId(null);
      }
    }, RECENT_ADD_HIGHLIGHT_MS);
  }, []);

  const applyWriteResult = useCallback(
    (
      result: { cache: AppCache; queuedOffline: boolean },
      options?: { skipOnlineReset?: boolean }
    ) => {
      applyCache(result.cache);
      if (result.queuedOffline) {
        setIsOffline(true);
        setErrorMessage(null);
      } else if (!result.cache.authExpired && !options?.skipOnlineReset) {
        setIsOffline(false);
      }
    },
    [applyCache]
  );

  const handleAddNote = useCallback(
    async (
      projectId: string,
      rawText: string,
      options?: QuickAddSubmitOptions
    ): Promise<boolean> => {
      const { title, notes, subtasks } = parseNoteQuickAdd(rawText);
      if (!cacheRef.current || !title) {
        return false;
      }
      const prevTaskIds = new Set(cacheRef.current.tasks.map((t) => t.id));
      setErrorMessage(null);
      try {
        const result = await createTask(
          projectId,
          title,
          null,
          notes || null,
          null
        );
        const addedTask = [...result.cache.tasks]
          .reverse()
          .find((t) => !prevTaskIds.has(t.id));
        if (addedTask) {
          highlightRecentTask(addedTask.id);
        }
        applyWriteResult(result);

        if (addedTask && subtasks.length > 0) {
          for (const subTitle of subtasks) {
            const subRes = await createTask(
              projectId,
              subTitle,
              null,
              null,
              addedTask.id
            );
            applyWriteResult(subRes);
          }
        }
        if (addedTask && options?.starred) {
          handleToggleStarTaskRef.current(addedTask.id);
        }
        return true;
      } catch (err) {
        handleApiError("Gagal menyimpan catatan baru", err);
        return false;
      }
    },
    [applyWriteResult, handleApiError, highlightRecentTask]
  );

  const handleAddTodo = useCallback(
    async (
      projectId: string,
      rawText: string,
      dueDate?: string,
      options?: QuickAddSubmitOptions
    ): Promise<boolean> => {
      const { title, subtasks } = parseTodoQuickAdd(rawText);
      if (!cacheRef.current || !title) {
        return false;
      }
      const prevTaskIds = new Set(cacheRef.current.tasks.map((t) => t.id));
      setErrorMessage(null);
      try {
        const parentRes = await createTask(
          projectId,
          title,
          dueDate ?? getLocalDateString(0),
          null,
          null
        );
        const createdParent = [...parentRes.cache.tasks]
          .reverse()
          .find((t) => !prevTaskIds.has(t.id));
        if (createdParent) {
          highlightRecentTask(createdParent.id);
        }
        applyWriteResult(parentRes);

        if (createdParent && subtasks.length > 0) {
          for (const subTitle of subtasks) {
            const subRes = await createTask(
              projectId,
              subTitle,
              null,
              null,
              createdParent.id
            );
            applyWriteResult(subRes);
          }
        }
        if (createdParent && options?.starred) {
          handleToggleStarTaskRef.current(createdParent.id);
        }
        return true;
      } catch (err) {
        handleApiError("Gagal menyimpan tugas baru", err);
        return false;
      }
    },
    [applyWriteResult, handleApiError, highlightRecentTask]
  );

  const handleCreateSubtask = useCallback(
    async (
      projectId: string,
      parentTaskId: string,
      rawTitle: string
    ): Promise<boolean> => {
      const title = rawTitle.trim();
      if (!cacheRef.current || !title) {
        return false;
      }
      setErrorMessage(null);
      try {
        const result = await createTask(
          projectId,
          title,
          null,
          null,
          parentTaskId
        );
        applyWriteResult(result);
        return true;
      } catch (err) {
        handleApiError("Gagal menambah subtask", err);
        return false;
      }
    },
    [applyWriteResult, handleApiError]
  );

  const handleCycleTargetProject = useCallback(() => {
    const projects = cacheRef.current?.projects ?? [];
    if (projects.length <= 1) {
      return;
    }
    setSelectedProjectId((prev) => {
      const idx = projects.findIndex((p) => p.id === prev);
      const nextIdx = idx >= 0 ? (idx + 1) % projects.length : 0;
      return projects[nextIdx].id;
    });
  }, []);

  const commitActiveUndoToast = useCallback(
    (options?: { skipFlush?: boolean }) => {
      if (undoTimerRef.current !== null) {
        window.clearTimeout(undoTimerRef.current);
        undoTimerRef.current = null;
      }
      const current = activeUndoToastRef.current;
      if (!current) {
        return;
      }
      activeUndoToastRef.current = null;
      if (isMountedRef.current) {
        setActiveUndoToast(null);
      }
      if (current.onCommit) {
        current.onCommit();
      }
      if (!current.deferredTask && !options?.skipFlush) {
        flushPendingSync();
      }
    },
    [flushPendingSync]
  );

  commitActiveUndoToastRef.current = commitActiveUndoToast;

  const pushUndoToast = useCallback(
    (next: Omit<ActiveUndoToast, "id">) => {
      const panelOpen = morphPhaseRef.current === "open";
      commitActiveUndoToast({ skipFlush: panelOpen });
      if (!panelOpen) {
        next.onCommit?.();
        return;
      }
      if (toastTimerRef.current !== null) {
        window.clearTimeout(toastTimerRef.current);
        toastTimerRef.current = null;
      }
      setToastMessage(null);
      const toast: ActiveUndoToast = {
        ...next,
        id: undoToastSeqRef.current + 1,
      };
      undoToastSeqRef.current = toast.id;
      activeUndoToastRef.current = toast;
      setActiveUndoToast(toast);
      undoTimerRef.current = window.setTimeout(() => {
        commitActiveUndoToast();
      }, UNDO_TOAST_MS);
    },
    [commitActiveUndoToast]
  );

  const handleUndoToastClick = useCallback(async () => {
    if (undoTimerRef.current !== null) {
      window.clearTimeout(undoTimerRef.current);
      undoTimerRef.current = null;
    }
    const current = activeUndoToastRef.current;
    if (!current) {
      return;
    }
    activeUndoToastRef.current = null;
    setActiveUndoToast(null);
    await current.onUndo();
    flushPendingSync();
  }, [flushPendingSync]);

  const triggerAllDoneCheck = useCallback(() => {
    if (isFocusModeRef.current || prefersReducedMotion()) {
      return;
    }
    if (allDoneCheckTimerRef.current !== null) {
      window.clearTimeout(allDoneCheckTimerRef.current);
    }
    setShowAllDoneCheck(true);
    allDoneCheckTimerRef.current = window.setTimeout(() => {
      allDoneCheckTimerRef.current = null;
      if (isMountedRef.current) {
        setShowAllDoneCheck(false);
      }
    }, ALL_DONE_CHECK_MS);
  }, []);

  const commitCompleteTask = useCallback(
    (task: TaskItem) => {
      const wasPendingOfflineCreate =
        cacheRef.current?.offlineQueue.some(
          (op) => op.type === "createTask" && op.tempId === task.id
        ) ?? false;
      setErrorMessage(null);
      void completeTask(task.projectId, task.id)
        .then((result) => {
          if (!isMountedRef.current) {
            return;
          }
          applyWriteResult(result, {
            skipOnlineReset: wasPendingOfflineCreate,
          });
        })
        .catch((err) => {
          if (!isMountedRef.current) {
            return;
          }
          loadCache().then(applyCache).catch(() => {});
          handleApiError("Gagal menandai tugas selesai", err);
        })
        .finally(() => {
          flushPendingSync();
        });
    },
    [applyCache, applyWriteResult, flushPendingSync, handleApiError]
  );

  const handleCompleteTask = useCallback(
    (taskId: string) => {
      const current = cacheRef.current;
      const task = current?.tasks.find((t) => t.id === taskId);
      if (!task || !current) {
        return;
      }

      if (activeCategory !== "completed") {
        const prevToast = activeUndoToastRef.current;
        const allIds = new Set(current.tasks.map((t) => t.id));
        const activeInView = current.tasks.filter((t) => {
          if (t.completed) {
            return false;
          }
          if (t.parentId && allIds.has(t.parentId)) {
            return false;
          }
          if (
            prevToast?.deferredTask &&
            (prevToast.kind === "complete" || prevToast.kind === "delete") &&
            (t.id === prevToast.deferredTask.id ||
              (prevToast.kind === "delete" &&
                t.parentId === prevToast.deferredTask.id))
          ) {
            return false;
          }
          return activeCategory === "all" || t.projectId === activeCategory;
        });
        if (
          activeInView.length === 1 &&
          activeInView[0].id === task.id
        ) {
          triggerAllDoneCheck();
        }
      }

      const completedAt = new Date().toISOString();
      pushUndoToast({
        kind: "complete",
        label: "Tugas selesai",
        deferredTask: task,
        deferredCompletedAt: completedAt,
        onCommit: () => commitCompleteTask(task),
        onUndo: () => {},
      });
    },
    [activeCategory, commitCompleteTask, pushUndoToast, triggerAllDoneCheck]
  );

  const handleUncompleteTask = useCallback(
    async (taskId: string) => {
      if (
        activeUndoToastRef.current?.kind === "complete" &&
        activeUndoToastRef.current.deferredTask?.id === taskId
      ) {
        await handleUndoToastClick();
        return;
      }
      const current = cacheRef.current;
      const task = current?.tasks.find((t) => t.id === taskId);
      if (!task) {
        return;
      }
      setErrorMessage(null);
      try {
        const result = await uncompleteTask(task.projectId, taskId);
        applyWriteResult(result);
      } catch (err) {
        handleApiError("Gagal mengembalikan tugas", err);
      }
    },
    [applyWriteResult, handleApiError, handleUndoToastClick]
  );

  const handleToggleSubtask = useCallback(
    async (subtask: TaskItem) => {
      const wasPendingOfflineCreate =
        !subtask.completed &&
        (cacheRef.current?.offlineQueue.some(
          (op) => op.type === "createTask" && op.tempId === subtask.id
        ) ??
          false);
      setErrorMessage(null);
      try {
        const result = subtask.completed
          ? await uncompleteTask(subtask.projectId, subtask.id)
          : await completeTask(subtask.projectId, subtask.id);
        applyWriteResult(result, { skipOnlineReset: wasPendingOfflineCreate });
      } catch (err) {
        handleApiError("Gagal memperbarui subtask", err);
      }
    },
    [applyWriteResult, handleApiError]
  );

  const handleUpdateTask = useCallback(
    async (
      projectId: string,
      taskId: string,
      patch: UpdateTaskPatch,
      options?: {
        skipUndoToast?: boolean;
        undoKind?: "edit" | "snooze";
        undoLabel?: string;
      }
    ): Promise<boolean> => {
      if (!options?.skipUndoToast) {
        commitActiveUndoToast();
      }
      const prevTask =
        cacheRef.current?.tasks.find((t) => t.id === taskId) ?? null;
      setErrorMessage(null);
      try {
        const result = await updateTask(projectId, taskId, patch);
        const wasPendingOfflineCreate =
          cacheRef.current?.offlineQueue.some(
            (op) => op.type === "createTask" && op.tempId === taskId
          ) ?? false;
        applyWriteResult(result, { skipOnlineReset: wasPendingOfflineCreate });

        if (!options?.skipUndoToast && prevTask) {
          const revertPatch: UpdateTaskPatch = {};
          if (patch.title !== undefined) {
            revertPatch.title = prevTask.title;
          }
          if (patch.notes !== undefined) {
            revertPatch.notes = prevTask.notes ?? "";
          }
          if (patch.due !== undefined) {
            revertPatch.due = prevTask.dueDate;
          }
          pushUndoToast({
            kind: options?.undoKind ?? "edit",
            label: options?.undoLabel ?? "Perubahan disimpan",
            onUndo: () => {
              void handleUpdateTask(projectId, taskId, revertPatch, {
                skipUndoToast: true,
              });
            },
          });
        }
        return true;
      } catch (err) {
        if (isNotFoundError(err)) {
          loadCache().then(applyCache).catch(() => {});
          showToast("Item sudah dihapus di Google Tasks");
          return false;
        }
        handleApiError("Gagal memperbarui item", err);
        return false;
      } finally {
        flushPendingSync();
      }
    },
    [
      applyCache,
      applyWriteResult,
      commitActiveUndoToast,
      flushPendingSync,
      handleApiError,
      pushUndoToast,
      showToast,
    ]
  );

  const handleSnoozeTask = useCallback(
    async (task: TaskItem, choice: SnoozeChoice) => {
      const due = computeSnoozeDueDate(choice);
      const labels: Record<SnoozeChoice, string> = {
        today: "Dijadwalkan hari ini",
        tomorrow: "Dijadwalkan besok",
        "next-monday": "Dijadwalkan Senin depan",
        "next-week": "Dijadwalkan +1 minggu",
        none: "Tanggal dihapus",
      };
      return handleUpdateTask(
        task.projectId,
        task.id,
        { due },
        { undoKind: "snooze", undoLabel: labels[choice] }
      );
    },
    [handleUpdateTask]
  );

  const handleSetTaskDueDate = useCallback(
    async (task: TaskItem, dueDate: string | null) => {
      const undoLabel = formatPickedDateToastLabel(
        dueDate,
        getLocalDateString(0),
        getLocalDateString(1)
      );
      return handleUpdateTask(
        task.projectId,
        task.id,
        { due: dueDate },
        { undoKind: "snooze", undoLabel }
      );
    },
    [handleUpdateTask]
  );

  const handleMoveTask = useCallback(
    async (
      task: TaskItem,
      destinationProjectId: string | null,
      previousTaskId: string | null,
      options?: { skipUndoToast?: boolean }
    ): Promise<boolean> => {
      const current = cacheRef.current;
      if (!current) {
        return false;
      }
      const normalizedDest =
        destinationProjectId && destinationProjectId !== task.projectId
          ? destinationProjectId
          : null;
      const prevLocation = {
        projectId: task.projectId,
        previousTaskId: getTaskCurrentPreviousId(
          visibleTasksRef.current,
          task.id
        ),
      };
      if (
        normalizedDest === null &&
        previousTaskId === prevLocation.previousTaskId
      ) {
        return false;
      }
      if (!options?.skipUndoToast) {
        commitActiveUndoToastRef.current();
      }

      const latestBeforeMove = cacheRef.current ?? current;
      const prevTaskIds = new Set(latestBeforeMove.tasks.map((t) => t.id));
      const optimisticTasks = applyMoveTaskToList(
        latestBeforeMove.tasks,
        task.id,
        normalizedDest,
        previousTaskId
      );
      applyCache({ ...latestBeforeMove, tasks: optimisticTasks });
      setErrorMessage(null);

      const wasLocalOnlyQueue =
        latestBeforeMove.offlineQueue.some(
          (op) =>
            (op.type === "createTask" &&
              (op.tempId === task.id || op.tempId === previousTaskId)) ||
            (op.type === "moveTask" &&
              (op.taskId === task.id || op.taskId === previousTaskId))
        ) ||
        (latestBeforeMove.failedOps ?? []).some(
          (item) =>
            item.op.type === "createTask" && item.op.tempId === task.id
        );

      try {
        const result = await moveTask(
          task.projectId,
          task.id,
          normalizedDest,
          previousTaskId
        );
        if (!isMountedRef.current) {
          return true;
        }
        applyWriteResult(result, { skipOnlineReset: wasLocalOnlyQueue });
        if (result.queuedOffline && wasLocalOnlyQueue && navigator.onLine) {
          setIsOffline(false);
        }

        if (!options?.skipUndoToast) {
          const targetProjectAfterMove = normalizedDest ?? task.projectId;
          const revertDest =
            normalizedDest !== null ? prevLocation.projectId : null;
          const movedTaskAfter =
            result.cache.tasks.find((t) => t.id === task.id) ??
            result.cache.tasks.find(
              (t) =>
                !prevTaskIds.has(t.id) &&
                t.projectId === targetProjectAfterMove
            ) ?? {
              ...task,
              projectId: targetProjectAfterMove,
            };
          const undoLabel =
            normalizedDest !== null ? "Tugas dipindahkan" : "Urutan diubah";
          pushUndoToast({
            kind: "move",
            label: undoLabel,
            onUndo: () => {
              void handleMoveTask(
                movedTaskAfter,
                revertDest,
                prevLocation.previousTaskId,
                { skipUndoToast: true }
              );
            },
          });
        }
        return true;
      } catch (err) {
        if (!isMountedRef.current) {
          return false;
        }
        loadCache().then(applyCache).catch(() => {});
        if (isNotFoundError(err)) {
          showToast("Item sudah dihapus di Google Tasks");
          return false;
        }
        handleApiError("Gagal memindahkan tugas", err);
        return false;
      } finally {
        if (options?.skipUndoToast || activeUndoToastRef.current === null) {
          flushPendingSync();
        }
      }
    },
    [
      applyCache,
      applyWriteResult,
      flushPendingSync,
      handleApiError,
      pushUndoToast,
      showToast,
    ]
  );

  const handleOpenExternalUrl = useCallback(
    (url: string) => {
      openExternalUrl(url).catch(() => {
        showToast("Gagal membuka tautan");
      });
    },
    [showToast]
  );

  const handleRevealFilePath = useCallback(
    (path: string) => {
      revealFileInExplorer(path).catch(() => {
        showToast("Path tidak ditemukan di Explorer");
      });
    },
    [showToast]
  );

  const handleClearCompleted = useCallback(async () => {
    if (clearCompletedInFlightRef.current) {
      return;
    }
    const current = cacheRef.current;
    if (!current) {
      return;
    }
    const allIds = new Set(current.tasks.map((t) => t.id));
    const completedTopLevel = current.tasks.filter(
      (t) => t.completed && (!t.parentId || !allIds.has(t.parentId))
    );
    if (completedTopLevel.length === 0) {
      return;
    }
    clearCompletedInFlightRef.current = true;
    setErrorMessage(null);
    let failed = false;
    let lastResult: { cache: AppCache; queuedOffline: boolean } | null = null;
    let anyQueuedOffline = false;
    let allPendingOfflineCreate = true;
    try {
      for (const item of completedTopLevel) {
        const wasPendingOfflineCreate =
          cacheRef.current?.offlineQueue.some(
            (op) => op.type === "createTask" && op.tempId === item.id
          ) ?? false;
        if (!wasPendingOfflineCreate) {
          allPendingOfflineCreate = false;
        }
        try {
          const result = await deleteTask(item.projectId, item.id);
          lastResult = result;
          if (result.queuedOffline) {
            anyQueuedOffline = true;
          }
        } catch (err) {
          failed = true;
          handleApiError("Gagal membersihkan item selesai", err);
          break;
        }
      }
      if (lastResult && isMountedRef.current) {
        applyWriteResult(
          { cache: lastResult.cache, queuedOffline: anyQueuedOffline },
          { skipOnlineReset: allPendingOfflineCreate }
        );
        if (!failed) {
          showToast("Semua item selesai dihapus");
        }
      }
    } finally {
      clearCompletedInFlightRef.current = false;
    }
  }, [applyWriteResult, handleApiError, showToast]);

  const commitDeleteTask = useCallback(
    (pending: TaskItem) => {
      if (isMountedRef.current && cacheRef.current) {
        applyCache({
          ...cacheRef.current,
          tasks: cacheRef.current.tasks.filter(
            (t) => t.id !== pending.id && t.parentId !== pending.id
          ),
        });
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
    },
    [applyCache, flushPendingSync, handleApiError]
  );

  const handleRequestDeleteTask = useCallback(
    (task: TaskItem) => {
      pushUndoToast({
        kind: "delete",
        label: "Item dihapus",
        deferredTask: task,
        onCommit: () => commitDeleteTask(task),
        onUndo: () => {},
      });
    },
    [commitDeleteTask, pushUndoToast]
  );

  const handleDeleteSubtask = useCallback(
    (subtask: TaskItem) => {
      pushUndoToast({
        kind: "delete",
        label: "Subtask dihapus",
        deferredTask: subtask,
        onCommit: () => commitDeleteTask(subtask),
        onUndo: () => {},
      });
    },
    [commitDeleteTask, pushUndoToast]
  );

  const enqueueLayoutSave = useCallback(
    (runIpc: () => Promise<AppCache>, errorPrefix: string): Promise<void> => {
      const seq = layoutSaveSeqRef.current + 1;
      layoutSaveSeqRef.current = seq;
      const run = saveQueueRef.current
        .catch(() => {})
        .then(async () => {
          const updated = await runIpc();
          if (isMountedRef.current && layoutSaveSeqRef.current === seq) {
            const latest = cacheRef.current;
            applyCache(
              latest
                ? {
                    ...latest,
                    cardLayouts: updated.cardLayouts,
                    allTabOrder: updated.allTabOrder,
                  }
                : updated
            );
          }
        });
      saveQueueRef.current = run.catch(() => {});
      return run.catch((err) => {
        if (isMountedRef.current) {
          setErrorMessage(`${errorPrefix}: ${String(err)}`);
          loadCache().then(applyCache).catch(() => {});
        }
      });
    },
    [applyCache]
  );

  const restoreTabLayoutSnapshot = useCallback(
    async (snapshot: ArrangeSessionSnapshot) => {
      const prev = cacheRef.current;
      if (!prev) {
        return;
      }
      const nextCardLayouts = { ...(prev.cardLayouts ?? {}) };
      if (Object.keys(snapshot.cardLayouts).length === 0) {
        delete nextCardLayouts[snapshot.tabKey];
      } else {
        nextCardLayouts[snapshot.tabKey] = cloneTabCardLayouts(
          snapshot.cardLayouts
        );
      }
      const nextAllTabOrder =
        snapshot.tabKey === "all" ? [...snapshot.allTabOrder] : prev.allTabOrder;
      applyCache({
        ...prev,
        cardLayouts: nextCardLayouts,
        allTabOrder: nextAllTabOrder,
      });
      setLayoutVersion((v) => v + 1);

      await enqueueLayoutSave(
        () =>
          setBentoLayoutState({
            tabKey: snapshot.tabKey,
            cardLayouts: cloneTabCardLayouts(snapshot.cardLayouts),
            allTabOrder:
              snapshot.tabKey === "all" ? [...snapshot.allTabOrder] : null,
          }),
        "Gagal memulihkan layout"
      );
    },
    [applyCache, enqueueLayoutSave]
  );

  const exitArrangeMode = useCallback(
    (options?: { showSessionUndo?: boolean }) => {
      if (!isArrangingRef.current) {
        return;
      }
      const snapshot = arrangeSnapshotRef.current;
      const resetDone = arrangeResetDoneRef.current;
      arrangeSnapshotRef.current = null;
      arrangeResetDoneRef.current = false;
      isArrangingRef.current = false;
      setIsArranging(false);

      if (
        options?.showSessionUndo !== false &&
        snapshot &&
        !resetDone &&
        didTabLayoutChange(snapshot, cacheRef.current)
      ) {
        pushUndoToast({
          kind: "layout",
          label: "Layout diperbarui",
          onUndo: () => restoreTabLayoutSnapshot(snapshot),
        });
      }
      flushPendingSync();
    },
    [flushPendingSync, pushUndoToast, restoreTabLayoutSnapshot]
  );

  exitArrangeModeRef.current = exitArrangeMode;

  const enterArrangeMode = useCallback(() => {
    const tabKey = activeCategoryRef.current;
    if (tabKey === "completed") {
      showToast("Mode Atur tidak tersedia di Completed");
      return;
    }
    const draft = editingDraftRef.current;
    if (draft !== null) {
      if (draft.text.trim().length > 0) {
        showToast("Selesaikan edit dulu");
        return;
      }
      handleEditingDraftChange(null);
    }
    commitActiveUndoToast();
    setCloseOverlaysSignal((n) => n + 1);

    const current = cacheRef.current;
    arrangeSnapshotRef.current = {
      tabKey,
      cardLayouts: cloneTabCardLayouts(current?.cardLayouts?.[tabKey]),
      allTabOrder: [...(current?.allTabOrder ?? [])],
    };
    arrangeResetDoneRef.current = false;
    isArrangingRef.current = true;
    setIsArranging(true);
  }, [commitActiveUndoToast, handleEditingDraftChange, showToast]);

  const handleToggleArrangeMode = useCallback(() => {
    if (isArrangingRef.current) {
      exitArrangeMode({ showSessionUndo: true });
    } else {
      enterArrangeMode();
    }
  }, [enterArrangeMode, exitArrangeMode]);

  const handleSetCardLayout = useCallback(
    (tabKey: string, taskId: string, layout: CardLayout | null) => {
      const prev = cacheRef.current;
      if (!prev || tabKey === "completed") {
        return;
      }
      const nextCardLayouts = { ...(prev.cardLayouts ?? {}) };
      const tabMap = cloneTabCardLayouts(nextCardLayouts[tabKey]);
      if (layout) {
        tabMap[taskId] = { colSpan: layout.colSpan, rowSpan: layout.rowSpan };
        nextCardLayouts[tabKey] = tabMap;
      } else {
        delete tabMap[taskId];
        if (Object.keys(tabMap).length === 0) {
          delete nextCardLayouts[tabKey];
        } else {
          nextCardLayouts[tabKey] = tabMap;
        }
      }
      applyCache({ ...prev, cardLayouts: nextCardLayouts });
      if (isArrangingRef.current) {
        arrangeResetDoneRef.current = false;
      }
      setLayoutVersion((v) => v + 1);

      void enqueueLayoutSave(
        () => setCardLayout(tabKey, taskId, layout),
        "Gagal menyimpan ukuran kartu"
      );
    },
    [applyCache, enqueueLayoutSave]
  );

  const persistAllTabOrder = useCallback(
    (nextOrder: string[], errorPrefix = "Gagal menyimpan urutan tab Semua") => {
      const prev = cacheRef.current;
      if (!prev) {
        return Promise.resolve();
      }
      applyCache({ ...prev, allTabOrder: [...nextOrder] });
      if (isArrangingRef.current) {
        arrangeResetDoneRef.current = false;
      }
      setLayoutVersion((v) => v + 1);

      return enqueueLayoutSave(
        () => setBentoLayoutState({ allTabOrder: [...nextOrder] }),
        errorPrefix
      );
    },
    [applyCache, enqueueLayoutSave]
  );

  const handleReorderAllTab = useCallback(
    (nextOrder: string[], opts: { withUndoToast: boolean }) => {
      const prev = cacheRef.current;
      if (!prev) {
        return;
      }
      const previousAllTabOrder = [...(prev.allTabOrder ?? [])];
      if (opts.withUndoToast) {
        commitActiveUndoToastRef.current();
      }
      void persistAllTabOrder(nextOrder);
      if (opts.withUndoToast) {
        pushUndoToast({
          kind: "layout",
          label: "Urutan diubah",
          onUndo: () =>
            persistAllTabOrder(
              previousAllTabOrder,
              "Gagal memulihkan urutan tab Semua"
            ),
        });
      }
    },
    [persistAllTabOrder, pushUndoToast]
  );

  const handleResetTabLayout = useCallback(() => {
    const tabKey = activeCategoryRef.current;
    const prev = cacheRef.current;
    if (!prev || tabKey === "completed") {
      return;
    }
    const preResetSnapshot: ArrangeSessionSnapshot = {
      tabKey,
      cardLayouts: cloneTabCardLayouts(prev.cardLayouts?.[tabKey]),
      allTabOrder: [...(prev.allTabOrder ?? [])],
    };
    const nextCardLayouts = { ...(prev.cardLayouts ?? {}) };
    delete nextCardLayouts[tabKey];
    const nextAllTabOrder = tabKey === "all" ? [] : prev.allTabOrder;
    const resetAllTabOrder =
      tabKey === "all" ? [] : [...(prev.allTabOrder ?? [])];

    applyCache({
      ...prev,
      cardLayouts: nextCardLayouts,
      allTabOrder: nextAllTabOrder,
    });
    setLayoutVersion((v) => v + 1);
    arrangeResetDoneRef.current = true;

    void enqueueLayoutSave(
      () =>
        setBentoLayoutState({
          tabKey,
          cardLayouts: {},
          allTabOrder: tabKey === "all" ? [] : null,
        }),
      "Gagal mereset layout"
    );

    pushUndoToast({
      kind: "layout",
      label: "Layout direset",
      onCommit: () => {
        if (isArrangingRef.current && arrangeResetDoneRef.current) {
          arrangeSnapshotRef.current = {
            tabKey,
            cardLayouts: {},
            allTabOrder: resetAllTabOrder,
          };
        }
      },
      onUndo: () => {
        arrangeResetDoneRef.current = false;
        return restoreTabLayoutSnapshot(preResetSnapshot);
      },
    });
  }, [applyCache, enqueueLayoutSave, pushUndoToast, restoreTabLayoutSnapshot]);

  useEffect(() => {
    if (activeCategory === "completed" && isArrangingRef.current) {
      exitArrangeMode({ showSessionUndo: true });
    }
  }, [activeCategory, exitArrangeMode]);

  const handleSelectCategory = useCallback(
    (categoryId: string) => {
      if (isArrangingRef.current && categoryId !== activeCategoryRef.current) {
        exitArrangeMode({ showSessionUndo: true });
      }
      setActiveCategory(categoryId);
      if (categoryId !== "all" && categoryId !== "completed") {
        setSelectedProjectId(categoryId);
      }
    },
    [exitArrangeMode]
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
          if (isMountedRef.current) {
            const latest = cacheRef.current;
            applyCache(
              latest
                ? { ...latest, projectColors: updated.projectColors }
                : updated
            );
          }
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

  const handleCreateProject = useCallback(
    async (title: string): Promise<boolean> => {
      setErrorMessage(null);
      const prevIds = new Set(
        (cacheRef.current?.projects ?? []).map((project) => project.id)
      );
      const layoutSeqBeforeCreate = layoutSaveSeqRef.current;
      try {
        const updated = await createProject(title);
        if (!isMountedRef.current) {
          return true;
        }
        const latestBeforeApply = cacheRef.current;
        const cacheToApply =
          layoutSaveSeqRef.current !== layoutSeqBeforeCreate &&
          latestBeforeApply
            ? {
                ...updated,
                cardLayouts: latestBeforeApply.cardLayouts,
                allTabOrder: latestBeforeApply.allTabOrder,
              }
            : updated;
        applyCache(cacheToApply);
        setIsOffline(false);
        const created =
          updated.projects.find((project) => !prevIds.has(project.id)) ??
          updated.projects[updated.projects.length - 1];
        if (created) {
          handleSelectCategory(created.id);
        }
        showToast("Kategori dibuat");
        flushPendingSync();
        return true;
      } catch (err) {
        if (isMountedRef.current) {
          handleApiError("Gagal membuat kategori", err);
        }
        return false;
      }
    },
    [
      applyCache,
      flushPendingSync,
      handleApiError,
      handleSelectCategory,
      showToast,
    ]
  );

  const handleDeleteProject = useCallback(
    async (projectId: string): Promise<boolean> => {
      setErrorMessage(null);
      try {
        const updated = await deleteProject(projectId);
        if (!isMountedRef.current) {
          return true;
        }
        if (activeUndoToastRef.current?.deferredTask?.projectId === projectId) {
          if (undoTimerRef.current !== null) {
            window.clearTimeout(undoTimerRef.current);
            undoTimerRef.current = null;
          }
          activeUndoToastRef.current = null;
          setActiveUndoToast(null);
        }
        applyCache(updated);
        setIsOffline(false);
        showToast("Kategori dihapus");
        flushPendingSync();
        return true;
      } catch (err) {
        if (isMountedRef.current) {
          handleApiError("Gagal menghapus kategori", err);
        }
        return false;
      }
    },
    [applyCache, flushPendingSync, handleApiError, showToast]
  );

  const handleCopyText = useCallback(
    (text: string) => {
      if (navigator.clipboard?.writeText) {
        navigator.clipboard
          .writeText(text)
          .then(() => showToast("Teks disalin"))
          .catch(() => showToast("Gagal menyalin teks"));
      } else {
        showToast("Teks disalin");
      }
    },
    [showToast]
  );

  const handleFocusQuickAdd = useCallback(() => {
    quickAddInputRef.current?.focus();
  }, []);

  const handleMenuOpenChange = useCallback((isOpen: boolean) => {
    hasOpenMenuRef.current = isOpen;
  }, []);

  const handleQuickAddAutocompleteOpenChange = useCallback((isOpen: boolean) => {
    hasOpenQuickAddMenuRef.current = isOpen;
  }, []);

  const persistStarredTaskIds = useCallback(
    (nextIds: string[]) => {
      const prev = cacheRef.current;
      if (!prev) {
        return Promise.resolve();
      }
      applyCache({ ...prev, starredTaskIds: nextIds });
      const run = saveQueueRef.current
        .catch(() => {})
        .then(async () => {
          const updated = await setStarredTaskIds(nextIds);
          if (isMountedRef.current) {
            const latest = cacheRef.current;
            applyCache(
              latest
                ? { ...latest, starredTaskIds: updated.starredTaskIds }
                : updated
            );
          }
        });
      saveQueueRef.current = run.catch(() => {});
      return run.catch((err) => {
        if (isMountedRef.current) {
          setErrorMessage(`Gagal menyimpan bintang: ${String(err)}`);
          loadCache().then(applyCache).catch(() => {});
        }
      });
    },
    [applyCache]
  );

  const handleToggleStarTask = useCallback(
    (taskId: string) => {
      const current = cacheRef.current;
      if (!current) {
        return;
      }
      const deferred = activeUndoToastRef.current;
      const deferredId =
        deferred?.deferredTask &&
        (deferred.kind === "complete" || deferred.kind === "delete")
          ? deferred.deferredTask.id
          : null;
      const activeNonDeferredIds = new Set(
        current.tasks
          .filter(
            (t) =>
              !t.completed &&
              t.id !== deferredId &&
              !(deferred?.kind === "delete" && t.parentId === deferredId)
          )
          .map((t) => t.id)
      );
      const prevIds = (current.starredTaskIds ?? []).filter((id) =>
        activeNonDeferredIds.has(id)
      );
      const { nextIds, evictedId } = toggleStarTaskIds(
        prevIds,
        taskId,
        MAX_STARRED_TASKS
      );
      void persistStarredTaskIds(nextIds);
      if (evictedId !== null) {
        pushUndoToast({
          kind: "star",
          label: "Bintang terlama dilepas",
          onUndo: () => persistStarredTaskIds(prevIds),
        });
      }
    },
    [persistStarredTaskIds, pushUndoToast]
  );

  handleToggleStarTaskRef.current = handleToggleStarTask;

  const clearIntervalRef = useCallback((ref: { current: number | null }) => {
    if (ref.current !== null) {
      window.clearInterval(ref.current);
      ref.current = null;
    }
  }, []);

  const clearLongPressTimer = useCallback(() => {
    if (longPressTimerRef.current !== null) {
      window.clearTimeout(longPressTimerRef.current);
      longPressTimerRef.current = null;
    }
  }, []);

  const startPausableCollapse = useCallback(
    (
      timerRef: { current: number | null },
      durationMs: number,
      tickMs: number,
      cancelWhenActive: boolean,
      onRemainingSeconds?: (seconds: number | null) => void
    ) => {
      clearIntervalRef(timerRef);
      if (durationMs <= 0) {
        onRemainingSeconds?.(null);
        return;
      }
      let remainingMs = durationMs;
      let lastTickAt = Date.now();
      onRemainingSeconds?.(Math.ceil(remainingMs / 1000));

      timerRef.current = window.setInterval(() => {
        if (
          cancelWhenActive &&
          (isPinnedRef.current || isSidebarHoveredRef.current)
        ) {
          clearIntervalRef(timerRef);
          onRemainingSeconds?.(null);
          return;
        }

        const now = Date.now();
        const elapsed = Math.min(now - lastTickAt, 1000);
        lastTickAt = now;

        const isTyping = hasActiveDraftOrTyping({
          nowMs: now,
          lastKeystrokeAt: lastKeystrokeAtRef.current,
          quickAddText: quickAddTextRef.current,
          editingDraft: editingDraftRef.current,
          graceMs: TYPING_GRACE_MS,
        });

        if (
          shouldPauseAutoClose({
            isPinned: isPinnedRef.current,
            isHovered: isSidebarHoveredRef.current,
            isTyping,
            hasPendingUndo: activeUndoToastRef.current !== null,
            hasOpenMenu:
              hasOpenMenuRef.current ||
              hasOpenQuickAddMenuRef.current ||
              isCommandPaletteOpenRef.current,
            isArranging: isArrangingRef.current,
          })
        ) {
          return;
        }

        remainingMs -= elapsed;
        onRemainingSeconds?.(Math.max(0, Math.ceil(remainingMs / 1000)));
        if (remainingMs <= 0) {
          clearIntervalRef(timerRef);
          onRemainingSeconds?.(null);
          requestAnimatedCollapse("mouse-leave");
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
    setWakeSecondsLeft(null);
  }, [clearIntervalRef]);

  const startAutoPopup = useCallback(
    (durationSeconds: number) => {
      startPausableCollapse(
        autoPopupTimerRef,
        durationSeconds * 1000,
        AUTO_POPUP_TICK_MS,
        false,
        setWakeSecondsLeft
      );
    },
    [startPausableCollapse]
  );

  useEffect(() => {
    isMountedRef.current = true;
    return () => {
      isMountedRef.current = false;
      commitActiveUndoToastRef.current();
      if (allDoneCheckTimerRef.current !== null) {
        window.clearTimeout(allDoneCheckTimerRef.current);
        allDoneCheckTimerRef.current = null;
      }
      if (recentAddedTimerRef.current !== null) {
        window.clearTimeout(recentAddedTimerRef.current);
        recentAddedTimerRef.current = null;
      }
      if (highlightTimerRef.current !== null) {
        window.clearTimeout(highlightTimerRef.current);
        highlightTimerRef.current = null;
      }
      if (longPressTimerRef.current !== null) {
        window.clearTimeout(longPressTimerRef.current);
        longPressTimerRef.current = null;
      }
      if (toastTimerRef.current !== null) {
        window.clearTimeout(toastTimerRef.current);
        toastTimerRef.current = null;
      }
    };
  }, []);

  useEffect(() => {
    const mediaQuery =
      typeof window !== "undefined" && typeof window.matchMedia === "function"
        ? window.matchMedia("(prefers-color-scheme: dark)")
        : null;

    const applyResolvedTheme = (systemPrefersDark: boolean) => {
      const resolved = resolveTheme(themeMode, systemPrefersDark);
      document.documentElement.dataset.theme = resolved;
      document.documentElement.style.colorScheme = resolved;
    };

    applyResolvedTheme(mediaQuery?.matches ?? true);
    writeThemeHint(themeMode);

    if (themeMode !== "system" || !mediaQuery) {
      return;
    }

    const handleChange = (event: MediaQueryListEvent) => {
      applyResolvedTheme(event.matches);
    };
    mediaQuery.addEventListener("change", handleChange);
    return () => {
      mediaQuery.removeEventListener("change", handleChange);
    };
  }, [themeMode]);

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
        activeCloseSeqRef.current = null;
        activeCloseReasonRef.current = null;
        applyMorphEvent(open ? "rustOpen" : "rustClosed");
      })
      .catch(() => {});
    getPinned()
      .then((pinned) => {
        isPinnedRef.current = pinned;
        setIsPinned(pinned);
      })
      .catch(() => {});
    getFocusMode()
      .then((active) => {
        isFocusModeRef.current = active;
        setIsFocusMode(active);
      })
      .catch(() => {});
    getUpdateState()
      .then((state) => {
        if (!disposed) {
          setUpdateStatus(state);
        }
      })
      .catch(() => {});

    let unlistenSidebar: (() => void) | undefined;
    let unlistenSidebarWillClose: (() => void) | undefined;
    let unlistenQcOpen: (() => void) | undefined;
    let unlistenQcClose: (() => void) | undefined;
    let unlistenFocusMode: (() => void) | undefined;
    let unlistenThemeMode: (() => void) | undefined;
    let unlistenAutoPopup: (() => void) | undefined;
    let unlistenWakeToastClicked: (() => void) | undefined;
    let unlistenPowerPause: (() => void) | undefined;
    let unlistenPowerResume: (() => void) | undefined;
    let unlistenTraySync: (() => void) | undefined;
    let unlistenTrayRelogin: (() => void) | undefined;
    let unlistenTrayInstallUpdate: (() => void) | undefined;
    let unlistenUpdateStatus: (() => void) | undefined;
    let disposed = false;

    onQuickCaptureOpened(({ prefill }) => {
      if (!disposed) {
        cancelNotchLaunch();
        clearLongPressTimer();
        notchPointerDownPosRef.current = null;
        isNotchDraggingRef.current = false;
        setIsNotchDragging(false);
        clearCloseAnimTimer();
        activeCloseSeqRef.current = null;
        activeCloseReasonRef.current = null;
        cancelMouseLeaveClose();
        cancelAutoPopup();
        setErrorMessage(null);
        const normalized = prefill
          .replace(/\r?\n+/g, " ")
          .trim()
          .slice(0, MAX_TITLE_LENGTH);
        setQcText(normalized);
        setQcDismissedDateKey(null);
        setQcSubmitting(false);
        const current = cacheRef.current;
        if (current && current.projects.length > 0) {
          const preferred =
            current.lastUsedProjectId &&
            current.projects.some((p) => p.id === current.lastUsedProjectId)
              ? current.lastUsedProjectId
              : current.projects[0].id;
          setSelectedProjectId(preferred);
        }
        isQuickCaptureOpenRef.current = true;
        setIsQuickCaptureOpen(true);
        setQcPrefillSeq((seq) => seq + 1);
      }
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenQcOpen = fn;
      }
    });

    onQuickCaptureClosed(() => {
      if (!disposed) {
        isQuickCaptureOpenRef.current = false;
        setIsQuickCaptureOpen(false);
        setQcText("");
        setQcDismissedDateKey(null);
        setQcSubmitting(false);
        setErrorMessage(null);
      }
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenQcClose = fn;
      }
    });

    onSidebarStateChanged((open) => {
      if (!disposed) {
        cancelNotchLaunch();
        clearLongPressTimer();
        notchPointerDownPosRef.current = null;
        isNotchDraggingRef.current = false;
        setIsNotchDragging(false);
        clearCloseAnimTimer();
        activeCloseSeqRef.current = null;
        activeCloseReasonRef.current = null;
        applyMorphEvent(open ? "rustOpen" : "rustClosed");
        if (!open) {
          isSidebarHoveredRef.current = false;
          isPinnedRef.current = false;
          setIsPinned(false);
          setRestartConfirmPending(false);
          setShowAllDoneCheck(false);
          cancelMouseLeaveClose();
          cancelAutoPopup();
          flushPendingSync();
        }
      }
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenSidebar = fn;
      }
    });

    onSidebarWillClose(({ seq, reason }) => {
      if (disposed) {
        return;
      }
      cancelMouseLeaveClose();
      cancelAutoPopup();

      if (prefersReducedMotion() || morphPhaseRef.current === "closed") {
        clearCloseAnimTimer();
        activeCloseSeqRef.current = null;
        activeCloseReasonRef.current = null;
        confirmAnimatedCollapse(seq)
          .then((stillOpen) => {
            if (!stillOpen && isMountedRef.current) {
              applyMorphEvent("rustClosed");
            }
          })
          .catch(() => {});
        return;
      }

      activeCloseSeqRef.current = seq;
      activeCloseReasonRef.current = reason;
      if (morphPhaseRef.current === "open") {
        applyMorphEvent("startClosing");
      }
      clearCloseAnimTimer();
      // Fallback if animationend is throttled; tracks CLOSE_MORPH_DURATION_MS + 20ms margin.
      closeAnimTimerRef.current = window.setTimeout(() => {
        closeAnimTimerRef.current = null;
        finishRustAnimatedClose(seq);
      }, CLOSE_MORPH_DURATION_MS + 20);
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenSidebarWillClose = fn;
      }
    });

    onFocusModeChanged((active) => {
      if (!disposed) {
        isFocusModeRef.current = active;
        setIsFocusMode(active);
        if (active) {
          cancelAutoPopup();
        }
      }
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenFocusMode = fn;
      }
    });

    onThemeModeChanged((mode) => {
      if (!disposed) {
        applyThemeMode(mode);
      }
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenThemeMode = fn;
      }
    });

    onPowerAutoPopup((durationSeconds) => {
      if (!disposed && !isFocusModeRef.current) {
        startAutoPopup(durationSeconds);
      }
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenAutoPopup = fn;
      }
    });

    onWakeToastClicked(() => {
      if (!disposed) {
        cancelClosingMorph();
        cancelMouseLeaveClose();
        cancelAutoPopup();
        setActiveCategory("all");
      }
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenWakeToastClicked = fn;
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

    onTrayInstallUpdate(() => {
      if (!disposed) {
        handleInstallUpdateRef.current(true);
      }
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenTrayInstallUpdate = fn;
      }
    });

    onUpdateStatus((next) => {
      if (!disposed) {
        setUpdateStatus(next);
        if (next.status !== "ready") {
          setRestartConfirmPending(false);
        }
        if (morphPhaseRef.current === "open") {
          if (next.status === "upToDate") {
            showToast("Sudah versi terbaru");
          } else if (next.status === "error") {
            showToast(formatUpdateErrorToast("Gagal cek update", next.message));
          } else if (next.status === "available" && next.message) {
            showToast(
              formatUpdateErrorToast("Gagal mengunduh update", next.message)
            );
          } else if (
            next.status === "available" &&
            next.manual === true
          ) {
            showToast(
              next.version
                ? `Update v${next.version} tersedia`
                : "Update baru tersedia"
            );
          }
        }
      }
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlistenUpdateStatus = fn;
      }
    });

    return () => {
      disposed = true;
      unlistenSidebar?.();
      unlistenSidebarWillClose?.();
      unlistenQcOpen?.();
      unlistenQcClose?.();
      unlistenFocusMode?.();
      unlistenThemeMode?.();
      unlistenAutoPopup?.();
      unlistenWakeToastClicked?.();
      unlistenPowerPause?.();
      unlistenPowerResume?.();
      unlistenTraySync?.();
      unlistenTrayRelogin?.();
      unlistenTrayInstallUpdate?.();
      unlistenUpdateStatus?.();
      clearCloseAnimTimer();
      cancelNotchLaunch();
      cancelMouseLeaveClose();
      cancelAutoPopup();
      clearLongPressTimer();
    };
  }, [
    applyMorphEvent,
    applyThemeMode,
    cancelAutoPopup,
    cancelClosingMorph,
    cancelMouseLeaveClose,
    cancelNotchLaunch,
    clearCloseAnimTimer,
    clearLongPressTimer,
    finishRustAnimatedClose,
    flushPendingSync,
    handleRefresh,
    handleRelogin,
    runSync,
    showToast,
    startAutoPopup,
    startAutoRefresh,
    stopAutoRefresh,
  ]);

  const pumpNotchDragMove = useCallback(() => {
    if (dragMoveInFlightRef.current) {
      dragMoveQueuedRef.current = true;
      return;
    }
    dragMoveInFlightRef.current = true;
    dragMoveQueuedRef.current = false;
    moveNotchToCursor(false)
      .catch(() => {})
      .finally(() => {
        dragMoveInFlightRef.current = false;
        if (dragMoveQueuedRef.current && isNotchDraggingRef.current) {
          pumpNotchDragMove();
        }
      });
  }, []);

  const clearSuppressedNotchClickSoon = useCallback(() => {
    if (suppressNextNotchClickRef.current) {
      window.setTimeout(() => {
        suppressNextNotchClickRef.current = false;
      }, 0);
    }
  }, []);

  const finishNotchDrag = useCallback(
    (pointerId?: number) => {
      clearLongPressTimer();
      notchPointerDownPosRef.current = null;
      const targetPointerId = pointerId ?? dragPointerIdRef.current;
      dragPointerIdRef.current = null;
      if (
        targetPointerId !== null &&
        notchButtonRef.current?.hasPointerCapture(targetPointerId)
      ) {
        try {
          notchButtonRef.current.releasePointerCapture(targetPointerId);
        } catch {
          // Ignore if pointer capture was already released.
        }
      }
      if (!isNotchDraggingRef.current) {
        clearSuppressedNotchClickSoon();
        return;
      }
      isNotchDraggingRef.current = false;
      dragMoveQueuedRef.current = false;
      setIsNotchDragging(false);
      clearSuppressedNotchClickSoon();
      moveNotchToCursor(true).catch(() => {});
    },
    [clearLongPressTimer, clearSuppressedNotchClickSoon]
  );

  const handleNotchPointerDown = (
    event: React.PointerEvent<HTMLButtonElement>
  ) => {
    if (event.button !== 0) {
      return;
    }
    suppressNextNotchClickRef.current = false;
    clearLongPressTimer();
    notchPointerDownPosRef.current = { x: event.clientX, y: event.clientY };
    const pointerId = event.pointerId;
    dragPointerIdRef.current = pointerId;
    longPressTimerRef.current = window.setTimeout(() => {
      longPressTimerRef.current = null;
      notchPointerDownPosRef.current = null;
      isNotchDraggingRef.current = true;
      suppressNextNotchClickRef.current = true;
      setIsNotchDragging(true);
      try {
        notchButtonRef.current?.setPointerCapture(pointerId);
      } catch {
        // Ignore if pointer capture is unavailable.
      }
      pumpNotchDragMove();
    }, NOTCH_LONG_PRESS_MS);
  };

  const handleNotchPointerMove = (
    event: React.PointerEvent<HTMLButtonElement>
  ) => {
    if (isNotchDraggingRef.current) {
      pumpNotchDragMove();
      return;
    }
    const startPos = notchPointerDownPosRef.current;
    if (
      startPos &&
      dragPointerIdRef.current === event.pointerId &&
      exceededPointerSlop(startPos.x, startPos.y, event.clientX, event.clientY)
    ) {
      clearLongPressTimer();
      notchPointerDownPosRef.current = null;
      suppressNextNotchClickRef.current = true;
    }
  };

  const handleNotchPointerUp = (
    event: React.PointerEvent<HTMLButtonElement>
  ) => {
    finishNotchDrag(event.pointerId);
  };

  const handleNotchPointerCancel = (
    event: React.PointerEvent<HTMLButtonElement>
  ) => {
    finishNotchDrag(event.pointerId);
  };

  const handleNotchLeave = () => {
    if (!isNotchDraggingRef.current) {
      clearLongPressTimer();
      notchPointerDownPosRef.current = null;
      dragPointerIdRef.current = null;
      clearSuppressedNotchClickSoon();
    }
  };

  const handleNotchClick = () => {
    if (suppressNextNotchClickRef.current) {
      suppressNextNotchClickRef.current = false;
      return;
    }
    if (isNotchLaunchingRef.current) {
      return;
    }
    handleNotchLeave();
    isNotchLaunchingRef.current = true;
    setIsNotchLaunching(true);
    // Wait two frames so WebView2 commits the transparent notch frame before SetWindowPos expands HWND.
    notchLaunchFrameRef.current = window.requestAnimationFrame(() => {
      notchLaunchFrameRef.current = window.requestAnimationFrame(() => {
        notchLaunchFrameRef.current = null;
        if (!isMountedRef.current || !isNotchLaunchingRef.current) {
          return;
        }
        expandSidebar(false, true)
          .then((opened) => {
            if (!isMountedRef.current) {
              return;
            }
            if (!opened) {
              cancelNotchLaunch();
              return;
            }
            if (!isPinnedRef.current && !isSidebarHoveredRef.current) {
              startMouseLeaveClose();
            }
          })
          .catch(() => {
            if (isMountedRef.current) {
              cancelNotchLaunch();
            }
          });
      });
    });
  };

  const handleTogglePin = useCallback(() => {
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
  }, [cancelAutoPopup, cancelClosingMorph, cancelMouseLeaveClose]);

  const handleSetFocusMode = useCallback(
    (mode: FocusModeSetting) => {
      setFocusMode(mode)
        .then((active) => {
          isFocusModeRef.current = active;
          setIsFocusMode(active);
          if (mode === "1h") {
            showToast("Mode Fokus aktif 1 jam");
          } else if (mode === "indefinite") {
            showToast("Mode Fokus aktif terus");
          } else {
            showToast("Mode Fokus dimatikan");
          }
        })
        .catch(() => {
          showToast("Gagal mengubah Mode Fokus");
        });
    },
    [showToast]
  );

  const handleSetThemeMode = useCallback(
    (mode: ThemeMode) => {
      const prevMode = themeMode;
      applyThemeMode(mode);
      setThemeMode(mode)
        .then(() => {
          const labels: Record<ThemeMode, string> = {
            system: "Tema: Ikuti sistem",
            light: "Tema: Terang",
            dark: "Tema: Gelap",
          };
          showToast(labels[mode]);
        })
        .catch(() => {
          applyThemeMode(prevMode);
          showToast("Gagal mengubah tema");
        });
    },
    [applyThemeMode, showToast, themeMode]
  );

  const handleOpenDataFolder = useCallback(() => {
    openDataFolder().catch(() => {
      showToast("Gagal membuka folder data");
    });
  }, [showToast]);

  const handleCheckForUpdate = useCallback(() => {
    showToast("Memeriksa update...");
    checkForUpdate().catch((err) => {
      const msg =
        err instanceof Error ? err.message : typeof err === "string" ? err : "";
      showToast(formatUpdateErrorToast("Gagal cek update", msg));
    });
  }, [showToast]);

  const handlePaletteSelectTask = useCallback(
    (task: TaskItem) => {
      if (task.completed) {
        setActiveCategory("completed");
      } else if (activeCategory !== "all" && activeCategory !== task.projectId) {
        handleSelectCategory(task.projectId);
      }
      triggerExternalHighlight([task.id]);
      window.requestAnimationFrame(() => {
        window.requestAnimationFrame(() => {
          const cardEl = panelMainRef.current?.querySelector<HTMLElement>(
            `[data-task-card-id="${CSS.escape(task.id)}"]`
          );
          if (cardEl) {
            cardEl.scrollIntoView({
              block: "nearest",
              behavior:
                prefersReducedMotion() || isFocusModeRef.current
                  ? "auto"
                  : "smooth",
            });
            cardEl.focus({ preventScroll: true });
          }
        });
      });
    },
    [activeCategory, handleSelectCategory, triggerExternalHighlight]
  );

  const handleHideClick = useCallback(() => {
    commitActiveUndoToast();
    cancelMouseLeaveClose();
    cancelAutoPopup();
    requestAnimatedCollapse("manual");
  }, [
    cancelAutoPopup,
    cancelMouseLeaveClose,
    commitActiveUndoToast,
    requestAnimatedCollapse,
  ]);

  const handleHideClickRef = useRef(handleHideClick);
  handleHideClickRef.current = handleHideClick;

  const handleDownloadUpdate = useCallback(() => {
    downloadUpdate().catch((err) => {
      const msg =
        err instanceof Error ? err.message : typeof err === "string" ? err : "";
      showToast(formatUpdateErrorToast("Gagal mengunduh update", msg));
    });
  }, [showToast]);

  const handleInstallUpdate = useCallback(
    (fromTray = false) => {
      const hasDraft = hasActiveDraftOrTyping({
        nowMs: Date.now(),
        lastKeystrokeAt: lastKeystrokeAtRef.current,
        quickAddText: quickAddTextRef.current,
        editingDraft: editingDraftRef.current,
        graceMs: TYPING_GRACE_MS,
      });
      const action = resolveRestartAction({
        hasDraft,
        alreadyConfirmed: restartConfirmPending,
      });
      if (action === "confirm-draft") {
        setRestartConfirmPending(true);
        if (fromTray || morphPhaseRef.current !== "open") {
          expandSidebar(true, true).catch(() => {});
        }
        return;
      }
      setRestartConfirmPending(false);
      installUpdate().catch((err) => {
        showToast(`Gagal memasang update: ${String(err)}`);
      });
    },
    [restartConfirmPending, showToast]
  );

  const handleInstallUpdateRef = useRef(handleInstallUpdate);
  handleInstallUpdateRef.current = handleInstallUpdate;

  // Prevent default WebView2 native context menu so outside-click rect checks stay reliable.
  useEffect(() => {
    const onContextMenu = (event: MouseEvent) => {
      event.preventDefault();
    };
    window.addEventListener("contextmenu", onContextMenu);
    return () => window.removeEventListener("contextmenu", onContextMenu);
  }, []);

  // Single centralized capture-phase Escape handler: Quick Capture -> overlays -> Quick-Add blur -> collapse.
  useEffect(() => {
    const onKeyDownCapture = (event: KeyboardEvent) => {
      if (event.key !== "Escape") {
        return;
      }
      if (isQuickCaptureOpenRef.current) {
        if (event.isComposing || event.repeat) {
          return;
        }
        event.preventDefault();
        event.stopPropagation();
        closeQuickCapture().catch(() => {});
        return;
      }
      const activeEl = document.activeElement;
      const isQuickAddFocused =
        activeEl instanceof HTMLElement && activeEl.id === "quick-add-input";
      const action = resolveEscapeAction({
        isOpen: morphPhaseRef.current === "open",
        isComposing: event.isComposing,
        repeat: event.repeat,
        hasOpenOverlay:
          hasOpenMenuRef.current ||
          hasOpenQuickAddMenuRef.current ||
          editingDraftRef.current !== null,
        hasCommandPalette: isCommandPaletteOpenRef.current,
        isArranging: isArrangingRef.current,
        isQuickAddFocused,
        isPinned: isPinnedRef.current,
      });
      if (action === "ignore") {
        return;
      }
      event.preventDefault();
      event.stopPropagation();
      if (action === "close-overlay") {
        if (isCommandPaletteOpenRef.current) {
          isCommandPaletteOpenRef.current = false;
          setIsCommandPaletteOpen(false);
          return;
        }
        if (
          hasOpenMenuRef.current ||
          hasOpenQuickAddMenuRef.current ||
          editingDraftRef.current !== null
        ) {
          if (editingDraftRef.current !== null) {
            editingDraftRef.current = null;
            setEditingDraft(null);
            flushPendingSyncRef.current();
          }
          setCloseOverlaysSignal((n) => n + 1);
          return;
        }
        if (isArrangingRef.current) {
          exitArrangeModeRef.current({ showSessionUndo: true });
          return;
        }
        setCloseOverlaysSignal((n) => n + 1);
        return;
      }
      if (action === "blur-quick-add") {
        if (activeEl instanceof HTMLElement) {
          activeEl.blur();
        }
        return;
      }
      handleHideClickRef.current();
    };
    window.addEventListener("keydown", onKeyDownCapture, { capture: true });
    return () =>
      window.removeEventListener("keydown", onKeyDownCapture, {
        capture: true,
      });
  }, []);

  const qcParsedDate = useMemo(
    () => (isQuickCaptureOpen ? parseTodoDateToken(qcText) : null),
    [isQuickCaptureOpen, qcText]
  );
  const qcDateTokenKey = qcParsedDate
    ? `${qcParsedDate.rawToken.toLowerCase()}|${qcParsedDate.dueDate}`
    : null;
  const qcActiveDateToken =
    qcParsedDate && qcDismissedDateKey !== qcDateTokenKey ? qcParsedDate : null;

  useEffect(() => {
    if (qcDismissedDateKey !== null && qcDismissedDateKey !== qcDateTokenKey) {
      setQcDismissedDateKey(null);
    }
  }, [qcDismissedDateKey, qcDateTokenKey]);

  useEffect(() => {
    if (!isQuickCaptureOpen) {
      return;
    }
    const frame = window.requestAnimationFrame(() => {
      const input = qcInputRef.current;
      if (!input) {
        return;
      }
      input.focus();
      if (input.value.length > 0) {
        input.select();
      }
    });
    return () => window.cancelAnimationFrame(frame);
  }, [isQuickCaptureOpen, qcPrefillSeq]);

  const handleQuickCaptureSubmit = useCallback(async () => {
    if (qcSubmitting) {
      return;
    }
    const current = cacheRef.current;
    const projects = current?.projects ?? [];
    const targetProject =
      projects.find((p) => p.id === selectedProjectId) ??
      projects.find((p) => p.id === current?.lastUsedProjectId) ??
      projects[0] ??
      null;
    const title = qcActiveDateToken
      ? qcActiveDateToken.cleanTitle
      : qcText.trim();
    if (!targetProject || !title) {
      return;
    }
    const dueDate = qcActiveDateToken
      ? qcActiveDateToken.dueDate
      : getLocalDateString(0);

    setErrorMessage(null);
    setQcSubmitting(true);
    try {
      const result = await createTask(
        targetProject.id,
        title,
        dueDate,
        null,
        null
      );
      applyWriteResult(result);
      await closeQuickCapture().catch(() => {});
    } catch (err) {
      handleApiError("Gagal menyimpan tugas cepat", err);
    } finally {
      if (isMountedRef.current) {
        setQcSubmitting(false);
      }
    }
  }, [
    applyWriteResult,
    handleApiError,
    qcActiveDateToken,
    qcSubmitting,
    qcText,
    selectedProjectId,
  ]);

  const hasLoadedCache = cache !== null;

  const visibleTasks = useMemo(() => {
    const base = cache?.tasks ?? [];
    if (!activeUndoToast?.deferredTask) {
      return base;
    }
    const deferredId = activeUndoToast.deferredTask.id;
    if (activeUndoToast.kind === "delete") {
      return base.filter(
        (t) => t.id !== deferredId && t.parentId !== deferredId
      );
    }
    if (activeUndoToast.kind === "complete") {
      const completedAt =
        activeUndoToast.deferredCompletedAt ?? new Date().toISOString();
      return base.map((t) =>
        t.id === deferredId
          ? { ...t, completed: true, completedAt }
          : t
      );
    }
    return base;
  }, [cache?.tasks, activeUndoToast]);

  const completedStats = useMemo(
    () => countCompletedStats(visibleTasks),
    [visibleTasks]
  );
  const activeTaskCount = countActiveTasks(visibleTasks);
  const notchUrgency = getNotchUrgency(visibleTasks, getLocalDateString(0));
  const hasExternalChanges = externalChangedIds.length > 0;
  const failedTaskIds = useMemo(
    () => getFailedTaskIds(cache?.failedOps),
    [cache?.failedOps]
  );

  const visibleStarredTaskIds = useMemo(() => {
    const raw = cache?.starredTaskIds ?? [];
    if (raw.length === 0) {
      return [];
    }
    const activeIds = new Set(
      visibleTasks.filter((t) => !t.completed).map((t) => t.id)
    );
    return raw.filter((id) => activeIds.has(id)).slice(0, MAX_STARRED_TASKS);
  }, [cache?.starredTaskIds, visibleTasks]);

  const measureAndApplyPanelHeight = useCallback((animate: boolean) => {
    if (morphPhaseRef.current !== "open") {
      return;
    }
    const mainEl = panelMainRef.current;
    if (!mainEl) {
      return;
    }
    const scrollEl = mainEl.querySelector<HTMLElement>(".bento-scroll");
    if (!scrollEl) {
      return;
    }
    const overhead = Math.max(0, mainEl.clientHeight - scrollEl.clientHeight);
    let cardsHeight = 0;
    for (const child of Array.from(scrollEl.children)) {
      const el = child as HTMLElement;
      // Skip position:absolute overlays (e.g. showAllDoneCheck) so they don't pin height at clientHeight.
      if (window.getComputedStyle(el).position === "absolute") {
        continue;
      }
      const bottom = el.offsetTop + el.offsetHeight;
      if (bottom > cardsHeight) {
        cardsHeight = bottom;
      }
    }
    const desiredHeight = Math.ceil(overhead + cardsHeight + 4);
    const prevSentHeight = lastSentPanelHeightRef.current;
    if (prevSentHeight === desiredHeight) {
      return;
    }
    const firstAfterOpen = prevSentHeight === null;
    lastSentPanelHeightRef.current = desiredHeight;
    const shouldAnimate =
      animate &&
      shouldAnimatePanelHeight({
        firstAfterOpen,
        reducedMotion: prefersReducedMotion(),
        focusMode: isFocusModeRef.current,
      });
    setPanelHeight(desiredHeight, shouldAnimate).catch(() => {
      if (lastSentPanelHeightRef.current === desiredHeight) {
        lastSentPanelHeightRef.current = prevSentHeight;
      }
    });
  }, []);

  // Measure adaptive panel height on open and layout/category changes, skipping closing->open cancels.
  useEffect(() => {
    if (lastMeasuredOpenSeqRef.current !== panelOpenSeq) {
      lastMeasuredOpenSeqRef.current = panelOpenSeq;
      lastSentPanelHeightRef.current = null;
    }
    if (morphPhaseRef.current !== "open" || !hasLoadedCache) {
      return;
    }
    const frame = window.requestAnimationFrame(() => {
      measureAndApplyPanelHeight(true);
    });
    return () => window.cancelAnimationFrame(frame);
  }, [
    panelOpenSeq,
    activeCategory,
    hasLoadedCache,
    layoutVersion,
    isArranging,
    visibleStarredTaskIds.length,
    measureAndApplyPanelHeight,
  ]);

  // Re-measure on in-flow DOM mutations (.bento-scroll) and header/footer resizes without adding dozens of deps.
  useEffect(() => {
    if (morphPhaseRef.current !== "open" || !hasLoadedCache) {
      return;
    }
    const mainEl = panelMainRef.current;
    if (!mainEl) {
      return;
    }
    const scrollEl = mainEl.querySelector<HTMLElement>(".bento-scroll");
    if (!scrollEl) {
      return;
    }

    let frameId: number | null = null;
    const scheduleMeasure = () => {
      if (frameId !== null) {
        window.cancelAnimationFrame(frameId);
      }
      frameId = window.requestAnimationFrame(() => {
        frameId = null;
        measureAndApplyPanelHeight(true);
      });
    };

    const mutationObserver = new MutationObserver(scheduleMeasure);
    mutationObserver.observe(scrollEl, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ["class"],
    });

    const resizeObserver = new ResizeObserver(scheduleMeasure);
    const observeChrome = () => {
      resizeObserver.disconnect();
      for (const child of Array.from(mainEl.children)) {
        const el = child as HTMLElement;
        // Skip .bento-scroll, its flex-1 wrapper, and absolute overlays so window resize doesn't loop.
        if (
          el === scrollEl ||
          el.contains(scrollEl) ||
          window.getComputedStyle(el).position === "absolute"
        ) {
          continue;
        }
        resizeObserver.observe(el);
      }
    };
    observeChrome();

    const mainChildrenObserver = new MutationObserver(() => {
      observeChrome();
      scheduleMeasure();
    });
    mainChildrenObserver.observe(mainEl, { childList: true });

    return () => {
      mutationObserver.disconnect();
      mainChildrenObserver.disconnect();
      resizeObserver.disconnect();
      if (frameId !== null) {
        window.cancelAnimationFrame(frameId);
      }
    };
  }, [morphPhase, hasLoadedCache, measureAndApplyPanelHeight]);

  const visibleTasksRef = useRef<TaskItem[]>(visibleTasks);
  visibleTasksRef.current = visibleTasks;

  const paletteActions = useMemo<PaletteActionItem[]>(() => {
    const projects = cache?.projects ?? [];
    const colors = cache?.projectColors ?? {};
    const list: PaletteActionItem[] = [
      {
        id: "arrange-layout",
        label: "Atur Layout",
        hint: isArranging
          ? "Aktif · Esc"
          : activeCategory === "completed"
            ? "Tidak tersedia"
            : undefined,
        keywords: "atur layout bento grid ukuran susun arrange",
        onExecute: handleToggleArrangeMode,
      },
      {
        id: "pin",
        label: isPinned ? "Lepas pin panel" : "Pin panel",
        hint: isPinned ? "Aktif" : undefined,
        keywords: "pin sematkan tahan panel",
        onExecute: handleTogglePin,
      },
      {
        id: "focus-1h",
        label: "Mode Fokus (1 jam)",
        keywords: "focus mode fokus 1 jam mute",
        onExecute: () => handleSetFocusMode("1h"),
      },
      {
        id: "focus-indef",
        label: "Mode Fokus (Aktif terus)",
        keywords: "focus mode fokus aktif terus sampai dimatikan",
        onExecute: () => handleSetFocusMode("indefinite"),
      },
    ];
    if (isFocusMode) {
      list.push({
        id: "focus-off",
        label: "Matikan Mode Fokus",
        keywords: "focus mode fokus off matikan nonaktif",
        onExecute: () => handleSetFocusMode("off"),
      });
    }
    list.push(
      {
        id: "theme-system",
        label:
          themeMode === "system"
            ? "Tema: Ikuti sistem (aktif)"
            : "Tema: Ikuti sistem",
        keywords: "tema theme mode sistem system otomatis auto gelap terang",
        onExecute: () => handleSetThemeMode("system"),
      },
      {
        id: "theme-light",
        label:
          themeMode === "light" ? "Tema: Terang (aktif)" : "Tema: Terang",
        keywords: "tema theme mode terang light cerah siang",
        onExecute: () => handleSetThemeMode("light"),
      },
      {
        id: "theme-dark",
        label: themeMode === "dark" ? "Tema: Gelap (aktif)" : "Tema: Gelap",
        keywords: "tema theme mode gelap dark malam",
        onExecute: () => handleSetThemeMode("dark"),
      },
      {
        id: "sync",
        label: "Sync sekarang",
        keywords: "sync refresh sinkron google tasks",
        onExecute: handleRefresh,
      },
      {
        id: "cat-all",
        label: "Pindah kategori: Semua",
        hint: "1",
        colorHex: "#d9e3ac",
        keywords: "kategori tab semua all",
        onExecute: () => handleSelectCategory("all"),
      }
    );
    projects.forEach((project, idx) => {
      const colorId = resolveProjectColorId(project.id, colors, idx);
      const shortcutNum = idx + 2;
      list.push({
        id: `cat-${project.id}`,
        label: `Pindah kategori: ${project.title}`,
        hint: shortcutNum <= 9 ? String(shortcutNum) : undefined,
        colorHex: PROJECT_COLOR_HEX[colorId],
        keywords: `kategori tab pindah ${project.title}`,
        onExecute: () => handleSelectCategory(project.id),
      });
    });
    const completedNum = projects.length + 2;
    list.push(
      {
        id: "cat-completed",
        label: "Pindah kategori: Completed",
        hint: completedNum <= 9 ? String(completedNum) : undefined,
        colorHex: "#cfd4dc",
        keywords: "kategori tab selesai completed",
        onExecute: () => handleSelectCategory("completed"),
      },
      {
        id: "open-data-folder",
        label: "Buka folder data",
        keywords: "appdata cache explorer folder data",
        onExecute: handleOpenDataFolder,
      },
      {
        id: "check-update",
        label: "Cek update",
        keywords: "update pembaruan versi terbaru",
        onExecute: handleCheckForUpdate,
      }
    );
    return list;
  }, [
    activeCategory,
    cache?.projectColors,
    cache?.projects,
    handleCheckForUpdate,
    handleOpenDataFolder,
    handleRefresh,
    handleSelectCategory,
    handleSetFocusMode,
    handleSetThemeMode,
    handleToggleArrangeMode,
    handleTogglePin,
    isArranging,
    isFocusMode,
    isPinned,
    themeMode,
  ]);

  // Panel keyboard shortcuts: Ctrl+K, 1-9 category switch, N focus Quick-Add, Space toggle focused card.
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const activeEl = document.activeElement;
      const isTypingTarget =
        activeEl instanceof HTMLElement &&
        (activeEl.tagName === "INPUT" ||
          activeEl.tagName === "TEXTAREA" ||
          activeEl.tagName === "SELECT" ||
          activeEl.isContentEditable);
      const isCardFocused =
        activeEl instanceof HTMLElement &&
        activeEl.hasAttribute("data-task-card-id");
      const projects = cacheRef.current?.projects ?? [];
      const categoryIds = ["all", ...projects.map((p) => p.id), "completed"];

      const action = resolvePanelShortcut({
        key: event.key,
        ctrlKey: event.ctrlKey,
        altKey: event.altKey,
        shiftKey: event.shiftKey,
        metaKey: event.metaKey,
        isComposing: event.isComposing,
        repeat: event.repeat,
        isPanelOpen: morphPhaseRef.current === "open",
        isCommandPaletteOpen: isCommandPaletteOpenRef.current,
        isQuickCaptureOpen: isQuickCaptureOpenRef.current,
        isTypingTarget,
        isArranging: isArrangingRef.current,
        isCardFocused,
        categoryCount: categoryIds.length,
      });

      if (action.type === "none") {
        return;
      }
      if (action.type === "undo") {
        if (!activeUndoToastRef.current) {
          return;
        }
        event.preventDefault();
        void handleUndoToastClick();
        return;
      }
      event.preventDefault();
      if (action.type === "toggle-command-palette") {
        setIsCommandPaletteOpen((prev) => {
          const next = !prev;
          isCommandPaletteOpenRef.current = next;
          if (next) {
            setCloseOverlaysSignal((n) => n + 1);
          }
          return next;
        });
        return;
      }
      if (action.type === "select-category") {
        const targetId = categoryIds[action.index];
        if (targetId) {
          handleSelectCategory(targetId);
        }
        return;
      }
      if (action.type === "focus-quick-add") {
        handleFocusQuickAdd();
        return;
      }
      if (action.type === "toggle-focused-card" && activeEl instanceof HTMLElement) {
        if (isArrangingRef.current) {
          return;
        }
        const taskId = activeEl.getAttribute("data-task-card-id");
        if (!taskId) {
          return;
        }
        const targetTask = visibleTasksRef.current.find((t) => t.id === taskId);
        if (!targetTask) {
          return;
        }
        if (targetTask.completed) {
          void handleUncompleteTask(targetTask.id);
        } else {
          handleCompleteTask(targetTask.id);
        }
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    handleCompleteTask,
    handleFocusQuickAdd,
    handleSelectCategory,
    handleUncompleteTask,
    handleUndoToastClick,
  ]);

  if (isQuickCaptureOpen) {
    const projects = cache?.projects ?? [];
    const projectIndex = Math.max(
      0,
      projects.findIndex((p) => p.id === selectedProjectId)
    );
    const targetProject = projects[projectIndex] ?? projects[0] ?? null;
    const targetHex = targetProject
      ? PROJECT_COLOR_HEX[
          resolveProjectColorId(
            targetProject.id,
            cache?.projectColors ?? {},
            projectIndex
          )
        ]
      : "#f4d18c";
    const canSubmitQc =
      !qcSubmitting &&
      qcText.trim().length > 0 &&
      targetProject !== null;

    return (
      <div
        className="flex h-screen w-screen items-center bg-transparent pr-[10px]"
        onClick={(event) => {
          if (event.target === event.currentTarget) {
            closeQuickCapture().catch(() => {});
          }
        }}
      >
        <form
          onSubmit={(event) => {
            event.preventDefault();
            void handleQuickCaptureSubmit();
          }}
          aria-label="Tangkap tugas cepat"
          className="dark-bento-panel sidebar-morph-open flex h-full w-full flex-col justify-center gap-1.5 rounded-[20px] px-2.5 py-2 text-ink select-none"
        >
          <div className="flex items-center justify-between gap-1.5">
            <div className="flex min-w-0 items-center gap-1.5">
              {targetProject ? (
                <button
                  type="button"
                  onClick={handleCycleTargetProject}
                  disabled={qcSubmitting || projects.length <= 1}
                  title="Klik untuk ganti daftar tujuan"
                  aria-label={`Target daftar ${targetProject.title}. Klik untuk ganti`}
                  style={{ backgroundColor: targetHex }}
                  className="inline-flex max-w-[140px] items-center gap-1 rounded-full px-2 py-0.5 text-[10px] font-semibold text-on-card transition hover:opacity-90 focus-visible:outline-2 focus-visible:outline-ink disabled:opacity-60"
                >
                  <span className="fade-text">+ {targetProject.title}</span>
                </button>
              ) : (
                <span className="text-[10px] text-muted-2">
                  Belum ada daftar tugas
                </span>
              )}
              {qcActiveDateToken && (
                <button
                  type="button"
                  onClick={() => setQcDismissedDateKey(qcDateTokenKey)}
                  disabled={qcSubmitting}
                  title="Klik untuk membatalkan token tanggal"
                  aria-label={`Batalkan tanggal ${qcActiveDateToken.label}`}
                  className="inline-flex shrink-0 items-center gap-1 rounded-full bg-[#d9e3ac] px-2 py-0.5 text-[10px] font-semibold text-on-card transition hover:opacity-90 focus-visible:outline-2 focus-visible:outline-ink disabled:opacity-50"
                >
                  <span>{qcActiveDateToken.label}</span>
                  <span aria-hidden="true">×</span>
                </button>
              )}
            </div>
            {errorMessage ? (
              <span
                role="alert"
                title={errorMessage}
                className="max-w-[160px] fade-text text-[9.5px] font-medium text-st-danger"
              >
                {errorMessage}
              </span>
            ) : (
              <span className="shrink-0 text-[9.5px] text-muted-2">
                Enter · Esc
              </span>
            )}
          </div>

          <div className="flex items-center gap-1.5">
            <label htmlFor="quick-capture-input" className="sr-only">
              Judul tugas cepat
            </label>
            <input
              id="quick-capture-input"
              ref={qcInputRef}
              type="text"
              maxLength={MAX_TITLE_LENGTH}
              value={qcText}
              onChange={(e) => setQcText(e.target.value)}
              placeholder="Tugas cepat (besok, +3, senin, tgl 15)..."
              disabled={qcSubmitting || targetProject === null}
              className="h-8 flex-1 select-text rounded-lg bg-surface px-2.5 text-xs text-ink placeholder:text-muted-2 outline-none focus-visible:outline-2 focus-visible:outline-ink disabled:opacity-50"
            />
            <button
              type="submit"
              disabled={!canSubmitQc}
              aria-label="Simpan tugas cepat"
              title="Simpan tugas (Enter)"
              className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-ink text-canvas transition hover:opacity-90 active:scale-95 focus-visible:outline-2 focus-visible:outline-ink disabled:bg-surface-strong disabled:text-faint"
            >
              <svg
                className="h-3.5 w-3.5"
                viewBox="0 0 16 16"
                fill="currentColor"
                aria-hidden="true"
              >
                <path d="M7 2h2v5h5v2H9v5H7V9H2V7h5V2z" />
              </svg>
            </button>
          </div>
        </form>
      </div>
    );
  }

  if (morphPhase === "closed") {
    const badgeLabel =
      activeTaskCount > 99 ? "99+" : String(activeTaskCount).padStart(2, "0");
    const urgencyLabel =
      notchUrgency === "overdue"
        ? ", ada tugas terlewat"
        : notchUrgency === "today"
          ? ", ada tugas hari ini"
          : "";
    const externalLabel = hasExternalChanges
      ? ", ada pembaruan dari perangkat lain"
      : "";
    const notchAriaLabel = `${isFocusMode ? "Mode Fokus aktif. " : ""}Buka panel catatan dan tugas${
      activeTaskCount > 0 ? ` (${activeTaskCount} aktif${urgencyLabel})` : ""
    }${externalLabel}`;
    const notchDot = hasExternalChanges ? (
      <span
        aria-hidden="true"
        className={`pointer-events-none absolute -top-1 -right-1 h-1.5 w-1.5 rounded-full bg-[#38bdf8] ${
          isFocusMode ? "notch-change-dot-static" : "notch-change-dot"
        }`}
      />
    ) : null;

    return (
      <div className="flex h-screen w-screen items-center justify-end bg-transparent">
        <button
          ref={notchButtonRef}
          type="button"
          onMouseLeave={handleNotchLeave}
          onPointerDown={handleNotchPointerDown}
          onPointerMove={handleNotchPointerMove}
          onPointerUp={handleNotchPointerUp}
          onPointerCancel={handleNotchPointerCancel}
          onClick={handleNotchClick}
          aria-label={notchAriaLabel}
          title={
            isNotchDragging
              ? "Geser vertikal untuk mengatur posisi notch"
              : isFocusMode
                ? "Mode Fokus aktif (Popup otomatis mati). Klik atau Alt+Shift+T untuk buka, tahan klik untuk geser"
                : "Buka panel catatan dan tugas (Klik, Alt+Shift+T, atau tahan klik untuk geser)"
          }
          style={
            isNotchLaunching ? { opacity: 0, transition: "none" } : undefined
          }
          className={`notch-button group relative flex h-[116px] w-[22px] flex-col items-center justify-between rounded-l-[14px] bg-[#0a0a0a] py-3 text-[#f5f1e8] transition-colors hover:bg-[#171717] active:bg-[#222222] focus-visible:outline-2 focus-visible:outline-[#f5f1e8] focus-visible:outline-offset-[-2px] ${
            isFocusMode ? "notch-focus-mode" : ""
          } ${isNotchDragging ? "notch-dragging" : ""} ${
            isNotchLaunching ? "opacity-0 transition-none" : ""
          }`}
        >
          <svg
            className="pointer-events-none absolute -top-[13px] right-0 h-3.5 w-3.5 text-[#0a0a0a] transition-colors group-hover:text-[#171717] group-active:text-[#222222]"
            viewBox="0 0 16 16"
            fill="currentColor"
            aria-hidden="true"
          >
            <path d="M16 0 C16 8.837 8.837 16 0 16 L16 16 Z" />
          </svg>

          <span className="relative z-10 flex h-4 w-4 items-center justify-center text-[#f5f1e8]">
            <svg
              className="h-3.5 w-3.5"
              viewBox="0 0 16 16"
              fill="currentColor"
              aria-hidden="true"
            >
              <path d="M3 1h7l3 3v11H3V1zm6.5 1.5V5H12L9.5 2.5zM5 7v1.5h6V7H5zm0 3v1.5h4V10H5z" />
            </svg>
            {activeTaskCount === 0 && notchDot}
          </span>

          {isNotchDragging ? (
            <span
              className="relative z-10 flex flex-col items-center gap-1 text-[#f5f1e8]/85"
              aria-hidden="true"
            >
              <span className="h-0.5 w-3 rounded-full bg-current" />
              <span className="h-0.5 w-3 rounded-full bg-current" />
              <span className="h-0.5 w-3 rounded-full bg-current" />
            </span>
          ) : (
            activeTaskCount > 0 && (
              <span
                style={{ color: NOTCH_URGENCY_COLOR[notchUrgency] }}
                className="relative z-10 font-display text-[11px] font-semibold leading-none tracking-tight tabular-nums"
              >
                {badgeLabel}
                {notchDot}
              </span>
            )
          )}

          <span
            className="relative z-10 h-1 w-2.5 rounded-full bg-[#f5f1e8]/35"
            aria-hidden="true"
          />

          <svg
            className="pointer-events-none absolute -bottom-[13px] right-0 h-3.5 w-3.5 text-[#0a0a0a] transition-colors group-hover:text-[#171717] group-active:text-[#222222]"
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
    <div
      className="h-screen w-screen bg-transparent pr-[10px]"
      onMouseEnter={() => {
        isSidebarHoveredRef.current = true;
        cancelMouseLeaveClose();
        if (shouldHoverCancelClosing(activeCloseReasonRef.current)) {
          cancelClosingMorph();
        }
      }}
      onMouseLeave={() => {
        isSidebarHoveredRef.current = false;
        startMouseLeaveClose();
      }}
      onMouseMove={() => {
        if (!isSidebarHoveredRef.current) {
          isSidebarHoveredRef.current = true;
          cancelMouseLeaveClose();
          if (shouldHoverCancelClosing(activeCloseReasonRef.current)) {
            cancelClosingMorph();
          }
        }
      }}
      onClick={(event) => {
        if (
          event.target === event.currentTarget &&
          !isPinnedRef.current &&
          Date.now() - openedAtRef.current >= GAP_CLICK_GUARD_MS
        ) {
          handleHideClick();
        }
      }}
    >
      <main
        ref={panelMainRef}
        onPointerDownCapture={() => {
          if (morphPhaseRef.current === "closing") {
            cancelClosingMorph();
          }
        }}
        onAnimationEnd={(event) => {
          if (event.target !== event.currentTarget) {
            return;
          }
          if (event.animationName === "sidebar-morph-open") {
            shouldPlayOpenMorphRef.current = false;
            setShouldPlayOpenMorph(false);
            return;
          }
          if (
            event.animationName !== "sidebar-morph-close" ||
            morphPhaseRef.current !== "closing"
          ) {
            return;
          }
          const seq = activeCloseSeqRef.current;
          if (seq !== null) {
            finishRustAnimatedClose(seq);
          } else {
            finishLocalAnimatedClose();
          }
        }}
        onKeyDownCapture={() => {
          lastKeystrokeAtRef.current = Date.now();
          cancelClosingMorph();
        }}
        onInputCapture={() => {
          lastKeystrokeAtRef.current = Date.now();
          cancelClosingMorph();
        }}
        className={`dark-bento-panel relative flex h-full w-full flex-col rounded-[24px] p-2.5 text-ink select-none ${resolvePanelMorphClass(
          morphPhase,
          shouldPlayOpenMorph
        )}`}
      >
        <StatusBar
          onOpenPalette={() => {
            isCommandPaletteOpenRef.current = true;
            setIsCommandPaletteOpen(true);
            setCloseOverlaysSignal((n) => n + 1);
          }}
          authExpired={cache?.authExpired ?? false}
          offlineQueueCount={cache?.offlineQueue.length ?? 0}
          failedOpsCount={cache?.failedOps?.length ?? 0}
          isOffline={isOffline}
          isSyncing={isSyncing}
          isPinned={isPinned}
          isFocusMode={isFocusMode}
          lastSyncedAt={cache?.lastSyncedAt ?? null}
          completedTodayCount={completedStats.today}
          completedWeekCount={completedStats.week}
          errorMessage={errorMessage}
          wakeSecondsLeft={wakeSecondsLeft}
          updateStatus={updateStatus}
          restartConfirmPending={restartConfirmPending}
          onRefresh={handleRefresh}
          onTogglePin={handleTogglePin}
          onClose={handleHideClick}
          onRelogin={handleRelogin}
          onHoldWake={cancelAutoPopup}
          onRetryFailedOps={handleRetryFailedOps}
          onDiscardFailedOps={handleDiscardFailedOps}
          onDismissError={() => setErrorMessage(null)}
          onDownloadUpdate={handleDownloadUpdate}
          onInstallUpdate={() => handleInstallUpdate(false)}
        />

        <div className="relative flex min-h-0 flex-1 flex-col">
          {!isLoading && !cache ? (
            <div className="mt-1.5 flex flex-1 flex-col items-center justify-center gap-2 rounded-xl bg-surface p-4 text-center text-xs text-muted">
              <p>Data tugas tidak dapat dimuat dari penyimpanan lokal.</p>
              <button
                type="button"
                onClick={loadInitial}
                className="rounded-full bg-ink px-3 py-1 font-display text-xs font-semibold text-canvas transition hover:opacity-90 focus-visible:outline-2 focus-visible:outline-ink"
              >
                Coba lagi
              </button>
            </div>
          ) : (
            <ProjectList
              projects={cache?.projects ?? []}
              tasks={visibleTasks}
              projectColors={cache?.projectColors ?? {}}
              activeCategory={activeCategory}
              panelOpenSeq={panelOpenSeq}
              externalSyncSeq={externalSyncSeq}
              isLoadingCache={!hasLoadedCache}
              isSyncing={isSyncing}
              lastSyncedAt={cache?.lastSyncedAt ?? null}
              recentAddedTaskId={recentAddedTaskId}
              highlightedTaskIds={highlightedTaskIds}
              failedTaskIds={failedTaskIds}
              closeOverlaysSignal={closeOverlaysSignal}
              onSelectCategory={handleSelectCategory}
              onSetProjectColor={handleSetProjectColor}
              onCreateProject={handleCreateProject}
              onDeleteProject={handleDeleteProject}
              isOffline={isOffline}
              isFocusMode={isFocusMode}
              completedTodayCount={completedStats.today}
              showAllDoneCheck={showAllDoneCheck}
              starredTaskIds={visibleStarredTaskIds}
              cardLayouts={cache?.cardLayouts}
              allTabOrder={cache?.allTabOrder}
              layoutVersion={layoutVersion}
              isArranging={isArranging}
              onSetCardLayout={handleSetCardLayout}
              onReorderAllTab={handleReorderAllTab}
              onEnterArrangeMode={enterArrangeMode}
              onExitArrangeMode={() => exitArrangeMode({ showSessionUndo: true })}
              onResetTabLayout={handleResetTabLayout}
              onCompleteTask={handleCompleteTask}
              onUncompleteTask={handleUncompleteTask}
              onToggleStarTask={handleToggleStarTask}
              onFocusStarredTask={handlePaletteSelectTask}
              onCreateSubtask={handleCreateSubtask}
              onToggleSubtask={handleToggleSubtask}
              onDeleteSubtask={handleDeleteSubtask}
              onRequestDeleteTask={handleRequestDeleteTask}
              onUpdateTask={handleUpdateTask}
              onMoveTask={handleMoveTask}
              onSnoozeTask={handleSnoozeTask}
              onSetTaskDueDate={handleSetTaskDueDate}
              onOpenUrl={handleOpenExternalUrl}
              onRevealPath={handleRevealFilePath}
              editingDraft={editingDraft}
              onEditingDraftChange={handleEditingDraftChange}
              onClearCompleted={handleClearCompleted}
              onCopyText={handleCopyText}
              onFocusQuickAdd={handleFocusQuickAdd}
              onMenuOpenChange={handleMenuOpenChange}
            />
          )}

          {activeUndoToast && (
            <div
              key={activeUndoToast.id}
              role="status"
              aria-live="polite"
              className={`absolute right-1.5 bottom-1.5 left-1.5 z-30 overflow-hidden rounded-xl border border-hairline bg-ink text-xs text-canvas ${
                !isFocusMode ? "undo-toast-in" : ""
              }`}
            >
              <div className="flex items-center justify-between gap-2 px-2.5 py-1.5">
                <span className="truncate text-[11px] font-medium">
                  {activeUndoToast.label}
                </span>
                <button
                  type="button"
                  onClick={handleUndoToastClick}
                  className="shrink-0 rounded-full bg-canvas px-2.5 py-0.5 font-display text-[10.5px] font-semibold text-ink transition hover:opacity-90 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-canvas"
                >
                  Urungkan
                </button>
              </div>
              <div className="h-[2.5px] w-full bg-canvas/20" aria-hidden="true">
                <div
                  className={`h-full w-full bg-canvas ${
                    isFocusMode
                      ? "undo-countdown-bar-static"
                      : "undo-countdown-bar"
                  }`}
                />
              </div>
            </div>
          )}
        </div>

        <div className="shrink-0 border-t border-hairline-soft pt-1.5">
          <QuickAdd
            projects={cache?.projects ?? []}
            projectColors={cache?.projectColors ?? {}}
            activeCategory={activeCategory}
            targetProjectId={selectedProjectId}
            mode={quickAddMode}
            text={quickAddText}
            closeOverlaysSignal={closeOverlaysSignal}
            onModeChange={setQuickAddMode}
            onTextChange={setQuickAddText}
            onCycleTargetProject={handleCycleTargetProject}
            onSubmitNote={handleAddNote}
            onSubmitTodo={handleAddTodo}
            onAutocompleteOpenChange={handleQuickAddAutocompleteOpenChange}
            inputRef={quickAddInputRef}
            disabled={isLoading || !cache}
          />
        </div>

        {toastMessage && !activeUndoToast && (
          <div
            role="status"
            aria-live="polite"
            className="pointer-events-none absolute bottom-14 left-1/2 z-40 max-w-[calc(100%-24px)] -translate-x-1/2 rounded-full bg-ink px-3 py-1 text-[11px] font-semibold text-canvas"
          >
            <span className="block fade-text">{toastMessage}</span>
          </div>
        )}

        <CommandPalette
          isOpen={isCommandPaletteOpen}
          isFocusMode={isFocusMode}
          projects={cache?.projects ?? []}
          projectColors={cache?.projectColors ?? {}}
          tasks={visibleTasks}
          actions={paletteActions}
          onClose={() => {
            isCommandPaletteOpenRef.current = false;
            setIsCommandPaletteOpen(false);
          }}
          onSelectTask={handlePaletteSelectTask}
        />
      </main>
    </div>
  );
}

export default App;
