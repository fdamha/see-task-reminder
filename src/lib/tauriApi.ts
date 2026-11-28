import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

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
