import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { AppCache, AuthStatus, TaskItem } from "../types";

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

function createPhase3DummyCache(): AppCache {
  const twoDaysAgo = getLocalDateString(-2);
  const yesterday = getLocalDateString(-1);
  const today = getLocalDateString(0);
  const tomorrow = getLocalDateString(1);
  const nextWeek = getLocalDateString(4);

  return {
    projects: [
      { id: "proj-cad", title: "Proyek CAD & 3D" },
      { id: "proj-work", title: "Koordinasi Tim" },
      { id: "proj-personal", title: "Pribadi" },
    ],
    tasks: [
      {
        id: "task-1",
        projectId: "proj-cad",
        title: "Revisi detail sambungan kolom lantai 2",
        notes: "Pastikan jarak baut sesuai tabel struktur revisi B sebelum export PDF.",
        dueDate: yesterday,
        parentId: null,
        completed: false,
      },
      {
        id: "task-2",
        projectId: "proj-cad",
        title: "Render perspektif fasad barat",
        notes: "Gunakan HDRI sore 16:30, resolusi 2560x1440 untuk bahan presentasi.",
        dueDate: today,
        parentId: null,
        completed: false,
      },
      {
        id: "task-2a",
        projectId: "proj-cad",
        title: "Cek material kaca dan refleksi kanopi",
        notes: null,
        dueDate: today,
        parentId: "task-2",
        completed: false,
      },
      {
        id: "task-2b",
        projectId: "proj-cad",
        title: "Export PNG tanpa watermark",
        notes: null,
        dueDate: today,
        parentId: "task-2",
        completed: false,
      },
      {
        id: "task-3",
        projectId: "proj-cad",
        title: "Rapikan layer dan tag SketchUp",
        notes: "Pisahkan furnitur lepas ke tag terpisah agar takeoff volume rapi.",
        dueDate: null,
        parentId: null,
        completed: false,
      },
      {
        id: "task-4",
        projectId: "proj-work",
        title: "Kirim BOQ revisi ke kontraktor",
        notes: "Lampirkan catatan perubahan luas keramik kamar mandi utama.",
        dueDate: twoDaysAgo,
        parentId: null,
        completed: false,
      },
      {
        id: "task-5",
        projectId: "proj-work",
        title: "Konfirmasi jadwal survey lapangan",
        notes: null,
        dueDate: tomorrow,
        parentId: null,
        completed: false,
      },
      {
        id: "task-6",
        projectId: "proj-personal",
        title: "Perpanjang domain proyek pribadi",
        notes: "Cek auto-renew di registrar sebelum akhir bulan.",
        dueDate: nextWeek,
        parentId: null,
        completed: false,
      },
      {
        id: "task-7",
        projectId: "proj-personal",
        title: "Backup folder library tekstur ke SSD eksternal",
        notes: null,
        dueDate: null,
        parentId: null,
        completed: false,
      },
    ],
    calendarEvents: [
      {
        id: "evt-1",
        title: "Batas akhir revisi gambar kerja",
        startTime: "",
        endTime: "",
        allDay: true,
      },
      {
        id: "evt-2",
        title: "Review model 3D dengan klien",
        startTime: "10:00",
        endTime: "11:00",
        allDay: false,
      },
      {
        id: "evt-3",
        title: "Sinkronisasi progres MEP",
        startTime: "14:30",
        endTime: "15:15",
        allDay: false,
      },
    ],
    expandedProjects: {
      "proj-cad": true,
      "proj-work": true,
      "proj-personal": false,
    },
    lastUsedProjectId: "proj-cad",
    lastSyncedAt: new Date().toISOString(),
    offlineQueue: [],
    authExpired: false,
  };
}

// Phase 3 dummy data gateway; Phase 4 replaces these bodies with live Google Tasks/Calendar IPC.
export async function fetchInitialData(): Promise<AppCache> {
  const existing = await loadCache();
  if (existing.projects.length > 0) {
    return existing;
  }
  const seeded = createPhase3DummyCache();
  await saveCache(seeded);
  return seeded;
}

export async function syncNow(current: AppCache): Promise<AppCache> {
  const updated: AppCache = {
    ...current,
    lastSyncedAt: new Date().toISOString(),
  };
  await saveCache(updated);
  return updated;
}

export async function reloginGoogle(current: AppCache): Promise<AppCache> {
  const status = await googleLogin();
  return {
    ...current,
    authExpired: status.authExpired,
  };
}

export async function addTask(
  current: AppCache,
  projectId: string,
  rawTitle: string
): Promise<AppCache> {
  const title = rawTitle.trim();
  if (!title) {
    return current;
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

  const updated: AppCache = {
    ...current,
    tasks: [...current.tasks, newTask],
    lastUsedProjectId: projectId,
    expandedProjects: {
      ...current.expandedProjects,
      [projectId]: true,
    },
  };
  await saveCache(updated);
  return updated;
}

export async function completeTask(
  current: AppCache,
  taskId: string
): Promise<AppCache> {
  const updated: AppCache = {
    ...current,
    tasks: current.tasks.map((task) =>
      task.id === taskId ? { ...task, completed: true } : task
    ),
  };
  await saveCache(updated);
  return updated;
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
