import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";
import type {
  AppCache,
  AuthStatus,
  CardLayout,
  FailedOp,
  OfflineOp,
  Project,
  TaskItem,
  UpdateTaskPatch,
  WriteResult,
} from "../types";

export const MAX_TITLE_LENGTH = 1024;
export const MAX_NOTES_LENGTH = 8192;
export const MAX_PROJECT_TITLE_LENGTH = 100;
export const DOUBLE_CLICK_DEFER_MS = 500;

export function createDeferredAction(delayMs: number): {
  schedule(fn: () => void): void;
  cancel(): void;
  flush(): void;
} {
  let timer: ReturnType<typeof setTimeout> | null = null;
  let pending: (() => void) | null = null;
  const cancel = () => {
    if (timer !== null) {
      clearTimeout(timer);
      timer = null;
    }
    pending = null;
  };
  const flush = () => {
    const fn = pending;
    cancel();
    fn?.();
  };
  return {
    schedule(fn: () => void) {
      cancel();
      pending = fn;
      timer = setTimeout(flush, delayMs);
    },
    cancel,
    flush,
  };
}

export function isTabDocked(
  chipLeft: number,
  threshold: number,
  wasDocked: boolean,
  hysteresis = 4
): boolean {
  return wasDocked ? chipLeft < threshold + hysteresis : chipLeft < threshold;
}

export function clampTaskText(
  title: string,
  notes: string | null = null
): { title: string; notes: string | null } {
  return {
    title: title.trim().slice(0, MAX_TITLE_LENGTH),
    notes: notes === null ? null : notes.trim().slice(0, MAX_NOTES_LENGTH),
  };
}

export function getFailedTaskIds(
  failedOps: FailedOp[] | null | undefined
): Set<string> {
  const ids = new Set<string>();
  if (!failedOps) {
    return ids;
  }
  for (const item of failedOps) {
    const op = item.op;
    if (op.type === "createTask") {
      ids.add(op.tempId);
    } else {
      ids.add(op.taskId);
    }
  }
  return ids;
}

export function ping(): Promise<string> {
  return invoke<string>("ping");
}

export function expandSidebar(
  focus = true,
  userInitiated = false
): Promise<boolean> {
  return invoke<boolean>("expand_sidebar", { focus, userInitiated });
}

export const NOTCH_CLICK_SLOP_PX = 4;

export function exceededPointerSlop(
  startX: number,
  startY: number,
  currentX: number,
  currentY: number,
  thresholdPx = NOTCH_CLICK_SLOP_PX
): boolean {
  const dx = currentX - startX;
  const dy = currentY - startY;
  return dx * dx + dy * dy > thresholdPx * thresholdPx;
}

export const SWIPE_LOCK_DISTANCE_PX = 14;
export const SWIPE_DIRECTION_RATIO = 1.5;
export const SWIPE_TRIGGER_RATIO = 0.4;

export type SwipeMoveDecision = "pending" | "lock" | "cancel";
export type SwipeResolveAction = "none" | "complete" | "snooze-tomorrow";

export function evaluateSwipeMove(
  dx: number,
  dy: number,
  options?: {
    deadzonePx?: number;
    ratio?: number;
    hasTextSelection?: boolean;
  }
): SwipeMoveDecision {
  if (
    options?.hasTextSelection ||
    !Number.isFinite(dx) ||
    !Number.isFinite(dy)
  ) {
    return "cancel";
  }
  const deadzone = options?.deadzonePx ?? SWIPE_LOCK_DISTANCE_PX;
  const ratio = options?.ratio ?? SWIPE_DIRECTION_RATIO;
  const absDx = Math.abs(dx);
  const absDy = Math.abs(dy);
  if (absDx >= deadzone && absDx > absDy * ratio) {
    return "lock";
  }
  if (absDy >= deadzone) {
    return "cancel";
  }
  return "pending";
}

export function resolveSwipeAction(
  dx: number,
  cardWidth: number,
  thresholdRatio = SWIPE_TRIGGER_RATIO
): SwipeResolveAction {
  if (
    !Number.isFinite(dx) ||
    !Number.isFinite(cardWidth) ||
    cardWidth <= 0 ||
    !Number.isFinite(thresholdRatio) ||
    thresholdRatio <= 0
  ) {
    return "none";
  }
  const threshold = cardWidth * thresholdRatio;
  if (dx >= threshold) {
    return "complete";
  }
  if (dx <= -threshold) {
    return "snooze-tomorrow";
  }
  return "none";
}

export function collapseSidebar(): Promise<boolean> {
  return invoke<boolean>("collapse_sidebar");
}

export function confirmAnimatedCollapse(seq: number): Promise<boolean> {
  return invoke<boolean>("confirm_animated_collapse", { seq });
}

export function cancelAnimatedCollapse(seq: number): Promise<boolean> {
  return invoke<boolean>("cancel_animated_collapse", { seq });
}

export function toggleSidebar(): Promise<boolean> {
  return invoke<boolean>("toggle_sidebar");
}

export function getSidebarOpen(): Promise<boolean> {
  return invoke<boolean>("get_sidebar_open");
}

export function setPinned(pinned: boolean): Promise<boolean> {
  return invoke<boolean>("set_pinned", { pinned });
}

export function getPinned(): Promise<boolean> {
  return invoke<boolean>("get_pinned");
}

export function getFocusMode(): Promise<boolean> {
  return invoke<boolean>("get_focus_mode");
}

export type FocusModeSetting = "off" | "1h" | "indefinite";

export function setFocusMode(mode: FocusModeSetting): Promise<boolean> {
  return invoke<boolean>("set_focus_mode", { mode });
}

export const THEME_MODES = ["system", "light", "dark"] as const;
export type ThemeMode = (typeof THEME_MODES)[number];
export type ResolvedTheme = "light" | "dark";
export const THEME_STORAGE_KEY = "see-theme-mode";

export function normalizeThemeMode(raw: unknown): ThemeMode {
  if (typeof raw === "string") {
    const normalized = raw.trim().toLowerCase();
    if (
      normalized === "system" ||
      normalized === "light" ||
      normalized === "dark"
    ) {
      return normalized;
    }
  }
  return "system";
}

export function resolveTheme(
  mode: ThemeMode,
  systemPrefersDark: boolean
): ResolvedTheme {
  if (mode === "light") {
    return "light";
  }
  if (mode === "dark") {
    return "dark";
  }
  return systemPrefersDark ? "dark" : "light";
}

export function setThemeMode(mode: ThemeMode): Promise<void> {
  return invoke<void>("set_theme_mode", { mode });
}

export function closeQuickCapture(): Promise<boolean> {
  return invoke<boolean>("close_quick_capture");
}

export function moveNotchToCursor(persist = false): Promise<number> {
  return invoke<number>("move_notch_to_cursor", { persist });
}

export function setPanelHeight(
  logicalHeight: number,
  animate = false
): Promise<void> {
  return invoke<void>("set_panel_height", { logicalHeight, animate });
}

export function shouldAnimatePanelHeight(options: {
  firstAfterOpen: boolean;
  reducedMotion: boolean;
  focusMode: boolean;
}): boolean {
  return (
    !options.firstAfterOpen && !options.reducedMotion && !options.focusMode
  );
}

export type UpdateStatusKind =
  | "idle"
  | "available"
  | "downloading"
  | "ready"
  | "upToDate"
  | "error";

export interface UpdateStatus {
  status: UpdateStatusKind;
  version?: string;
  message?: string;
  manual?: boolean;
}

export function getUpdateState(): Promise<UpdateStatus> {
  return invoke<UpdateStatus>("get_update_state");
}

export function checkForUpdate(): Promise<UpdateStatus> {
  return invoke<UpdateStatus>("check_for_update");
}

export function downloadUpdate(): Promise<UpdateStatus> {
  return invoke<UpdateStatus>("download_update");
}

export function installUpdate(): Promise<void> {
  return invoke<void>("install_update");
}

