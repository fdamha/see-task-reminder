import {
  Fragment,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
} from "react";
import {
  buildCalendarMonthGrid,
  CARD_LAYOUT_PRESETS,
  computeAdjacentReorderTarget,
  computeMoveTargetForCardDrop,
  computeRowUnit,
  computeSnoozeDueDate,
  createDeferredAction,
  daysUntilAutoDelete,
  didCompleteLastSubtask,
  DOUBLE_CLICK_DEFER_MS,
  evaluateSwipeMove,
  exceededPointerSlop,
  formatMonthYearId,
  getEffectiveCardLayout,
  buildInlineEditPatch,
  getInlineEditInitialText,
  getLayoutToLockOnTaskChange,
  getLocalDateString,
  getNextCardLayoutPreset,
  getSharpCardId,
  getTaskCardColorHex,
  hashTaskId,
  isNoteTask,
  isTabDocked,
  MAX_NOTES_LENGTH,
  MAX_PROJECT_TITLE_LENGTH,
  MAX_TITLE_LENGTH,
  mergeAllTabOrder,
  parseTextLinks,
  prefersReducedMotion,
  PROJECT_COLOR_HEX,
  PROJECT_COLOR_IDS,
  reorderIds,
  resolveProjectColorId,
  resolveSwipeAction,
  shiftCalendarMonth,
  snapResize,
  type EditingDraft,
  type ProjectColorId,
  type SnoozeChoice,
} from "../lib/tauriApi";
import type { CardLayout, Project, TaskItem, UpdateTaskPatch } from "../types";

