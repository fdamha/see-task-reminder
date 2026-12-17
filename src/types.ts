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
    }
  | {
      type: "updateTask";
      projectId: string;
      taskId: string;
      title?: string;
      notes?: string;
      due?: string | null;
    }
  | {
      type: "moveTask";
      id: string;
      projectId: string;
      taskId: string;
      destinationProjectId: string | null;
      previousTaskId: string | null;
    };

export interface FailedOp {
  op: OfflineOp;
  reason: string;
  failedAt: string;
}

export interface UpdateTaskPatch {
  title?: string;
  notes?: string;
  due?: string | null;
}

export interface CardLayout {
  colSpan: 1 | 2;
  rowSpan: 1 | 2;
}

export interface AppCache {
  projects: Project[];
  tasks: TaskItem[];
  expandedProjects: Record<string, boolean>;
  projectColors: Record<string, string>;
  lastUsedProjectId: string | null;
  lastSyncedAt: string | null;
  offlineQueue: OfflineOp[];
  failedOps: FailedOp[];
  authExpired: boolean;
  notchYRatio?: number | null;
  starredTaskIds?: string[];
  cardLayouts?: Record<string, Record<string, CardLayout>>;
  allTabOrder?: string[];
  themeMode?: string;
}

export interface AuthStatus {
  hasTokens: boolean;
  authExpired: boolean;
}

export interface WriteResult {
  cache: AppCache;
  queuedOffline: boolean;
}