export function onUpdateStatus(
  handler: (status: UpdateStatus) => void
): Promise<UnlistenFn> {
  return listen<UpdateStatus>("update-status", (event) => {
    handler(event.payload);
  });
}

export type RestartAction = "confirm-draft" | "install";

export function resolveRestartAction(state: {
  hasDraft: boolean;
  alreadyConfirmed: boolean;
}): RestartAction {
  if (state.hasDraft && !state.alreadyConfirmed) {
    return "confirm-draft";
  }
  return "install";
}

export type SidebarCloseReason = "blur" | "outside-click" | "toggle";
export type ActiveCloseReason = SidebarCloseReason | "mouse-leave" | "manual";

export interface SidebarWillClosePayload {
  seq: number;
  reason: SidebarCloseReason;
}

export function onSidebarStateChanged(
  handler: (isOpen: boolean) => void
): Promise<UnlistenFn> {
  return listen<boolean>("sidebar-state-changed", (event) => {
    handler(event.payload);
  });
}

export function onSidebarWillClose(
  handler: (payload: SidebarWillClosePayload) => void
): Promise<UnlistenFn> {
  return listen<SidebarWillClosePayload>("sidebar-will-close", (event) => {
    handler(event.payload);
  });
}

export function onQuickCaptureOpened(
  handler: (payload: { prefill: string }) => void
): Promise<UnlistenFn> {
  return listen<{ prefill: string }>("quick-capture-opened", (event) => {
    handler(event.payload);
  });
}

export function onQuickCaptureClosed(handler: () => void): Promise<UnlistenFn> {
  return listen("quick-capture-closed", () => {
    handler();
  });
}

export function onFocusModeChanged(
  handler: (active: boolean) => void
): Promise<UnlistenFn> {
  return listen<boolean>("focus-mode-changed", (event) => {
    handler(event.payload);
  });
}

export function onThemeModeChanged(
  handler: (mode: ThemeMode) => void
): Promise<UnlistenFn> {
  return listen<string>("theme-mode-changed", (event) => {
    handler(normalizeThemeMode(event.payload));
  });
}

export function onTraySyncNow(handler: () => void): Promise<UnlistenFn> {
  return listen("tray-sync-now", () => {
    handler();
  });
}

export function onTrayReloginGoogle(handler: () => void): Promise<UnlistenFn> {
  return listen("tray-relogin-google", () => {
    handler();
  });
}

export function onTrayInstallUpdate(handler: () => void): Promise<UnlistenFn> {
  return listen("tray-install-update", () => {
    handler();
  });
}

export function onPowerSyncPause(handler: () => void): Promise<UnlistenFn> {
  return listen("power-sync-pause", () => {
    handler();
  });
}

export function onPowerSyncResume(handler: () => void): Promise<UnlistenFn> {
  return listen("power-sync-resume", () => {
    handler();
  });
}

export function onPowerAutoPopup(
  handler: (durationSeconds: number) => void
): Promise<UnlistenFn> {
  return listen<number>("power-auto-popup", (event) => {
    handler(event.payload);
  });
}

export function onWakeToastClicked(handler: () => void): Promise<UnlistenFn> {
  return listen("wake-toast-clicked", () => {
    handler();
  });
}

export function loadCache(): Promise<AppCache> {
  return invoke<AppCache>("load_cache");
}

export function saveCache(cache: AppCache): Promise<void> {
  return invoke<void>("save_cache", { cache });
}

export function googleLogin(): Promise<AuthStatus> {
  return invoke<AuthStatus>("google_login");
}

export function getAuthStatus(): Promise<AuthStatus> {
  return invoke<AuthStatus>("get_auth_status");
}

export function getLocalDateString(offsetDays = 0): string {
  const date = new Date();
  date.setDate(date.getDate() + offsetDays);
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
}

export function countActiveTasks(tasks: TaskItem[]): number {
  const allIds = new Set(tasks.map((t) => t.id));
  let count = 0;
  for (const task of tasks) {
    if (!task.completed && (!task.parentId || !allIds.has(task.parentId))) {
      count += 1;
    }
  }
  return count;
}

/**
 * Counts top-level (and orphan subtask) completions falling on today's local
 * date and within the current Monday-start local week.
 */
export function countCompletedStats(
  tasks: TaskItem[],
  now: Date = new Date()
): { today: number; week: number } {
  const allIds = new Set(tasks.map((t) => t.id));
  const todayStart = new Date(
    now.getFullYear(),
    now.getMonth(),
    now.getDate()
  ).getTime();
  const tomorrowStart = new Date(
    now.getFullYear(),
    now.getMonth(),
    now.getDate() + 1
  ).getTime();
  const daysSinceMonday = (now.getDay() + 6) % 7;
  const weekStart = new Date(
    now.getFullYear(),
    now.getMonth(),
    now.getDate() - daysSinceMonday
  ).getTime();
  const nextWeekStart = new Date(
    now.getFullYear(),
    now.getMonth(),
    now.getDate() - daysSinceMonday + 7
  ).getTime();

  let today = 0;
  let week = 0;
  for (const task of tasks) {
    if (!task.completed || !task.completedAt) {
      continue;
    }
    if (task.parentId && allIds.has(task.parentId)) {
      continue;
    }
    const ms = Date.parse(task.completedAt);
    if (Number.isNaN(ms)) {
      continue;
    }
    if (ms >= todayStart && ms < tomorrowStart) {
      today += 1;
    }
    if (ms >= weekStart && ms < nextWeekStart) {
      week += 1;
    }
  }
  return { today, week };
}

export function didCompleteLastSubtask(
  tasks: TaskItem[],
  toggledSubtask: TaskItem
): string | null {
  if (toggledSubtask.completed || !toggledSubtask.parentId) {
    return null;
  }
  const parent = tasks.find((t) => t.id === toggledSubtask.parentId);
  if (!parent || parent.completed) {
    return null;
  }
  const hasOtherIncomplete = tasks.some(
    (t) =>
      t.parentId === parent.id &&
      t.id !== toggledSubtask.id &&
      !t.completed
  );
  return hasOtherIncomplete ? null : parent.id;
}

export type NotchUrgency = "overdue" | "today" | "neutral";

export function getNotchUrgency(
  tasks: TaskItem[],
  todayDateStr: string
): NotchUrgency {
  let hasToday = false;
  for (const task of tasks) {
    if (task.completed || !task.dueDate) {
      continue;
    }
    if (task.dueDate < todayDateStr) {
      return "overdue";
    }
    if (task.dueDate === todayDateStr) {
      hasToday = true;
    }
  }
  return hasToday ? "today" : "neutral";
}

function createTaskSignature(
  projectId: string,
  title: string,
  notes: string | null | undefined,
  dueDate: string | null | undefined
): string {
  return `${projectId}\u0000${title.trim()}\u0000${(notes ?? "").trim()}\u0000${dueDate ?? ""}`;
}

export function detectExternalTaskChanges(
  prevTasks: TaskItem[],
  nextTasks: TaskItem[],
  flushedOfflineCreates?: Iterable<OfflineOp>
): string[] {
  const prevById = new Map<string, TaskItem>();
  for (const task of prevTasks) {
    prevById.set(task.id, task);
  }

  const flushedCreateCounts = new Map<string, number>();
  if (flushedOfflineCreates) {
    for (const op of flushedOfflineCreates) {
      if (op.type === "createTask") {
        const sig = createTaskSignature(
          op.projectId,
          op.title,
          op.notes,
          op.dueDate
        );
        flushedCreateCounts.set(sig, (flushedCreateCounts.get(sig) ?? 0) + 1);
      }
    }
  }

  const changedIds: string[] = [];
  for (const next of nextTasks) {
    const prev = prevById.get(next.id);
    if (!prev) {
      const sig = createTaskSignature(
        next.projectId,
        next.title,
        next.notes,
        next.dueDate
      );
      const pendingCount = flushedCreateCounts.get(sig) ?? 0;
      if (pendingCount > 0) {
        flushedCreateCounts.set(sig, pendingCount - 1);
        continue;
      }
      changedIds.push(next.id);
      continue;
    }
    const prevNotes = prev.notes ?? "";
    const nextNotes = next.notes ?? "";
    const prevDue = prev.dueDate ?? null;
    const nextDue = next.dueDate ?? null;
    if (
      prev.title !== next.title ||
      prevNotes !== nextNotes ||
      prevDue !== nextDue ||
      prev.completed !== next.completed
    ) {
      changedIds.push(next.id);
    }
  }
  return changedIds;
}