interface ProjectListProps {
  projects: Project[];
  tasks: TaskItem[];
  projectColors: Record<string, string>;
  activeCategory: string;
  panelOpenSeq: number;
  externalSyncSeq?: number;
  isLoadingCache?: boolean;
  isSyncing?: boolean;
  lastSyncedAt?: string | null;
  recentAddedTaskId?: string | null;
  highlightedTaskIds?: Set<string>;
  failedTaskIds?: Set<string>;
  closeOverlaysSignal?: number;
  editingDraft: EditingDraft | null;
  isOffline: boolean;
  isFocusMode: boolean;
  completedTodayCount: number;
  showAllDoneCheck: boolean;
  starredTaskIds: string[];
  cardLayouts?: Record<string, Record<string, CardLayout>>;
  allTabOrder?: string[];
  layoutVersion?: number;
  isArranging?: boolean;
  onSetCardLayout?: (
    tabKey: string,
    taskId: string,
    layout: CardLayout | null
  ) => void;
  onReorderAllTab?: (
    nextOrder: string[],
    opts: { withUndoToast: boolean }
  ) => void;
  onEnterArrangeMode?: () => void;
  onExitArrangeMode?: () => void;
  onResetTabLayout?: () => void;
  onEditingDraftChange: (draft: EditingDraft | null) => void;
  onSelectCategory: (categoryId: string) => void;
  onSetProjectColor: (projectId: string, color: string | null) => void;
  onCreateProject: (title: string) => Promise<boolean>;
  onDeleteProject: (projectId: string) => Promise<boolean>;
  onCompleteTask: (taskId: string) => void | Promise<void>;
  onUncompleteTask: (taskId: string) => void | Promise<void>;
  onToggleStarTask: (taskId: string) => void;
  onFocusStarredTask: (task: TaskItem) => void;
  onUpdateTask: (
    projectId: string,
    taskId: string,
    patch: UpdateTaskPatch
  ) => Promise<boolean>;
  onMoveTask: (
    task: TaskItem,
    destinationProjectId: string | null,
    previousTaskId: string | null
  ) => Promise<boolean> | void;
  onSnoozeTask: (task: TaskItem, choice: SnoozeChoice) => Promise<boolean>;
  onSetTaskDueDate: (
    task: TaskItem,
    dueDate: string | null
  ) => Promise<boolean>;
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
  onFocusQuickAdd: () => void;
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
// Harus sama dengan --tab-fillet dan --feed-corner di App.css
const TAB_FILLET_PX = 10;
const FEED_CORNER_PX = 16;
const DOCK_THRESHOLD_PX = TAB_FILLET_PX + FEED_CORNER_PX;
const PARENT_COMPLETE_CHIP_MS = 4000;
const STAGGER_RESET_MS = 260;
const SWIPE_SNAP_BACK_MS = 220;
const FLIP_DURATION_MS = 240;
const FLIP_CLEANUP_MS = 280;
const RING_RADIUS = 5.5;
const RING_CIRCUMFERENCE = 2 * Math.PI * RING_RADIUS;
const EMPTY_ID_SET = new Set<string>();

const SIZE_LABELS: Record<string, string> = {
  "1x1": "1×1 (kecil)",
  "2x1": "2×1 (lebar)",
  "1x2": "1×2 (tinggi)",
  "2x2": "2×2 (besar)",
};

function CardSizeGlyph({ colSpan, rowSpan }: CardLayout) {
  return (
    <svg
      className="h-3.5 w-3.5 shrink-0"
      viewBox="0 0 16 16"
      fill="currentColor"
      aria-hidden="true"
    >
      <rect x="1" y="1" width="6" height="6" rx="1.5" opacity="0.24" />
      <rect x="9" y="1" width="6" height="6" rx="1.5" opacity="0.24" />
      <rect x="1" y="9" width="6" height="6" rx="1.5" opacity="0.24" />
      <rect x="9" y="9" width="6" height="6" rx="1.5" opacity="0.24" />
      <rect
        x="1"
        y="1"
        width={colSpan === 2 ? 14 : 6}
        height={rowSpan === 2 ? 14 : 6}
        rx="1.5"
      />
    </svg>
  );
}

const SNOOZE_OPTIONS: { choice: SnoozeChoice; label: string }[] = [
  { choice: "today", label: "Hari ini" },
  { choice: "tomorrow", label: "Besok" },
  { choice: "next-monday", label: "Senin depan" },
  { choice: "none", label: "Tanpa tanggal" },
];

const DATE_PICKER_CHIPS: { choice: SnoozeChoice; label: string }[] = [
  { choice: "today", label: "Hari ini" },
  { choice: "tomorrow", label: "Besok" },
  { choice: "next-monday", label: "Senin" },
  { choice: "next-week", label: "+1 minggu" },
  { choice: "none", label: "Tanpa tanggal" },
];

const CALENDAR_WEEKDAYS_ID = [
  "Sen",
  "Sel",
  "Rab",
  "Kam",
  "Jum",
  "Sab",
  "Min",
] as const;

const EXPAND_IGNORE_SELECTOR =
  "a, button, input, textarea, [contenteditable], [data-no-expand], [data-drag-handle], [data-resize-handle]";
const SWIPE_IGNORE_SELECTOR =
  "button, a, input, textarea, [contenteditable], [data-drag-handle], [data-resize-handle]";

function isInteractiveTarget(target: EventTarget | null): boolean {
  return (
    target instanceof Element &&
    Boolean(
      target.closest(
        "a, button, input, textarea, [data-drag-handle], [data-resize-handle]"
      )
    )
  );
}

type DragDropTarget =
  | { kind: "category"; projectId: string; title: string }
  | { kind: "card"; taskId: string; edge: "before" | "after" }
  | null;

function attachWindowPointerListeners(
  pointerId: number,
  onMove: (event: PointerEvent) => void,
  onUpOrCancel: (event: PointerEvent) => void,
  onBlur: () => void
): () => void {
  const handleMove = (event: PointerEvent) => {
    if (!event.isPrimary || event.pointerId !== pointerId) {
      return;
    }
    onMove(event);
  };
  const handleEnd = (event: PointerEvent) => {
    if (!event.isPrimary || event.pointerId !== pointerId) {
      return;
    }
    onUpOrCancel(event);
  };
  window.addEventListener("pointermove", handleMove);
  window.addEventListener("pointerup", handleEnd);
  window.addEventListener("pointercancel", handleEnd);
  window.addEventListener("blur", onBlur);
  return () => {
    window.removeEventListener("pointermove", handleMove);
    window.removeEventListener("pointerup", handleEnd);
    window.removeEventListener("pointercancel", handleEnd);
    window.removeEventListener("blur", onBlur);
  };
}

function suppressNextGhostClicks(): void {
  const stop = (event: MouseEvent) => {
    event.preventDefault();
    event.stopPropagation();
  };
  window.addEventListener("click", stop, { capture: true, once: true });
  window.addEventListener("dblclick", stop, { capture: true, once: true });
  window.setTimeout(() => {
    window.removeEventListener("click", stop, { capture: true });
    window.removeEventListener("dblclick", stop, { capture: true });
  }, 0);
}

function findTopNonAnimatingCardId(
  elements: Element[],
  container: HTMLElement | null
): string | null {
  if (!container) {
    return null;
  }
  for (const el of elements) {
    const cardEl = el.closest("[data-task-card-id]");
    if (!cardEl || !container.contains(cardEl)) {
      continue;
    }
    if ((cardEl as HTMLElement).style.transform) {
      continue;
    }
    const cardId = cardEl.getAttribute("data-task-card-id");
    if (cardId) {
      return cardId;
    }
  }
  return null;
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
  externalSyncSeq = 0,
  isLoadingCache = false,
  isSyncing = false,
  lastSyncedAt = null,
  recentAddedTaskId = null,
  highlightedTaskIds = EMPTY_ID_SET,
  failedTaskIds = EMPTY_ID_SET,
  closeOverlaysSignal = 0,
  editingDraft,
  isOffline,
  isFocusMode,
  completedTodayCount,
  showAllDoneCheck,
  starredTaskIds,
  cardLayouts,
  allTabOrder,
  layoutVersion = 0,
  isArranging = false,
  onSetCardLayout,
  onReorderAllTab,
  onEnterArrangeMode,
  onExitArrangeMode,
  onResetTabLayout,
  onEditingDraftChange,
  onSelectCategory,
  onSetProjectColor,
  onCreateProject,
  onDeleteProject,
  onCompleteTask,
  onUncompleteTask,
  onToggleStarTask,
  onFocusStarredTask,
  onUpdateTask,
  onMoveTask,
  onSnoozeTask,
  onSetTaskDueDate,
  onOpenUrl,
  onRevealPath,
  onCreateSubtask,
  onToggleSubtask,
  onDeleteSubtask,
  onRequestDeleteTask,
  onClearCompleted,
  onCopyText,
  onFocusQuickAdd,
  onMenuOpenChange,
}: ProjectListProps) {
  const [promptCompleteParentId, setPromptCompleteParentId] = useState<
    string | null
  >(null);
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
  const [datePicker, setDatePicker] = useState<{
    taskId: string;
    x: number;
    y: number;
    year: number;
    monthIndex: number;
  } | null>(null);
  const [confirmDeleteProjectId, setConfirmDeleteProjectId] = useState<
    string | null
  >(null);
  const [isDeletingProject, setIsDeletingProject] = useState<boolean>(false);
  const [createCategoryPopover, setCreateCategoryPopover] = useState<{
    x: number;
    y: number;
  } | null>(null);
  const [newCategoryTitle, setNewCategoryTitle] = useState("");
  const [createCategoryError, setCreateCategoryError] = useState<string | null>(
    null
  );
  const [isCreatingCategory, setIsCreatingCategory] = useState<boolean>(false);
  const isCreatingCategoryRef = useRef<boolean>(false);
  isCreatingCategoryRef.current = isCreatingCategory;
  const [inlineSubtaskTargetId, setInlineSubtaskTargetId] = useState<
    string | null
  >(null);
  const [inlineSubtaskText, setInlineSubtaskText] = useState("");
  const [isSubmittingSubtask, setIsSubmittingSubtask] = useState(false);
  const [expandedSubtaskIds, setExpandedSubtaskIds] = useState<Set<string>>(
    () => new Set()
  );
  const [swipeState, setSwipeState] = useState<{
    taskId: string;
    dx: number;
    direction: "left" | "right";
    cardWidth: number;
    isSnapping: boolean;
  } | null>(null);
  const [dragState, setDragState] = useState<{
    task: TaskItem;
    clientX: number;
    clientY: number;
    target: DragDropTarget;
  } | null>(null);
  const [moveMenu, setMoveMenu] = useState<{
    taskId: string;
    x: number;
    y: number;
  } | null>(null);
  const [resizingPreview, setResizingPreview] = useState<{
    taskId: string;
    layout: CardLayout;
  } | null>(null);
  const [liveOrderIds, setLiveOrderIds] = useState<string[] | null>(null);
  const [isActiveTabDocked, setIsActiveTabDocked] = useState<boolean>(false);

  const parentPromptTimerRef = useRef<number | null>(null);
  const onMenuOpenChangeRef = useRef(onMenuOpenChange);
  onMenuOpenChangeRef.current = onMenuOpenChange;
  const contextMenuRef = useRef<HTMLDivElement | null>(null);
  const colorPopoverRef = useRef<HTMLDivElement | null>(null);
  const createCategoryPopoverRef = useRef<HTMLDivElement | null>(null);
  const createCategoryInputRef = useRef<HTMLInputElement | null>(null);
  const datePickerRef = useRef<HTMLDivElement | null>(null);
  const moveMenuRef = useRef<HTMLDivElement | null>(null);
  const inlineSubtaskInputRef = useRef<HTMLInputElement | null>(null);
  const editInputRef = useRef<HTMLInputElement | null>(null);
  const editTextareaRef = useRef<HTMLTextAreaElement | null>(null);
  const categoryScrollRef = useRef<HTMLDivElement | null>(null);
  const bentoScrollRef = useRef<HTMLDivElement | null>(null);
  const liveOrderIdsRef = useRef<string[] | null>(null);
  const updateLiveOrderIds = useCallback((next: string[] | null) => {
    liveOrderIdsRef.current = next;
    setLiveOrderIds(next);
  }, []);
  const swipeGestureRef = useRef<{
    taskId: string;
    pointerId: number;
    startX: number;
    startY: number;
    cardWidth: number;
    phase: "tracking" | "locked";
  } | null>(null);
  const dragGestureRef = useRef<{
    task: TaskItem;
    pointerId: number;
    startX: number;
    startY: number;
    active: boolean;
    target: DragDropTarget;
    initialOrderIds: string[] | null;
    lastSwapTargetId: string | null;
    detach: () => void;
  } | null>(null);
  const resizeGestureRef = useRef<{
    taskId: string;
    pointerId: number;
    startX: number;
    startY: number;
    startSpan: CardLayout;
    colWidth: number;
    rowUnit: number;
    movedPastSlop: boolean;
    detach: () => void;
  } | null>(null);
  const dragHandlersRef = useRef<{
    move: (event: PointerEvent) => void;
    end: (event: PointerEvent) => void;
    cancel: () => void;
  }>({
    move: () => {},
    end: () => {},
    cancel: () => {},
  });
  const resizeHandlersRef = useRef<{
    move: (event: PointerEvent) => void;
    end: (event: PointerEvent) => void;
    cancel: () => void;
  }>({
    move: () => {},
    end: () => {},
    cancel: () => {},
  });
  const suppressClickTaskIdRef = useRef<string | null>(null);
  const swipeSnapTimerRef = useRef<number | null>(null);
  const deferredExpandRef = useRef<ReturnType<typeof createDeferredAction> | null>(null);
  if (!deferredExpandRef.current) {
    deferredExpandRef.current = createDeferredAction(DOUBLE_CLICK_DEFER_MS);
  }
  const pendingExpandTaskIdRef = useRef<string | null>(null);
  const prevCardRectsRef = useRef<Map<string, { left: number; top: number }>>(
    new Map()
  );
  const prevFlipKeyRef = useRef<{
    externalSyncSeq: number;
    layoutVersion: number;
    activeCategory: string;
    panelOpenSeq: number;
    liveOrderKey: string | null;
  }>({
    externalSyncSeq,
    layoutVersion,
    activeCategory,
    panelOpenSeq,
    liveOrderKey: null,
  });
  const flipCleanupRef = useRef<(() => void) | null>(null);
  const isSavingEditRef = useRef<boolean>(false);
  const editingDraftRef = useRef<EditingDraft | null>(editingDraft);
  editingDraftRef.current = editingDraft;
  const editingTaskId = editingDraft?.taskId ?? null;

  const clearParentCompletePrompt = useCallback(() => {
    if (parentPromptTimerRef.current !== null) {
      window.clearTimeout(parentPromptTimerRef.current);
      parentPromptTimerRef.current = null;
    }
    setPromptCompleteParentId(null);
  }, []);

  const showParentCompletePrompt = useCallback((parentId: string) => {
    if (parentPromptTimerRef.current !== null) {
      window.clearTimeout(parentPromptTimerRef.current);
    }
    setPromptCompleteParentId(parentId);
    parentPromptTimerRef.current = window.setTimeout(() => {
      parentPromptTimerRef.current = null;
      setPromptCompleteParentId(null);
    }, PARENT_COMPLETE_CHIP_MS);
  }, []);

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

  const clearSwipeState = useCallback(() => {
    swipeGestureRef.current = null;
    if (swipeSnapTimerRef.current !== null) {
      window.clearTimeout(swipeSnapTimerRef.current);
      swipeSnapTimerRef.current = null;
    }
    setSwipeState(null);
  }, []);

  const cancelCardDrag = useCallback(() => {
    const active = dragGestureRef.current;
    dragGestureRef.current = null;
    if (active) {
      active.detach();
    }
    document.body.classList.remove("is-dragging-card");
    updateLiveOrderIds(null);
    setDragState(null);
  }, [updateLiveOrderIds]);

  const cancelCardResize = useCallback(() => {
    const active = resizeGestureRef.current;
    resizeGestureRef.current = null;
    if (active) {
      active.detach();
    }
    setResizingPreview(null);
  }, []);

  useEffect(() => {
    return () => {
      if (parentPromptTimerRef.current !== null) {
        window.clearTimeout(parentPromptTimerRef.current);
        parentPromptTimerRef.current = null;
      }
      if (swipeSnapTimerRef.current !== null) {
        window.clearTimeout(swipeSnapTimerRef.current);
        swipeSnapTimerRef.current = null;
      }
      deferredExpandRef.current?.cancel();
      const activeDrag = dragGestureRef.current;
      dragGestureRef.current = null;
      activeDrag?.detach();
      const activeResize = resizeGestureRef.current;
      resizeGestureRef.current = null;
      activeResize?.detach();
      document.body.classList.remove("is-dragging-card");
      flipCleanupRef.current?.();
      flipCleanupRef.current = null;
      onMenuOpenChangeRef.current?.(false);
    };
  }, []);

  useEffect(() => {
    if (!isArranging || activeCategory === "completed") {
      cancelCardResize();
    }
  }, [isArranging, activeCategory, cancelCardResize]);

  useEffect(() => {
    cancelCardDrag();
  }, [isArranging, cancelCardDrag]);

  useEffect(() => {
    setConfirmDeleteProjectId(null);
  }, [colorPopover?.projectId]);

  useEffect(() => {
    const taskIds = new Set(tasks.map((t) => t.id));
    if (inlineSubtaskTargetId && !taskIds.has(inlineSubtaskTargetId)) {
      setInlineSubtaskTargetId(null);
      setInlineSubtaskText("");
    }
    if (datePicker && !taskIds.has(datePicker.taskId)) {
      setDatePicker(null);
    }
    if (moveMenu && !taskIds.has(moveMenu.taskId)) {
      setMoveMenu(null);
    }
    if (
      (dragState && !taskIds.has(dragState.task.id)) ||
      (dragGestureRef.current && !taskIds.has(dragGestureRef.current.task.id))
    ) {
      cancelCardDrag();
    }
    if (
      (resizingPreview && !taskIds.has(resizingPreview.taskId)) ||
      (resizeGestureRef.current && !taskIds.has(resizeGestureRef.current.taskId))
    ) {
      cancelCardResize();
    }
    if (promptCompleteParentId) {
      const parent = tasks.find((t) => t.id === promptCompleteParentId);
      const hasIncompleteChild = tasks.some(
        (t) => t.parentId === promptCompleteParentId && !t.completed
      );
      if (!parent || parent.completed || hasIncompleteChild) {
        clearParentCompletePrompt();
      }
    }
  }, [
    tasks,
    inlineSubtaskTargetId,
    datePicker,
    moveMenu,
    dragState,
    cancelCardDrag,
    resizingPreview,
    cancelCardResize,
    promptCompleteParentId,
    clearParentCompletePrompt,
  ]);

  useEffect(() => {
    if (closeOverlaysSignal > 0) {
      setContextMenu(null);
      setColorPopover(null);
      if (!isCreatingCategoryRef.current) {
        setCreateCategoryPopover(null);
        setCreateCategoryError(null);
      }
      setDatePicker(null);
      setMoveMenu(null);
      setInlineSubtaskTargetId(null);
      setInlineSubtaskText("");
      clearParentCompletePrompt();
      clearSwipeState();
      cancelCardDrag();
      cancelCardResize();
    }
  }, [
    closeOverlaysSignal,
    clearParentCompletePrompt,
    clearSwipeState,
    cancelCardDrag,
    cancelCardResize,
  ]);

  useEffect(() => {
    clearSwipeState();
    cancelCardDrag();
    cancelCardResize();
    setMoveMenu(null);
    setCreateCategoryPopover(null);
    setCreateCategoryError(null);
  }, [
    panelOpenSeq,
    activeCategory,
    clearSwipeState,
    cancelCardDrag,
    cancelCardResize,
  ]);

  useEffect(() => {
    if (
      swipeGestureRef.current?.taskId === editingTaskId ||
      (swipeState && swipeState.taskId === editingTaskId)
    ) {
      clearSwipeState();
    }
    if (
      dragGestureRef.current?.task.id === editingTaskId ||
      dragState?.task.id === editingTaskId
    ) {
      cancelCardDrag();
    }
    if (
      resizeGestureRef.current?.taskId === editingTaskId ||
      resizingPreview?.taskId === editingTaskId
    ) {
      cancelCardResize();
    }
  }, [
    editingTaskId,
    swipeState,
    clearSwipeState,
    dragState,
    cancelCardDrag,
    resizingPreview,
    cancelCardResize,
  ]);

  useEffect(() => {
    onMenuOpenChange?.(
      Boolean(
        contextMenu ||
          colorPopover ||
          createCategoryPopover ||
          datePicker ||
          moveMenu ||
          inlineSubtaskTargetId ||
          dragState ||
          resizingPreview
      )
    );
  }, [
    contextMenu,
    colorPopover,
    createCategoryPopover,
    datePicker,
    moveMenu,
    inlineSubtaskTargetId,
    dragState,
    resizingPreview,
    onMenuOpenChange,
  ]);

  useEffect(() => {
    if (!createCategoryPopover) {
      return;
    }
    const frame = window.requestAnimationFrame(() => {
      createCategoryInputRef.current?.focus();
    });
    return () => window.cancelAnimationFrame(frame);
  }, [createCategoryPopover]);

  // Replay staggered card entrance only when opening the panel.
  useEffect(() => {
    if (isFocusMode || prefersReducedMotion()) {
      setIsStaggerActive(false);
      return;
    }
    setIsStaggerActive(true);
    const timer = window.setTimeout(() => {
      setIsStaggerActive(false);
    }, STAGGER_RESET_MS);
    return () => window.clearTimeout(timer);
  }, [panelOpenSeq, isFocusMode]);

  useEffect(() => {
    setExpandedSubtaskIds((prev) => (prev.size === 0 ? prev : new Set()));
    clearParentCompletePrompt();
  }, [panelOpenSeq, clearParentCompletePrompt]);

  useEffect(() => {
    if (
      !contextMenu &&
      !colorPopover &&
      !createCategoryPopover &&
      !datePicker &&
      !moveMenu
    ) {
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
      if (
        createCategoryPopover &&
        !isCreatingCategory &&
        createCategoryPopoverRef.current &&
        !createCategoryPopoverRef.current.contains(target)
      ) {
        setCreateCategoryPopover(null);
        setCreateCategoryError(null);
      }
      if (
        datePicker &&
        datePickerRef.current &&
        !datePickerRef.current.contains(target)
      ) {
        setDatePicker(null);
      }
      if (
        moveMenu &&
        moveMenuRef.current &&
        !moveMenuRef.current.contains(target)
      ) {
        setMoveMenu(null);
      }
    };

    document.addEventListener("pointerdown", handlePointerDown);
    return () => {
      document.removeEventListener("pointerdown", handlePointerDown);
    };
  }, [
    contextMenu,
    colorPopover,
    createCategoryPopover,
    isCreatingCategory,
    datePicker,
    moveMenu,
  ]);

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
    () => sortCompletedTasks(topLevelTasks.filter((t) => t.completed)),
    [topLevelTasks]
  );

  const visibleCards = useMemo(() => {
    if (activeCategory === "completed") {
      return completedTopLevel;
    }
    if (activeCategory === "all") {
      const activeTopLevel = topLevelTasks.filter((t) => !t.completed);
      const baseIds = activeTopLevel.map((t) => t.id);
      const orderedIds = mergeAllTabOrder(
        liveOrderIds ?? allTabOrder,
        baseIds
      );
      const byId = new Map(activeTopLevel.map((t) => [t.id, t]));
      const ordered: TaskItem[] = [];
      for (const id of orderedIds) {
        const task = byId.get(id);
        if (task) {
          ordered.push(task);
        }
      }
      return ordered;
    }
    return topLevelTasks.filter(
      (t) => !t.completed && t.projectId === activeCategory
    );
  }, [
    activeCategory,
    allTabOrder,
    completedTopLevel,
    liveOrderIds,
    topLevelTasks,
  ]);

  const showSkeleton =
    isLoadingCache ||
    (isSyncing &&
      projects.length === 0 &&
      tasks.length === 0 &&
      !lastSyncedAt);

  useLayoutEffect(() => {
    const scrollEl = bentoScrollRef.current;
    const prevMeta = prevFlipKeyRef.current;
    const liveOrderKey = liveOrderIds ? liveOrderIds.join("\0") : null;
    const liveOrderChanged = liveOrderKey !== prevMeta.liveOrderKey;
    const draggingTaskId = dragState?.task.id ?? null;
    const canFlip =
      ((externalSyncSeq > prevMeta.externalSyncSeq ||
        layoutVersion > prevMeta.layoutVersion ||
        liveOrderChanged) &&
        !isArranging) &&
      prevMeta.activeCategory === activeCategory &&
      prevMeta.panelOpenSeq === panelOpenSeq &&
      !isFocusMode &&
      !prefersReducedMotion() &&
      !showSkeleton;

    prevFlipKeyRef.current = {
      externalSyncSeq,
      layoutVersion,
      activeCategory,
      panelOpenSeq,
      liveOrderKey,
    };

    if (!scrollEl || showSkeleton) {
      flipCleanupRef.current?.();
      flipCleanupRef.current = null;
      prevCardRectsRef.current = new Map();
      return;
    }

    flipCleanupRef.current?.();
    flipCleanupRef.current = null;

    const scrollRect = scrollEl.getBoundingClientRect();
    const scrollLeft = scrollEl.scrollLeft;
    const scrollTop = scrollEl.scrollTop;
    const cardElements = Array.from(
      scrollEl.querySelectorAll<HTMLElement>("[data-task-card-id]")
    );

    const nextRects = new Map<string, { left: number; top: number }>();
    for (const el of cardElements) {
      const id = el.getAttribute("data-task-card-id");
      if (!id) {
        continue;
      }
      const rect = el.getBoundingClientRect();
      nextRects.set(id, {
        left: rect.left - scrollRect.left + scrollLeft,
        top: rect.top - scrollRect.top + scrollTop,
      });
    }

    const prevRects = prevCardRectsRef.current;
    prevCardRectsRef.current = nextRects;

    if (!canFlip || prevRects.size === 0) {
      return;
    }

    const animatingEls: HTMLElement[] = [];
    for (const el of cardElements) {
      const id = el.getAttribute("data-task-card-id");
      if (!id || id === draggingTaskId) {
        continue;
      }
      const first = prevRects.get(id);
      const last = nextRects.get(id);
      if (!first || !last) {
        continue;
      }
      const dx = first.left - last.left;
      const dy = first.top - last.top;
      if (Math.abs(dx) < 1 && Math.abs(dy) < 1) {
        continue;
      }
      el.style.transition = "none";
      el.style.transform = `translate3d(${dx}px, ${dy}px, 0)`;
      animatingEls.push(el);
    }

    if (animatingEls.length === 0) {
      return;
    }

    void scrollEl.offsetHeight;

    const cleanupListeners: Array<() => void> = [];
    const finishEl = (el: HTMLElement) => {
      el.style.transition = "";
      el.style.transform = "";
    };

    for (const el of animatingEls) {
      el.style.transition = `transform ${FLIP_DURATION_MS}ms cubic-bezier(0.22, 1, 0.36, 1)`;
      el.style.transform = "translate3d(0, 0, 0)";
      const onTransitionEnd = (event: TransitionEvent) => {
        if (event.target === el && event.propertyName === "transform") {
          el.removeEventListener("transitionend", onTransitionEnd);
          finishEl(el);
        }
      };
      el.addEventListener("transitionend", onTransitionEnd);
      cleanupListeners.push(() => {
        el.removeEventListener("transitionend", onTransitionEnd);
        finishEl(el);
      });
    }

    const fallbackTimer = window.setTimeout(() => {
      flipCleanupRef.current?.();
      flipCleanupRef.current = null;
    }, FLIP_CLEANUP_MS);

    flipCleanupRef.current = () => {
      window.clearTimeout(fallbackTimer);
      for (const cleanup of cleanupListeners) {
        cleanup();
      }
    };
  }, [
    visibleCards,
    externalSyncSeq,
    layoutVersion,
    activeCategory,
    panelOpenSeq,
    isArranging,
    isFocusMode,
    showSkeleton,
    liveOrderIds,
    dragState?.task.id,
  ]);

  const isEmptyVisibleCards = visibleCards.length === 0;

  useEffect(() => {
    const gridEl = bentoScrollRef.current;
    if (!gridEl) {
      return;
    }
    if (activeCategory === "completed" || showSkeleton || isEmptyVisibleCards) {
      gridEl.style.removeProperty("--row-unit");
      return;
    }
    const frame = window.requestAnimationFrame(() => {
      const heights = Array.from(
        gridEl.querySelectorAll<HTMLElement>('[data-row-span="1"]')
      ).map((el) => el.offsetHeight);
      const unit = computeRowUnit(heights);
      gridEl.style.setProperty("--row-unit", `${unit}px`);
    });
    return () => window.cancelAnimationFrame(frame);
  }, [
    panelOpenSeq,
    activeCategory,
    layoutVersion,
    showSkeleton,
    isEmptyVisibleCards,
  ]);

  const starredIdSet = useMemo(
    () => new Set(starredTaskIds),
    [starredTaskIds]
  );

  const starredTasks = useMemo(() => {
    if (starredTaskIds.length === 0) {
      return [];
    }
    const activeById = new Map<string, TaskItem>();
    for (const task of topLevelTasks) {
      if (!task.completed) {
        activeById.set(task.id, task);
      }
    }
    const list: TaskItem[] = [];
    for (const id of starredTaskIds) {
      const found = activeById.get(id);
      if (found) {
        list.push(found);
      }
      if (list.length >= 3) {
        break;
      }
    }
    return list;
  }, [starredTaskIds, topLevelTasks]);

  const handleToggleTopLevel = (task: TaskItem) => {
    if (isArranging) {
      return;
    }
    setIsStaggerActive(false);
    if (promptCompleteParentId === task.id) {
      clearParentCompletePrompt();
    }
    if (task.completed) {
      void onUncompleteTask(task.id);
      return;
    }
    void onCompleteTask(task.id);
  };

  const handleToggleSubtaskClick = (sub: TaskItem) => {
    if (isArranging) {
      return;
    }
    setIsStaggerActive(false);
    if (sub.completed && promptCompleteParentId === sub.parentId) {
      clearParentCompletePrompt();
    } else {
      const completedParentId = didCompleteLastSubtask(tasks, sub);
      if (completedParentId) {
        showParentCompletePrompt(completedParentId);
      }
    }
    void onToggleSubtask(sub);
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
    if (isArranging) {
      return;
    }
    setColorPopover(null);
    setDatePicker(null);
    const menuWidth = 196;
    const menuHeight = activeCategory === "completed" ? 256 : 352;
    const x = Math.max(8, Math.min(event.clientX, window.innerWidth - menuWidth));
    const y = Math.max(8, Math.min(event.clientY, window.innerHeight - menuHeight));
    setContextMenu({ taskId, x, y });
  };

  const openCardContextMenuFromButton = (
    event: React.MouseEvent<HTMLButtonElement>,
    taskId: string
  ) => {
    event.stopPropagation();
    if (isArranging) {
      return;
    }
    setColorPopover(null);
    setDatePicker(null);
    setMoveMenu(null);
    if (contextMenu?.taskId === taskId) {
      setContextMenu(null);
      return;
    }
    const rect = event.currentTarget.getBoundingClientRect();
    const menuWidth = 196;
    const menuHeight = activeCategory === "completed" ? 256 : 352;
    const x = Math.max(
      8,
      Math.min(rect.right - menuWidth, window.innerWidth - menuWidth)
    );
    const belowY = rect.bottom + 4;
    const aboveY = rect.top - menuHeight - 4;
    const y =
      belowY + menuHeight <= window.innerHeight - 8
        ? belowY
        : Math.max(8, Math.min(aboveY, window.innerHeight - menuHeight - 8));
    setContextMenu({ taskId, x, y });
  };

  const openDatePicker = (
    event: React.MouseEvent<HTMLButtonElement>,
    task: TaskItem
  ) => {
    event.stopPropagation();
    if (isArranging) {
      return;
    }
    setContextMenu(null);
    setColorPopover(null);
    if (datePicker?.taskId === task.id) {
      setDatePicker(null);
      return;
    }
    const rect = event.currentTarget.getBoundingClientRect();
    const popWidth = 232;
    const popHeight = 268;
    const panelRightLimit = Math.min(window.innerWidth - 10, 368);
    const x = Math.max(8, Math.min(rect.left, panelRightLimit - popWidth - 8));
    const belowY = rect.bottom + 4;
    const aboveY = rect.top - popHeight - 4;
    const y =
      belowY + popHeight <= window.innerHeight - 8
        ? belowY
        : Math.max(8, Math.min(aboveY, window.innerHeight - popHeight - 8));

    let year = new Date().getFullYear();
    let monthIndex = new Date().getMonth();
    if (task.dueDate) {
      const parts = task.dueDate.split("-");
      const parsedY = Number(parts[0]);
      const parsedM = Number(parts[1]) - 1;
      if (Number.isFinite(parsedY) && Number.isFinite(parsedM) && parsedM >= 0 && parsedM <= 11) {
        year = parsedY;
        monthIndex = parsedM;
      }
    }
    setDatePicker({ taskId: task.id, x, y, year, monthIndex });
  };

  // Keeps the card's current width when a due-date change would flip note/to-do default.
  const changeDueDate = async (
    task: TaskItem,
    dueDate: string | null,
    apply: () => Promise<boolean>
  ) => {
    const locked = getLayoutToLockOnTaskChange(task, activeCategory, cardLayouts, {
      dueDate,
    });
    if ((await apply()) && locked) {
      onSetCardLayout?.(activeCategory, task.id, locked);
    }
  };

  // Card menu a11y: focus first item on open, return focus to the trigger on close (Escape is global in App.tsx).
  const contextMenuTaskId = contextMenu?.taskId ?? null;
  const menuTriggerRef = useRef<Element | null>(null);
  useEffect(() => {
    if (!contextMenuTaskId) {
      return;
    }
    // Re-opening on another card keeps the original trigger (focus is inside the old menu).
    const active = document.activeElement;
    if (!contextMenuRef.current?.contains(active)) {
      menuTriggerRef.current = active;
    }
    contextMenuRef.current
      ?.querySelector<HTMLElement>('[role="menuitem"]:not([disabled])')
      ?.focus();
    return () => {
      requestAnimationFrame(() => {
        const now = document.activeElement;
        const trigger = menuTriggerRef.current;
        if (
          trigger instanceof HTMLElement &&
          trigger.isConnected &&
          (!now || now === document.body)
        ) {
          trigger.focus();
        }
      });
    };
  }, [contextMenuTaskId]);

  const handleContextMenuKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") {
      return;
    }
    const items = Array.from(
      e.currentTarget.querySelectorAll<HTMLElement>('[role="menuitem"]:not([disabled])')
    );
    if (items.length === 0) {
      return;
    }
    e.preventDefault();
    const idx = items.indexOf(document.activeElement as HTMLElement);
    const step = e.key === "ArrowDown" ? 1 : -1;
    items[(idx + step + items.length) % items.length].focus();
  };

  const startInlineEdit = (task: TaskItem) => {
    if (isArranging) {
      return;
    }
    setIsStaggerActive(false);
    setContextMenu(null);
    const initialText = getInlineEditInitialText(task);
    onEditingDraftChange({ taskId: task.id, text: initialText });
  };

  const commitInlineEdit = async (task: TaskItem) => {
    if (isSavingEditRef.current) {
      return;
    }
    const draft = editingDraftRef.current;
    if (!draft || draft.taskId !== task.id) {
      return;
    }

    const patch = buildInlineEditPatch(task, draft.text, !task.parentId);

    onEditingDraftChange(null);
    if (!patch) {
      return;
    }

    const locked =
      patch.notes !== undefined
        ? getLayoutToLockOnTaskChange(task, activeCategory, cardLayouts, {
            notes: patch.notes,
          })
        : null;

    isSavingEditRef.current = true;
    try {
      if ((await onUpdateTask(task.projectId, task.id, patch)) && locked) {
        onSetCardLayout?.(activeCategory, task.id, locked);
      }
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
            className="break-all rounded-xs font-medium text-[#0f2942] underline decoration-[#0f2942]/65 underline-offset-2 hover:decoration-[#0f2942] focus-visible:outline-2 focus-visible:outline-on-card"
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
            className="inline break-all rounded-xs text-left font-medium text-[#0f2942] underline decoration-[#0f2942]/65 underline-offset-2 hover:decoration-[#0f2942] focus-visible:outline-2 focus-visible:outline-on-card"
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
    setCreateCategoryPopover(null);
    setCreateCategoryError(null);
    setDatePicker(null);
    const popWidth = 188;
    const popHeight = 88;
    const x = Math.max(8, Math.min(event.clientX, window.innerWidth - popWidth));
    const y = Math.max(8, Math.min(event.clientY, window.innerHeight - popHeight));
    setColorPopover({ projectId, x, y });
  };

  const openCreateCategoryPopover = (
    event: React.MouseEvent<HTMLButtonElement>
  ) => {
    if (isOffline || isCreatingCategory) {
      return;
    }
    setContextMenu(null);
    setColorPopover(null);
    setDatePicker(null);
    setMoveMenu(null);
    if (createCategoryPopover) {
      setCreateCategoryPopover(null);
      setCreateCategoryError(null);
      return;
    }
    const rect = event.currentTarget.getBoundingClientRect();
    const popWidth = 220;
    const popHeight = 104;
    const panelRightLimit = Math.min(window.innerWidth - 10, 368);
    const x = Math.max(
      8,
      Math.min(rect.right - popWidth, panelRightLimit - popWidth - 8)
    );
    const belowY = rect.bottom + 4;
    const aboveY = rect.top - popHeight - 4;
    const y =
      belowY + popHeight <= window.innerHeight - 8
        ? belowY
        : Math.max(8, Math.min(aboveY, window.innerHeight - popHeight - 8));
    setCreateCategoryError(null);
    setCreateCategoryPopover({ x, y });
  };

  const submitCreateCategory = async () => {
    if (isCreatingCategory) {
      return;
    }
    const trimmed = newCategoryTitle.trim();
    if (!trimmed) {
      setCreateCategoryError("Nama kategori tidak boleh kosong");
      createCategoryInputRef.current?.focus();
      return;
    }
    setCreateCategoryError(null);
    isCreatingCategoryRef.current = true;
    setIsCreatingCategory(true);
    try {
      const ok = await onCreateProject(trimmed);
      if (ok) {
        setCreateCategoryPopover(null);
        setNewCategoryTitle("");
        setCreateCategoryError(null);
      }
    } finally {
      isCreatingCategoryRef.current = false;
      setIsCreatingCategory(false);
    }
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

  const clearSuppressedCardClickSoon = (taskId: string) => {
    window.setTimeout(() => {
      if (suppressClickTaskIdRef.current === taskId) {
        suppressClickTaskIdRef.current = null;
      }
    }, 0);
  };

  const startSwipeSnapBack = (
    taskId: string,
    direction: "left" | "right",
    cardWidth: number
  ) => {
    if (swipeSnapTimerRef.current !== null) {
      window.clearTimeout(swipeSnapTimerRef.current);
      swipeSnapTimerRef.current = null;
    }
    if (isFocusMode || prefersReducedMotion()) {
      setSwipeState(null);
      return;
    }
    setSwipeState({
      taskId,
      dx: 0,
      direction,
      cardWidth,
      isSnapping: true,
    });
    swipeSnapTimerRef.current = window.setTimeout(() => {
      swipeSnapTimerRef.current = null;
      setSwipeState((prev) =>
        prev?.taskId === taskId && prev.isSnapping ? null : prev
      );
    }, SWIPE_SNAP_BACK_MS);
  };

  const handleCardPointerDown = (
    event: React.PointerEvent<HTMLElement>,
    task: TaskItem,
    canSwipe: boolean,
    canArrange: boolean
  ) => {
    if (event.button !== 0 || !event.isPrimary) {
      return;
    }
    if (canArrange) {
      if (resizingPreview) {
        return;
      }
      if (
        event.target instanceof Element &&
        event.target.closest("[data-resize-handle], [data-size-chip]")
      ) {
        return;
      }
      handleDragPointerDown(event, task);
      return;
    }
    if (!canSwipe) {
      return;
    }
    if (
      event.target instanceof Element &&
      event.target.closest(SWIPE_IGNORE_SELECTOR)
    ) {
      return;
    }
    const selection = window.getSelection();
    if (
      selection &&
      !selection.isCollapsed &&
      selection.anchorNode &&
      event.currentTarget.contains(selection.anchorNode)
    ) {
      return;
    }
    if (swipeSnapTimerRef.current !== null) {
      window.clearTimeout(swipeSnapTimerRef.current);
      swipeSnapTimerRef.current = null;
      setSwipeState(null);
    }
    const rect = event.currentTarget.getBoundingClientRect();
    swipeGestureRef.current = {
      taskId: task.id,
      pointerId: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      cardWidth: rect.width,
      phase: "tracking",
    };
  };

  const handleCardPointerMove = (
    event: React.PointerEvent<HTMLElement>,
    task: TaskItem
  ) => {
    const taskId = task.id;
    const gesture = swipeGestureRef.current;
    if (
      !gesture ||
      gesture.taskId !== taskId ||
      gesture.pointerId !== event.pointerId
    ) {
      return;
    }
    if ((event.buttons & 1) === 0) {
      if (event.currentTarget.hasPointerCapture(event.pointerId)) {
        try {
          event.currentTarget.releasePointerCapture(event.pointerId);
        } catch {
          // Ignore if capture was already released.
        }
      }
      clearSwipeState();
      return;
    }
    const rawDx = event.clientX - gesture.startX;
    const rawDy = event.clientY - gesture.startY;
    const clampedDx = Math.max(
      -gesture.cardWidth,
      Math.min(gesture.cardWidth, rawDx)
    );

    if (gesture.phase === "tracking") {
      const selection = window.getSelection();
      const hasTextSelection = Boolean(selection && !selection.isCollapsed);
      const decision = evaluateSwipeMove(rawDx, rawDy, { hasTextSelection });
      if (decision === "cancel") {
        swipeGestureRef.current = null;
        return;
      }
      if (decision === "pending") {
        return;
      }
      gesture.phase = "locked";
      suppressClickTaskIdRef.current = taskId;
      try {
        event.currentTarget.setPointerCapture(event.pointerId);
      } catch {
        // Ignore if pointer capture is unavailable.
      }
      setSwipeState({
        taskId,
        dx: clampedDx,
        direction: clampedDx >= 0 ? "right" : "left",
        cardWidth: gesture.cardWidth,
        isSnapping: false,
      });
      return;
    }

    setSwipeState((prev) =>
      prev && prev.taskId === taskId
        ? {
            ...prev,
            dx: clampedDx,
            direction: clampedDx >= 0 ? "right" : "left",
            isSnapping: false,
          }
        : prev
    );
  };

  const handleCardPointerUpOrCancel = (
    event: React.PointerEvent<HTMLElement>,
    task: TaskItem
  ) => {
    const gesture = swipeGestureRef.current;
    if (
      !gesture ||
      gesture.taskId !== task.id ||
      gesture.pointerId !== event.pointerId
    ) {
      return;
    }
    swipeGestureRef.current = null;
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      try {
        event.currentTarget.releasePointerCapture(event.pointerId);
      } catch {
        // Ignore if capture was already released.
      }
    }
    if (gesture.phase !== "locked") {
      return;
    }

    suppressClickTaskIdRef.current = task.id;
    clearSuppressedCardClickSoon(task.id);

    if (event.type !== "pointerup") {
      startSwipeSnapBack(task.id, "right", gesture.cardWidth);
      return;
    }

    const rawDx = event.clientX - gesture.startX;
    const clampedDx = Math.max(
      -gesture.cardWidth,
      Math.min(gesture.cardWidth, rawDx)
    );
    const direction: "left" | "right" = clampedDx >= 0 ? "right" : "left";
    const action = resolveSwipeAction(clampedDx, gesture.cardWidth);

    if (action === "complete") {
      clearSwipeState();
      setIsStaggerActive(false);
      if (promptCompleteParentId === task.id) {
        clearParentCompletePrompt();
      }
      void onCompleteTask(task.id);
      return;
    }

    startSwipeSnapBack(task.id, direction, gesture.cardWidth);
    if (action === "snooze-tomorrow") {
      void changeDueDate(task, tomorrow, () => onSetTaskDueDate(task, tomorrow));
    }
  };

  const handleCardSingleClick = (
    event: React.MouseEvent,
    taskId: string,
    canExpand: boolean
  ) => {
    if (suppressClickTaskIdRef.current === taskId) {
      suppressClickTaskIdRef.current = null;
      return;
    }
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
    if (pendingExpandTaskIdRef.current !== taskId) {
      deferredExpandRef.current?.flush();
    }
    pendingExpandTaskIdRef.current = taskId;
    deferredExpandRef.current?.schedule(() => {
      setExpandedSubtaskIds((prev) => {
        const next = new Set(prev);
        if (next.has(taskId)) {
          next.delete(taskId);
        } else {
          next.add(taskId);
        }
        return next;
      });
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
      <div className="mt-1.5 space-y-1 border-t border-on-card/10 pt-1.5">
        {subtasks.map((sub) => {
          const isEditingSub = editingDraft?.taskId === sub.id;
          return (
            <div
              key={sub.id}
              className="group/sub flex items-start justify-between gap-1"
            >
              <div className="flex min-w-0 flex-1 items-start gap-1.5 text-left text-[10.5px] leading-tight">
                <button
                  type="button"
                  tabIndex={isArranging ? -1 : undefined}
                  aria-disabled={isArranging || undefined}
                  onClick={() => handleToggleSubtaskClick(sub)}
                  aria-pressed={sub.completed}
                  aria-label={
                    sub.completed
                      ? `Batalkan selesai subtask ${sub.title}`
                      : `Tandai selesai subtask ${sub.title}`
                  }
                  className="relative flex h-4 w-4 shrink-0 items-center justify-center rounded-full focus-visible:outline-2 focus-visible:outline-on-card after:absolute after:-inset-1 after:content-['']"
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
                          void commitInlineEdit(sub);
                        }
                      }}
                      onBlur={() => void commitInlineEdit(sub)}
                      className="w-full select-text rounded bg-on-card/12 px-1.5 py-0.5 text-[10.5px] text-on-card outline-none focus-visible:ring-1 focus-visible:ring-on-card"
                    />
                  </div>
                ) : (
                  <span
                    role={isArranging ? undefined : "button"}
                    tabIndex={isArranging ? -1 : 0}
                    aria-label={isArranging ? undefined : `Edit subtask ${sub.title}`}
                    onDoubleClick={(e) => {
                      deferredExpandRef.current?.cancel();
                      if (isArranging) {
                        return;
                      }
                      e.stopPropagation();
                      startInlineEdit(sub);
                    }}
                    onKeyDown={(e) => {
                      if (isArranging) {
                        return;
                      }
                      if (e.key === "Enter" || e.key === "F2") {
                        e.preventDefault();
                        e.stopPropagation();
                        startInlineEdit(sub);
                      }
                    }}
                    title={isArranging ? undefined : "Double-click atau tekan Enter untuk edit"}
                    className={`min-w-0 flex-1 whitespace-normal break-words rounded-xs pt-[1px] focus-visible:outline-2 focus-visible:outline-on-card ${
                      isExpanded ? "" : "line-clamp-2"
                    } ${sub.completed ? "line-through opacity-75" : ""}`}
                  >
                    {sub.title}
                  </span>
                )}
                {failedTaskIds.has(sub.id) && (
                  <span
                    title="Gagal sinkron ke Google Tasks"
                    aria-label="Gagal sinkron ke Google Tasks"
                    className="inline-flex h-4 w-4 shrink-0 items-center justify-center rounded-full bg-[#991b1b] text-white"
                  >
                    <svg
                      className="h-2.5 w-2.5 shrink-0"
                      viewBox="0 0 16 16"
                      fill="currentColor"
                      aria-hidden="true"
                    >
                      <path d="M8 1.5L1 14h14L8 1.5zm-.75 4.75h1.5v4h-1.5v-4zm0 5.25h1.5v1.5h-1.5v-1.5z" />
                    </svg>
                  </span>
                )}
              </div>

              {!isArranging && (
              <button
                type="button"
                onClick={() => {
                  setIsStaggerActive(false);
                  void onDeleteSubtask(sub);
                }}
                aria-label={`Hapus subtask ${sub.title}`}
                title="Hapus subtask"
                className="mt-[1px] flex h-3.5 w-3.5 shrink-0 items-center justify-center rounded-full bg-on-card/15 text-on-card opacity-0 transition hover:bg-[#991b1b] hover:text-white group-hover/sub:opacity-100 group-focus-within/sub:opacity-100 focus-visible:opacity-100 focus-visible:outline-2 focus-visible:outline-on-card"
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
              )}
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
              className="w-full select-text rounded-lg bg-on-card/12 px-2 py-1 text-[10.5px] text-on-card placeholder:text-on-card/75 outline-none focus-visible:ring-1 focus-visible:ring-on-card disabled:opacity-50"
            />
          </div>
        )}
      </div>
    );
  };

  const renderSubtaskProgressRing = (
    doneSub: number,
    totalSub: number,
    isPopping: boolean
  ) => {
    const ratio = totalSub > 0 ? Math.min(1, doneSub / totalSub) : 0;
    const dashOffset = RING_CIRCUMFERENCE * (1 - ratio);
    return (
      <span
        aria-label={`${doneSub} dari ${totalSub} subtask selesai`}
        className={`font-display inline-flex shrink-0 items-center gap-1 rounded-full bg-on-card/14 px-1.5 py-0.5 text-[8.5px] font-semibold tabular-nums text-on-card ${
          isPopping && !isFocusMode ? "subtask-ring-pop" : ""
        }`}
      >
        <svg
          className="h-3 w-3 shrink-0"
          viewBox="0 0 16 16"
          fill="none"
          aria-hidden="true"
        >
          <circle
            cx="8"
            cy="8"
            r={RING_RADIUS}
            stroke="rgba(30, 31, 34, 0.22)"
            strokeWidth="2.2"
          />
          <circle
            cx="8"
            cy="8"
            r={RING_RADIUS}
            stroke="#1e1f22"
            strokeWidth="2.2"
            strokeLinecap="round"
            strokeDasharray={RING_CIRCUMFERENCE}
            strokeDashoffset={dashOffset}
            transform="rotate(-90 8 8)"
          />
        </svg>
        <span>
          {doneSub}/{totalSub}
        </span>
      </span>
    );
  };

  const renderStarButton = (task: TaskItem) => {
    if (task.completed) {
      return null;
    }
    const isStarred = starredIdSet.has(task.id);
    return (
      <button
        type="button"
        data-no-expand
        onClick={(e) => {
          e.stopPropagation();
          setIsStaggerActive(false);
          onToggleStarTask(task.id);
        }}
        aria-pressed={isStarred}
        aria-label={
          isStarred
            ? `Lepas bintang ${task.title}`
            : `Bintangi ${task.title}`
        }
        title={
          isStarred
            ? "Lepas dari Fokus hari ini"
            : "Sematkan ke Fokus hari ini"
        }
        className={`relative flex h-5 w-5 shrink-0 items-center justify-center rounded-full transition focus-visible:pointer-events-auto focus-visible:opacity-100 focus-visible:outline-2 focus-visible:outline-on-card after:absolute after:-inset-x-0 after:-inset-y-1.5 after:content-[''] ${
          isStarred
            ? "pointer-events-auto bg-on-card text-[#f4d18c] opacity-100 hover:opacity-90"
            : "pointer-events-none bg-on-card/18 text-on-card opacity-0 group-hover:pointer-events-auto group-hover:opacity-100 group-focus-within:pointer-events-auto group-focus-within:opacity-100 hover:bg-on-card hover:text-[#f4d18c]"
        }`}
      >
        <svg
          className="h-2.5 w-2.5"
          viewBox="0 0 16 16"
          fill={isStarred ? "currentColor" : "none"}
          stroke="currentColor"
          strokeWidth={isStarred ? "0" : "1.6"}
          aria-hidden="true"
        >
          <path d="M8 1.6l1.94 3.93 4.34.63-3.14 3.06.74 4.32L8 11.5l-3.88 2.04.74-4.32L1.72 6.16l4.34-.63L8 1.6z" />
        </svg>
      </button>
    );
  };

  const renderCardActionOverlay = (
    task: TaskItem,
    bgColor: string,
    canDrag: boolean,
    isStarred: boolean
  ) => {
    if (isArranging) {
      return null;
    }
    return (
    <div
      className={`absolute top-1.5 right-1.5 z-10 flex items-center gap-0.5 rounded-full px-0.5 transition-opacity ${
        isStarred
          ? "pointer-events-auto opacity-100"
          : "pointer-events-none opacity-0 group-hover:pointer-events-auto group-hover:opacity-100 group-focus-within:pointer-events-auto group-focus-within:opacity-100"
      }`}
    >
      <span
        aria-hidden="true"
        style={{ backgroundColor: bgColor }}
        className="pointer-events-none absolute inset-0 rounded-full opacity-0 transition-opacity group-hover:opacity-100 group-focus-within:opacity-100"
      />
      <div className="relative flex items-center gap-0.5">
        {renderDragHandle(task, canDrag)}
        <button
          type="button"
          data-no-expand
          onClick={(e) => openCardContextMenuFromButton(e, task.id)}
          aria-label={`Menu aksi ${task.title}`}
          aria-haspopup="menu"
          aria-expanded={contextMenu?.taskId === task.id}
          title="Menu aksi"
          className="pointer-events-none relative flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-on-card/18 text-on-card opacity-0 transition hover:bg-on-card hover:text-[#ecece8] group-hover:pointer-events-auto group-hover:opacity-100 group-focus-within:pointer-events-auto group-focus-within:opacity-100 focus-visible:pointer-events-auto focus-visible:opacity-100 focus-visible:outline-2 focus-visible:outline-on-card after:absolute after:-inset-x-0 after:-inset-y-1.5 after:content-['']"
        >
          <svg
            className="h-3 w-3"
            viewBox="0 0 16 16"
            fill="currentColor"
            aria-hidden="true"
          >
            <circle cx="3.5" cy="8" r="1.4" />
            <circle cx="8" cy="8" r="1.4" />
            <circle cx="12.5" cy="8" r="1.4" />
          </svg>
        </button>
        {renderStarButton(task)}
      </div>
    </div>
    );
  };

  const renderDueDatePill = (
    task: TaskItem,
    dueBadge: ReturnType<typeof formatDueBadge>
  ) => {
    if (dueBadge) {
      if (isArranging) {
        return (
          <span
            className={`shrink-0 rounded-full px-1.5 py-0.5 text-[8.5px] font-bold ${
              dueBadge.urgency === "overdue"
                ? "bg-[#991b1b] text-white"
                : "bg-on-card/15 text-on-card"
            }`}
          >
            {dueBadge.label}
          </span>
        );
      }
      return (
        <button
          type="button"
          data-no-expand
          onClick={(e) => openDatePicker(e, task)}
          aria-label={`Ubah tanggal jatuh tempo (${dueBadge.label})`}
          title="Ubah tanggal"
          className={`shrink-0 rounded-full px-1.5 py-0.5 text-[8.5px] font-bold transition hover:opacity-85 focus-visible:outline-2 focus-visible:outline-on-card ${
            dueBadge.urgency === "overdue"
              ? "bg-[#991b1b] text-white"
              : "bg-on-card/15 text-on-card"
          }`}
        >
          {dueBadge.label}
        </button>
      );
    }
    if (!task.completed && !isArranging) {
      return (
        <button
          type="button"
          data-no-expand
          onClick={(e) => openDatePicker(e, task)}
          aria-label={`Tambah tanggal untuk ${task.title}`}
          title="Tambah tanggal"
          className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-on-card/14 text-on-card opacity-0 transition hover:bg-on-card/24 group-hover:opacity-100 group-focus-within:opacity-100 focus-visible:opacity-100 focus-visible:outline-2 focus-visible:outline-on-card"
        >
          <svg
            className="h-3 w-3"
            viewBox="0 0 16 16"
            fill="currentColor"
            aria-hidden="true"
          >
            <path d="M5 1v1.5h6V1h1.5v1.5H14a1 1 0 0 1 1 1V14a1 1 0 0 1-1 1H2a1 1 0 0 1-1-1V3.5a1 1 0 0 1 1-1h1.5V1H5zm8.5 5H2.5v7.5h11V6zM7.25 7.25h1.5v1.5h1.5v1.5h-1.5v1.5h-1.5v-1.5h-1.5v-1.5h1.5v-1.5z" />
          </svg>
        </button>
      );
    }
    return null;
  };

  const renderParentCompleteChip = (task: TaskItem) => {
    if (promptCompleteParentId !== task.id || task.completed) {
      return null;
    }
    return (
      <div className="mt-1.5 flex items-center justify-end" data-no-expand>
        <button
          type="button"
          onClick={(e) => {
            e.stopPropagation();
            clearParentCompletePrompt();
            void onCompleteTask(task.id);
          }}
          className={`inline-flex items-center gap-1 rounded-full bg-on-card px-2.5 py-0.5 text-[10px] font-bold text-[#ecece8] transition-opacity hover:opacity-90 focus-visible:outline-2 focus-visible:outline-on-card ${
            !isFocusMode ? "chip-fade-in" : ""
          }`}
        >
          <svg
            className="h-2.5 w-2.5 shrink-0"
            viewBox="0 0 16 16"
            fill="currentColor"
            aria-hidden="true"
          >
            <path d="M6.2 12.2L2 8l1.4-1.4 2.8 2.8 6.4-6.4L14 4.4l-7.8 7.8z" />
          </svg>
          <span>Selesaikan induk?</span>
        </button>
      </div>
    );
  };

  const resolveCategoryTileHit = (
    elements: Element[],
    draggedTask: TaskItem
  ): { hitTile: boolean; target: DragDropTarget } => {
    for (const el of elements) {
      const tile = el.closest("[data-drop-category-id]");
      if (tile) {
        const catId = tile.getAttribute("data-drop-category-id");
        if (
          catId &&
          catId !== "all" &&
          catId !== "completed" &&
          catId !== draggedTask.projectId
        ) {
          const meta = projectMetaMap.get(catId);
          return {
            hitTile: true,
            target: {
              kind: "category",
              projectId: catId,
              title: meta?.project.title ?? "Kategori",
            },
          };
        }
        return { hitTile: true, target: null };
      }
    }
    return { hitTile: false, target: null };
  };

  const resolveCardDropTarget = (
    elements: Element[],
    draggedTask: TaskItem
  ): DragDropTarget => {
    const draggedIndex = visibleCards.findIndex((t) => t.id === draggedTask.id);
    if (draggedIndex < 0) {
      return null;
    }
    const cardId = findTopNonAnimatingCardId(elements, bentoScrollRef.current);
    if (!cardId || cardId === draggedTask.id) {
      return null;
    }
    const targetIndex = visibleCards.findIndex((t) => t.id === cardId);
    if (targetIndex < 0) {
      return null;
    }
    const edge: "before" | "after" =
      targetIndex > draggedIndex ? "after" : "before";
    const moveTarget = computeMoveTargetForCardDrop(
      visibleCards,
      draggedTask.id,
      cardId,
      edge
    );
    if (!moveTarget) {
      return null;
    }
    return { kind: "card", taskId: cardId, edge };
  };

  const handleAdjacentReorder = (
    task: TaskItem,
    dir: "up" | "down",
    withUndoToast: boolean
  ) => {
    if (activeCategory === "all") {
      const idx = visibleCards.findIndex((t) => t.id === task.id);
      if (idx < 0) {
        return;
      }
      const neighborIdx = dir === "up" ? idx - 1 : idx + 1;
      if (neighborIdx < 0 || neighborIdx >= visibleCards.length) {
        return;
      }
      const nextOrder = reorderIds(
        visibleCards.map((t) => t.id),
        task.id,
        visibleCards[neighborIdx].id
      );
      setIsStaggerActive(false);
      onReorderAllTab?.(nextOrder, { withUndoToast });
      return;
    }

    const target = computeAdjacentReorderTarget(visibleCards, task.id, dir);
    if (target) {
      setIsStaggerActive(false);
      void onMoveTask(
        task,
        target.destinationProjectId,
        target.previousTaskId
      );
    }
  };

  const handleDragPointerDown = (
    event: React.PointerEvent<HTMLElement>,
    task: TaskItem
  ) => {
    event.stopPropagation();
    if (event.button !== 0 || !event.isPrimary) {
      return;
    }
    if (dragGestureRef.current) {
      cancelCardDrag();
    }
    setContextMenu(null);
    setColorPopover(null);
    setDatePicker(null);
    setMoveMenu(null);
    setIsStaggerActive(false);
    const detach = attachWindowPointerListeners(
      event.pointerId,
      (e) => dragHandlersRef.current.move(e),
      (e) => dragHandlersRef.current.end(e),
      () => dragHandlersRef.current.cancel()
    );
    dragGestureRef.current = {
      task,
      pointerId: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      active: false,
      target: null,
      initialOrderIds:
        activeCategory === "all" ? visibleCards.map((t) => t.id) : null,
      lastSwapTargetId: null,
      detach,
    };
  };

  const handleDragPointerMove = (event: PointerEvent) => {
    const gesture = dragGestureRef.current;
    if (!gesture || !event.isPrimary || gesture.pointerId !== event.pointerId) {
      return;
    }
    if ((event.buttons & 1) === 0) {
      cancelCardDrag();
      return;
    }
    if (!gesture.active) {
      if (
        !exceededPointerSlop(
          gesture.startX,
          gesture.startY,
          event.clientX,
          event.clientY
        )
      ) {
        return;
      }
      gesture.active = true;
      document.body.classList.add("is-dragging-card");
    }

    const scrollEl = bentoScrollRef.current;
    if (scrollEl) {
      const rect = scrollEl.getBoundingClientRect();
      if (event.clientY >= rect.top && event.clientY <= rect.bottom) {
        if (event.clientY - rect.top < 26) {
          scrollEl.scrollTop -= 8;
        } else if (rect.bottom - event.clientY < 26) {
          scrollEl.scrollTop += 8;
        }
      }
    }
    const catScrollEl = categoryScrollRef.current;
    if (catScrollEl && catScrollEl.scrollWidth > catScrollEl.clientWidth) {
      const rect = catScrollEl.getBoundingClientRect();
      if (event.clientY >= rect.top && event.clientY <= rect.bottom) {
        if (event.clientX - rect.left < 22) {
          catScrollEl.scrollLeft -= 10;
        } else if (rect.right - event.clientX < 22) {
          catScrollEl.scrollLeft += 10;
        }
      }
    }

    const elements = document.elementsFromPoint(event.clientX, event.clientY);
    const categoryHit = resolveCategoryTileHit(elements, gesture.task);
    let hitTarget: DragDropTarget = null;

    if (categoryHit.hitTile) {
      if (activeCategory === "all" && liveOrderIdsRef.current !== null) {
        updateLiveOrderIds(null);
        gesture.lastSwapTargetId = null;
      }
      hitTarget = categoryHit.target;
    } else if (activeCategory === "all") {
      const cardId = findTopNonAnimatingCardId(
        elements,
        bentoScrollRef.current
      );
      if (cardId) {
        if (cardId === gesture.task.id) {
          gesture.lastSwapTargetId = null;
        } else {
          const baseOrder =
            liveOrderIdsRef.current ??
            gesture.initialOrderIds ??
            visibleCards.map((t) => t.id);
          if (
            baseOrder.includes(cardId) &&
            gesture.lastSwapTargetId !== cardId
          ) {
            const nextOrder = reorderIds(baseOrder, gesture.task.id, cardId);
            if (nextOrder.some((id, idx) => id !== baseOrder[idx])) {
              updateLiveOrderIds(nextOrder);
              gesture.lastSwapTargetId = cardId;
            }
          }
        }
      }
      hitTarget = null;
    } else {
      hitTarget = resolveCardDropTarget(elements, gesture.task);
    }

    gesture.target = hitTarget;
    setDragState({
      task: gesture.task,
      clientX: event.clientX,
      clientY: event.clientY,
      target: hitTarget,
    });
  };

  const handleDragPointerUpOrCancel = (event: PointerEvent) => {
    const gesture = dragGestureRef.current;
    if (!gesture || !event.isPrimary || gesture.pointerId !== event.pointerId) {
      return;
    }
    const finalLiveOrder = liveOrderIdsRef.current;
    dragGestureRef.current = null;
    gesture.detach();
    document.body.classList.remove("is-dragging-card");
    updateLiveOrderIds(null);
    setDragState(null);

    if (!gesture.active || event.type !== "pointerup") {
      return;
    }

    suppressNextGhostClicks();

    if (gesture.target?.kind === "category") {
      void onMoveTask(gesture.task, gesture.target.projectId, null);
      return;
    }

    if (activeCategory === "all") {
      if (
        finalLiveOrder &&
        gesture.initialOrderIds &&
        (finalLiveOrder.length !== gesture.initialOrderIds.length ||
          finalLiveOrder.some((id, idx) => id !== gesture.initialOrderIds?.[idx]))
      ) {
        setIsStaggerActive(false);
        onReorderAllTab?.(finalLiveOrder, { withUndoToast: !isArranging });
      }
      return;
    }

    if (!gesture.target) {
      return;
    }

    const moveTarget = computeMoveTargetForCardDrop(
      visibleCards,
      gesture.task.id,
      gesture.target.taskId,
      gesture.target.edge
    );
    if (moveTarget) {
      void onMoveTask(
        gesture.task,
        moveTarget.destinationProjectId,
        moveTarget.previousTaskId
      );
    }
  };

  const openMoveMenu = (
    event: React.MouseEvent<HTMLButtonElement>,
    task: TaskItem
  ) => {
    setContextMenu(null);
    setColorPopover(null);
    setDatePicker(null);
    if (moveMenu?.taskId === task.id) {
      setMoveMenu(null);
      return;
    }
    const rect = event.currentTarget.getBoundingClientRect();
    const menuWidth = 184;
    const otherCount = Math.max(0, projects.length - 1);
    const menuHeight = Math.min(220, 76 + (otherCount > 0 ? 22 + otherCount * 24 : 0));
    const panelRightLimit = Math.min(window.innerWidth - 10, 368);
    const x = Math.max(8, Math.min(rect.right - menuWidth, panelRightLimit - menuWidth - 8));
    const belowY = rect.bottom + 4;
    const aboveY = rect.top - menuHeight - 4;
    const y =
      belowY + menuHeight <= window.innerHeight - 8
        ? belowY
        : Math.max(8, Math.min(aboveY, window.innerHeight - menuHeight - 8));
    setMoveMenu({ taskId: task.id, x, y });
  };

  const renderDragHandle = (task: TaskItem, canDrag: boolean) => {
    if (!canDrag) {
      return null;
    }
    return (
      <button
        type="button"
        data-drag-handle
        onPointerDown={(e) => handleDragPointerDown(e, task)}
        onClick={(e) => {
          e.stopPropagation();
          openMoveMenu(e, task);
        }}
        onDoubleClick={(e) => e.stopPropagation()}
        onKeyDown={(e) => {
          if (
            e.key === "ArrowUp" ||
            e.key === "ArrowLeft" ||
            e.key === "ArrowDown" ||
            e.key === "ArrowRight"
          ) {
            e.preventDefault();
            e.stopPropagation();
            const dir =
              e.key === "ArrowUp" || e.key === "ArrowLeft" ? "up" : "down";
            handleAdjacentReorder(task, dir, true);
          }
        }}
        aria-label={`Ubah urutan atau pindah kategori ${task.title}`}
        title="Seret untuk geser/pindah kategori (klik atau panah untuk menu)"
        className="pointer-events-none flex h-5 w-4 shrink-0 cursor-grab items-center justify-center rounded-md text-on-card opacity-0 transition hover:bg-on-card/16 active:cursor-grabbing group-hover:pointer-events-auto group-hover:opacity-100 group-focus-within:pointer-events-auto group-focus-within:opacity-100 focus-visible:pointer-events-auto focus-visible:opacity-100 focus-visible:outline-2 focus-visible:outline-on-card"
      >
        <svg
          className="h-3 w-3"
          viewBox="0 0 16 16"
          fill="currentColor"
          aria-hidden="true"
        >
          <circle cx="5.5" cy="3.5" r="1.2" />
          <circle cx="10.5" cy="3.5" r="1.2" />
          <circle cx="5.5" cy="8" r="1.2" />
          <circle cx="10.5" cy="8" r="1.2" />
          <circle cx="5.5" cy="12.5" r="1.2" />
          <circle cx="10.5" cy="12.5" r="1.2" />
        </svg>
      </button>
    );
  };

  const handleResizePointerDown = (
    event: React.PointerEvent<HTMLButtonElement>,
    task: TaskItem,
    startSpan: CardLayout
  ) => {
    event.stopPropagation();
    if (!isArranging || activeCategory === "completed" || task.completed) {
      return;
    }
    if (event.button !== 0 || !event.isPrimary) {
      return;
    }
    event.preventDefault();
    if (resizeGestureRef.current) {
      cancelCardResize();
    }
    setIsStaggerActive(false);
    const gridEl = bentoScrollRef.current;
    const colWidth =
      gridEl && gridEl.clientWidth > 0 ? gridEl.clientWidth / 2 : 170;
    const parsedRowUnit = gridEl
      ? Number.parseFloat(gridEl.style.getPropertyValue("--row-unit"))
      : Number.NaN;
    const rowUnit =
      Number.isFinite(parsedRowUnit) && parsedRowUnit > 0 ? parsedRowUnit : 56;

    const detach = attachWindowPointerListeners(
      event.pointerId,
      (e) => resizeHandlersRef.current.move(e),
      (e) => resizeHandlersRef.current.end(e),
      () => resizeHandlersRef.current.cancel()
    );
    resizeGestureRef.current = {
      taskId: task.id,
      pointerId: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      startSpan,
      colWidth,
      rowUnit,
      movedPastSlop: false,
      detach,
    };
    setResizingPreview({ taskId: task.id, layout: startSpan });
  };

  const handleResizePointerMove = (event: PointerEvent) => {
    const gesture = resizeGestureRef.current;
    if (!gesture || !event.isPrimary || gesture.pointerId !== event.pointerId) {
      return;
    }
    if ((event.buttons & 1) === 0) {
      cancelCardResize();
      return;
    }
    if (
      !gesture.movedPastSlop &&
      exceededPointerSlop(
        gesture.startX,
        gesture.startY,
        event.clientX,
        event.clientY
      )
    ) {
      gesture.movedPastSlop = true;
    }
    const nextLayout = snapResize(
      gesture.startSpan,
      event.clientX - gesture.startX,
      event.clientY - gesture.startY,
      gesture.colWidth,
      gesture.rowUnit
    );
    const taskId = gesture.taskId;
    setResizingPreview((prev) =>
      prev &&
      prev.taskId === taskId &&
      prev.layout.colSpan === nextLayout.colSpan &&
      prev.layout.rowSpan === nextLayout.rowSpan
        ? prev
        : { taskId, layout: nextLayout }
    );
  };

  const handleResizePointerUpOrCancel = (event: PointerEvent) => {
    const gesture = resizeGestureRef.current;
    if (!gesture || !event.isPrimary || gesture.pointerId !== event.pointerId) {
      return;
    }
    resizeGestureRef.current = null;
    gesture.detach();
    setResizingPreview(null);

    const taskId = gesture.taskId;
    if (event.type === "pointerup" && gesture.movedPastSlop) {
      suppressNextGhostClicks();
    }

    if (event.type !== "pointerup") {
      return;
    }

    if (!visibleCards.some((t) => t.id === taskId)) {
      return;
    }

    const finalLayout = snapResize(
      gesture.startSpan,
      event.clientX - gesture.startX,
      event.clientY - gesture.startY,
      gesture.colWidth,
      gesture.rowUnit
    );
    if (
      finalLayout.colSpan !== gesture.startSpan.colSpan ||
      finalLayout.rowSpan !== gesture.startSpan.rowSpan
    ) {
      onSetCardLayout?.(activeCategory, taskId, finalLayout);
    }
  };

  dragHandlersRef.current = {
    move: handleDragPointerMove,
    end: handleDragPointerUpOrCancel,
    cancel: cancelCardDrag,
  };
  resizeHandlersRef.current = {
    move: handleResizePointerMove,
    end: handleResizePointerUpOrCancel,
    cancel: cancelCardResize,
  };

  const renderArrangeControls = (
    task: TaskItem,
    effectiveLayout: CardLayout,
    isResizing: boolean
  ) => (
    <>
      <button
        type="button"
        data-no-expand
        data-size-chip
        onClick={(e) => {
          e.stopPropagation();
          const next = getNextCardLayoutPreset(effectiveLayout);
          onSetCardLayout?.(activeCategory, task.id, next);
        }}
        aria-label={`Ubah ukuran kotak ${task.title}, saat ini ${effectiveLayout.colSpan}×${effectiveLayout.rowSpan}`}
        title={`Ukuran ${SIZE_LABELS[`${effectiveLayout.colSpan}x${effectiveLayout.rowSpan}`]} · Klik untuk ganti`}
        className={`absolute top-1.5 right-1.5 z-10 flex h-6 w-6 items-center justify-center rounded-md border transition after:absolute after:-inset-1 after:content-[''] focus-visible:outline-2 focus-visible:outline-on-card ${
          isResizing
            ? "border-on-card bg-on-card text-[#ecece8]"
            : "border-on-card/25 bg-white/65 text-on-card hover:bg-white/85"
        }`}
      >
        <CardSizeGlyph
          colSpan={effectiveLayout.colSpan}
          rowSpan={effectiveLayout.rowSpan}
        />
      </button>

      <button
        type="button"
        data-no-expand
        data-resize-handle
        onPointerDown={(e) => handleResizePointerDown(e, task, effectiveLayout)}
        onClick={(e) => {
          e.stopPropagation();
          onSetCardLayout?.(
            activeCategory,
            task.id,
            getNextCardLayoutPreset(effectiveLayout)
          );
        }}
        onDoubleClick={(e) => e.stopPropagation()}
        onKeyDown={(e) => {
          let nextCol = effectiveLayout.colSpan;
          let nextRow = effectiveLayout.rowSpan;
          if (e.key === "ArrowRight") {
            nextCol = 2;
          } else if (e.key === "ArrowLeft") {
            nextCol = 1;
          } else if (e.key === "ArrowDown") {
            nextRow = 2;
          } else if (e.key === "ArrowUp") {
            nextRow = 1;
          } else {
            return;
          }
          e.preventDefault();
          e.stopPropagation();
          if (
            nextCol !== effectiveLayout.colSpan ||
            nextRow !== effectiveLayout.rowSpan
          ) {
            onSetCardLayout?.(activeCategory, task.id, {
              colSpan: nextCol,
              rowSpan: nextRow,
            });
          }
        }}
        style={{ touchAction: "none" }}
        aria-label="Ubah ukuran kartu"
        title="Seret sudut atau tekan panah untuk ubah ukuran"
        className={`absolute right-1 bottom-1 z-10 flex h-5 w-5 cursor-nwse-resize items-center justify-center rounded-md transition focus-visible:outline-2 focus-visible:outline-on-card ${
          isResizing
            ? "bg-on-card text-[#ecece8]"
            : "text-on-card hover:bg-on-card/15"
        }`}
      >
        <svg
          className="h-3 w-3"
          viewBox="0 0 12 12"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.6"
          strokeLinecap="round"
          aria-hidden="true"
        >
          <path d="M10.5 4.5L4.5 10.5" />
          <path d="M10.5 8L8 10.5" />
        </svg>
      </button>
    </>
  );

  const contextTask = contextMenu
    ? tasks.find((t) => t.id === contextMenu.taskId) ?? null
    : null;
  const datePickerTask = datePicker
    ? tasks.find((t) => t.id === datePicker.taskId) ?? null
    : null;
  const moveMenuTask = moveMenu
    ? tasks.find((t) => t.id === moveMenu.taskId) ?? null
    : null;
  const colorTargetMeta = colorPopover
    ? projectMetaMap.get(colorPopover.projectId) ?? null
    : null;
  const activeTabHex =
    activeCategory === "all"
      ? ALL_CATEGORY_FILL
      : activeCategory === "completed"
        ? COMPLETED_CATEGORY_FILL
        : projectMetaMap.get(activeCategory)?.hex ?? ALL_CATEGORY_FILL;

  useEffect(() => {
    const el = categoryScrollRef.current;
    if (!el) {
      setIsActiveTabDocked((prev) => (prev ? false : prev));
      return;
    }
    const handleWheel = (event: WheelEvent) => {
      if (el.scrollWidth <= el.clientWidth || event.deltaY === 0) return;
      event.preventDefault();
      el.scrollBy({ left: event.deltaY, behavior: "auto" });
    };
    el.addEventListener("wheel", handleWheel, { passive: false });

    if (activeCategory === "all" || activeCategory === "completed") {
      setIsActiveTabDocked((prev) => (prev ? false : prev));
      return () => {
        el.removeEventListener("wheel", handleWheel);
      };
    }
    const updateDocked = () => {
      const activeChip = Array.from(
        el.querySelectorAll<HTMLElement>("[data-category-tab]")
      ).find((node) => node.dataset.categoryTab === activeCategory);
      if (!activeChip) {
        setIsActiveTabDocked((prev) => (prev ? false : prev));
        return;
      }
      const chipLeft =
        activeChip.getBoundingClientRect().left - el.getBoundingClientRect().left;
      setIsActiveTabDocked((prev) => {
        const next = isTabDocked(chipLeft, DOCK_THRESHOLD_PX, prev);
        return prev === next ? prev : next;
      });
    };

    updateDocked();

    let frameId: number | null = null;
    const handleScroll = () => {
      if (frameId !== null) {
        return;
      }
      frameId = window.requestAnimationFrame(() => {
        frameId = null;
        updateDocked();
      });
    };
    el.addEventListener("scroll", handleScroll, { passive: true });
    return () => {
      el.removeEventListener("wheel", handleWheel);
      el.removeEventListener("scroll", handleScroll);
      if (frameId !== null) {
        window.cancelAnimationFrame(frameId);
      }
    };
  }, [activeCategory, projects.length]);

  useEffect(() => {
    const container = categoryScrollRef.current;
    if (!container) {
      return;
    }
    const activeChip = Array.from(
      container.querySelectorAll<HTMLElement>("[data-category-tab]")
    ).find((el) => el.dataset.categoryTab === activeCategory);
    if (!activeChip) {
      return;
    }
    activeChip.scrollIntoView({
      inline: "nearest",
      block: "nearest",
      behavior: prefersReducedMotion() ? "auto" : "smooth",
    });
  }, [activeCategory, projects.length]);

  const sharpCardId = getSharpCardId(
    editingDraft?.taskId ?? null,
    tasks,
    visibleCards.map((t) => t.id)
  );

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      {!isArranging && starredTasks.length > 0 && (
        <section
          aria-label="Fokus hari ini"
          className="mb-1.5 shrink-0 rounded-xl bg-surface px-2 py-1.5"
        >
          <div className="flex items-center justify-between gap-2">
            <span className="font-display inline-flex items-center gap-1 text-[9.5px] font-semibold uppercase tracking-wider text-muted">
              <svg
                className="h-2.5 w-2.5 shrink-0 text-st-warn"
                viewBox="0 0 16 16"
                fill="currentColor"
                aria-hidden="true"
              >
                <path d="M8 1.3l2.06 4.18 4.61.67-3.34 3.25.79 4.6L8 11.83 3.88 14l.79-4.6L1.33 6.15l4.61-.67L8 1.3z" />
              </svg>
              <span>Fokus hari ini</span>
            </span>
            <span className="font-display text-[9.5px] font-semibold tabular-nums text-muted-2">
              {starredTasks.length}/3
            </span>
          </div>

          <ul className="mt-1 space-y-1">
            {starredTasks.map((task) => {
              const meta = projectMetaMap.get(task.projectId);
              const swatchHex = meta?.hex ?? "#f4d18c";
              return (
                <li
                  key={task.id}
                  className={`card-dimmable flex items-center gap-1.5 rounded-lg bg-canvas px-2 py-1 ${
                    sharpCardId !== null && task.id !== sharpCardId
                      ? "card-dim"
                      : ""
                  }`}
                >
                  <button
                    type="button"
                    onClick={() => handleToggleTopLevel(task)}
                    aria-label={`Tandai selesai ${task.title}`}
                    title="Tandai selesai"
                    className="relative flex h-3.5 w-3.5 shrink-0 items-center justify-center rounded-full border border-hairline bg-ink/15 text-canvas transition hover:bg-[#d9e3ac] focus-visible:outline-2 focus-visible:outline-ink after:absolute after:-inset-2 after:content-['']"
                  />
                  <span
                    className="h-2 w-2 shrink-0 rounded-full"
                    style={{ backgroundColor: swatchHex }}
                    aria-hidden="true"
                  />
                  <button
                    type="button"
                    onClick={() => onFocusStarredTask(task)}
                    title={task.title}
                    className="min-w-0 flex-1 truncate rounded-xs text-left text-[11px] font-semibold text-ink transition hover:opacity-85 focus-visible:outline-2 focus-visible:outline-ink"
                  >
                    {task.title}
                  </button>
                  <button
                    type="button"
                    onClick={() => onToggleStarTask(task.id)}
                    aria-pressed={true}
                    aria-label={`Lepas bintang ${task.title}`}
                    title="Lepas dari Fokus hari ini"
                    className="relative flex h-4 w-4 shrink-0 items-center justify-center rounded-full text-st-warn transition hover:bg-ink/10 focus-visible:outline-2 focus-visible:outline-ink after:absolute after:-inset-1 after:content-['']"
                  >
                    <svg
                      className="h-2.5 w-2.5"
                      viewBox="0 0 16 16"
                      fill="currentColor"
                      aria-hidden="true"
                    >
                      <path d="M8 1.3l2.06 4.18 4.61.67-3.34 3.25.79 4.6L8 11.83 3.88 14l.79-4.6L1.33 6.15l4.61-.67L8 1.3z" />
                    </svg>
                  </button>
                </li>
              );
            })}
          </ul>
        </section>
      )}

      <nav
        aria-label="Kategori proyek"
        className="relative z-10 flex shrink-0 items-end gap-1.5"
      >
        <div
          ref={categoryScrollRef}
          className="category-scroll fade-x-both-l12 flex min-w-0 flex-1 items-end gap-1.5 overflow-x-auto pt-[3px] pr-5 pl-0"
        >
          <button
            type="button"
            data-category-tab="all"
            onClick={() => onSelectCategory("all")}
            aria-pressed={activeCategory === "all"}
            title="Semua"
            style={
              {
                backgroundColor: ALL_CATEGORY_FILL,
                color: "#1e1f22",
                "--tab-bg": ALL_CATEGORY_FILL,
              } as CSSProperties
            }
            className={`relative flex min-w-max flex-1 scroll-mx-6 items-center justify-center px-3 transition focus-visible:outline-2 focus-visible:outline-on-card focus-visible:-outline-offset-2 ${
              activeCategory === "all"
                ? "category-tab-active category-tab-active-edge-left h-[38px] rounded-t-[10px] rounded-b-none pb-1.5 font-semibold"
                : "mb-1.5 h-8 rounded-xl font-semibold opacity-70 hover:opacity-95"
            }`}
          >
            <span className="font-display whitespace-nowrap text-[10.5px] leading-none tracking-tight">
              Semua
            </span>
          </button>

          {projects.map((project, idx) => {
            const meta = projectMetaMap.get(project.id);
            const fill =
              meta?.hex ??
              COLOR_HEX[resolveProjectColorId(project.id, projectColors, idx)];
            const isActive = activeCategory === project.id;
            const isDropTarget =
              dragState?.target?.kind === "category" &&
              dragState.target.projectId === project.id;
            const isValidDropTile =
              Boolean(dragState) && dragState?.task.projectId !== project.id;
            return (
              <button
                key={project.id}
                type="button"
                data-category-tab={project.id}
                data-drop-category-id={project.id}
                onClick={() => onSelectCategory(project.id)}
                onContextMenu={(e) => openProjectColorPopover(e, project.id)}
                aria-pressed={isActive}
                title={`${project.title} (klik kanan untuk warna & hapus)`}
                style={
                  {
                    backgroundColor: fill,
                    color: "#1e1f22",
                    "--tab-bg": fill,
                  } as CSSProperties
                }
                className={`relative flex min-w-max flex-1 scroll-mx-6 items-center justify-center px-3 transition focus-visible:outline-2 focus-visible:outline-on-card focus-visible:-outline-offset-2 ${
                  isDropTarget
                    ? "mb-1.5 h-8 rounded-xl font-semibold opacity-100 ring-2 ring-ink ring-offset-2 ring-offset-canvas outline-2 outline-dashed outline-on-card -outline-offset-3"
                    : isActive && !isActiveTabDocked
                      ? "category-tab-active h-[38px] rounded-t-[10px] rounded-b-none pb-1.5 font-semibold"
                      : isActive
                        ? "mb-1.5 h-8 rounded-xl font-semibold"
                        : isValidDropTile
                          ? "mb-1.5 h-8 rounded-xl font-semibold opacity-95"
                          : "mb-1.5 h-8 rounded-xl font-semibold opacity-70 hover:opacity-95"
                }`}
              >
                <span className="inline-flex items-center gap-0.5 text-[10.5px] leading-none tracking-tight">
                  {isDropTarget && (
                    <span className="font-semibold" aria-hidden="true">
                      +
                    </span>
                  )}
                  <span className="font-display whitespace-nowrap">{project.title}</span>
                </span>
              </button>
            );
          })}
        </div>

        <button
          type="button"
          onClick={openCreateCategoryPopover}
          disabled={isOffline}
          aria-label="Buat kategori baru"
          aria-expanded={Boolean(createCategoryPopover)}
          title={
            isOffline
              ? "Butuh koneksi untuk membuat kategori"
              : "Buat kategori baru"
          }
          className={`mb-1.5 flex h-8 w-8 flex-none items-center justify-center rounded-xl border border-hairline text-sm font-semibold leading-none transition focus-visible:outline-2 focus-visible:outline-ink disabled:cursor-not-allowed disabled:opacity-45 ${
            createCategoryPopover
              ? "bg-surface-hover text-ink ring-2 ring-ink"
              : "bg-popover text-body hover:bg-surface-hover hover:text-ink"
          }`}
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

        <button
          type="button"
          onClick={() => onSelectCategory("completed")}
          aria-pressed={activeCategory === "completed"}
          aria-label="Completed Task"
          title="Completed Task (Auto-hapus 7 hari)"
          style={
            {
              backgroundColor: COMPLETED_CATEGORY_FILL,
              color: "#1e1f22",
              "--tab-bg": COMPLETED_CATEGORY_FILL,
            } as CSSProperties
          }
          className={`relative flex w-8 flex-none items-center justify-center transition focus-visible:outline-2 focus-visible:outline-on-card focus-visible:-outline-offset-2 ${
            activeCategory === "completed"
              ? "category-tab-active category-tab-active-edge-right h-[38px] rounded-t-[10px] rounded-b-none pb-1.5"
              : "mb-1.5 h-8 rounded-xl opacity-70 hover:opacity-95"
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
        </button>
      </nav>

      {/* -mt-px closes subpixel seams between the active tab and anchor line at 125/150% DPI */}
      <div
        className="relative -mt-px flex min-h-0 flex-1 flex-col px-1.5 pt-4 pb-1.5"
        style={{ "--active-tab-bg": activeTabHex } as CSSProperties}
      >
        <div
          aria-hidden="true"
          className={`feed-tint-backdrop rounded-b-[var(--feed-corner)] ${
            activeCategory === "all"
              ? "rounded-tl-none rounded-tr-[var(--feed-corner)]"
              : activeCategory === "completed"
                ? "rounded-tl-[var(--feed-corner)] rounded-tr-none"
                : "rounded-t-[var(--feed-corner)]"
          }`}
        />

        {activeCategory === "completed" && (
          <div className="relative z-10 mb-1.5 flex shrink-0 items-center justify-between gap-2 rounded-xl bg-surface px-2.5 py-1.5 text-[10.5px] text-muted">
            <span className="truncate">Auto-hapus 7 hari setelah selesai</span>
            <button
              type="button"
              onClick={() => void onClearCompleted()}
              disabled={completedTopLevel.length === 0}
              aria-label="Bersihkan semua item selesai"
              className="shrink-0 rounded-full bg-surface-strong px-2 py-0.5 font-semibold text-ink transition hover:bg-[#b91c1c] hover:text-white focus-visible:outline-2 focus-visible:outline-ink disabled:opacity-45"
            >
              Bersihkan Semua
            </button>
          </div>
        )}

        {isArranging && activeCategory !== "completed" && (
          <div
            role="region"
            aria-label="Mode atur layout"
            className="relative z-10 mb-1.5 flex shrink-0 items-center justify-between gap-2 rounded-xl bg-surface px-2.5 py-1.5 text-[10.5px] text-ink"
          >
            <span className="font-display truncate font-medium text-ink">
              Mode Atur · Esc selesai
            </span>
            <div className="flex shrink-0 items-center gap-1.5">
              <button
                type="button"
                onClick={() => onResetTabLayout?.()}
                className="rounded-full bg-surface-strong px-2.5 py-0.5 font-semibold text-ink transition hover:bg-surface-hover focus-visible:outline-2 focus-visible:outline-ink"
              >
                Reset
              </button>
              <button
                type="button"
                onClick={() => onExitArrangeMode?.()}
                className="rounded-full bg-[#f4d18c] px-2.5 py-0.5 font-bold text-on-card transition hover:bg-[#ecc474] focus-visible:outline-2 focus-visible:outline-ink"
              >
                Selesai
              </button>
            </div>
          </div>
        )}

        <div
          ref={bentoScrollRef}
          className={`bento-scroll relative z-10 min-h-0 flex-1 overflow-y-auto grid grid-cols-2 content-start gap-1.5 ${
            activeCategory === "completed" ? "auto-rows-min" : "auto-rows-auto"
          } ${isArranging ? "select-none" : ""}`}
        >
        {showAllDoneCheck && !isFocusMode && (
          <div
            aria-hidden="true"
            className="all-done-check pointer-events-none absolute inset-0 z-20 flex items-center justify-center"
          >
            <span className="flex h-16 w-16 items-center justify-center rounded-full bg-st-ok/20 text-st-ok">
              <svg
                className="h-10 w-10"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth="2.5"
                strokeLinecap="round"
                strokeLinejoin="round"
                aria-hidden="true"
              >
                <path d="M5 13l4.5 4.5L19 7.5" />
              </svg>
            </span>
          </div>
        )}

        {showSkeleton ? (
          <>
            <div
              role="status"
              aria-live="polite"
              className="col-span-2 flex w-fit items-center gap-1.5 rounded-full bg-canvas/85 px-2 py-0.5 text-[11px] font-medium text-muted"
            >
              <span>Memuat tugas...</span>
            </div>
            <div
              aria-hidden="true"
              className={`col-span-2 space-y-2 rounded-xl bg-surface px-2.5 py-2 ${
                isFocusMode ? "opacity-65" : "skeleton-pulse"
              }`}
            >
              <div className="flex items-center gap-1.5">
                <span className="h-4 w-4 rounded-full bg-surface-strong" />
                <span className="h-2.5 w-16 rounded-full bg-surface-strong" />
              </div>
              <div className="h-3 w-3/4 rounded-full bg-surface-strong" />
              <div className="space-y-1.5">
                <div className="h-2.5 w-full rounded-full bg-surface-strong" />
                <div className="h-2.5 w-5/6 rounded-full bg-surface-strong" />
              </div>
            </div>
            {[0, 1].map((skeletonIdx) => (
              <div
                key={skeletonIdx}
                aria-hidden="true"
                className={`col-span-1 flex flex-col justify-between gap-1.5 rounded-xl bg-surface px-2.5 py-2 ${
                  isFocusMode ? "opacity-65" : "skeleton-pulse"
                }`}
              >
                <div className="flex items-start gap-2">
                  <span className="mt-0.5 h-3.5 w-3.5 shrink-0 rounded-full bg-surface-strong" />
                  <div className="flex-1 space-y-1.5">
                    <div className="h-2.5 w-full rounded-full bg-surface-strong" />
                    <div className="h-2.5 w-2/3 rounded-full bg-surface-strong" />
                  </div>
                </div>
                <div className="flex items-center justify-between pl-5">
                  <span className="h-2 w-12 rounded-full bg-surface-strong" />
                  <span className="h-2.5 w-10 rounded-full bg-surface-strong" />
                </div>
              </div>
            ))}
            <div
              aria-hidden="true"
              className={`col-span-2 space-y-2 rounded-xl bg-surface px-2.5 py-2 ${
                isFocusMode ? "opacity-65" : "skeleton-pulse"
              }`}
            >
              <div className="flex items-center gap-1.5">
                <span className="h-4 w-4 rounded-full bg-surface-strong" />
                <span className="h-2.5 w-20 rounded-full bg-surface-strong" />
              </div>
              <div className="h-3 w-2/3 rounded-full bg-surface-strong" />
              <div className="h-2.5 w-4/5 rounded-full bg-surface-strong" />
            </div>
          </>
        ) : projects.length === 0 ? (
          <div className="col-span-2 rounded-xl bg-surface px-3 py-4 text-center text-xs font-medium text-muted">
            Belum ada daftar proyek. Klik Sync di atas untuk memuat data Google Tasks.
          </div>
        ) : visibleCards.length === 0 ? (
          activeCategory === "completed" ? (
            <div className="col-span-2 rounded-xl bg-surface px-3 py-4 text-center text-xs font-medium text-muted">
              Belum ada catatan atau tugas selesai.
            </div>
          ) : (
            <div className="col-span-2 flex flex-col items-center justify-center gap-2 rounded-xl bg-surface px-3 py-4 text-center">
              <svg
                width="44"
                height="44"
                viewBox="0 0 44 44"
                fill="none"
                aria-hidden="true"
                className="text-ink"
              >
                <rect
                  x="8"
                  y="9"
                  width="28"
                  height="28"
                  rx="7"
                  stroke="currentColor"
                  strokeOpacity="0.28"
                  strokeWidth="1.75"
                />
                <rect
                  x="16"
                  y="5.5"
                  width="12"
                  height="6"
                  rx="3"
                  fill="var(--surface)"
                  stroke="currentColor"
                  strokeOpacity="0.45"
                  strokeWidth="1.75"
                />
                <path
                  d="M16.5 23.5L20.5 27.5L28 19"
                  stroke="var(--st-ok)"
                  strokeWidth="2.4"
                  strokeLinecap="round"
                  strokeLinejoin="round"
                />
              </svg>
              <div className="space-y-0.5">
                <p className="text-xs font-bold text-ink">
                  {completedTodayCount > 0
                    ? "Semua beres"
                    : "Belum ada tugas aktif"}
                </p>
                <p className="text-[11px] font-medium text-muted tabular-nums">
                  {completedTodayCount > 0
                    ? `${completedTodayCount} selesai hari ini`
                    : "Belum ada tugas selesai hari ini"}
                </p>
              </div>
              <button
                type="button"
                onClick={onFocusQuickAdd}
                className="rounded-full bg-ink px-3 py-1 text-[11px] font-bold text-canvas transition hover:opacity-90 focus-visible:outline-2 focus-visible:outline-ink"
              >
                Tambah task
              </button>
            </div>
          )
        ) : (
          visibleCards.map((task, idx) => {
            const meta = projectMetaMap.get(task.projectId);
            const bgColor = getTaskCardColorHex(meta?.colorId, task.id);
            const projectLabel = meta?.project.title ?? "Tugas";
            const isNote = isNoteTask(task);
            const hasNotesText = Boolean(task.notes?.trim());
            const isStarred = !task.completed && starredIdSet.has(task.id);
            const isNewlyAdded = recentAddedTaskId === task.id;
            const shouldAnimate = !isFocusMode && (isStaggerActive || isNewlyAdded);
            const delayMs = isStaggerActive && idx < 5 ? idx * 14 : 0;
            const subtasks = subtasksByParent.get(task.id) ?? [];
            const isHighlighted =
              highlightedTaskIds.has(task.id) ||
              subtasks.some((s) => highlightedTaskIds.has(s.id));
            const doneSub = subtasks.filter((s) => s.completed).length;
            const totalSub = subtasks.length;
            const isSubtaskPromptActive = promptCompleteParentId === task.id;
            const dueBadge = !task.completed
              ? formatDueBadge(task.dueDate, today, tomorrow)
              : null;
            const daysLeft = task.completed
              ? daysUntilAutoDelete(task.completedAt)
              : null;

            const isCompletedTab = activeCategory === "completed";
            const canArrangeCard =
              isArranging && !isCompletedTab && !task.completed;
            const isResizingThisCard =
              canArrangeCard && resizingPreview?.taskId === task.id;
            const baseLayout = getEffectiveCardLayout(
              task,
              activeCategory,
              isCompletedTab ? undefined : cardLayouts
            );
            const effectiveLayout =
              isResizingThisCard && resizingPreview
                ? resizingPreview.layout
                : baseLayout;
            const colSpanClass =
              effectiveLayout.colSpan === 2 ? "col-span-2" : "col-span-1";
            const rowSpanClass =
              effectiveLayout.rowSpan === 2 ? "row-span-2" : "row-span-1";
            const isEditingCard = editingDraft?.taskId === task.id;
            const canExpandSubtasks =
              (totalSub > 0 || (!isNote && hasNotesText)) &&
              !isEditingCard &&
              !isArranging;
            const hasOpenOverlay = Boolean(
              contextMenu ||
                colorPopover ||
                datePicker ||
                moveMenu ||
                inlineSubtaskTargetId
            );
            const canDragCard =
              !isCompletedTab &&
              !task.completed &&
              !isEditingCard &&
              !isArranging;
            const canSwipeCard =
              canDragCard && !hasOpenOverlay && !dragState && !isArranging;
            const isBeingDragged = dragState?.task.id === task.id;
            const cardDropEdge =
              activeCategory !== "all" &&
              dragState?.target?.kind === "card" &&
              dragState.target.taskId === task.id
                ? dragState.target.edge
                : null;
            const isSwipeActive = swipeState?.taskId === task.id;
            const swipeDx = isSwipeActive ? swipeState.dx : 0;
            const isSwipeSnapping = isSwipeActive && swipeState.isSnapping;
            const isSwipingRight = isSwipeActive && swipeState.direction === "right";
            const swipeAction = isSwipeActive
              ? resolveSwipeAction(swipeDx, swipeState.cardWidth)
              : "none";
            const CardTag = isNote ? "article" : "div";

            return (
              <CardTag
                key={task.id}
                tabIndex={0}
                data-task-card-id={task.id}
                data-row-span={!isCompletedTab ? effectiveLayout.rowSpan : undefined}
                onClick={(e) =>
                  handleCardSingleClick(e, task.id, canExpandSubtasks)
                }
                onContextMenu={(e) => openCardContextMenu(e, task.id)}
                onDoubleClick={(e) => {
                  deferredExpandRef.current?.cancel();
                  if (!isArranging && !isInteractiveTarget(e.target)) {
                    startInlineEdit(task);
                  }
                }}
                onKeyDown={(e) => {
                  if (
                    canArrangeCard &&
                    e.target === e.currentTarget &&
                    (e.key === "ArrowUp" ||
                      e.key === "ArrowLeft" ||
                      e.key === "ArrowDown" ||
                      e.key === "ArrowRight")
                  ) {
                    e.preventDefault();
                    e.stopPropagation();
                    const dir =
                      e.key === "ArrowUp" || e.key === "ArrowLeft"
                        ? "up"
                        : "down";
                    handleAdjacentReorder(task, dir, false);
                  }
                }}
                onPointerDown={(e) =>
                  handleCardPointerDown(e, task, canSwipeCard, canArrangeCard)
                }
                onPointerMove={(e) => handleCardPointerMove(e, task)}
                onPointerUp={(e) => handleCardPointerUpOrCancel(e, task)}
                onPointerCancel={(e) => handleCardPointerUpOrCancel(e, task)}
                onLostPointerCapture={(e) =>
                  handleCardPointerUpOrCancel(e, task)
                }
                style={{
                  minHeight:
                    !isCompletedTab && effectiveLayout.rowSpan === 2
                      ? "calc(var(--row-unit, 56px) * 2 + 6px)"
                      : undefined,
                  touchAction: canArrangeCard
                    ? "none"
                    : canSwipeCard
                      ? "pan-y"
                      : undefined,
                  animationDelay: shouldAnimate ? `${delayMs}ms` : undefined,
                }}
                className={`group relative flex flex-col rounded-xl focus-visible:outline-2 focus-visible:outline-ink focus-visible:outline-offset-1 ${colSpanClass} ${rowSpanClass} ${
                  canArrangeCard
                    ? "cursor-grab"
                    : canExpandSubtasks
                      ? "cursor-pointer"
                      : ""
                } ${
                  shouldAnimate ? "bento-item-in" : ""
                } ${isHighlighted ? "ring-2 ring-ink" : ""} ${
                  isBeingDragged
                    ? "opacity-45"
                    : task.completed
                      ? "opacity-75"
                      : ""
                }`}
              >
                {cardDropEdge === "before" && (
                  <div
                    aria-hidden="true"
                    className="pointer-events-none absolute -top-[4px] right-1 left-1 z-30 flex items-center"
                  >
                    <span className="h-2 w-2 rounded-full bg-ink" />
                    <span className="h-[2.5px] flex-1 bg-ink" />
                    <span className="h-2 w-2 rounded-full bg-ink" />
                  </div>
                )}
                {cardDropEdge === "after" && (
                  <div
                    aria-hidden="true"
                    className="pointer-events-none absolute right-1 -bottom-[4px] left-1 z-30 flex items-center"
                  >
                    <span className="h-2 w-2 rounded-full bg-ink" />
                    <span className="h-[2.5px] flex-1 bg-ink" />
                    <span className="h-2 w-2 rounded-full bg-ink" />
                  </div>
                )}
                <div
                  style={{
                    animationDelay:
                      canArrangeCard &&
                      !isFocusMode &&
                      !isResizingThisCard &&
                      !isBeingDragged
                        ? `-${hashTaskId(task.id) % 240}ms`
                        : undefined,
                  }}
                  className={`card-dimmable relative flex flex-1 flex-col rounded-xl ${
                    sharpCardId !== null && task.id !== sharpCardId
                      ? "card-dim"
                      : ""
                  } ${
                    isSwipeActive ? "overflow-hidden select-none" : ""
                  } ${
                    canArrangeCard
                      ? isFocusMode || isResizingThisCard || isBeingDragged
                        ? "bento-arrange-static"
                        : "bento-arrange-wiggle"
                      : ""
                  } ${
                    isResizingThisCard
                      ? "outline-2 outline-on-card -outline-offset-2"
                      : ""
                  }`}
                >
                  {isSwipeActive && (
                    <div
                      aria-hidden="true"
                      className={`absolute inset-0 flex items-center rounded-xl px-3 text-[11px] font-bold ${
                        isSwipingRight
                          ? swipeAction === "complete"
                            ? "justify-start bg-[#d9e3ac] text-on-card"
                            : "justify-start bg-[#1b2d22] text-[#d9e3ac]"
                          : swipeAction === "snooze-tomorrow"
                            ? "justify-end bg-[#f4d18c] text-on-card"
                            : "justify-end bg-[#2c2418] text-[#f4d18c]"
                      }`}
                    >
                      {isSwipingRight ? (
                        <span className="inline-flex items-center gap-1.5">
                          <svg
                            className="h-3.5 w-3.5 shrink-0"
                            viewBox="0 0 16 16"
                            fill="currentColor"
                          >
                            <path d="M6.2 12.2L2 8l1.4-1.4 2.8 2.8 6.4-6.4L14 4.4l-7.8 7.8z" />
                          </svg>
                          <span>Selesai</span>
                        </span>
                      ) : (
                        <span className="inline-flex items-center gap-1.5">
                          <span>Besok</span>
                          <svg
                            className="h-3.5 w-3.5 shrink-0"
                            viewBox="0 0 16 16"
                            fill="currentColor"
                          >
                            <path d="M8 1.5A6.5 6.5 0 1 0 14.5 8 6.51 6.51 0 0 0 8 1.5zm.75 3.25v3.08l2.2 1.32-.75 1.25L7.25 8.65V4.75h1.5z" />
                          </svg>
                        </span>
                      )}
                    </div>
                  )}

                  <div
                    style={{
                      backgroundColor: bgColor,
                      transform: isSwipeActive
                        ? `translate3d(${swipeDx}px, 0, 0)`
                        : undefined,
                    }}
                    className={`relative flex flex-1 flex-col rounded-xl text-on-card ${
                      isNote
                        ? "px-3 py-2"
                        : "gap-1.5 px-2.5 py-2"
                    } ${isHighlighted ? "bento-item-highlight" : ""} ${
                      isSwipeSnapping && !isFocusMode ? "swipe-card-snap" : ""
                    }`}
                  >
                    {isNote ? (
                      <>
                        <div
                          className={`mb-1 flex min-w-0 items-center gap-1.5 ${
                            isArranging && !isCompletedTab
                              ? "pr-9"
                              : isStarred
                                ? "pr-5"
                                : ""
                          }`}
                        >
                          <button
                              type="button"
                              tabIndex={isArranging ? -1 : undefined}
                              aria-disabled={isArranging || undefined}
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
                              className={`flex h-4 w-4 shrink-0 items-center justify-center rounded-full transition focus-visible:outline-2 focus-visible:outline-on-card ${
                                isArranging ? "pointer-events-none" : ""
                              }`}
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

                            <span className="fade-text text-[9.5px] font-bold uppercase tracking-wider text-on-card/75">
                              {projectLabel}
                            </span>

                            {totalSub > 0 &&
                              renderSubtaskProgressRing(
                                doneSub,
                                totalSub,
                                isSubtaskPromptActive
                              )}

                            {renderDueDatePill(task, dueBadge)}

                            {daysLeft !== null && (
                              <span
                                title={`Auto-hapus ${daysLeft} hari lagi`}
                                aria-label={`Auto-hapus ${daysLeft} hari lagi`}
                                className="inline-flex shrink-0 items-center gap-0.5 rounded-full bg-on-card/15 px-1.5 py-0.5 text-[8.5px] font-bold tabular-nums"
                              >
                                <svg
                                  className="h-2.5 w-2.5 shrink-0"
                                  viewBox="0 0 16 16"
                                  fill="currentColor"
                                  aria-hidden="true"
                                >
                                  <path d="M8 1.5A6.5 6.5 0 1 0 14.5 8 6.51 6.51 0 0 0 8 1.5zm.75 3.25v3.08l2.2 1.32-.75 1.25L7.25 8.65V4.75h1.5z" />
                                </svg>
                                <span>{daysLeft}h</span>
                              </span>
                            )}

                            {failedTaskIds.has(task.id) && (
                              <span
                                title="Gagal sinkron ke Google Tasks"
                                aria-label="Gagal sinkron ke Google Tasks"
                                className="inline-flex h-4 w-4 shrink-0 items-center justify-center rounded-full bg-[#991b1b] text-white"
                              >
                                <svg
                                  className="h-2.5 w-2.5 shrink-0"
                                  viewBox="0 0 16 16"
                                  fill="currentColor"
                                  aria-hidden="true"
                                >
                                  <path d="M8 1.5L1 14h14L8 1.5zm-.75 4.75h1.5v4h-1.5v-4zm0 5.25h1.5v1.5h-1.5v-1.5z" />
                                </svg>
                              </span>
                            )}
                        </div>

                        {renderCardActionOverlay(
                          task,
                          bgColor,
                          canDragCard,
                          isStarred
                        )}

                        {isEditingCard ? (
                          <div>
                            <label
                              htmlFor={`edit-note-${task.id}`}
                              className="sr-only"
                            >
                              Edit catatan {task.title}
                            </label>
                            <textarea
                              id={`edit-note-${task.id}`}
                              ref={editTextareaRef}
                              rows={3}
                              maxLength={
                                MAX_TITLE_LENGTH + 1 + MAX_NOTES_LENGTH
                              }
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
                                  void commitInlineEdit(task);
                                }
                              }}
                              onBlur={() => void commitInlineEdit(task)}
                              className="w-full resize-none select-text rounded-lg bg-on-card/12 px-2 py-1.5 text-[11.5px] leading-snug text-on-card outline-none focus-visible:ring-1 focus-visible:ring-on-card"
                            />
                          </div>
                        ) : (
                          <>
                            <h3
                              className={`font-display mb-0.5 text-[12.5px] font-semibold leading-snug text-on-card ${
                                task.completed ? "line-through" : ""
                              }`}
                            >
                              {task.title}
                            </h3>
                            <p
                              className={`whitespace-pre-line text-[11px] font-normal leading-snug text-on-card/90 ${
                                isArranging ? "select-none" : "select-text"
                              } ${task.completed ? "line-through opacity-75" : ""}`}
                            >
                              {isArranging
                                ? task.notes ?? ""
                                : renderLinkedText(task.notes ?? "")}
                            </p>
                          </>
                        )}
                        {renderSubtasks(task)}
                        {renderParentCompleteChip(task)}
                      </>
                    ) : (
                      <>
                        <div
                          className={`flex min-w-0 items-start gap-2 text-left ${
                            isArranging && !isCompletedTab
                              ? "pr-9"
                              : isStarred
                                ? "pr-5"
                                : ""
                          }`}
                        >
                          <button
                              type="button"
                              tabIndex={isArranging ? -1 : undefined}
                              aria-disabled={isArranging || undefined}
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
                              className={`mt-0.5 flex h-3.5 w-3.5 shrink-0 items-center justify-center rounded-full transition focus-visible:outline-2 focus-visible:outline-on-card ${
                                isArranging ? "pointer-events-none" : ""
                              }`}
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

                            {isEditingCard ? (
                              <div className="min-w-0 flex-1">
                                <label
                                  htmlFor={`edit-todo-${task.id}`}
                                  className="sr-only"
                                >
                                  Edit tugas {task.title}
                                </label>
                                <textarea
                                  id={`edit-todo-${task.id}`}
                                  ref={editTextareaRef}
                                  rows={3}
                                  maxLength={
                                    MAX_TITLE_LENGTH + 1 + MAX_NOTES_LENGTH
                                  }
                                  placeholder="Judul — Shift+Enter untuk keterangan"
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
                                      void commitInlineEdit(task);
                                    }
                                  }}
                                  onBlur={() => void commitInlineEdit(task)}
                                  className="w-full resize-none select-text rounded-lg bg-on-card/12 px-2 py-1.5 text-[11.5px] leading-snug text-on-card outline-none focus-visible:ring-1 focus-visible:ring-on-card"
                                />
                              </div>
                            ) : (
                              <div className="min-w-0 flex-1">
                                <span
                                  className={`font-display block text-[11.5px] font-semibold leading-tight text-on-card ${
                                    task.completed ? "line-through" : ""
                                  }`}
                                >
                                  {task.title}
                                </span>
                                {hasNotesText && (
                                  <p
                                    className={`mt-0.5 whitespace-pre-wrap break-words text-[10.5px] font-normal leading-snug text-on-card/80 ${
                                      expandedSubtaskIds.has(task.id)
                                        ? ""
                                        : "line-clamp-2"
                                    } ${
                                      isArranging ? "select-none" : "select-text"
                                    } ${
                                      task.completed
                                        ? "line-through opacity-75"
                                        : ""
                                    }`}
                                  >
                                    {isArranging
                                      ? task.notes ?? ""
                                      : renderLinkedText(task.notes ?? "")}
                                  </p>
                                )}
                              </div>
                            )}
                        </div>

                        {renderCardActionOverlay(
                          task,
                          bgColor,
                          canDragCard,
                          isStarred
                        )}

                        {renderSubtasks(task)}
                        {renderParentCompleteChip(task)}

                        <div
                          className={`mt-auto flex items-center justify-between gap-1 pl-5 ${
                            canArrangeCard ? "pr-5" : ""
                          }`}
                        >
                          <span className="fade-text text-[9px] font-bold uppercase tracking-wider text-on-card/75">
                            {projectLabel}
                          </span>
                          <div className="flex shrink-0 items-center gap-1">
                            {totalSub > 0 &&
                              renderSubtaskProgressRing(
                                doneSub,
                                totalSub,
                                isSubtaskPromptActive
                              )}
                            {renderDueDatePill(task, dueBadge)}
                            {daysLeft !== null && (
                              <span
                                title={`Auto-hapus ${daysLeft} hari lagi`}
                                aria-label={`Auto-hapus ${daysLeft} hari lagi`}
                                className="inline-flex shrink-0 items-center gap-0.5 rounded-full bg-on-card/15 px-1.5 py-0.5 text-[8.5px] font-bold tabular-nums"
                              >
                                <svg
                                  className="h-2.5 w-2.5 shrink-0"
                                  viewBox="0 0 16 16"
                                  fill="currentColor"
                                  aria-hidden="true"
                                >
                                  <path d="M8 1.5A6.5 6.5 0 1 0 14.5 8 6.51 6.51 0 0 0 8 1.5zm.75 3.25v3.08l2.2 1.32-.75 1.25L7.25 8.65V4.75h1.5z" />
                                </svg>
                                <span>{daysLeft}h</span>
                              </span>
                            )}
                            {failedTaskIds.has(task.id) && (
                              <span
                                title="Gagal sinkron ke Google Tasks"
                                aria-label="Gagal sinkron ke Google Tasks"
                                className="inline-flex h-4 w-4 shrink-0 items-center justify-center rounded-full bg-[#991b1b] text-white"
                              >
                                <svg
                                  className="h-2.5 w-2.5 shrink-0"
                                  viewBox="0 0 16 16"
                                  fill="currentColor"
                                  aria-hidden="true"
                                >
                                  <path d="M8 1.5L1 14h14L8 1.5zm-.75 4.75h1.5v4h-1.5v-4zm0 5.25h1.5v1.5h-1.5v-1.5z" />
                                </svg>
                              </span>
                            )}
                          </div>
                        </div>
                      </>
                    )}
                    {canArrangeCard &&
                      renderArrangeControls(
                        task,
                        effectiveLayout,
                        isResizingThisCard
                      )}
                  </div>
                </div>
              </CardTag>
            );
          })
        )}
        </div>
      </div>

      {contextMenu && contextTask && (
        <div
          ref={contextMenuRef}
          role="menu"
          aria-label={`Aksi untuk ${contextTask.title}`}
          onKeyDown={handleContextMenuKeyDown}
          style={{ left: `${contextMenu.x}px`, top: `${contextMenu.y}px` }}
          className={`fixed z-50 min-w-[168px] rounded-xl border border-hairline bg-popover p-1 text-xs text-ink ${
            !isFocusMode ? "popover-in" : ""
          }`}
        >
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              handleToggleTopLevel(contextTask);
              setContextMenu(null);
            }}
            className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left transition hover:bg-surface-hover focus-visible:outline-2 focus-visible:outline-ink"
          >
            <span className="flex h-4 w-4 shrink-0 items-center justify-center rounded-full bg-[#d9e3ac] text-on-card">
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
            className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left transition hover:bg-surface-hover focus-visible:outline-2 focus-visible:outline-ink"
          >
            <span className="flex h-4 w-4 shrink-0 items-center justify-center rounded-full bg-[#a7e3d6] text-on-card">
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
            className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left transition hover:bg-surface-hover focus-visible:outline-2 focus-visible:outline-ink"
          >
            <span className="flex h-4 w-4 shrink-0 items-center justify-center rounded-full bg-[#b7d4f6] text-on-card">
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
            className="my-1 border-y border-hairline py-1.5"
          >
            <div className="mb-1 px-2 text-[10px] font-semibold text-muted">
              Snooze
            </div>
            <div className="grid grid-cols-2 gap-1 px-1">
              {SNOOZE_OPTIONS.map((opt) => (
                <button
                  key={opt.choice}
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    void changeDueDate(
                      contextTask,
                      computeSnoozeDueDate(opt.choice),
                      () => onSnoozeTask(contextTask, opt.choice)
                    );
                    setContextMenu(null);
                  }}
                  className="rounded-lg bg-surface-hover/70 px-2 py-1 text-left text-[10.5px] font-medium text-ink transition hover:bg-surface-press focus-visible:outline-2 focus-visible:outline-ink"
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
            className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left transition hover:bg-surface-hover focus-visible:outline-2 focus-visible:outline-ink"
          >
            <span className="flex h-4 w-4 shrink-0 items-center justify-center rounded-full bg-[#f4d18c] text-on-card">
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
            className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left text-st-danger transition hover:bg-[#991b1b] hover:text-white focus-visible:outline-2 focus-visible:outline-ink"
          >
            <span className="flex h-4 w-4 shrink-0 items-center justify-center rounded-full bg-[#f3b9aa] text-on-card">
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

          {activeCategory !== "completed" && !contextTask.completed && (() => {
            const currentLayout = getEffectiveCardLayout(
              contextTask,
              activeCategory,
              cardLayouts
            );
            const hasCustomLayout = Boolean(
              cardLayouts?.[activeCategory]?.[contextTask.id]
            );
            return (
              <>
                <div
                  role="group"
                  aria-label="Ukuran kotak"
                  className="my-1 border-y border-hairline py-1.5"
                >
                  <div className="mb-1 flex items-center justify-between px-2">
                    <span className="text-[10px] font-semibold text-muted">
                      Ukuran Kotak
                    </span>
                    <button
                      type="button"
                      role="menuitem"
                      disabled={!hasCustomLayout}
                      onClick={() => {
                        onSetCardLayout?.(activeCategory, contextTask.id, null);
                        setContextMenu(null);
                      }}
                      className="rounded px-1.5 py-0.5 text-[9.5px] font-semibold text-muted transition hover:bg-surface-hover hover:text-ink focus-visible:outline-2 focus-visible:outline-ink disabled:opacity-45"
                    >
                      Reset
                    </button>
                  </div>
                  <div className="grid grid-cols-4 gap-1 px-1">
                    {CARD_LAYOUT_PRESETS.map((preset) => {
                      const isActivePreset =
                        currentLayout.colSpan === preset.colSpan &&
                        currentLayout.rowSpan === preset.rowSpan;
                      return (
                        <button
                          key={`${preset.colSpan}x${preset.rowSpan}`}
                          type="button"
                          role="menuitem"
                          aria-pressed={isActivePreset}
                          aria-label={`Ukuran ${SIZE_LABELS[`${preset.colSpan}x${preset.rowSpan}`]}`}
                          title={`Ukuran ${SIZE_LABELS[`${preset.colSpan}x${preset.rowSpan}`]}`}
                          onClick={() => {
                            onSetCardLayout?.(
                              activeCategory,
                              contextTask.id,
                              preset
                            );
                            setContextMenu(null);
                          }}
                          className={`flex h-8 items-center justify-center rounded-lg transition focus-visible:outline-2 focus-visible:outline-ink ${
                            isActivePreset
                              ? "bg-[#f4d18c] text-on-card"
                              : "bg-surface-hover/70 text-ink hover:bg-surface-press"
                          }`}
                        >
                          <CardSizeGlyph
                            colSpan={preset.colSpan}
                            rowSpan={preset.rowSpan}
                          />
                        </button>
                      );
                    })}
                  </div>
                </div>

                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setContextMenu(null);
                    onEnterArrangeMode?.();
                  }}
                  className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left transition hover:bg-surface-hover focus-visible:outline-2 focus-visible:outline-ink"
                >
                  <span className="flex h-4 w-4 shrink-0 items-center justify-center rounded-full bg-[#a7e3d6] text-on-card">
                    <svg
                      className="h-2.5 w-2.5"
                      viewBox="0 0 16 16"
                      fill="currentColor"
                      aria-hidden="true"
                    >
                      <path d="M2 2h5v5H2V2zm7 0h5v5H9V2zM2 9h5v5H2V9zm7 0h5v5H9V9z" />
                    </svg>
                  </span>
                  <span>Atur layout...</span>
                </button>
              </>
            );
          })()}
        </div>
      )}

      {datePicker && datePickerTask && (() => {
        const calendarCells = buildCalendarMonthGrid(
          datePicker.year,
          datePicker.monthIndex,
          today,
          datePickerTask.dueDate
        );
        return (
          <div
            ref={datePickerRef}
            role="dialog"
            aria-label={`Pilih tanggal untuk ${datePickerTask.title}`}
            style={{ left: `${datePicker.x}px`, top: `${datePicker.y}px` }}
            className={`fixed z-50 w-[232px] rounded-xl border border-hairline bg-popover p-2 text-ink ${
              !isFocusMode ? "datepicker-in" : ""
            }`}
          >
            <div className="mb-2 flex flex-wrap gap-1">
              {DATE_PICKER_CHIPS.map((chip) => (
                <button
                  key={chip.choice}
                  type="button"
                  onClick={() => {
                    const nextDue = computeSnoozeDueDate(chip.choice);
                    setDatePicker(null);
                    void changeDueDate(datePickerTask, nextDue, () =>
                      onSetTaskDueDate(datePickerTask, nextDue)
                    );
                  }}
                  className="rounded-full bg-surface-strong px-2 py-0.5 text-[10px] font-semibold text-ink transition hover:bg-surface-hover focus-visible:outline-2 focus-visible:outline-ink"
                >
                  {chip.label}
                </button>
              ))}
            </div>

            <div className="border-t border-hairline pt-2">
              <div className="mb-1.5 flex items-center justify-between gap-1">
                <button
                  type="button"
                  aria-label="Bulan sebelumnya"
                  title="Bulan sebelumnya"
                  onClick={() =>
                    setDatePicker((prev) =>
                      prev
                        ? {
                            ...prev,
                            ...shiftCalendarMonth(
                              prev.year,
                              prev.monthIndex,
                              -1
                            ),
                          }
                        : null
                    )
                  }
                  className="flex h-6 w-6 items-center justify-center rounded-lg bg-surface-strong text-ink transition hover:bg-surface-hover focus-visible:outline-2 focus-visible:outline-ink"
                >
                  <svg
                    className="h-3 w-3"
                    viewBox="0 0 16 16"
                    fill="currentColor"
                    aria-hidden="true"
                  >
                    <path d="M10.3 2.3L4.6 8l5.7 5.7 1.4-1.4L7.4 8l4.3-4.3-1.4-1.4z" />
                  </svg>
                </button>
                <span className="text-[11px] font-bold text-ink">
                  {formatMonthYearId(datePicker.year, datePicker.monthIndex)}
                </span>
                <button
                  type="button"
                  aria-label="Bulan berikutnya"
                  title="Bulan berikutnya"
                  onClick={() =>
                    setDatePicker((prev) =>
                      prev
                        ? {
                            ...prev,
                            ...shiftCalendarMonth(
                              prev.year,
                              prev.monthIndex,
                              1
                            ),
                          }
                        : null
                    )
                  }
                  className="flex h-6 w-6 items-center justify-center rounded-lg bg-surface-strong text-ink transition hover:bg-surface-hover focus-visible:outline-2 focus-visible:outline-ink"
                >
                  <svg
                    className="h-3 w-3"
                    viewBox="0 0 16 16"
                    fill="currentColor"
                    aria-hidden="true"
                  >
                    <path d="M5.7 2.3L11.4 8l-5.7 5.7-1.4-1.4L8.6 8 4.3 3.7l1.4-1.4z" />
                  </svg>
                </button>
              </div>

              <div className="mb-1 grid grid-cols-7 gap-0.5 text-center text-[9.5px] font-semibold text-muted">
                {CALENDAR_WEEKDAYS_ID.map((dayName) => (
                  <span key={dayName}>{dayName}</span>
                ))}
              </div>

              <div className="grid grid-cols-7 gap-0.5">
                {calendarCells.map((cell) => (
                  <button
                    key={cell.dateStr}
                    type="button"
                    aria-label={cell.dateStr}
                    aria-pressed={cell.isSelected}
                    onClick={() => {
                      setDatePicker(null);
                      void changeDueDate(datePickerTask, cell.dateStr, () =>
                        onSetTaskDueDate(datePickerTask, cell.dateStr)
                      );
                    }}
                    className={`flex h-6 items-center justify-center rounded-md text-[10.5px] tabular-nums transition focus-visible:outline-2 focus-visible:outline-ink ${
                      cell.isSelected
                        ? "bg-[#f4d18c] font-bold text-on-card"
                        : cell.inCurrentMonth
                          ? "text-ink hover:bg-surface-hover"
                          : "text-muted-2 hover:bg-surface-hover/60"
                    } ${
                      cell.isToday && !cell.isSelected
                        ? "ring-1 ring-st-warn"
                        : ""
                    }`}
                  >
                    {cell.day}
                  </button>
                ))}
              </div>
            </div>
          </div>
        );
      })()}

      {createCategoryPopover && (
        <div
          ref={createCategoryPopoverRef}
          role="dialog"
          aria-label="Buat kategori baru"
          style={{
            left: `${createCategoryPopover.x}px`,
            top: `${createCategoryPopover.y}px`,
          }}
          className={`fixed z-50 w-[220px] rounded-xl border border-hairline bg-popover p-2.5 text-xs text-ink ${
            !isFocusMode ? "popover-in" : ""
          }`}
        >
          <form
            onSubmit={(event) => {
              event.preventDefault();
              void submitCreateCategory();
            }}
            className="flex flex-col gap-2"
          >
            <label
              htmlFor="new-category-title-input"
              className="text-[11px] font-semibold text-body"
            >
              Kategori baru
            </label>
            <input
              ref={createCategoryInputRef}
              id="new-category-title-input"
              type="text"
              maxLength={MAX_PROJECT_TITLE_LENGTH}
              disabled={isCreatingCategory}
              value={newCategoryTitle}
              onChange={(event) => {
                setNewCategoryTitle(event.target.value);
                if (createCategoryError) {
                  setCreateCategoryError(null);
                }
              }}
              onKeyDown={(event) => {
                if (event.nativeEvent.isComposing) {
                  return;
                }
                if (event.key === "Enter") {
                  if (event.repeat) {
                    event.preventDefault();
                    return;
                  }
                  event.preventDefault();
                  event.stopPropagation();
                  void submitCreateCategory();
                }
              }}
              placeholder="Nama kategori..."
              className="w-full rounded-lg border border-hairline bg-surface px-2.5 py-1.5 text-xs text-ink placeholder:text-muted-2 focus:border-st-warn focus:outline-none disabled:cursor-not-allowed disabled:opacity-55"
            />
            {createCategoryError && (
              <p className="text-[10.5px] text-st-danger" role="alert">
                {createCategoryError}
              </p>
            )}
            <div className="flex items-center justify-end gap-1.5">
              <button
                type="button"
                disabled={isCreatingCategory}
                onClick={() => {
                  setCreateCategoryPopover(null);
                  setCreateCategoryError(null);
                }}
                className="rounded-lg bg-surface-strong px-2.5 py-1 text-[11px] font-medium text-body transition hover:bg-surface-hover hover:text-ink focus-visible:outline-2 focus-visible:outline-ink disabled:cursor-not-allowed disabled:opacity-45"
              >
                Batal
              </button>
              <button
                type="submit"
                disabled={isCreatingCategory}
                className="rounded-lg bg-[#f4d18c] px-2.5 py-1 text-[11px] font-bold text-on-card transition hover:bg-[#ecc474] focus-visible:outline-2 focus-visible:outline-ink disabled:cursor-not-allowed disabled:opacity-55"
              >
                {isCreatingCategory ? "Membuat..." : "Buat"}
              </button>
            </div>
          </form>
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
            className={`fixed z-50 flex w-[180px] flex-col gap-2 rounded-xl border border-hairline bg-popover p-2 ${
              !isFocusMode ? "popover-in" : ""
            }`}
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
                    className={`h-5 w-5 rounded-full transition hover:scale-110 focus-visible:outline-2 focus-visible:outline-ink disabled:cursor-not-allowed disabled:opacity-50 ${
                      isSelected ? "ring-2 ring-ink" : ""
                    }`}
                  />
                );
              })}
            </div>

            <div className="border-t border-hairline pt-1.5">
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
                  className="flex w-full items-center justify-center rounded-lg bg-[#991b1b] px-2 py-1 text-[11px] font-semibold text-white transition hover:bg-[#b91c1c] focus-visible:outline-2 focus-visible:outline-ink disabled:cursor-not-allowed disabled:opacity-50"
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
                  className="flex w-full items-center justify-center rounded-lg bg-surface-hover/80 px-2 py-1 text-[11px] font-medium text-st-danger transition hover:bg-[#991b1b] hover:text-white focus-visible:outline-2 focus-visible:outline-ink disabled:cursor-not-allowed disabled:opacity-45"
                >
                  Hapus kategori
                </button>
              )}
            </div>
          </div>
        );
      })()}

      {moveMenu && moveMenuTask && (() => {
        const isAllTab = activeCategory === "all";
        const moveMenuIdx = isAllTab
          ? visibleCards.findIndex((t) => t.id === moveMenuTask.id)
          : -1;
        const canMoveUp = isAllTab
          ? moveMenuIdx > 0
          : Boolean(
              computeAdjacentReorderTarget(visibleCards, moveMenuTask.id, "up")
            );
        const canMoveDown = isAllTab
          ? moveMenuIdx >= 0 && moveMenuIdx < visibleCards.length - 1
          : Boolean(
              computeAdjacentReorderTarget(
                visibleCards,
                moveMenuTask.id,
                "down"
              )
            );
        const otherProjects = projects.filter(
          (p) => p.id !== moveMenuTask.projectId
        );
        return (
          <div
            ref={moveMenuRef}
            role="menu"
            aria-label={`Pindah posisi atau kategori ${moveMenuTask.title}`}
            style={{ left: `${moveMenu.x}px`, top: `${moveMenu.y}px` }}
            className={`fixed z-50 max-h-[220px] w-[184px] overflow-y-auto rounded-xl border border-hairline bg-popover p-1 text-xs text-ink ${
              !isFocusMode ? "popover-in" : ""
            }`}
          >
            <button
              type="button"
              role="menuitem"
              disabled={!canMoveUp}
              onClick={() => {
                setMoveMenu(null);
                handleAdjacentReorder(moveMenuTask, "up", true);
              }}
              className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left transition hover:bg-surface-hover focus-visible:outline-2 focus-visible:outline-ink disabled:opacity-45"
            >
              <svg
                className="h-3 w-3 shrink-0"
                viewBox="0 0 16 16"
                fill="currentColor"
                aria-hidden="true"
              >
                <path d="M8 3l5 5H9.5v5h-3V8H3l5-5z" />
              </svg>
              <span>Geser naik</span>
            </button>

            <button
              type="button"
              role="menuitem"
              disabled={!canMoveDown}
              onClick={() => {
                setMoveMenu(null);
                handleAdjacentReorder(moveMenuTask, "down", true);
              }}
              className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1.5 text-left transition hover:bg-surface-hover focus-visible:outline-2 focus-visible:outline-ink disabled:opacity-45"
            >
              <svg
                className="h-3 w-3 shrink-0"
                viewBox="0 0 16 16"
                fill="currentColor"
                aria-hidden="true"
              >
                <path d="M8 13l-5-5h3.5V3h3v5H13l-5 5z" />
              </svg>
              <span>Geser turun</span>
            </button>

            {otherProjects.length > 0 && (
              <div className="mt-1 border-t border-hairline pt-1">
                <div className="px-2 py-0.5 text-[10px] font-semibold text-muted">
                  Pindah ke kategori
                </div>
                {otherProjects.map((project, idx) => {
                  const meta = projectMetaMap.get(project.id);
                  const swatch =
                    meta?.hex ??
                    COLOR_HEX[
                      resolveProjectColorId(project.id, projectColors, idx)
                    ];
                  return (
                    <button
                      key={project.id}
                      type="button"
                      role="menuitem"
                      onClick={() => {
                        setMoveMenu(null);
                        setIsStaggerActive(false);
                        void onMoveTask(moveMenuTask, project.id, null);
                      }}
                      className="flex w-full items-center gap-2 rounded-lg px-2.5 py-1 text-left text-[11px] transition hover:bg-surface-hover focus-visible:outline-2 focus-visible:outline-ink"
                    >
                      <span
                        className="h-2.5 w-2.5 shrink-0 rounded-full"
                        style={{ backgroundColor: swatch }}
                        aria-hidden="true"
                      />
                      <span className="truncate">{project.title}</span>
                    </button>
                  );
                })}
              </div>
            )}
          </div>
        );
      })()}

      {dragState && (() => {
        const draggedMeta = projectMetaMap.get(dragState.task.projectId);
        const swatchHex = draggedMeta?.hex ?? "#f4d18c";
        const previewLeft = Math.max(
          8,
          Math.min(dragState.clientX - 72, window.innerWidth - 190)
        );
        const previewTop = Math.max(
          8,
          Math.min(dragState.clientY - 18, window.innerHeight - 48)
        );
        return (
          <div
            aria-hidden="true"
            style={{
              transform: `translate3d(${previewLeft}px, ${previewTop}px, 0)`,
            }}
            className="pointer-events-none fixed top-0 left-0 z-50 flex max-w-[180px] items-center gap-1.5 rounded-xl border border-hairline bg-popover px-2.5 py-1.5 text-[11px] font-semibold text-ink"
          >
            <span
              className="h-2.5 w-2.5 shrink-0 rounded-full"
              style={{ backgroundColor: swatchHex }}
            />
            <span className="truncate">
              {dragState.target?.kind === "category"
                ? `Ke ${dragState.target.title}`
                : dragState.task.title}
            </span>
          </div>
        );
      })()}
    </div>
  );
}
