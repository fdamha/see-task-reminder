import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { AppCache, AuthStatus, TaskItem, WriteResult } from "../types";

export function ping(): Promise<string> {
  return invoke<string>("ping");
}

export function expandSidebar(focus = true): Promise<boolean> {
  return invoke<boolean>("expand_sidebar", { focus });
}

export function collapseSidebar(): Promise<boolean> {
  return invoke<boolean>("collapse_sidebar");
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

export function onSidebarStateChanged(
  handler: (isOpen: boolean) => void
): Promise<UnlistenFn> {
  return listen<boolean>("sidebar-state-changed", (event) => {
    handler(event.payload);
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
  let count = 0;
  for (const task of tasks) {
    if (!task.completed && !task.parentId) {
      count += 1;
    }
  }
  return count;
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

export function countOverdueAndTodayTasks(
  tasks: TaskItem[],
  today = getLocalDateString(0)
): number {
  let count = 0;
  for (const task of tasks) {
    if (task.completed || !task.dueDate) {
      continue;
    }
    const dueDay = task.dueDate.slice(0, 10);
    if (dueDay.length === 10 && dueDay <= today) {
      count += 1;
    }
  }
  return count;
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

export function prefersReducedMotion(): boolean {
  return (
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );
}

export function shouldPauseAutoClose(state: {
  isPinned: boolean;
  isHovered: boolean;
  isTyping: boolean;
  hasPendingUndo?: boolean;
  hasPendingComplete?: boolean;
  hasOpenMenu?: boolean;
}): boolean {
  return (
    state.isPinned ||
    state.isHovered ||
    state.isTyping ||
    Boolean(state.hasPendingUndo) ||
    Boolean(state.hasPendingComplete) ||
    Boolean(state.hasOpenMenu)
  );
}

export function isAuthExpiredError(err: unknown): boolean {
  return String(err).startsWith("AUTH_EXPIRED:");
}

export function isNetworkError(err: unknown): boolean {
  return String(err).startsWith("NETWORK_ERROR:");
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

export function parseNoteQuickAdd(raw: string): { title: string; notes: string } {
  const trimmed = raw.trim();
  if (!trimmed) {
    return { title: "", notes: "" };
  }
  const lines = trimmed.split(/\r?\n/);
  if (lines.length > 1) {
    const title = lines[0].trim();
    const rest = lines.slice(1).join("\n").trim();
    return { title, notes: rest.length > 0 ? rest : title };
  }
  const title = trimmed.split(/\s+/).slice(0, 5).join(" ");
  return { title, notes: trimmed };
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
  const title = rawTitle.trim();
  return invoke<WriteResult>("create_task", {
    projectId,
    title,
    dueDate,
    notes,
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

export function toggleProjectExpanded(
  current: AppCache,
  projectId: string
): Promise<AppCache> {
  const currentlyOpen = current.expandedProjects[projectId] ?? true;
  return invoke<AppCache>("set_project_expanded", {
    projectId,
    expanded: !currentlyOpen,
  });
}

export function setProjectColor(
  projectId: string,
  color: string | null
): Promise<AppCache> {
  return invoke<AppCache>("set_project_color", { projectId, color });
}