export function didExternalLayoutChange(
  prevTasks: TaskItem[],
  nextTasks: TaskItem[]
): boolean {
  const nextById = new Map<string, TaskItem>();
  for (const task of nextTasks) {
    nextById.set(task.id, task);
  }
  for (const prev of prevTasks) {
    const next = nextById.get(prev.id);
    if (!next || next.projectId !== prev.projectId) {
      return true;
    }
  }
  const prevAllIds = new Set(prevTasks.map((t) => t.id));
  const nextAllIds = new Set(nextTasks.map((t) => t.id));
  const prevTopIds = prevTasks
    .filter((t) => !t.parentId || !prevAllIds.has(t.parentId))
    .map((t) => t.id);
  const nextTopIds = nextTasks
    .filter((t) => !t.parentId || !nextAllIds.has(t.parentId))
    .map((t) => t.id);
  if (prevTopIds.length !== nextTopIds.length) {
    return true;
  }
  for (let i = 0; i < prevTopIds.length; i += 1) {
    if (prevTopIds[i] !== nextTopIds[i]) {
      return true;
    }
  }
  return false;
}

export const PROJECT_COLOR_IDS = [
  "amber",
  "blue",
  "coral",
  "plum",
  "sage",
  "teal",
] as const;

export type ProjectColorId = (typeof PROJECT_COLOR_IDS)[number];

export const PROJECT_COLOR_HEX: Record<ProjectColorId, string> = {
  amber: "#f4d18c",
  blue: "#b7d4f6",
  coral: "#f3b9aa",
  plum: "#f4bdd3",
  sage: "#d9e3ac",
  teal: "#a7e3d6",
};

// Lightness-only pastel shades per category; every shade meets WCAG AA (>= 4.5:1)
// against #1e1f22 at both 100% and 75% alpha.
export const PROJECT_CARD_SHADES: Record<ProjectColorId, readonly string[]> = {
  amber: ["#f1c670", "#f4d18c", "#f6daa3", "#f8e4bb"],
  blue: ["#9cc4f3", "#b7d4f6", "#cee2f9", "#dfecfb"],
  coral: ["#efa38f", "#f3b9aa", "#f6cbc0", "#f9ded7"],
  plum: ["#f0a3c2", "#f4bdd3", "#f8d3e2", "#fae0eb"],
  sage: ["#cfdb95", "#d9e3ac", "#e2e9bf", "#eaf0d2"],
  teal: ["#90dccb", "#a7e3d6", "#bae9df", "#ceefe8"],
};

export function hashTaskId(taskId: string): number {
  let hash = 2166136261;
  for (let i = 0; i < taskId.length; i += 1) {
    hash ^= taskId.charCodeAt(i);
    hash = Math.imul(hash, 16777619);
  }
  return hash >>> 0;
}

export function getTaskCardColorHex(
  projectColorId: string | undefined,
  taskId: string
): string {
  const colorId: ProjectColorId =
    projectColorId &&
    (PROJECT_COLOR_IDS as readonly string[]).includes(projectColorId)
      ? (projectColorId as ProjectColorId)
      : "amber";
  const shades = PROJECT_CARD_SHADES[colorId];
  return shades[hashTaskId(taskId) % shades.length];
}

export function resolveProjectColorId(
  projectId: string,
  projectColors: Record<string, string>,
  fallbackIndex: number
): ProjectColorId {
  const saved = projectColors[projectId];
  if (
    saved &&
    (PROJECT_COLOR_IDS as readonly string[]).includes(saved)
  ) {
    return saved as ProjectColorId;
  }
  const safeIdx =
    ((fallbackIndex % PROJECT_COLOR_IDS.length) + PROJECT_COLOR_IDS.length) %
    PROJECT_COLOR_IDS.length;
  return PROJECT_COLOR_IDS[safeIdx];
}

export function daysUntilAutoDelete(
  completedAt: string | null | undefined,
  nowMs = Date.now(),
  retentionDays = 7
): number | null {
  if (!completedAt || !completedAt.trim()) {
    return null;
  }
  const completedMs = Date.parse(completedAt);
  if (Number.isNaN(completedMs)) {
    return null;
  }
  const elapsedDays = Math.max(0, Math.floor((nowMs - completedMs) / 86_400_000));
  return Math.max(1, retentionDays - elapsedDays);
}

export type MorphPhase = "closed" | "open" | "closing";
export type MorphEvent =
  | "rustOpen"
  | "rustClosed"
  | "startClosing"
  | "cancelClosing"
  | "collapseFailed";

export function transitionMorphPhase(
  current: MorphPhase,
  event: MorphEvent
): MorphPhase {
  switch (event) {
    case "rustOpen":
      return "open";
    case "rustClosed":
      return "closed";
    case "startClosing":
      return current === "open" ? "closing" : current;
    case "cancelClosing":
    case "collapseFailed":
      return current === "closing" ? "open" : current;
  }
}

export function nextPlayOpenMorph(
  prevPhase: MorphPhase,
  nextPhase: MorphPhase,
  currentPlayOpenMorph: boolean
): boolean {
  if (nextPhase === "closed") {
    return false;
  }
  if (prevPhase === "closed" && nextPhase === "open") {
    return true;
  }
  if (
    nextPhase === "closing" ||
    (prevPhase === "closing" && nextPhase === "open")
  ) {
    return false;
  }
  return currentPlayOpenMorph;
}

export function resolvePanelMorphClass(
  phase: MorphPhase,
  playOpenMorph: boolean
): "sidebar-morph-closing" | "sidebar-morph-open" | "" {
  if (phase === "closing") {
    return "sidebar-morph-closing";
  }
  if (phase === "open" && playOpenMorph) {
    return "sidebar-morph-open";
  }
  return "";
}

export function shouldHoverCancelClosing(
  reason: ActiveCloseReason | null
): boolean {
  return reason === "mouse-leave";
}

export function prefersReducedMotion(): boolean {
  return (
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );
}

export type ComposeMode = "note" | "todo";

export interface EditingDraft {
  taskId: string;
  text: string;
}

export const TYPING_GRACE_MS = 1500;

export function hasActiveDraftOrTyping(state: {
  nowMs: number;
  lastKeystrokeAt: number;
  quickAddText: string;
  editingDraft: EditingDraft | null;
  graceMs?: number;
}): boolean {
  const grace = state.graceMs ?? TYPING_GRACE_MS;
  const recentlyTyped =
    state.lastKeystrokeAt > 0 && state.nowMs - state.lastKeystrokeAt < grace;
  const hasQuickAddDraft = state.quickAddText.trim().length > 0;
  const hasEditingDraft = state.editingDraft !== null;
  return recentlyTyped || hasQuickAddDraft || hasEditingDraft;
}

export function getSharpCardId(
  editingTaskId: string | null,
  tasks: readonly Pick<TaskItem, "id" | "parentId">[],
  visibleCardIds: readonly string[]
): string | null {
  if (!editingTaskId) {
    return null;
  }
  const editedTask = tasks.find((t) => t.id === editingTaskId);
  if (!editedTask) {
    return null;
  }
  const sharpId = editedTask.parentId ? editedTask.parentId : editedTask.id;
  return visibleCardIds.includes(sharpId) ? sharpId : null;
}

export type EscapeAction =
  | "ignore"
  | "close-overlay"
  | "blur-quick-add"
  | "close-panel";

