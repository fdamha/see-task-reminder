import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { AppCache, AuthStatus, WriteResult } from "../types";

export function ping(): Promise<string> {
  return invoke<string>("ping");
}

export function expandSidebar(): Promise<boolean> {
  return invoke<boolean>("expand_sidebar");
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

export function addTask(
  projectId: string,
  rawTitle: string
): Promise<WriteResult> {
  const title = rawTitle.trim();
  return invoke<WriteResult>("create_task", {
    projectId,
    title,
    dueDate: getLocalDateString(0),
  });
}

export function completeTask(
  projectId: string,
  taskId: string
): Promise<WriteResult> {
  return invoke<WriteResult>("complete_task", { projectId, taskId });
}

export async function toggleProjectExpanded(
  current: AppCache,
  projectId: string
): Promise<AppCache> {
  const currentlyOpen = current.expandedProjects[projectId] ?? true;
  const updated: AppCache = {
    ...current,
    expandedProjects: {
      ...current.expandedProjects,
      [projectId]: !currentlyOpen,
    },
  };
  await saveCache(updated);
  return updated;
}
