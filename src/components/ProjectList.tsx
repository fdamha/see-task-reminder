import { Fragment, useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  clampTaskText,
  daysUntilAutoDelete,
  getLocalDateString,
  getTaskCardColorHex,
  MAX_NOTES_LENGTH,
  MAX_TITLE_LENGTH,
  parseNoteInlineEdit,
  parseTextLinks,
  prefersReducedMotion,
  PROJECT_COLOR_HEX,
  PROJECT_COLOR_IDS,
  resolveProjectColorId,
  type EditingDraft,
  type ProjectColorId,
  type SnoozeChoice,
} from "../lib/tauriApi";
import type { Project, TaskItem, UpdateTaskPatch } from "../types";

interface ProjectListProps {
  projects: Project[];
  tasks: TaskItem[];
  projectColors: Record<string, string>;
  activeCategory: string;
  panelOpenSeq: number;
  recentAddedTaskId?: string | null;
  highlightedTaskIds?: Set<string>;
  failedTaskIds?: Set<string>;
  flushPendingCompletesSignal?: number;
  closeOverlaysSignal?: number;
  editingDraft: EditingDraft | null;
  isOffline: boolean;
  onEditingDraftChange: (draft: EditingDraft | null) => void;
  onSelectCategory: (categoryId: string) => void;
  onSetProjectColor: (projectId: string, color: string | null) => void;
  onDeleteProject: (projectId: string) => Promise<boolean>;
  onCompleteTask: (taskId: string) => void | Promise<void>;
  onUncompleteTask: (taskId: string) => void | Promise<void>;
  onUpdateTask: (
    projectId: string,
    taskId: string,
    patch: UpdateTaskPatch
  ) => Promise<boolean>;
  onSnoozeTask: (task: TaskItem, choice: SnoozeChoice) => void | Promise<void>;
  onOpenUrl: (url: string) => void;
  onRevealPath: (path: string) => void;
  onCreateSubtask: (
    projectId: string,
    parentTaskId: string,
    title: string
  ) => Promise<boolean>;
  onToggleSubtask: (subtask: TaskItem) => void | Promise<void>;
  onDeleteSubtask: (subtask: TaskItem) => void | Promise<void>;
  onRequestDeleteTask: (task: TaskItem) => void;
  onClearCompleted: () => void | Promise<void>;
  onCopyText: (text: string) => void;
  onPendingCompleteChange?: (hasPending: boolean) => void;
  onMenuOpenChange?: (isOpen: boolean) => void;
}

const COLOR_HEX = PROJECT_COLOR_HEX;

const COLOR_LABELS: Record<ProjectColorId, string> = {
  amber: "Amber",
  blue: "Biru",
  coral: "Koral",
  plum: "Plum",
  sage: "Sage",
  teal: "Teal",
};

const ALL_CATEGORY_FILL = "#d9e3ac";
const COMPLETED_CATEGORY_FILL = "#cfd4dc";
const COMPLETE_UNDO_DELAY_MS = 3000;
const STAGGER_RESET_MS = 460;
const EMPTY_ID_SET = new Set<string>();

const SNOOZE_OPTIONS: { choice: SnoozeChoice; label: string }[] = [
  { choice: "today", label: "Hari ini" },
  { choice: "tomorrow", label: "Besok" },
  { choice: "next-monday", label: "Senin depan" },
  { choice: "none", label: "Tanpa tanggal" },
];

const EXPAND_IGNORE_SELECTOR =
  "a, button, input, textarea, [role], [contenteditable], [data-no-expand]";

function isInteractiveTarget(target: EventTarget | null): boolean {
  return (
    target instanceof Element &&
    Boolean(target.closest("a, button, input, textarea"))
  );
}

const SHORT_MONTHS = [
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
];

type DateUrgency = "overdue" | "today" | "future" | "none";

function getDateUrgency(dueDate: string | null, today: string): DateUrgency {
  if (!dueDate) {
    return "none";
  }
  if (dueDate < today) {
    return "overdue";
  }
  if (dueDate === today) {
    return "today";
  }
  return "future";
}

function formatDueBadge(
  dueDate: string | null,
  today: string,
  tomorrow: string
): { label: string; urgency: DateUrgency } | null {
  if (!dueDate) {
    return null;
  }
  const urgency = getDateUrgency(dueDate, today);
  if (urgency === "overdue") {
    return { label: "Terlewat", urgency };
  }
  if (urgency === "today") {
    return { label: "Hari ini", urgency };
  }
  if (dueDate === tomorrow) {
    return { label: "Besok", urgency };
  }
  const parts = dueDate.split("-");
  const day = Number(parts[2]);
  const monthIdx = Number(parts[1]) - 1;
  const formatted =
    Number.isFinite(day) && SHORT_MONTHS[monthIdx]
      ? `${day} ${SHORT_MONTHS[monthIdx]}`
      : dueDate;
  return { label: formatted, urgency };
}

function sortActiveTasks(list: TaskItem[], today: string): TaskItem[] {
  const rank: Record<DateUrgency, number> = {
    overdue: 0,
    today: 1,
    future: 2,
    none: 3,
  };
  return [...list].sort((a, b) => {
    const ua = getDateUrgency(a.dueDate, today);
    const ub = getDateUrgency(b.dueDate, today);
    if (rank[ua] !== rank[ub]) {
      return rank[ua] - rank[ub];
    }
    if (a.dueDate && b.dueDate && a.dueDate !== b.dueDate) {
      return a.dueDate.localeCompare(b.dueDate);
    }
    return a.title.localeCompare(b.title);
  });
}

function sortCompletedTasks(list: TaskItem[]): TaskItem[] {
  return [...list].sort((a, b) => {
    const ta = a.completedAt ? Date.parse(a.completedAt) : 0;
    const tb = b.completedAt ? Date.parse(b.completedAt) : 0;
    if (tb !== ta) {
      return tb - ta;
    }
    return a.title.localeCompare(b.title);
  });
}