export function resolveEscapeAction(state: {
  isOpen: boolean;
  isComposing: boolean;
  repeat: boolean;
  hasOpenOverlay: boolean;
  hasCommandPalette?: boolean;
  isArranging?: boolean;
  isQuickAddFocused: boolean;
  isPinned: boolean;
}): EscapeAction {
  if (!state.isOpen || state.isComposing || state.repeat) {
    return "ignore";
  }
  if (state.hasOpenOverlay || state.hasCommandPalette || state.isArranging) {
    return "close-overlay";
  }
  if (state.isQuickAddFocused) {
    return "blur-quick-add";
  }
  if (!state.isPinned) {
    return "close-panel";
  }
  return "ignore";
}

export type PanelShortcutAction =
  | { type: "none" }
  | { type: "toggle-command-palette" }
  | { type: "undo" }
  | { type: "select-category"; index: number }
  | { type: "focus-quick-add" }
  | { type: "toggle-focused-card" };

export function resolvePanelShortcut(input: {
  key: string;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
  isComposing: boolean;
  repeat: boolean;
  isPanelOpen: boolean;
  isCommandPaletteOpen: boolean;
  isQuickCaptureOpen: boolean;
  isTypingTarget: boolean;
  isArranging?: boolean;
  isCardFocused: boolean;
  categoryCount: number;
}): PanelShortcutAction {
  if (
    !input.isPanelOpen ||
    input.isQuickCaptureOpen ||
    input.isComposing ||
    input.repeat
  ) {
    return { type: "none" };
  }
  if (
    (input.ctrlKey || input.metaKey) &&
    !input.altKey &&
    input.key.toLowerCase() === "k"
  ) {
    return { type: "toggle-command-palette" };
  }
  if (input.isCommandPaletteOpen || input.isTypingTarget) {
    return { type: "none" };
  }
  if (
    (input.ctrlKey || input.metaKey) &&
    !input.altKey &&
    !input.shiftKey &&
    !input.isArranging &&
    input.key.toLowerCase() === "z"
  ) {
    return { type: "undo" };
  }
  if (input.ctrlKey || input.altKey || input.metaKey) {
    return { type: "none" };
  }
  if (input.key >= "1" && input.key <= "9") {
    const index = Number(input.key) - 1;
    return index < input.categoryCount
      ? { type: "select-category", index }
      : { type: "none" };
  }
  if (input.key.toLowerCase() === "n") {
    return { type: "focus-quick-add" };
  }
  if (input.key === " " && input.isCardFocused) {
    return { type: "toggle-focused-card" };
  }
  return { type: "none" };
}

export function shouldPauseAutoClose(state: {
  isPinned: boolean;
  isHovered: boolean;
  isTyping: boolean;
  hasPendingUndo?: boolean;
  hasPendingComplete?: boolean;
  hasOpenMenu?: boolean;
  isArranging?: boolean;
}): boolean {
  return (
    state.isPinned ||
    state.isHovered ||
    state.isTyping ||
    Boolean(state.hasPendingUndo) ||
    Boolean(state.hasPendingComplete) ||
    Boolean(state.hasOpenMenu) ||
    Boolean(state.isArranging)
  );
}

export function isAuthExpiredError(err: unknown): boolean {
  return String(err).startsWith("AUTH_EXPIRED:");
}

export function isNetworkError(err: unknown): boolean {
  return String(err).startsWith("NETWORK_ERROR:");
}

export function isNotFoundError(err: unknown): boolean {
  return String(err).startsWith("NOT_FOUND:");
}

export type SyncSource = "manual" | "background" | "periodic";

export function coalescePendingSync(
  active: SyncSource | null,
  pending: SyncSource | null,
  incoming: SyncSource
): SyncSource | null {
  if (incoming === "manual") {
    return active === "manual" ? pending : "manual";
  }
  if (incoming === "background") {
    return pending === "manual" ? pending : "background";
  }
  return pending;
}

export function shouldRunSync(
  source: SyncSource,
  state: { powerPaused: boolean; isOnline: boolean; authExpired: boolean }
): boolean {
  if (source === "manual") {
    return true;
  }
  return !state.powerPaused && state.isOnline && !state.authExpired;
}

export function fetchInitialData(): Promise<AppCache> {
  return loadCache();
}

export function syncNow(): Promise<AppCache> {
  return invoke<AppCache>("sync_google_data");
}

export async function reloginGoogle(current: AppCache): Promise<AppCache> {
  const status = await googleLogin();
  return {
    ...current,
    authExpired: status.authExpired,
  };
}

export function parseNoteQuickAdd(raw: string): {
  title: string;
  notes: string;
  subtasks: string[];
} {
  const trimmed = raw.trim();
  if (!trimmed) {
    return { title: "", notes: "", subtasks: [] };
  }
  const lines = trimmed.split(/\r?\n/);
  if (lines.length > 1) {
    const title = lines[0].trim();
    const noteLines: string[] = [];
    const subtasks: string[] = [];
    for (const line of lines.slice(1)) {
      const bulletMatch = line.trim().match(/^[-*]\s+(.+)/);
      if (bulletMatch) {
        subtasks.push(bulletMatch[1].trim());
      } else {
        noteLines.push(line);
      }
    }
    const rest = noteLines.join("\n").trim();
    const notes = rest.length > 0 ? rest : subtasks.length > 0 ? "" : title;
    return { title, notes, subtasks };
  }
  const title = trimmed.split(/\s+/).slice(0, 5).join(" ");
  return { title, notes: trimmed, subtasks: [] };
}

export function parseTodoQuickAdd(raw: string): {
  title: string;
  subtasks: string[];
} {
  const lines = raw
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line.length > 0);
  if (lines.length === 0) {
    return { title: "", subtasks: [] };
  }
  const title = lines[0];
  const subtasks = lines
    .slice(1)
    .map((line) => line.replace(/^[-*](?:\s+|$)/, "").trim())
    .filter((line) => line.length > 0);
  return { title, subtasks };
}

export function createTask(
  projectId: string,
  rawTitle: string,
  dueDate: string | null = null,
  notes: string | null = null,
  parentId: string | null = null
): Promise<WriteResult> {
  const clamped = clampTaskText(rawTitle, notes);
  return invoke<WriteResult>("create_task", {
    projectId,
    title: clamped.title,
    dueDate,
    notes: clamped.notes,
    parentId,
  });
}

export function completeTask(
  projectId: string,
  taskId: string
): Promise<WriteResult> {
  return invoke<WriteResult>("complete_task", { projectId, taskId });
}

export function uncompleteTask(
  projectId: string,
  taskId: string
): Promise<WriteResult> {
  return invoke<WriteResult>("uncomplete_task", { projectId, taskId });
}

export function deleteTask(
  projectId: string,
  taskId: string
): Promise<WriteResult> {
  return invoke<WriteResult>("delete_task", { projectId, taskId });
}

export function setProjectColor(
  projectId: string,
  color: string | null
): Promise<AppCache> {
  return invoke<AppCache>("set_project_color", { projectId, color });
}

export const MAX_STARRED_TASKS = 3;

export function setStarredTaskIds(taskIds: string[]): Promise<AppCache> {
  return invoke<AppCache>("set_starred_task_ids", { taskIds });
}

export function toggleStarTaskIds(
  currentIds: string[],
  taskId: string,
  max = MAX_STARRED_TASKS
): { nextIds: string[]; evictedId: string | null; isStarred: boolean } {
  const unique: string[] = [];
  for (const id of currentIds) {
    if (id && !unique.includes(id)) {
      unique.push(id);
    }
  }
  const existingIdx = unique.indexOf(taskId);
  if (existingIdx >= 0) {
    unique.splice(existingIdx, 1);
    return { nextIds: unique, evictedId: null, isStarred: false };
  }
  const safeMax = Math.max(1, max);
  unique.push(taskId);
  if (unique.length > safeMax) {
    const evictedId = unique[0] ?? null;
    return {
      nextIds: unique.slice(unique.length - safeMax),
      evictedId,
      isStarred: true,
    };
  }
  return { nextIds: unique, evictedId: null, isStarred: true };
}

