export interface Project {
  id: string;
  title: string;
}

export interface TaskItem {
  id: string;
  projectId: string;
  title: string;
  notes: string | null;
  dueDate: string | null;
  parentId: string | null;
  completed: boolean;
  completedAt: string | null;
}

export interface CalendarEvent {
  id: string;
  title: string;
  startTime: string;
  endTime: string;
  allDay: boolean;
}

export type OfflineOp =
  | {
      type: "createTask";
      tempId: string;
      projectId: string;
      title: string;
      dueDate: string | null;
      notes?: string | null;
      parentId?: string | null;
    }
  | {
      type: "completeTask";
      projectId: string;
      taskId: string;
    }
  | {
      type: "uncompleteTask";
      projectId: string;
      taskId: string;
    }
  | {
      type: "deleteTask";
      projectId: string;
      taskId: string;
    };

export interface AppCache {
  projects: Project[];
  tasks: TaskItem[];
  calendarEvents: CalendarEvent[];
  expandedProjects: Record<string, boolean>;
  projectColors: Record<string, string>;
  lastUsedProjectId: string | null;
  lastSyncedAt: string | null;
  offlineQueue: OfflineOp[];
  authExpired: boolean;
}

export interface AuthStatus {
  hasTokens: boolean;
  authExpired: boolean;
}

export interface WriteResult {
  cache: AppCache;
  queuedOffline: boolean;
}