export function ProjectList({
  projects,
  tasks,
  projectColors,
  activeCategory,
  panelOpenSeq,
  recentAddedTaskId = null,
  highlightedTaskIds = EMPTY_ID_SET,
  failedTaskIds = EMPTY_ID_SET,
  flushPendingCompletesSignal = 0,
  closeOverlaysSignal = 0,
  editingDraft,
  isOffline,
  onEditingDraftChange,
  onSelectCategory,
  onSetProjectColor,
  onDeleteProject,
  onCompleteTask,
  onUncompleteTask,
  onUpdateTask,
  onSnoozeTask,
  onOpenUrl,
  onRevealPath,
  onCreateSubtask,
  onToggleSubtask,
  onDeleteSubtask,
  onRequestDeleteTask,
  onClearCompleted,
  onCopyText,
  onPendingCompleteChange,
  onMenuOpenChange,
}: ProjectListProps) {
  const [pendingCompleteIds, setPendingCompleteIds] = useState<
    Record<string, boolean>
  >({});
  const [isStaggerActive, setIsStaggerActive] = useState<boolean>(false);
  const [contextMenu, setContextMenu] = useState<{
    taskId: string;
    x: number;
    y: number;
  } | null>(null);
  const [colorPopover, setColorPopover] = useState<{
    projectId: string;
    x: number;
    y: number;
  } | null>(null);
  const [confirmDeleteProjectId, setConfirmDeleteProjectId] = useState<
    string | null
  >(null);
  const [isDeletingProject, setIsDeletingProject] = useState<boolean>(false);
  const [inlineSubtaskTargetId, setInlineSubtaskTargetId] = useState<
    string | null
  >(null);
  const [inlineSubtaskText, setInlineSubtaskText] = useState("");
  const [isSubmittingSubtask, setIsSubmittingSubtask] = useState(false);
  const [expandedSubtaskIds, setExpandedSubtaskIds] = useState<Set<string>>(
    () => new Set()
  );

  const pendingTimersRef = useRef<Map<string, number>>(new Map());
  const onCompleteRef = useRef(onCompleteTask);
  onCompleteRef.current = onCompleteTask;
  const onPendingChangeRef = useRef(onPendingCompleteChange);
  onPendingChangeRef.current = onPendingCompleteChange;
  const onMenuOpenChangeRef = useRef(onMenuOpenChange);
  onMenuOpenChangeRef.current = onMenuOpenChange;
  const contextMenuRef = useRef<HTMLDivElement | null>(null);
  const colorPopoverRef = useRef<HTMLDivElement | null>(null);
  const inlineSubtaskInputRef = useRef<HTMLInputElement | null>(null);
  const editInputRef = useRef<HTMLInputElement | null>(null);
  const editTextareaRef = useRef<HTMLTextAreaElement | null>(null);
  const categoryScrollRef = useRef<HTMLDivElement | null>(null);
  const isSavingEditRef = useRef<boolean>(false);
  const editingDraftRef = useRef<EditingDraft | null>(editingDraft);
  editingDraftRef.current = editingDraft;
  const editingTaskId = editingDraft?.taskId ?? null;

  useEffect(() => {
    if (!editingTaskId) {
      return;
    }
    window.requestAnimationFrame(() => {
      const textarea = editTextareaRef.current;
      if (textarea) {
        textarea.style.height = "auto";
        textarea.style.height = `${Math.max(54, Math.min(textarea.scrollHeight, 180))}px`;
        textarea.focus();
        const len = textarea.value.length;
        textarea.setSelectionRange(len, len);
        return;
      }
      const input = editInputRef.current;
      if (input) {
        input.focus();
        const len = input.value.length;
        input.setSelectionRange(len, len);
      }
    });
  }, [editingTaskId]);

  useEffect(() => {
    if (inlineSubtaskTargetId) {
      window.requestAnimationFrame(() => {
        inlineSubtaskInputRef.current?.focus();
      });
    }
  }, [inlineSubtaskTargetId]);

  const flushAllPendingCompletes = useCallback(() => {
    const timers = pendingTimersRef.current;
    if (timers.size === 0) {
      return;
    }
    const ids = Array.from(timers.keys());
    timers.forEach((timerId) => window.clearTimeout(timerId));
    timers.clear();
    setPendingCompleteIds({});
    onPendingChangeRef.current?.(false);
    for (const id of ids) {
      void onCompleteRef.current(id);
    }
  }, []);

  useEffect(() => {
    return () => {
      const timers = pendingTimersRef.current;
      const ids = Array.from(timers.keys());
      timers.forEach((timerId) => window.clearTimeout(timerId));
      timers.clear();
      onPendingChangeRef.current?.(false);
      onMenuOpenChangeRef.current?.(false);
      for (const id of ids) {
        void onCompleteRef.current(id);
      }
    };
  }, []);

  useEffect(() => {
    if (flushPendingCompletesSignal > 0) {
      flushAllPendingCompletes();
    }
  }, [flushPendingCompletesSignal, flushAllPendingCompletes]);

  useEffect(() => {
    const hasPending = Object.keys(pendingCompleteIds).length > 0;
    onPendingChangeRef.current?.(hasPending);
  }, [pendingCompleteIds]);

  useEffect(() => {
    setConfirmDeleteProjectId(null);
  }, [colorPopover?.projectId]);

  useEffect(() => {
    const taskIds = new Set(tasks.map((t) => t.id));
    if (inlineSubtaskTargetId && !taskIds.has(inlineSubtaskTargetId)) {
      setInlineSubtaskTargetId(null);
      setInlineSubtaskText("");
    }
    const timers = pendingTimersRef.current;
    const staleIds: string[] = [];
    timers.forEach((timerId, taskId) => {
      if (!taskIds.has(taskId)) {
        window.clearTimeout(timerId);
        staleIds.push(taskId);
      }
    });
    if (staleIds.length > 0) {
      for (const id of staleIds) {
        timers.delete(id);
      }
      setPendingCompleteIds((prev) => {
        const next = { ...prev };
        let changed = false;
        for (const id of staleIds) {
          if (next[id]) {
            delete next[id];
            changed = true;
          }
        }
        return changed ? next : prev;
      });
    }
  }, [tasks, inlineSubtaskTargetId]);

  useEffect(() => {
    if (closeOverlaysSignal > 0) {
      setContextMenu(null);
      setColorPopover(null);
      setInlineSubtaskTargetId(null);
      setInlineSubtaskText("");
    }
  }, [closeOverlaysSignal]);

  useEffect(() => {
    onMenuOpenChange?.(
      Boolean(contextMenu || colorPopover || inlineSubtaskTargetId)
    );
  }, [contextMenu, colorPopover, inlineSubtaskTargetId, onMenuOpenChange]);

  // Replay staggered card entrance only when opening the panel or switching categories.
  useEffect(() => {
    if (prefersReducedMotion()) {
      setIsStaggerActive(false);
      return;
    }
    setIsStaggerActive(true);
    const timer = window.setTimeout(() => {
      setIsStaggerActive(false);
    }, STAGGER_RESET_MS);
    return () => window.clearTimeout(timer);
  }, [panelOpenSeq, activeCategory]);

  useEffect(() => {
    setExpandedSubtaskIds((prev) => (prev.size === 0 ? prev : new Set()));
  }, [panelOpenSeq]);

  useEffect(() => {
    if (!contextMenu && !colorPopover) {
      return;
    }

    const handlePointerDown = (event: PointerEvent) => {
      const target = event.target;
      if (!(target instanceof Node)) {
        return;
      }
      if (
        contextMenu &&
        contextMenuRef.current &&
        !contextMenuRef.current.contains(target)
      ) {
        setContextMenu(null);
      }
      if (
        colorPopover &&
        colorPopoverRef.current &&
        !colorPopoverRef.current.contains(target)
      ) {
        setColorPopover(null);
      }
    };

    document.addEventListener("pointerdown", handlePointerDown);
    return () => {
      document.removeEventListener("pointerdown", handlePointerDown);
    };
  }, [contextMenu, colorPopover]);

  const projectMetaMap = useMemo(() => {
    const map = new Map<
      string,
      { project: Project; colorId: ProjectColorId; hex: string }
    >();
    projects.forEach((project, idx) => {
      const colorId = resolveProjectColorId(project.id, projectColors, idx);
      map.set(project.id, { project, colorId, hex: COLOR_HEX[colorId] });
    });
    return map;
  }, [projects, projectColors]);

  const { topLevelTasks, subtasksByParent } = useMemo(() => {
    const allIds = new Set(tasks.map((t) => t.id));
    const byParent = new Map<string, TaskItem[]>();
    const topLevel: TaskItem[] = [];

    for (const task of tasks) {
      if (task.parentId && allIds.has(task.parentId)) {
        const list = byParent.get(task.parentId) ?? [];
        list.push(task);
        byParent.set(task.parentId, list);
      } else {
        topLevel.push(task);
      }
    }
    return { topLevelTasks: topLevel, subtasksByParent: byParent };
  }, [tasks]);

  const today = getLocalDateString(0);
  const tomorrow = getLocalDateString(1);

  const completedTopLevel = useMemo(
    () =>
      sortCompletedTasks(
        topLevelTasks.filter((t) => t.completed && !pendingCompleteIds[t.id])
      ),
    [topLevelTasks, pendingCompleteIds]
  );

  const visibleCards = useMemo(() => {
    if (activeCategory === "completed") {
      return completedTopLevel;
    }
    const filtered = topLevelTasks.filter((t) => {
      const isVisibleActive = !t.completed || Boolean(pendingCompleteIds[t.id]);
      if (!isVisibleActive) {
        return false;
      }
      return activeCategory === "all" || t.projectId === activeCategory;
    });
    return sortActiveTasks(filtered, today);
  }, [activeCategory, completedTopLevel, topLevelTasks, pendingCompleteIds, today]);

  const startPendingComplete = (taskId: string) => {
    setIsStaggerActive(false);
    if (pendingTimersRef.current.has(taskId)) {
      return;
    }
    setPendingCompleteIds((prev) => ({ ...prev, [taskId]: true }));
    const timerId = window.setTimeout(() => {
      pendingTimersRef.current.delete(taskId);
      setPendingCompleteIds((prev) => {
        if (!prev[taskId]) {
          return prev;
        }
        const next = { ...prev };
        delete next[taskId];
        return next;
      });
      void onCompleteRef.current(taskId);
    }, COMPLETE_UNDO_DELAY_MS);
    pendingTimersRef.current.set(taskId, timerId);
  };

  const cancelPendingComplete = (taskId: string) => {
    const timerId = pendingTimersRef.current.get(taskId);
    if (timerId !== undefined) {
      window.clearTimeout(timerId);
      pendingTimersRef.current.delete(taskId);
    }
    setPendingCompleteIds((prev) => {
      if (!prev[taskId]) {
        return prev;
      }
      const next = { ...prev };
      delete next[taskId];
      return next;
    });
  };

  const handleToggleTopLevel = (task: TaskItem) => {
    if (pendingCompleteIds[task.id]) {
      cancelPendingComplete(task.id);
      return;
    }
    if (task.completed) {
      setIsStaggerActive(false);
      void onUncompleteTask(task.id);
      return;
    }
    startPendingComplete(task.id);
  };

  const handleCopyCard = (task: TaskItem) => {
    const notes = task.notes?.trim();
    onCopyText(notes ? `${task.title}\n${notes}` : task.title);
  };

  const openCardContextMenu = (
    event: React.MouseEvent,
    taskId: string
  ) => {
    event.preventDefault();
    setColorPopover(null);
    const menuWidth = 188;
    const menuHeight = 256;
    const x = Math.max(8, Math.min(event.clientX, window.innerWidth - menuWidth));
    const y = Math.max(8, Math.min(event.clientY, window.innerHeight - menuHeight));
    setContextMenu({ taskId, x, y });
  };

  const startInlineEdit = (task: TaskItem) => {
    setIsStaggerActive(false);
    setContextMenu(null);
    const trimmedNotes = task.notes?.trim();
    const initialText = trimmedNotes
      ? `${task.title}\n${trimmedNotes}`
      : task.title;
    onEditingDraftChange({ taskId: task.id, text: initialText });
  };

  const commitInlineEdit = async (task: TaskItem, isNote: boolean) => {
    if (isSavingEditRef.current) {
      return;
    }
    const draft = editingDraftRef.current;
    if (!draft || draft.taskId !== task.id) {
      return;
    }

    let patch: UpdateTaskPatch | null = null;
    if (isNote) {
      const parsed = parseNoteInlineEdit(draft.text);
      const clamped = clampTaskText(parsed.title, parsed.notes);
      const title = clamped.title;
      const notes = clamped.notes ?? "";
      const prevNotes = task.notes?.trim() ?? "";
      if (title) {
        const nextPatch: UpdateTaskPatch = {};
        if (title !== task.title) {
          nextPatch.title = title;
        }
        if (notes !== prevNotes) {
          nextPatch.notes = notes;
        }
        if (nextPatch.title !== undefined || nextPatch.notes !== undefined) {
          patch = nextPatch;
        }
      }
    } else {
      const { title } = clampTaskText(draft.text);
      if (title && title !== task.title) {
        patch = { title };
      }
    }

    onEditingDraftChange(null);
    if (!patch) {
      return;
    }

    isSavingEditRef.current = true;
    try {
      await onUpdateTask(task.projectId, task.id, patch);
    } finally {
      isSavingEditRef.current = false;
    }
  };

  const renderLinkedText = (text: string) => {
    const tokens = parseTextLinks(text);
    return tokens.map((token, idx) => {
      if (token.type === "url") {
        return (
          <a
            key={idx}
            href={token.target}
            onClick={(e) => {
              e.preventDefault();
              e.stopPropagation();
              onOpenUrl(token.target);
            }}
            title={`Buka tautan: ${token.target}`}
            className="break-all rounded-xs font-medium text-[#0f2942] underline decoration-[#0f2942]/65 underline-offset-2 hover:decoration-[#0f2942] focus-visible:outline-2 focus-visible:outline-[#1e1f22]"
          >
            {token.text}
          </a>
        );
      }
      if (token.type === "path") {
        return (
          <button
            key={idx}
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              onRevealPath(token.target);
            }}
            title={`Tampilkan di Explorer: ${token.target}`}
            className="inline break-all rounded-xs text-left font-medium text-[#0f2942] underline decoration-[#0f2942]/65 underline-offset-2 hover:decoration-[#0f2942] focus-visible:outline-2 focus-visible:outline-[#1e1f22]"
          >
            {token.text}
          </button>
        );
      }
      return <Fragment key={idx}>{token.text}</Fragment>;
    });
  };

  const openProjectColorPopover = (
    event: React.MouseEvent,
    projectId: string
  ) => {
    event.preventDefault();
    setContextMenu(null);
    const popWidth = 188;
    const popHeight = 88;
    const x = Math.max(8, Math.min(event.clientX, window.innerWidth - popWidth));
    const y = Math.max(8, Math.min(event.clientY, window.innerHeight - popHeight));
    setColorPopover({ projectId, x, y });
  };

  const closeInlineSubtask = () => {
    setInlineSubtaskTargetId(null);
    setInlineSubtaskText("");
  };

  const submitInlineSubtask = async (parentTask: TaskItem) => {
    const trimmed = inlineSubtaskText.trim();
    if (!trimmed || isSubmittingSubtask) {
      return;
    }
    setIsStaggerActive(false);
    setIsSubmittingSubtask(true);
    try {
      const saved = await onCreateSubtask(
        parentTask.projectId,
        parentTask.id,
        trimmed
      );
      if (saved) {
        setInlineSubtaskText("");
        window.requestAnimationFrame(() => {
          inlineSubtaskInputRef.current?.focus();
        });
      }
    } finally {
      setIsSubmittingSubtask(false);
    }
  };

  const handleCardSingleClick = (
    event: React.MouseEvent,
    taskId: string,
    canExpand: boolean
  ) => {
    if (!canExpand || event.detail !== 1) {
      return;
    }
    if (
      event.target instanceof Element &&
      event.target.closest(EXPAND_IGNORE_SELECTOR)
    ) {
      return;
    }
    const selection = window.getSelection();
    if (selection && !selection.isCollapsed) {
      return;
    }
    setExpandedSubtaskIds((prev) => {
      const next = new Set(prev);
      if (next.has(taskId)) {
        next.delete(taskId);
      } else {
        next.add(taskId);
      }
      return next;
    });
  };

  const renderSubtasks = (parentTask: TaskItem) => {
    const subtasks = subtasksByParent.get(parentTask.id) ?? [];
    const isAddingHere = inlineSubtaskTargetId === parentTask.id;
    if (subtasks.length === 0 && !isAddingHere) {
      return null;
    }
    const isExpanded = expandedSubtaskIds.has(parentTask.id);
    return (
      <div className="mt-1.5 space-y-1 border-t border-[#1e1f22]/10 pt-1.5">
        {subtasks.map((sub) => {
          const isEditingSub = editingDraft?.taskId === sub.id;
          return (
            <div
              key={sub.id}
              className={`group/sub flex justify-between gap-1 ${
                isExpanded ? "items-start" : "items-center"
              }`}
            >
              <div
                className={`flex min-w-0 flex-1 gap-1.5 text-left text-[10.5px] leading-tight ${
                  isExpanded ? "items-start" : "items-center"
                }`}
              >
                <button
                  type="button"
                  onClick={() => {
                    setIsStaggerActive(false);
                    void onToggleSubtask(sub);
                  }}
                  aria-pressed={sub.completed}
                  aria-label={
                    sub.completed
                      ? `Batalkan selesai subtask ${sub.title}`
                      : `Tandai selesai subtask ${sub.title}`
                  }
                  className="flex h-4 w-4 shrink-0 items-center justify-center rounded-full focus-visible:outline-2 focus-visible:outline-[#1e1f22]"
                >
                  <span
                    className="flex h-3 w-3 items-center justify-center rounded-full"
                    style={{
                      backgroundColor: sub.completed
                        ? "#1e1f22"
                        : "rgba(30, 31, 34, 0.18)",
                    }}
                  >
                    {sub.completed && (
                      <svg
                        className="h-2 w-2 text-white"
                        viewBox="0 0 16 16"
                        fill="currentColor"
                        aria-hidden="true"
                      >
                        <path d="M6.2 12.2L2 8l1.4-1.4 2.8 2.8 6.4-6.4L14 4.4l-7.8 7.8z" />
                      </svg>
                    )}
                  </span>
                </button>

                {isEditingSub ? (
                  <div className="min-w-0 flex-1">
                    <label htmlFor={`edit-sub-${sub.id}`} className="sr-only">
                      Edit subtask {sub.title}
                    </label>
                    <input
                      id={`edit-sub-${sub.id}`}
                      ref={editInputRef}
                      type="text"
                      maxLength={MAX_TITLE_LENGTH}
                      value={editingDraft.text}
                      onChange={(e) =>
                        onEditingDraftChange({
                          taskId: sub.id,
                          text: e.target.value,
                        })
                      }
                      onKeyDown={(e) => {
                        if (e.key === "Enter" && !e.nativeEvent.isComposing) {
                          e.preventDefault();
                          void commitInlineEdit(sub, false);
                        }
                      }}
                      onBlur={() => void commitInlineEdit(sub, false)}
                      className="w-full select-text rounded bg-[#1e1f22]/12 px-1.5 py-0.5 text-[10.5px] text-[#1e1f22] outline-none focus-visible:ring-1 focus-visible:ring-[#1e1f22]"
                    />
                  </div>
                ) : (
                  <span
                    role="button"
                    tabIndex={0}
                    aria-label={`Edit subtask ${sub.title}`}
                    onDoubleClick={(e) => {
                      e.stopPropagation();
                      startInlineEdit(sub);
                    }}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" || e.key === "F2") {
                        e.preventDefault();
                        e.stopPropagation();
                        startInlineEdit(sub);
                      }
                    }}
                    title="Double-click atau tekan Enter untuk edit"
                    className={`min-w-0 flex-1 rounded-xs focus-visible:outline-2 focus-visible:outline-[#1e1f22] ${
                      isExpanded ? "whitespace-normal break-words pt-[1px]" : "truncate"
                    } ${sub.completed ? "line-through opacity-75" : ""}`}
                  >
                    {sub.title}
                  </span>
                )}
                {failedTaskIds.has(sub.id) && (
                  <span className="shrink-0 rounded-full bg-[#991b1b] px-1.5 py-0.5 text-[8px] font-bold text-white">
                    Gagal sinkron
                  </span>
                )}
              </div>

              <button
                type="button"
                onClick={() => {
                  setIsStaggerActive(false);
                  void onDeleteSubtask(sub);
                }}
                aria-label={`Hapus subtask ${sub.title}`}
                title="Hapus subtask"
                className="flex h-3.5 w-3.5 shrink-0 items-center justify-center rounded-full bg-[#1e1f22]/15 text-[#1e1f22] opacity-0 transition hover:bg-[#991b1b] hover:text-white group-hover/sub:opacity-100 group-focus-within/sub:opacity-100 focus-visible:opacity-100 focus-visible:outline-2 focus-visible:outline-[#1e1f22]"
              >
                <svg
                  className="h-2 w-2"
                  viewBox="0 0 16 16"
                  fill="currentColor"
                  aria-hidden="true"
                >
                  <path d="M4.2 2.8L8 6.6l3.8-3.8 1.4 1.4L9.4 8l3.8 3.8-1.4 1.4L8 9.4l-3.8 3.8-1.4-1.4L6.6 8 2.8 4.2l1.4-1.4z" />
                </svg>
              </button>
            </div>
          );
        })}

        {isAddingHere && (
          <div>
            <label
              htmlFor={`inline-subtask-${parentTask.id}`}
              className="sr-only"
            >
              Subtask baru untuk {parentTask.title}
            </label>
            <input
              id={`inline-subtask-${parentTask.id}`}
              ref={inlineSubtaskInputRef}
              type="text"
              maxLength={MAX_TITLE_LENGTH}
              value={inlineSubtaskText}
              disabled={isSubmittingSubtask}
              onChange={(e) => setInlineSubtaskText(e.target.value)}
              placeholder="Subtask baru (Enter simpan, Esc tutup)..."
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  void submitInlineSubtask(parentTask);
                }
              }}
              onBlur={() => {
                if (!isSubmittingSubtask) {
                  closeInlineSubtask();
                }
              }}
              className="w-full select-text rounded-lg bg-[#1e1f22]/12 px-2 py-1 text-[10.5px] text-[#1e1f22] placeholder:text-[#1e1f22]/75 outline-none focus-visible:ring-1 focus-visible:ring-[#1e1f22] disabled:opacity-50"
            />
          </div>
        )}
      </div>
    );
  };

  const contextTask = contextMenu
    ? tasks.find((t) => t.id === contextMenu.taskId) ?? null
    : null;
  const colorTargetMeta = colorPopover
    ? projectMetaMap.get(colorPopover.projectId) ?? null
    : null;
  const isScrollableCategories = projects.length > 3;

  useEffect(() => {
    const el = categoryScrollRef.current;
    if (!el || !isScrollableCategories) {
      return;
    }
    const handleWheel = (event: WheelEvent) => {
      if (el.scrollWidth <= el.clientWidth || event.deltaY === 0) {
        return;
      }
      event.preventDefault();
      el.scrollLeft += event.deltaY;
    };
    el.addEventListener("wheel", handleWheel, { passive: false });
    return () => el.removeEventListener("wheel", handleWheel);
  }, [isScrollableCategories]);

  return (
    <div className="flex min-h-0 flex-1 flex-col pt-1.5">
      <nav
        aria-label="Kategori proyek"
        className="flex shrink-0 items-stretch gap-1.5 border-b border-white/[0.06] pb-1.5"
      >
        <div
          ref={categoryScrollRef}
          className={`flex min-w-0 flex-1 items-stretch gap-1.5 ${
            isScrollableCategories ? "category-scroll overflow-x-auto pb-0.5" : ""
          }`}
        >
          <button
            type="button"
            onClick={() => onSelectCategory("all")}
            aria-pressed={activeCategory === "all"}
            title="Semua"
            style={{ backgroundColor: ALL_CATEGORY_FILL, color: "#1e1f22" }}
            className={`flex flex-col items-center justify-center rounded-xl px-1.5 py-1.5 transition focus-visible:outline-2 focus-visible:outline-[#ecece8] ${
              isScrollableCategories ? "min-w-[64px] shrink-0" : "min-w-0 flex-1"
            } ${
              activeCategory === "all"
                ? "font-bold ring-2 ring-[#ecece8]"
                : "font-semibold opacity-70 hover:opacity-95"
            }`}
          >
            <span className="max-w-full truncate text-[10.5px] leading-none tracking-tight">
              Semua
            </span>
            {activeCategory === "all" && (
              <span
                className="mt-1 h-0.5 w-4 rounded-full bg-[#1e1f22]/75"
                aria-hidden="true"
              />
            )}
          </button>

          {projects.map((project, idx) => {
            const meta = projectMetaMap.get(project.id);
            const fill =
              meta?.hex ??
              COLOR_HEX[resolveProjectColorId(project.id, projectColors, idx)];
            const isActive = activeCategory === project.id;
            return (
              <button
                key={project.id}
                type="button"
                onClick={() => onSelectCategory(project.id)}
                onContextMenu={(e) => openProjectColorPopover(e, project.id)}
                aria-pressed={isActive}
                title={`${project.title} (klik kanan untuk warna & hapus)`}
                style={{ backgroundColor: fill, color: "#1e1f22" }}
                className={`flex flex-col items-center justify-center rounded-xl px-1.5 py-1.5 transition focus-visible:outline-2 focus-visible:outline-[#ecece8] ${
                  isScrollableCategories
                    ? "min-w-[70px] shrink-0"
                    : "min-w-0 flex-1"
                } ${
                  isActive
                    ? "font-bold ring-2 ring-[#ecece8]"
                    : "font-semibold opacity-70 hover:opacity-95"
                }`}
              >
                <span className="max-w-full truncate text-[10.5px] leading-none tracking-tight">
                  {project.title}
                </span>
                {isActive && (
                  <span
                    className="mt-1 h-0.5 w-4 rounded-full bg-[#1e1f22]/75"
                    aria-hidden="true"
                  />
                )}
              </button>
            );
          })}
        </div>

        <button
          type="button"
          onClick={() => onSelectCategory("completed")}
          aria-pressed={activeCategory === "completed"}
          aria-label="Completed Task"
          title="Completed Task (Auto-hapus 7 hari)"
          style={{ backgroundColor: COMPLETED_CATEGORY_FILL, color: "#1e1f22" }}
          className={`flex w-8 flex-none flex-col items-center justify-center rounded-xl py-1.5 transition focus-visible:outline-2 focus-visible:outline-[#ecece8] ${
            activeCategory === "completed"
              ? "ring-2 ring-[#ecece8]"
              : "opacity-70 hover:opacity-95"
          }`}
        >
          <svg
            className="h-3.5 w-3.5"
            viewBox="0 0 16 16"
            fill="currentColor"
            aria-hidden="true"
          >
            <path d="M6.2 12.2L2 8l1.4-1.4 2.8 2.8 6.4-6.4L14 4.4l-7.8 7.8z" />
          </svg>
          {activeCategory === "completed" && (
            <span
              className="mt-1 h-0.5 w-3 rounded-full bg-[#1e1f22]/75"
              aria-hidden="true"
            />
          )}
        </button>
      </nav>

      {activeCategory === "completed" && (
        <div className="mt-1.5 flex shrink-0 items-center justify-between gap-2 rounded-xl bg-[#202226] px-2.5 py-1.5 text-[10.5px] text-[#b4b8c2]">
          <span className="truncate">Auto-hapus 7 hari setelah selesai</span>
          <button
            type="button"
            onClick={() => void onClearCompleted()}
            disabled={completedTopLevel.length === 0}
            aria-label="Bersihkan semua item selesai"
            className="shrink-0 rounded-full bg-[#2e3138] px-2 py-0.5 font-semibold text-[#ecece8] transition hover:bg-[#b91c1c] hover:text-white focus-visible:outline-2 focus-visible:outline-[#ecece8] disabled:opacity-45"
          >
            Bersihkan Semua
          </button>
        </div>
      )}

      <div className="bento-scroll relative mt-1.5 min-h-0 flex-1 overflow-y-auto grid grid-cols-2 auto-rows-min content-start gap-1.5">
        {projects.length === 0 ? (
          <div className="col-span-2 rounded-xl bg-[#202226] px-3 py-8 text-center text-xs font-medium text-[#b4b8c2]">
            Belum ada daftar proyek. Klik Sync di atas untuk memuat data Google Tasks.
          </div>
        ) : visibleCards.length === 0 ? (
          <div className="col-span-2 rounded-xl bg-[#202226] px-3 py-8 text-center text-xs font-medium text-[#b4b8c2]">
            {activeCategory === "completed"
              ? "Belum ada catatan atau tugas selesai."
              : "Belum ada catatan atau tugas aktif di kategori ini."}
          </div>
        ) : (
          visibleCards.map((task, idx) => {
            const meta = projectMetaMap.get(task.projectId);
            const bgColor = getTaskCardColorHex(meta?.colorId, task.id);
            const projectLabel = meta?.project.title ?? "Tugas";
            const hasNotes = Boolean(task.notes && task.notes.trim().length > 0);
            const isPendingComplete = Boolean(pendingCompleteIds[task.id]);
            const isNewlyAdded = recentAddedTaskId === task.id;
            const shouldAnimate = isStaggerActive || isNewlyAdded;
            const delayMs = isStaggerActive ? Math.min(idx, 6) * 28 : 0;
            const subtasks = subtasksByParent.get(task.id) ?? [];
            const isHighlighted =
              highlightedTaskIds.has(task.id) ||
              subtasks.some((s) => highlightedTaskIds.has(s.id));
            const doneSub = subtasks.filter((s) => s.completed).length;
            const totalSub = subtasks.length;
            const dueBadge = !task.completed
              ? formatDueBadge(task.dueDate, today, tomorrow)
              : null;
            const daysLeft =
              task.completed && !isPendingComplete
                ? daysUntilAutoDelete(task.completedAt)
                : null;

            const undoOverlay = isPendingComplete ? (
              <button
                type="button"
                onClick={() => cancelPendingComplete(task.id)}
                title="Urungkan"
                aria-label={`Urungkan selesai ${task.title}`}
                className="group/undo absolute inset-0 z-10 flex h-full w-full items-center justify-center rounded-xl bg-[#16171a]/82 transition hover:bg-[#16171a]/75 focus-visible:outline-2 focus-visible:outline-[#ecece8]"
              >
                <svg
                  style={{ color: bgColor }}
                  className="h-8 w-8 transition-transform group-hover/undo:scale-110"
                  viewBox="0 0 16 16"
                  fill="currentColor"
                  aria-hidden="true"
                >
                  <path d="M6 2L1 6.5 6 11V8h3.5a3 3 0 0 1 0 6H7v2h2.5a5 5 0 0 0 0-10H6V2z" />
                </svg>
              </button>
            ) : null;

            if (hasNotes) {
              const isEditingNote = editingDraft?.taskId === task.id;
              const canExpandSubtasks =
                totalSub > 0 && !isEditingNote && !isPendingComplete;
              return (
                <article
                  key={task.id}
                  onClick={(e) =>
                    handleCardSingleClick(e, task.id, canExpandSubtasks)
                  }
                  onContextMenu={(e) => openCardContextMenu(e, task.id)}
                  onDoubleClick={(e) => {
                    if (!isPendingComplete && !isInteractiveTarget(e.target)) {
                      startInlineEdit(task);
                    }
                  }}
                  style={{
                    backgroundColor: bgColor,
                    animationDelay: shouldAnimate ? `${delayMs}ms` : undefined,
                  }}
                  className={`group relative col-span-2 rounded-xl px-3 py-2 text-[#1e1f22] ${
                    canExpandSubtasks ? "cursor-pointer" : ""
                  } ${shouldAnimate ? "bento-item-in" : ""} ${
                    isHighlighted ? "bento-item-highlight ring-2 ring-[#ecece8]" : ""
                  } ${
                    task.completed && !isPendingComplete ? "opacity-75" : ""
                  }`}
                >
                  {undoOverlay}
                  <div className="mb-1 flex items-center justify-between gap-2">
                    <div className="flex min-w-0 items-center gap-1.5">
                      <button
                        type="button"
                        onClick={() => handleToggleTopLevel(task)}
                        aria-pressed={task.completed}
                        aria-label={
                          task.completed
                            ? `Kembalikan ke aktif ${task.title}`
                            : `Tandai selesai ${task.title}`
                        }
                        style={{
                          backgroundColor: task.completed
                            ? "#1e1f22"
                            : "rgba(30, 31, 34, 0.2)",
                        }}
                        className="flex h-4 w-4 shrink-0 items-center justify-center rounded-full transition focus-visible:outline-2 focus-visible:outline-[#1e1f22]"
                      >
                        {task.completed && (
                          <svg
                            className="h-2.5 w-2.5 text-white"
                            viewBox="0 0 16 16"
                            fill="currentColor"
                            aria-hidden="true"
                          >
                            <path d="M6.2 12.2L2 8l1.4-1.4 2.8 2.8 6.4-6.4L14 4.4l-7.8 7.8z" />
                          </svg>
                        )}
                      </button>

                      <span className="truncate text-[9.5px] font-bold uppercase tracking-wider text-[#1e1f22]/75">
                        {projectLabel}
                      </span>

                      {dueBadge && (
                        <span
                          className={`shrink-0 rounded-full px-1.5 py-0.5 text-[8.5px] font-bold ${
                            dueBadge.urgency === "overdue"
                              ? "bg-[#991b1b] text-white"
                              : "bg-[#1e1f22]/15 text-[#1e1f22]"
                          }`}
                        >
                          {dueBadge.label}
                        </span>
                      )}

                      {daysLeft !== null && (
                        <span className="shrink-0 rounded-full bg-[#1e1f22]/15 px-1.5 py-0.5 text-[8.5px] font-bold">
                          Auto-hapus {daysLeft}h lagi
                        </span>
                      )}

                      {failedTaskIds.has(task.id) && (
                        <span className="shrink-0 rounded-full bg-[#991b1b] px-1.5 py-0.5 text-[8.5px] font-bold text-white">
                          Gagal sinkron
                        </span>
                      )}
                    </div>

                    <div className="flex shrink-0 items-center gap-1 opacity-0 transition group-hover:opacity-100 group-focus-within:opacity-100">
                      <button
                        type="button"
                        onClick={() => handleCopyCard(task)}
                        aria-label={`Salin catatan ${task.title}`}
                        title="Salin"
                        className="flex h-5 w-5 items-center justify-center rounded-full bg-[#1e1f22] text-[#ecece8] transition hover:scale-105 focus-visible:outline-2 focus-visible:outline-[#1e1f22]"
                      >
                        <svg
                          className="h-2.5 w-2.5"
                          viewBox="0 0 16 16"
                          fill="currentColor"
                          aria-hidden="true"
                        >
                          <path d="M5 1h8v10h-2V3H5V1zM2 4h8v11H2V4z" />
                        </svg>
                      </button>
                      <button
                        type="button"
                        onClick={() => {
                          setIsStaggerActive(false);
                          onRequestDeleteTask(task);
                        }}
                        aria-label={`Hapus catatan ${task.title}`}
                        title="Hapus"
                        className="flex h-5 w-5 items-center justify-center rounded-full bg-[#1e1f22] text-[#ecece8] transition hover:bg-[#b91c1c] hover:text-white focus-visible:outline-2 focus-visible:outline-[#1e1f22]"
                      >
                        <svg
                          className="h-2.5 w-2.5"
                          viewBox="0 0 16 16"
                          fill="currentColor"
                          aria-hidden="true"
                        >
                          <path d="M5 1h6v2h3v2H2V3h3V1zm-2 5h10v9H3V6z" />
                        </svg>
                      </button>
                    </div>
                  </div>

                  {isEditingNote ? (
                    <div>
                      <label htmlFor={`edit-note-${task.id}`} className="sr-only">
                        Edit catatan {task.title}
                      </label>
                      <textarea
                        id={`edit-note-${task.id}`}
                        ref={editTextareaRef}
                        rows={3}
                        maxLength={MAX_TITLE_LENGTH + 1 + MAX_NOTES_LENGTH}
                        value={editingDraft.text}
                        onChange={(e) => {
                          const el = e.currentTarget;
                          el.style.height = "auto";
                          el.style.height = `${Math.max(54, Math.min(el.scrollHeight, 180))}px`;
                          onEditingDraftChange({
                            taskId: task.id,
                            text: e.target.value,
                          });
                        }}
                        onKeyDown={(e) => {
                          if (
                            e.key === "Enter" &&
                            !e.shiftKey &&
                            !e.nativeEvent.isComposing
                          ) {
                            e.preventDefault();
                            void commitInlineEdit(task, true);
                          }
                        }}
                        onBlur={() => void commitInlineEdit(task, true)}
                        className="w-full resize-none select-text rounded-lg bg-[#1e1f22]/12 px-2 py-1.5 text-[11.5px] leading-snug text-[#1e1f22] outline-none focus-visible:ring-1 focus-visible:ring-[#1e1f22]"
                      />
                    </div>
                  ) : (
                    <>
                      <h3
                        className={`mb-0.5 text-[12.5px] font-bold leading-snug text-[#1e1f22] ${
                          task.completed ? "line-through" : ""
                        }`}
                      >
                        {task.title}
                      </h3>
                      <p
                        className={`select-text whitespace-pre-line text-[11px] font-normal leading-snug text-[#1e1f22]/90 ${
                          task.completed ? "line-through opacity-75" : ""
                        }`}
                      >
                        {renderLinkedText(task.notes ?? "")}
                      </p>
                    </>
                  )}
                  {renderSubtasks(task)}
                </article>
              );
            }

            const isEditingTodo = editingDraft?.taskId === task.id;
            const canExpandSubtasks =
              totalSub > 0 && !isEditingTodo && !isPendingComplete;
            return (
              <div
                key={task.id}
                onClick={(e) =>
                  handleCardSingleClick(e, task.id, canExpandSubtasks)
                }
                onContextMenu={(e) => openCardContextMenu(e, task.id)}
                onDoubleClick={(e) => {
                  if (!isPendingComplete && !isInteractiveTarget(e.target)) {
                    startInlineEdit(task);
                  }
                }}
                style={{
                  backgroundColor: bgColor,
                  animationDelay: shouldAnimate ? `${delayMs}ms` : undefined,
                }}
                className={`group relative col-span-1 flex flex-col justify-between gap-1.5 rounded-xl px-2.5 py-2 text-[#1e1f22] ${
                  canExpandSubtasks ? "cursor-pointer" : ""
                } ${shouldAnimate ? "bento-item-in" : ""} ${
                  isHighlighted ? "bento-item-highlight ring-2 ring-[#ecece8]" : ""
                } ${
                  task.completed && !isPendingComplete ? "opacity-75" : ""
                }`}
              >
                {undoOverlay}
                <div className="flex items-start justify-between gap-1.5">
                  <div className="flex min-w-0 flex-1 items-start gap-2 text-left">
                    <button
                      type="button"
                      onClick={() => handleToggleTopLevel(task)}
                      aria-pressed={task.completed}
                      aria-label={
                        task.completed
                          ? `Kembalikan ke aktif ${task.title}`
                          : `Tandai selesai ${task.title}`
                      }
                      style={{
                        backgroundColor: task.completed
                          ? "#1e1f22"
                          : "rgba(30, 31, 34, 0.2)",
                      }}
                      className="mt-0.5 flex h-3.5 w-3.5 shrink-0 items-center justify-center rounded-full transition focus-visible:outline-2 focus-visible:outline-[#1e1f22]"
                    >
                      {task.completed && (
                        <svg
                          className="h-2 w-2 text-white"
                          viewBox="0 0 16 16"
                          fill="currentColor"
                          aria-hidden="true"
                        >
                          <path d="M6.2 12.2L2 8l1.4-1.4 2.8 2.8 6.4-6.4L14 4.4l-7.8 7.8z" />
                        </svg>
                      )}
                    </button>

                    {isEditingTodo ? (
                      <div className="min-w-0 flex-1">
                        <label
                          htmlFor={`edit-todo-${task.id}`}
                          className="sr-only"
                        >
                          Edit tugas {task.title}
                        </label>
                        <input
                          id={`edit-todo-${task.id}`}
                          ref={editInputRef}
                          type="text"
                          maxLength={MAX_TITLE_LENGTH}
                          value={editingDraft.text}
                          onChange={(e) =>
                            onEditingDraftChange({
                              taskId: task.id,
                              text: e.target.value,
                            })
                          }
                          onKeyDown={(e) => {
                            if (
                              e.key === "Enter" &&
                              !e.nativeEvent.isComposing
                            ) {
                              e.preventDefault();
                              void commitInlineEdit(task, false);
                            }
                          }}
                          onBlur={() => void commitInlineEdit(task, false)}
                          className="w-full select-text rounded bg-[#1e1f22]/12 px-1.5 py-0.5 text-[11.5px] font-semibold leading-tight text-[#1e1f22] outline-none focus-visible:ring-1 focus-visible:ring-[#1e1f22]"
                        />
                      </div>
                    ) : (
                      <span
                        className={`min-w-0 flex-1 text-[11.5px] font-semibold leading-tight text-[#1e1f22] ${
                          task.completed ? "line-through" : ""
                        }`}
                      >
                        {task.title}
                      </span>
                    )}
                  </div>

                  <button
                    type="button"
                    onClick={() => {
                      setIsStaggerActive(false);
                      onRequestDeleteTask(task);
                    }}
                    aria-label={`Hapus tugas ${task.title}`}
                    title="Hapus"
                    className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-[#1e1f22] text-[#ecece8] opacity-0 transition hover:bg-[#b91c1c] hover:text-white group-hover:opacity-100 group-focus-within:opacity-100 focus-visible:opacity-100 focus-visible:outline-2 focus-visible:outline-[#1e1f22]"
                  >
                    <svg
                      className="h-2.5 w-2.5"
                      viewBox="0 0 16 16"
                      fill="currentColor"
                      aria-hidden="true"
                    >
                      <path d="M5 1h6v2h3v2H2V3h3V1zm-2 5h10v9H3V6z" />
                    </svg>
                  </button>
                </div>

                {renderSubtasks(task)}

                <div className="flex items-center justify-between gap-1 pl-5">
                  <span className="truncate text-[9px] font-bold uppercase tracking-wider text-[#1e1f22]/75">
                    {projectLabel}
                  </span>
                  <div className="flex shrink-0 items-center gap-1">
                    {totalSub > 0 && (
                      <span className="rounded-full bg-[#1e1f22]/14 px-1.5 py-0.5 text-[8.5px] font-bold tabular-nums">
                        {doneSub}/{totalSub}
                      </span>
                    )}
                    {dueBadge && (
                      <span
                        className={`rounded-full px-1.5 py-0.5 text-[8.5px] font-bold ${
                          dueBadge.urgency === "overdue"
                            ? "bg-[#991b1b] text-white"
                            : "bg-[#1e1f22]/15 text-[#1e1f22]"
                        }`}
                      >
                        {dueBadge.label}
                      </span>
                    )}
                    {daysLeft !== null && (
                      <span className="rounded-full bg-[#1e1f22]/15 px-1.5 py-0.5 text-[8.5px] font-bold">
                        {daysLeft}h
                      </span>
                    )}
                    {failedTaskIds.has(task.id) && (
                      <span className="rounded-full bg-[#991b1b] px-1.5 py-0.5 text-[8.5px] font-bold text-white">
                        Gagal sinkron
                      </span>
                    )}
                  </div>
                </div>
              </div>
            );
          })
        )}
      </div>

      {contextMenu && contextTask && (
        <div
          ref={contextMenuRef}
          role="menu"
          aria-label={`Aksi untuk ${contextTask.title}`}
          style={{ left: `${contextMenu.x}px`, top: `${contextMenu.y}px` }}
          className="fixed z-50 min-w-[168px] rounded-xl border border-white/10 bg-[#27292e] p-1 text-xs text-[#ecece8]"
        >
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              handleToggleTopLevel(contextTask);
              setContextMenu(null);
            }}
            className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left transition hover:bg-[#353840] focus-visible:outline-2 focus-visible:outline-[#ecece8]"
          >
            <span className="flex h-4 w-4 shrink-0 items-center justify-center rounded-full bg-[#d9e3ac] text-[#1e1f22]">
              <svg
                className="h-2.5 w-2.5"
                viewBox="0 0 16 16"
                fill="currentColor"
                aria-hidden="true"
              >
                <path d="M6.2 12.2L2 8l1.4-1.4 2.8 2.8 6.4-6.4L14 4.4l-7.8 7.8z" />
              </svg>
            </span>
            <span>
              {contextTask.completed
                ? "Kembalikan ke Aktif"
                : "Tandai Selesai"}
            </span>
          </button>

          <button
            type="button"
            role="menuitem"
            onClick={() => {
              startInlineEdit(contextTask);
            }}
            className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left transition hover:bg-[#353840] focus-visible:outline-2 focus-visible:outline-[#ecece8]"
          >
            <span className="flex h-4 w-4 shrink-0 items-center justify-center rounded-full bg-[#a7e3d6] text-[#1e1f22]">
              <svg
                className="h-2.5 w-2.5"
                viewBox="0 0 16 16"
                fill="currentColor"
                aria-hidden="true"
              >
                <path d="M11.6 1.8l2.6 2.6-8.4 8.4-3.3.7.7-3.3 8.4-8.4z" />
              </svg>
            </span>
            <span>Edit</span>
          </button>

          <button
            type="button"
            role="menuitem"
            onClick={() => {
              setInlineSubtaskTargetId(contextTask.id);
              setInlineSubtaskText("");
              setContextMenu(null);
            }}
            className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left transition hover:bg-[#353840] focus-visible:outline-2 focus-visible:outline-[#ecece8]"
          >
            <span className="flex h-4 w-4 shrink-0 items-center justify-center rounded-full bg-[#b7d4f6] text-[#1e1f22]">
              <svg
                className="h-2.5 w-2.5"
                viewBox="0 0 16 16"
                fill="currentColor"
                aria-hidden="true"
              >
                <path d="M7 2h2v5h5v2H9v5H7V9H2V7h5V2z" />
              </svg>
            </span>
            <span>Tambah Subtask</span>
          </button>

          <div
            role="group"
            aria-label="Snooze jadwal"
            className="my-1 border-y border-white/10 py-1.5"
          >
            <div className="mb-1 px-2 text-[10px] font-semibold text-[#b4b8c2]">
              Snooze
            </div>
            <div className="grid grid-cols-2 gap-1 px-1">
              {SNOOZE_OPTIONS.map((opt) => (
                <button
                  key={opt.choice}
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    void onSnoozeTask(contextTask, opt.choice);
                    setContextMenu(null);
                  }}
                  className="rounded-lg bg-[#353840]/70 px-2 py-1 text-left text-[10.5px] font-medium text-[#ecece8] transition hover:bg-[#444854] focus-visible:outline-2 focus-visible:outline-[#ecece8]"
                >
                  {opt.label}
                </button>
              ))}
            </div>
          </div>

          <button
            type="button"
            role="menuitem"
            onClick={() => {
              handleCopyCard(contextTask);
              setContextMenu(null);
            }}
            className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left transition hover:bg-[#353840] focus-visible:outline-2 focus-visible:outline-[#ecece8]"
          >
            <span className="flex h-4 w-4 shrink-0 items-center justify-center rounded-full bg-[#f4d18c] text-[#1e1f22]">
              <svg
                className="h-2.5 w-2.5"
                viewBox="0 0 16 16"
                fill="currentColor"
                aria-hidden="true"
              >
                <path d="M5 1h8v10h-2V3H5V1zM2 4h8v11H2V4z" />
              </svg>
            </span>
            <span>Salin Teks</span>
          </button>

          <button
            type="button"
            role="menuitem"
            onClick={() => {
              setIsStaggerActive(false);
              onRequestDeleteTask(contextTask);
              setContextMenu(null);
            }}
            className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left transition hover:bg-[#991b1b] focus-visible:outline-2 focus-visible:outline-[#ecece8]"
          >
            <span className="flex h-4 w-4 shrink-0 items-center justify-center rounded-full bg-[#f3b9aa] text-[#1e1f22]">
              <svg
                className="h-2.5 w-2.5"
                viewBox="0 0 16 16"
                fill="currentColor"
                aria-hidden="true"
              >
                <path d="M5 1h6v2h3v2H2V3h3V1zm-2 5h10v9H3V6z" />
              </svg>
            </span>
            <span>Hapus</span>
          </button>
        </div>
      )}

      {colorPopover && colorTargetMeta && (() => {
        const projectTaskCount = tasks.filter(
          (t) => t.projectId === colorPopover.projectId
        ).length;
        const isConfirmingDelete =
          confirmDeleteProjectId === colorPopover.projectId;
        const confirmLabel =
          projectTaskCount > 0
            ? `Yakin hapus (+ ${projectTaskCount} item)?`
            : "Yakin hapus?";

        return (
          <div
            ref={colorPopoverRef}
            role="dialog"
            aria-label={`Opsi kategori ${colorTargetMeta.project.title}`}
            style={{ left: `${colorPopover.x}px`, top: `${colorPopover.y}px` }}
            className="fixed z-50 flex w-[180px] flex-col gap-2 rounded-xl border border-white/10 bg-[#27292e] p-2"
          >
            <div className="flex items-center justify-between gap-1.5">
              {PROJECT_COLOR_IDS.map((colorId) => {
                const isSelected = colorTargetMeta.colorId === colorId;
                return (
                  <button
                    key={colorId}
                    type="button"
                    disabled={isDeletingProject}
                    onClick={() => {
                      onSetProjectColor(colorPopover.projectId, colorId);
                      setColorPopover(null);
                    }}
                    aria-label={`Pilih warna ${COLOR_LABELS[colorId]}`}
                    aria-pressed={isSelected}
                    title={COLOR_LABELS[colorId]}
                    style={{ backgroundColor: COLOR_HEX[colorId] }}
                    className={`h-5 w-5 rounded-full transition hover:scale-110 focus-visible:outline-2 focus-visible:outline-[#ecece8] disabled:cursor-not-allowed disabled:opacity-50 ${
                      isSelected ? "ring-2 ring-[#ecece8]" : ""
                    }`}
                  />
                );
              })}
            </div>

            <div className="border-t border-white/10 pt-1.5">
              {isConfirmingDelete ? (
                <button
                  type="button"
                  disabled={isOffline || isDeletingProject}
                  onClick={async () => {
                    const targetId = colorPopover.projectId;
                    setIsDeletingProject(true);
                    try {
                      await onDeleteProject(targetId);
                    } finally {
                      setIsDeletingProject(false);
                      setConfirmDeleteProjectId(null);
                      setColorPopover((prev) =>
                        prev?.projectId === targetId ? null : prev
                      );
                    }
                  }}
                  title={
                    isOffline
                      ? "Butuh koneksi internet untuk menghapus kategori"
                      : confirmLabel
                  }
                  className="flex w-full items-center justify-center rounded-lg bg-[#991b1b] px-2 py-1 text-[11px] font-semibold text-white transition hover:bg-[#b91c1c] focus-visible:outline-2 focus-visible:outline-[#ecece8] disabled:cursor-not-allowed disabled:opacity-50"
                >
                  {isDeletingProject ? "Menghapus..." : confirmLabel}
                </button>
              ) : (
                <button
                  type="button"
                  disabled={isOffline || isDeletingProject}
                  onClick={() =>
                    setConfirmDeleteProjectId(colorPopover.projectId)
                  }
                  title={
                    isOffline
                      ? "Butuh koneksi internet untuk menghapus kategori"
                      : "Hapus kategori"
                  }
                  className="flex w-full items-center justify-center rounded-lg bg-[#353840]/80 px-2 py-1 text-[11px] font-medium text-[#fca5a5] transition hover:bg-[#991b1b] hover:text-white focus-visible:outline-2 focus-visible:outline-[#ecece8] disabled:cursor-not-allowed disabled:opacity-45"
                >
                  Hapus kategori
                </button>
              )}
            </div>
          </div>
        );
      })()}
    </div>
  );
}