export function setCardLayout(
  tabKey: string,
  taskId: string,
  layout: CardLayout | null
): Promise<AppCache> {
  return invoke<AppCache>("set_card_layout", { tabKey, taskId, layout });
}

export function setBentoLayoutState(params: {
  tabKey?: string | null;
  cardLayouts?: Record<string, CardLayout> | null;
  allTabOrder?: string[] | null;
}): Promise<AppCache> {
  return invoke<AppCache>("set_bento_layout_state", {
    tabKey: params.tabKey ?? null,
    cardLayouts: params.cardLayouts ?? null,
    allTabOrder: params.allTabOrder ?? null,
  });
}

function clampSpan(value: number): 1 | 2 {
  if (!Number.isFinite(value)) {
    return 1;
  }
  return Math.round(value) >= 2 ? 2 : 1;
}

export function clampCardLayout(layout: {
  colSpan: number;
  rowSpan: number;
}): CardLayout {
  return {
    colSpan: clampSpan(layout.colSpan),
    rowSpan: clampSpan(layout.rowSpan),
  };
}

export const CARD_LAYOUT_PRESETS: readonly CardLayout[] = [
  { colSpan: 1, rowSpan: 1 },
  { colSpan: 2, rowSpan: 1 },
  { colSpan: 1, rowSpan: 2 },
  { colSpan: 2, rowSpan: 2 },
];

export function getNextCardLayoutPreset(current: CardLayout): CardLayout {
  const idx = CARD_LAYOUT_PRESETS.findIndex(
    (p) => p.colSpan === current.colSpan && p.rowSpan === current.rowSpan
  );
  return CARD_LAYOUT_PRESETS[(idx + 1) % CARD_LAYOUT_PRESETS.length];
}

export function isNoteTask(
  task: Pick<TaskItem, "notes" | "dueDate">
): boolean {
  return Boolean(task.notes && task.notes.trim().length > 0) && !task.dueDate;
}

export function getEffectiveCardLayout(
  task: Pick<TaskItem, "id" | "notes" | "dueDate">,
  tabKey: string,
  cardLayouts?: Record<string, Record<string, CardLayout>>
): CardLayout {
  const saved = cardLayouts?.[tabKey]?.[task.id];
  if (saved) {
    return clampCardLayout(saved);
  }
  return { colSpan: isNoteTask(task) ? 2 : 1, rowSpan: 1 };
}

// Active tab only: other tabs keep their derived default (note/to-do width).
export function getLayoutToLockOnTaskChange(
  task: Pick<TaskItem, "id" | "notes" | "dueDate">,
  tabKey: string,
  cardLayouts: Record<string, Record<string, CardLayout>> | undefined,
  next: { notes?: string; dueDate?: string | null }
): CardLayout | null {
  if (tabKey === "completed" || cardLayouts?.[tabKey]?.[task.id]) {
    return null;
  }
  const before = getEffectiveCardLayout(task, tabKey, cardLayouts);
  const after = getEffectiveCardLayout(
    { ...task, ...next },
    tabKey,
    cardLayouts
  );
  return before.colSpan === after.colSpan ? null : before;
}

export function mergeAllTabOrder(
  allTabOrder: string[] | undefined,
  visibleIds: string[]
): string[] {
  if (!allTabOrder || allTabOrder.length === 0) {
    return visibleIds.slice();
  }
  const visibleSet = new Set(visibleIds);
  const knownInOrder: string[] = [];
  const knownSet = new Set<string>();
  for (const id of allTabOrder) {
    if (visibleSet.has(id) && !knownSet.has(id)) {
      knownSet.add(id);
      knownInOrder.push(id);
    }
  }
  const unknownIds = visibleIds.filter((id) => !knownSet.has(id));
  return [...unknownIds, ...knownInOrder];
}

export function reorderIds(
  ids: readonly string[],
  draggedId: string,
  targetId: string
): string[] {
  const fromIdx = ids.indexOf(draggedId);
  const toIdx = ids.indexOf(targetId);
  if (fromIdx < 0 || toIdx < 0 || fromIdx === toIdx) {
    return ids.slice();
  }
  const next = ids.slice();
  const [moved] = next.splice(fromIdx, 1);
  next.splice(toIdx, 0, moved);
  return next;
}

export function computeRowUnit(heights: number[]): number {
  let minHeight = Infinity;
  for (const h of heights) {
    if (Number.isFinite(h) && h > 0 && h < minHeight) {
      minHeight = h;
    }
  }
  if (!Number.isFinite(minHeight)) {
    return 56;
  }
  return Math.min(80, Math.max(48, minHeight));
}

function snapAxis(start: 1 | 2, delta: number, unitSize: number): 1 | 2 {
  const clampedStart = clampSpan(start);
  if (!Number.isFinite(delta) || !Number.isFinite(unitSize) || unitSize <= 0) {
    return clampedStart;
  }
  const ratio = delta / unitSize;
  const step =
    ratio >= 0 ? Math.floor(ratio + 0.5) : -Math.floor(-ratio + 0.5);
  return clampSpan(clampedStart + step);
}

export function snapResize(
  startSpan: CardLayout,
  dx: number,
  dy: number,
  colWidth: number,
  rowUnit: number
): CardLayout {
  return {
    colSpan: snapAxis(startSpan.colSpan, dx, colWidth),
    rowSpan: snapAxis(startSpan.rowSpan, dy, rowUnit),
  };
}

export function createProject(title: string): Promise<AppCache> {
  return invoke<AppCache>("create_project", { title: title.trim() });
}

export function deleteProject(projectId: string): Promise<AppCache> {
  return invoke<AppCache>("delete_project", { projectId });
}

export function updateTask(
  projectId: string,
  taskId: string,
  patch: UpdateTaskPatch
): Promise<WriteResult> {
  const clampedPatch: UpdateTaskPatch = { ...patch };
  if (clampedPatch.title !== undefined) {
    clampedPatch.title = clampedPatch.title.trim().slice(0, MAX_TITLE_LENGTH);
  }
  if (clampedPatch.notes !== undefined) {
    clampedPatch.notes = clampedPatch.notes.trim().slice(0, MAX_NOTES_LENGTH);
  }
  return invoke<WriteResult>("update_task", {
    projectId,
    taskId,
    patch: clampedPatch,
  });
}

export function moveTask(
  projectId: string,
  taskId: string,
  destinationProjectId: string | null = null,
  previousTaskId: string | null = null
): Promise<WriteResult> {
  return invoke<WriteResult>("move_task", {
    projectId,
    taskId,
    destinationProjectId,
    previousTaskId,
  });
}

export interface MoveTarget {
  destinationProjectId: string | null;
  previousTaskId: string | null;
}

export function getTaskCurrentPreviousId(
  tasks: TaskItem[],
  taskId: string
): string | null {
  const target = tasks.find((t) => t.id === taskId);
  if (!target) {
    return null;
  }
  const allIds = new Set(tasks.map((t) => t.id));
  const siblings = tasks.filter(
    (t) =>
      !t.completed &&
      t.projectId === target.projectId &&
      (!t.parentId || !allIds.has(t.parentId))
  );
  const idx = siblings.findIndex((t) => t.id === taskId);
  return idx > 0 ? siblings[idx - 1].id : null;
}

export function computeMoveTargetForCardDrop(
  visibleCards: TaskItem[],
  draggedTaskId: string,
  targetTaskId: string,
  edge: "before" | "after"
): MoveTarget | null {
  if (draggedTaskId === targetTaskId) {
    return null;
  }
  const dragged = visibleCards.find((t) => t.id === draggedTaskId);
  const target = visibleCards.find((t) => t.id === targetTaskId);
  if (!dragged || !target) {
    return null;
  }
  const destinationProjectId =
    target.projectId !== dragged.projectId ? target.projectId : null;
  const targetSiblings = visibleCards.filter(
    (t) => t.projectId === target.projectId && t.id !== dragged.id
  );
  const targetIdx = targetSiblings.findIndex((t) => t.id === target.id);
  if (targetIdx < 0) {
    return null;
  }
  const previousTaskId =
    edge === "after"
      ? target.id
      : targetIdx > 0
        ? targetSiblings[targetIdx - 1].id
        : null;

  if (
    destinationProjectId === null &&
    previousTaskId === getTaskCurrentPreviousId(visibleCards, dragged.id)
  ) {
    return null;
  }

  return { destinationProjectId, previousTaskId };
}

export function computeAdjacentReorderTarget(
  visibleCards: TaskItem[],
  taskId: string,
  direction: "up" | "down"
): MoveTarget | null {
  const idx = visibleCards.findIndex((t) => t.id === taskId);
  if (idx < 0) {
    return null;
  }
  const neighborIdx = direction === "up" ? idx - 1 : idx + 1;
  if (neighborIdx < 0 || neighborIdx >= visibleCards.length) {
    return null;
  }
  return computeMoveTargetForCardDrop(
    visibleCards,
    taskId,
    visibleCards[neighborIdx].id,
    direction === "up" ? "before" : "after"
  );
}

export function applyMoveTaskToList(
  tasks: TaskItem[],
  taskId: string,
  destinationProjectId: string | null,
  previousTaskId: string | null
): TaskItem[] {
  const sourceTask = tasks.find((t) => t.id === taskId);
  if (!sourceTask) {
    return tasks;
  }
  const trimmedDest = destinationProjectId?.trim() ?? "";
  const targetProjectId =
    trimmedDest && trimmedDest !== sourceTask.projectId
      ? trimmedDest
      : sourceTask.projectId;

  const movedIds = new Set<string>([taskId]);
  let added = true;
  while (added) {
    added = false;
    for (const task of tasks) {
      if (task.parentId && movedIds.has(task.parentId) && !movedIds.has(task.id)) {
        movedIds.add(task.id);
        added = true;
      }
    }
  }

  const movedBlock: TaskItem[] = [];
  const remaining: TaskItem[] = [];
  for (const task of tasks) {
    if (movedIds.has(task.id)) {
      movedBlock.push({
        ...task,
        parentId: task.id === taskId ? null : task.parentId,
        projectId: targetProjectId,
      });
    } else {
      remaining.push(task);
    }
  }

  const prevId =
    previousTaskId && previousTaskId.trim() && previousTaskId.trim() !== taskId
      ? previousTaskId.trim()
      : null;

  let insertIdx = -1;
  if (prevId) {
    const prevIdx = remaining.findIndex(
      (t) => t.id === prevId && t.projectId === targetProjectId
    );
    if (prevIdx >= 0) {
      insertIdx = prevIdx + 1;
      while (
        insertIdx < remaining.length &&
        remaining[insertIdx].parentId === prevId
      ) {
        insertIdx += 1;
      }
    }
  }
  if (insertIdx < 0) {
    const firstTargetIdx = remaining.findIndex(
      (t) => t.projectId === targetProjectId
    );
    insertIdx = firstTargetIdx >= 0 ? firstTargetIdx : remaining.length;
  }

  return [
    ...remaining.slice(0, insertIdx),
    ...movedBlock,
    ...remaining.slice(insertIdx),
  ];
}

export function retryFailedOps(): Promise<AppCache> {
  return invoke<AppCache>("retry_failed_ops");
}

export function discardFailedOps(): Promise<AppCache> {
  return invoke<AppCache>("discard_failed_ops");
}

export function openExternalUrl(url: string): Promise<void> {
  return openUrl(url);
}

export function revealFileInExplorer(path: string): Promise<void> {
  return revealItemInDir(path);
}

export function getDataDir(): Promise<string> {
  return invoke<string>("get_data_dir");
}

export async function openDataFolder(): Promise<void> {
  const path = await getDataDir();
  await revealItemInDir(path);
}

export function parseNoteInlineEdit(raw: string): {
  title: string;
  notes: string;
} {
  const lines = raw.replace(/\r\n/g, "\n").split("\n");
  const title = (lines[0] ?? "").trim();
  const notes = lines.slice(1).join("\n").trim();
  return { title, notes };
}

/** Draft for inline edit; subtasks edit the title only (a single-line input would glue notes onto it). */
export function getInlineEditInitialText(
  task: Pick<TaskItem, "title" | "notes" | "parentId">
): string {
  const notes = task.parentId ? undefined : task.notes?.trim();
  return notes ? `${task.title}\n${notes}` : task.title;
}

/** Builds the update patch for an inline edit; null when nothing changed or the title is empty. */
export function buildInlineEditPatch(
  task: Pick<TaskItem, "title" | "notes">,
  draftText: string,
  unified: boolean
): UpdateTaskPatch | null {
  if (!unified) {
    const { title } = clampTaskText(draftText);
    return title && title !== task.title ? { title } : null;
  }
  const parsed = parseNoteInlineEdit(draftText);
  const clamped = clampTaskText(parsed.title, parsed.notes);
  if (!clamped.title) {
    return null;
  }
  const patch: UpdateTaskPatch = {};
  if (clamped.title !== task.title) {
    patch.title = clamped.title;
  }
  const notes = clamped.notes ?? "";
  if (notes !== (task.notes?.trim() ?? "")) {
    patch.notes = notes;
  }
  return patch.title !== undefined || patch.notes !== undefined ? patch : null;
}

export type SnoozeChoice =
  | "today"
  | "tomorrow"
  | "next-monday"
  | "next-week"
  | "none";

function formatDateYmd(date: Date): string {
  const year = date.getFullYear();
  const month = String(date.getMonth() + 1).padStart(2, "0");
  const day = String(date.getDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
}

export interface ParsedTodoDateToken {
  cleanTitle: string;
  dueDate: string;
  label: string;
  rawToken: string;
}

const SHORT_MONTHS_ID = [
  "Jan",
  "Feb",
  "Mar",
  "Apr",
  "Mei",
  "Jun",
  "Jul",
  "Agu",
  "Sep",
  "Okt",
  "Nov",
  "Des",
] as const;

const WEEKDAY_MAP_ID: Record<string, { dayIndex: number; label: string }> = {
  minggu: { dayIndex: 0, label: "Minggu" },
  senin: { dayIndex: 1, label: "Senin" },
  selasa: { dayIndex: 2, label: "Selasa" },
  rabu: { dayIndex: 3, label: "Rabu" },
  kamis: { dayIndex: 4, label: "Kamis" },
  jumat: { dayIndex: 5, label: "Jumat" },
  sabtu: { dayIndex: 6, label: "Sabtu" },
};

const TRAILING_TODO_DATE_REGEX =
  /\s+(hari\s+ini|besok|lusa|\+(\d{1,3})|(senin|selasa|rabu|kamis|jumat|sabtu|minggu)|tgl\s+(\d{1,2}))$/i;

function formatShortDateId(date: Date): string {
  return `${date.getDate()} ${SHORT_MONTHS_ID[date.getMonth()]}`;
}

function daysInMonth(year: number, monthIndex: number): number {
  return new Date(year, monthIndex + 1, 0).getDate();
}

function resolveNextDayOfMonth(base: Date, targetDay: number): Date | null {
  if (targetDay < 1 || targetDay > 31) {
    return null;
  }
  const y0 = base.getFullYear();
  const m0 = base.getMonth();
  const d0 = base.getDate();
  if (targetDay >= d0 && targetDay <= daysInMonth(y0, m0)) {
    return new Date(y0, m0, targetDay);
  }
  for (let offset = 1; offset <= 12; offset += 1) {
    const y = y0 + Math.floor((m0 + offset) / 12);
    const m = (m0 + offset) % 12;
    if (targetDay <= daysInMonth(y, m)) {
      return new Date(y, m, targetDay);
    }
  }
  return null;
}

export function parseTodoDateToken(
  firstLine: string,
  now: Date = new Date()
): ParsedTodoDateToken | null {
  const trimmed = firstLine.trim();
  if (!trimmed) {
    return null;
  }
  const match = TRAILING_TODO_DATE_REGEX.exec(trimmed);
  if (!match) {
    return null;
  }

  const rawToken = match[1];
  const cleanTitle = trimmed.slice(0, match.index).trim();
  if (!cleanTitle) {
    return null;
  }

  const base = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  const lower = rawToken.toLowerCase();
  const plusGroup = match[2];
  const weekdayGroup = match[3];
  const tglGroup = match[4];

  let target: Date | null = null;
  let prefix = "";

  if (lower.startsWith("hari")) {
    target = base;
    prefix = "Hari ini";
  } else if (lower === "besok") {
    target = new Date(base.getFullYear(), base.getMonth(), base.getDate() + 1);
    prefix = "Besok";
  } else if (lower === "lusa") {
    target = new Date(base.getFullYear(), base.getMonth(), base.getDate() + 2);
    prefix = "Lusa";
  } else if (plusGroup !== undefined) {
    const offsetDays = Number.parseInt(plusGroup, 10);
    if (!Number.isFinite(offsetDays) || offsetDays < 1 || offsetDays > 365) {
      return null;
    }
    target = new Date(
      base.getFullYear(),
      base.getMonth(),
      base.getDate() + offsetDays
    );
    prefix = `+${offsetDays}h`;
  } else if (weekdayGroup !== undefined) {
    const info = WEEKDAY_MAP_ID[weekdayGroup.toLowerCase()];
    if (!info) {
      return null;
    }
    const diff = (info.dayIndex - base.getDay() + 7) % 7;
    const daysAhead = diff === 0 ? 7 : diff;
    target = new Date(
      base.getFullYear(),
      base.getMonth(),
      base.getDate() + daysAhead
    );
    prefix = info.label;
  } else if (tglGroup !== undefined) {
    const targetDay = Number.parseInt(tglGroup, 10);
    target = resolveNextDayOfMonth(base, targetDay);
  }

  if (!target) {
    return null;
  }

  const shortDate = formatShortDateId(target);
  const label = prefix ? `${prefix} · ${shortDate}` : shortDate;
  return {
    cleanTitle,
    dueDate: formatDateYmd(target),
    label,
    rawToken,
  };
}

export interface ParsedQuickAddFirstLine {
  cleanTitle: string;
  category: { project: Project; rawToken: string } | null;
  date: ParsedTodoDateToken | null;
  starred: boolean;
}

export interface HashAutocompleteState {
  query: string;
  start: number;
  end: number;
  matches: Project[];
}

function matchProjectByTag(rawTag: string, projects: Project[]): Project | null {
  const query = rawTag.trim().toLowerCase();
  if (!query || projects.length === 0) {
    return null;
  }

  for (const project of projects) {
    const lower = project.title.trim().toLowerCase();
    const compact = lower.replace(/\s+/g, "");
    if (lower === query || compact === query) {
      return project;
    }
  }

  const prefixMatches = projects.filter((project) => {
    const lower = project.title.trim().toLowerCase();
    const compact = lower.replace(/\s+/g, "");
    return lower.startsWith(query) || compact.startsWith(query);
  });
  if (prefixMatches.length === 1) {
    return prefixMatches[0];
  }

  const wordMatches = projects.filter((project) =>
    project.title
      .trim()
      .toLowerCase()
      .split(/\s+/)
      .some((word) => word.startsWith(query))
  );
  if (wordMatches.length === 1) {
    return wordMatches[0];
  }

  return null;
}

export function parseQuickAddFirstLine(
  firstLine: string,
  projects: Project[],
  options?: {
    parseDate?: boolean;
    now?: Date;
    dismissCategory?: boolean;
    dismissDate?: boolean;
    dismissStar?: boolean;
  }
): ParsedQuickAddFirstLine {
  const trimmed = firstLine.trim();
  if (!trimmed) {
    return { cleanTitle: "", category: null, date: null, starred: false };
  }

  const parseDate = options?.parseDate ?? false;
  const now = options?.now ?? new Date();
  let working = trimmed;
  let category: { project: Project; rawToken: string } | null = null;
  let date: ParsedTodoDateToken | null = null;
  let starred = false;
  const spans: Array<{
    kind: "category" | "date" | "star";
    start: number;
    end: number;
  }> = [];

  for (let i = 0; i < 3; i += 1) {
    let matched = false;

    if (!starred) {
      const starMatch = /\s+(!)$/.exec(working);
      if (starMatch && working.slice(0, starMatch.index).trim().length > 0) {
        starred = true;
        spans.push({
          kind: "star",
          start: working.length - 1,
          end: working.length,
        });
        working = working.slice(0, starMatch.index);
        matched = true;
        continue;
      }
    }

    if (!category) {
      const tagMatch = /\s+(#[^\s#]+)$/.exec(working);
      if (tagMatch) {
        const rawToken = tagMatch[1];
        const project = matchProjectByTag(rawToken.slice(1), projects);
        if (project && working.slice(0, tagMatch.index).trim().length > 0) {
          category = { project, rawToken };
          spans.push({
            kind: "category",
            start: working.length - rawToken.length,
            end: working.length,
          });
          working = working.slice(0, tagMatch.index);
          matched = true;
          continue;
        }
      }
    }

    if (parseDate && !date) {
      const parsedDate = parseTodoDateToken(working, now);
      if (parsedDate) {
        date = parsedDate;
        spans.push({
          kind: "date",
          start: working.length - parsedDate.rawToken.length,
          end: working.length,
        });
        working = parsedDate.cleanTitle;
        matched = true;
        continue;
      }
    }

    if (!matched) {
      break;
    }
  }

  if (!category && projects.length > 0) {
    const inlineRegex = /(?:^|\s)(#[^\s#]+)(?=\s|$)/g;
    let inlineMatch: RegExpExecArray | null;
    while ((inlineMatch = inlineRegex.exec(working)) !== null) {
      const rawToken = inlineMatch[1];
      const project = matchProjectByTag(rawToken.slice(1), projects);
      if (!project) {
        continue;
      }
      const tokStart = inlineMatch.index + inlineMatch[0].indexOf(rawToken);
      const tokEnd = tokStart + rawToken.length;
      const remainder = (
        working.slice(0, tokStart) + working.slice(tokEnd)
      ).trim();
      if (remainder.length > 0) {
        category = { project, rawToken };
        spans.push({ kind: "category", start: tokStart, end: tokEnd });
        break;
      }
    }
  }

  const activeSpans = spans
    .filter((span) => {
      if (span.kind === "category" && options?.dismissCategory) {
        return false;
      }
      if (span.kind === "date" && options?.dismissDate) {
        return false;
      }
      if (span.kind === "star" && options?.dismissStar) {
        return false;
      }
      return true;
    })
    .sort((a, b) => b.start - a.start);

  let clean = trimmed;
  for (const span of activeSpans) {
    clean = clean.slice(0, span.start) + clean.slice(span.end);
  }
  const cleanTitle = clean.replace(/\s{2,}/g, " ").trim() || trimmed;

  return { cleanTitle, category, date, starred };
}

export function getActiveHashAutocomplete(
  text: string,
  cursorPos: number,
  projects: Project[]
): HashAutocompleteState | null {
  if (projects.length === 0 || cursorPos < 1) {
    return null;
  }
  const before = text.slice(0, cursorPos);
  if (before.includes("\n") || before.includes("\r")) {
    return null;
  }
  const match = /(?:^|\s)(#([^\s#]*))$/.exec(before);
  if (!match) {
    return null;
  }
  const fullToken = match[1];
  const query = match[2].toLowerCase();
  const start = cursorPos - fullToken.length;
  let end = cursorPos;
  while (end < text.length && !/\s/.test(text[end])) {
    end += 1;
  }
  const matches = projects.filter((project) => {
    if (!query) {
      return true;
    }
    const lower = project.title.toLowerCase();
    const compact = lower.replace(/\s+/g, "");
    return lower.includes(query) || compact.includes(query);
  });
  return { query, start, end, matches };
}

export function computeSnoozeDueDate(
  choice: SnoozeChoice,
  now: Date = new Date()
): string | null {
  if (choice === "none") {
    return null;
  }
  const target = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  if (choice === "tomorrow") {
    target.setDate(target.getDate() + 1);
  } else if (choice === "next-monday") {
    const day = target.getDay();
    const daysUntilMonday = day === 1 ? 7 : (8 - day) % 7;
    target.setDate(target.getDate() + daysUntilMonday);
  } else if (choice === "next-week") {
    target.setDate(target.getDate() + 7);
  }
  return formatDateYmd(target);
}

const FULL_MONTHS_ID = [
  "Januari",
  "Februari",
  "Maret",
  "April",
  "Mei",
  "Juni",
  "Juli",
  "Agustus",
  "September",
  "Oktober",
  "November",
  "Desember",
] as const;

export interface CalendarDayCell {
  dateStr: string;
  day: number;
  inCurrentMonth: boolean;
  isToday: boolean;
  isSelected: boolean;
}

export function formatMonthYearId(year: number, monthIndex: number): string {
  const safeMonth = ((monthIndex % 12) + 12) % 12;
  return `${FULL_MONTHS_ID[safeMonth]} ${year}`;
}

export function shiftCalendarMonth(
  year: number,
  monthIndex: number,
  delta: number
): { year: number; monthIndex: number } {
  const total = year * 12 + monthIndex + delta;
  const nextYear = Math.floor(total / 12);
  const nextMonth = ((total % 12) + 12) % 12;
  return { year: nextYear, monthIndex: nextMonth };
}

export function buildCalendarMonthGrid(
  year: number,
  monthIndex: number,
  todayStr: string,
  selectedDateStr: string | null
): CalendarDayCell[] {
  const firstOfMonth = new Date(year, monthIndex, 1);
  const leadingOffset = (firstOfMonth.getDay() + 6) % 7;
  const totalDays = daysInMonth(year, monthIndex);
  const totalCells = Math.ceil((leadingOffset + totalDays) / 7) * 7;
  const cells: CalendarDayCell[] = [];

  for (let i = 0; i < totalCells; i += 1) {
    const date = new Date(year, monthIndex, 1 - leadingOffset + i);
    const dateStr = formatDateYmd(date);
    cells.push({
      dateStr,
      day: date.getDate(),
      inCurrentMonth:
        date.getFullYear() === year && date.getMonth() === monthIndex,
      isToday: dateStr === todayStr,
      isSelected: selectedDateStr !== null && dateStr === selectedDateStr,
    });
  }
  return cells;
}

export function formatPickedDateToastLabel(
  dueDate: string | null,
  todayStr: string,
  tomorrowStr: string
): string {
  if (!dueDate) {
    return "Tanggal dihapus";
  }
  if (dueDate === todayStr) {
    return "Dijadwalkan hari ini";
  }
  if (dueDate === tomorrowStr) {
    return "Dijadwalkan besok";
  }
  const parts = dueDate.split("-");
  const day = Number(parts[2]);
  const monthIdx = Number(parts[1]) - 1;
  if (Number.isFinite(day) && SHORT_MONTHS_ID[monthIdx]) {
    return `Dijadwalkan ${day} ${SHORT_MONTHS_ID[monthIdx]}`;
  }
  return `Dijadwalkan ${dueDate}`;
}

export function parseCommandPaletteQuery(raw: string): {
  mode: "tasks" | "actions";
  query: string;
} {
  const trimmed = raw.trim();
  if (trimmed.startsWith(">")) {
    return { mode: "actions", query: trimmed.slice(1).trim().toLowerCase() };
  }
  return { mode: "tasks", query: trimmed.toLowerCase() };
}

export function filterTasksForPalette(
  tasks: TaskItem[],
  rawQuery: string,
  limit = 12
): TaskItem[] {
  const allIds = new Set(tasks.map((t) => t.id));
  const query = rawQuery.trim().toLowerCase();
  const scored: { task: TaskItem; rank: number }[] = [];

  for (const task of tasks) {
    if (task.parentId && allIds.has(task.parentId)) {
      continue;
    }
    const titleLower = task.title.toLowerCase();
    const notesLower = (task.notes ?? "").toLowerCase();
    if (!query) {
      scored.push({ task, rank: task.completed ? 2 : 0 });
      continue;
    }
    const titleHit = titleLower.includes(query);
    const notesHit = notesLower.includes(query);
    if (!titleHit && !notesHit) {
      continue;
    }
    const rank = (task.completed ? 4 : 0) + (titleHit ? 0 : 1);
    scored.push({ task, rank });
  }

  scored.sort((a, b) => {
    if (a.rank !== b.rank) {
      return a.rank - b.rank;
    }
    return a.task.title.localeCompare(b.task.title);
  });

  return scored.slice(0, limit).map((item) => item.task);
}

export function filterPaletteActions<
  T extends { label: string; keywords?: string },
>(actions: T[], rawQuery: string): T[] {
  const query = rawQuery.trim().toLowerCase();
  if (!query) {
    return actions;
  }
  const tokens = query.split(/\s+/).filter(Boolean);
  return actions.filter((action) => {
    const haystack = `${action.label} ${action.keywords ?? ""}`.toLowerCase();
    return tokens.every((tok) => haystack.includes(tok));
  });
}

export type TextLinkToken =
  | { type: "text"; text: string }
  | { type: "url"; text: string; target: string }
  | { type: "path"; text: string; target: string };

const LINK_OR_PATH_REGEX =
  /"((?:[A-Za-z]:\\|\\\\[^\\/\s"<>|*?]+\\)[^"\r\n]+)"|(https?:\/\/[^\s<>"]+)|((?:[A-Za-z]:\\|\\\\[^\\/\s"<>|*?]+\\)[^\s"<>|*?]+)/g;
const TRAILING_PUNCT_REGEX = /[.,;:!?)\]}"']+$/;

export function parseTextLinks(text: string): TextLinkToken[] {
  if (!text) {
    return [];
  }
  const tokens: TextLinkToken[] = [];
  const pushText = (chunk: string) => {
    if (!chunk) {
      return;
    }
    const last = tokens[tokens.length - 1];
    if (last && last.type === "text") {
      last.text += chunk;
    } else {
      tokens.push({ type: "text", text: chunk });
    }
  };

  let cursor = 0;
  LINK_OR_PATH_REGEX.lastIndex = 0;
  let match: RegExpExecArray | null;

  while ((match = LINK_OR_PATH_REGEX.exec(text)) !== null) {
    const start = match.index;
    const full = match[0];
    const quotedPath = match[1];
    const rawUrl = match[2];
    const unquotedPath = match[3];

    if (start > cursor) {
      pushText(text.slice(cursor, start));
    }

    if (quotedPath !== undefined) {
      const target = quotedPath.trim();
      if (target.length > 0) {
        tokens.push({ type: "path", text: full, target });
      } else {
        pushText(full);
      }
    } else if (rawUrl !== undefined) {
      const stripped = rawUrl.replace(TRAILING_PUNCT_REGEX, "");
      const trailing = rawUrl.slice(stripped.length);
      const protocolEnd = stripped.indexOf("://") + 3;
      if (stripped.length > protocolEnd) {
        tokens.push({ type: "url", text: stripped, target: stripped });
        pushText(trailing);
      } else {
        pushText(full);
      }
    } else if (unquotedPath !== undefined) {
      const prevChar = start > 0 ? text[start - 1] : "";
      const stripped = unquotedPath.replace(TRAILING_PUNCT_REGEX, "");
      const trailing = unquotedPath.slice(stripped.length);
      if (/[A-Za-z0-9]/.test(prevChar) || stripped.length < 4) {
        pushText(full);
      } else {
        tokens.push({ type: "path", text: stripped, target: stripped });
        pushText(trailing);
      }
    }

    cursor = start + full.length;
  }

  if (cursor < text.length) {
    pushText(text.slice(cursor));
  }
  return tokens;
}
