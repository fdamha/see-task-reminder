import { Fragment, useEffect, useRef, useState } from "react";
import { Check, ChevronDown, ChevronRight, FileText, Trash2 } from "lucide-react";
import { getLocalDateString } from "../lib/tauriApi";
import type { Project, TaskItem } from "../types";

interface ProjectListProps {
  projects: Project[];
  tasks: TaskItem[];
  expandedProjects: Record<string, boolean>;
  projectColors: Record<string, string>;
  recentAddedTaskId?: string | null;
  onToggleProject: (projectId: string) => void;
  onSetProjectColor: (projectId: string, color: string | null) => void;
  onCompleteTask: (taskId: string) => void | Promise<void>;
  onRequestDeleteTask: (task: TaskItem) => void;
}

interface ColorPreset {
  id: string;
  label: string;
  cardClass: string;
  dotColor: string;
}

const PROJECT_COLOR_PRESETS: readonly ColorPreset[] = [
  {
    id: "default",
    label: "Netral",
    cardClass: "border-white/[0.1] bg-white/[0.04]",
    dotColor: "#9AA4B2",
  },
  {
    id: "blue",
    label: "Biru",
    cardClass: "border-[#4EA8DE]/[0.3] bg-[#4EA8DE]/[0.1]",
    dotColor: "#4EA8DE",
  },
  {
    id: "sage",
    label: "Hijau",
    cardClass: "border-[#3FB950]/[0.3] bg-[#3FB950]/[0.1]",
    dotColor: "#3FB950",
  },
  {
    id: "amber",
    label: "Amber",
    cardClass: "border-[#F59E0B]/[0.3] bg-[#F59E0B]/[0.1]",
    dotColor: "#F59E0B",
  },
  {
    id: "coral",
    label: "Koral",
    cardClass: "border-[#F87171]/[0.3] bg-[#F87171]/[0.1]",
    dotColor: "#F87171",
  },
  {
    id: "plum",
    label: "Ungu",
    cardClass: "border-[#A78BFA]/[0.3] bg-[#A78BFA]/[0.1]",
    dotColor: "#A78BFA",
  },
  {
    id: "teal",
    label: "Teal",
    cardClass: "border-[#2DD4BF]/[0.3] bg-[#2DD4BF]/[0.1]",
    dotColor: "#2DD4BF",
  },
];

function resolveColorPreset(colorKey: string | undefined): ColorPreset {
  return (
    PROJECT_COLOR_PRESETS.find((preset) => preset.id === colorKey) ??
    PROJECT_COLOR_PRESETS[0]
  );
}

const COMPLETE_STRIKE_MS = 850;
const COMPLETE_EXIT_MS = 200;
const TRASH_EXIT_MS = 180;

function prefersReducedMotion(): boolean {
  return (
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches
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

  if (urgency === "overdue") {
    return { label: `Terlambat, ${formatted}`, urgency };
  }
  return { label: formatted, urgency };
}

function sortTasksByDueDate(list: TaskItem[], today: string): TaskItem[] {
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

export function ProjectList({
  projects,
  tasks,
  expandedProjects,
  projectColors,
  recentAddedTaskId = null,
  onToggleProject,
  onSetProjectColor,
  onCompleteTask,
  onRequestDeleteTask,
}: ProjectListProps) {
  const [expandedNotes, setExpandedNotes] = useState<Record<string, boolean>>({});
  const [completingIds, setCompletingIds] = useState<Record<string, boolean>>({});
  const [exitingCompleteIds, setExitingCompleteIds] = useState<
    Record<string, boolean>
  >({});
  const [trashingIds, setTrashingIds] = useState<Record<string, boolean>>({});
  const [openPaletteProjectId, setOpenPaletteProjectId] = useState<string | null>(
    null
  );
  const completeTimersRef = useRef<Map<string, number>>(new Map());
  const trashTimersRef = useRef<Map<string, { timerId: number; task: TaskItem }>>(
    new Map()
  );
  const onCompleteRef = useRef(onCompleteTask);
  onCompleteRef.current = onCompleteTask;
  const onRequestDeleteRef = useRef(onRequestDeleteTask);
  onRequestDeleteRef.current = onRequestDeleteTask;
  const activePaletteRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    const completeTimers = completeTimersRef.current;
    const trashTimers = trashTimersRef.current;
    return () => {
      completeTimers.forEach((timerId, taskId) => {
        window.clearTimeout(timerId);
        void onCompleteRef.current(taskId);
      });
      completeTimers.clear();
      trashTimers.forEach(({ timerId, task }) => {
        window.clearTimeout(timerId);
        onRequestDeleteRef.current(task);
      });
      trashTimers.clear();
    };
  }, []);

  useEffect(() => {
    if (!openPaletteProjectId) {
      return;
    }

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setOpenPaletteProjectId(null);
      }
    };

    const handlePointerDown = (event: PointerEvent) => {
      const target = event.target;
      if (
        target instanceof Node &&
        activePaletteRef.current &&
        !activePaletteRef.current.contains(target)
      ) {
        setOpenPaletteProjectId(null);
      }
    };

    window.addEventListener("keydown", handleKeyDown);
    document.addEventListener("pointerdown", handlePointerDown);
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
      document.removeEventListener("pointerdown", handlePointerDown);
    };
  }, [openPaletteProjectId]);

  const today = getLocalDateString(0);
  const tomorrow = getLocalDateString(1);

  const handleCheckTask = (taskId: string) => {
    if (completingIds[taskId] || trashingIds[taskId]) {
      return;
    }

    const finalizeComplete = () => {
      void Promise.resolve(onCompleteRef.current(taskId)).finally(() => {
        setCompletingIds((prev) => {
          if (!prev[taskId]) {
            return prev;
          }
          const next = { ...prev };
          delete next[taskId];
          return next;
        });
        setExitingCompleteIds((prev) => {
          if (!prev[taskId]) {
            return prev;
          }
          const next = { ...prev };
          delete next[taskId];
          return next;
        });
      });
    };

    setCompletingIds((prev) => ({ ...prev, [taskId]: true }));
    const strikeTimerId = window.setTimeout(() => {
      if (prefersReducedMotion()) {
        completeTimersRef.current.delete(taskId);
        finalizeComplete();
        return;
      }
      setExitingCompleteIds((prev) => ({ ...prev, [taskId]: true }));
      const exitTimerId = window.setTimeout(() => {
        completeTimersRef.current.delete(taskId);
        finalizeComplete();
      }, COMPLETE_EXIT_MS);
      completeTimersRef.current.set(taskId, exitTimerId);
    }, COMPLETE_STRIKE_MS);

    completeTimersRef.current.set(taskId, strikeTimerId);
  };

  const handleTrashTask = (task: TaskItem) => {
    if (completingIds[task.id] || trashingIds[task.id]) {
      return;
    }

    if (prefersReducedMotion()) {
      onRequestDeleteRef.current(task);
      return;
    }

    setTrashingIds((prev) => ({ ...prev, [task.id]: true }));
    const timerId = window.setTimeout(() => {
      trashTimersRef.current.delete(task.id);
      setTrashingIds((prev) => {
        if (!prev[task.id]) {
          return prev;
        }
        const next = { ...prev };
        delete next[task.id];
        return next;
      });
      onRequestDeleteRef.current(task);
    }, TRASH_EXIT_MS);

    trashTimersRef.current.set(task.id, { timerId, task });
  };

  const toggleNotes = (taskId: string) => {
    setExpandedNotes((prev) => ({ ...prev, [taskId]: !prev[taskId] }));
  };

  if (projects.length === 0) {
    return (
      <div className="rounded-xl border border-white/[0.1] bg-white/[0.04] px-3 py-4 text-xs text-[#B1BAC4]">
        Belum ada daftar proyek. Klik Refresh di atas untuk memuat ulang data.
      </div>
    );
  }

  const renderTaskRow = (task: TaskItem, isSubtask: boolean) => {
    const isCompleting = Boolean(completingIds[task.id]);
    const isExitingComplete = Boolean(exitingCompleteIds[task.id]);
    const isTrashing = Boolean(trashingIds[task.id]);
    const isRecentAdded = recentAddedTaskId === task.id;
    const isBusy = isCompleting || isTrashing;
    const hasNotes = Boolean(task.notes && task.notes.trim().length > 0);
    const notesOpen = Boolean(expandedNotes[task.id]);
    const badge = formatDueBadge(task.dueDate, today, tomorrow);
    const motionClass = isTrashing
      ? "task-trash-exit"
      : isExitingComplete
        ? "task-exit"
        : isRecentAdded
          ? "task-enter"
          : "";

    return (
      <li
        key={task.id}
        className={`group rounded-md transition-colors hover:bg-white/[0.06] ${motionClass} ${
          isSubtask ? "ml-5 border-l border-white/[0.12] pl-2.5" : ""
        }`}
      >
        <div className="flex items-start gap-2 px-1.5 py-1.5">
          <input
            type="checkbox"
            checked={isCompleting}
            onChange={() => handleCheckTask(task.id)}
            disabled={isBusy}
            aria-label={`Tandai selesai: ${task.title}`}
            className="mt-0.5 h-4 w-4 shrink-0 rounded border-white/30 bg-black/30 accent-[#4EA8DE]"
          />

          <div className="min-w-0 flex-1">
            {hasNotes ? (
              <button
                type="button"
                onClick={() => toggleNotes(task.id)}
                aria-expanded={notesOpen}
                className="w-full text-left"
              >
                <span
                  className={`block text-[13px] leading-snug ${
                    isCompleting
                      ? "text-[#B1BAC4] line-through"
                      : "text-[#E6EDF3]"
                  }`}
                >
                  {task.title}
                </span>
              </button>
            ) : (
              <span
                className={`block text-[13px] leading-snug ${
                  isCompleting ? "text-[#B1BAC4] line-through" : "text-[#E6EDF3]"
                }`}
              >
                {task.title}
              </span>
            )}

            {(badge || hasNotes) && (
              <div className="mt-1 flex flex-wrap items-center gap-2 text-[11px]">
                {badge && (
                  <span
                    className={
                      badge.urgency === "overdue"
                        ? "font-medium text-[#FCA5A5]"
                        : badge.urgency === "today"
                          ? "font-medium text-[#7CC4EE]"
                          : "text-[#B1BAC4]"
                    }
                  >
                    {badge.label}
                  </span>
                )}
                {hasNotes && (
                  <button
                    type="button"
                    onClick={() => toggleNotes(task.id)}
                    aria-expanded={notesOpen}
                    aria-label={
                      notesOpen
                        ? `Sembunyikan catatan: ${task.title}`
                        : `Lihat catatan: ${task.title}`
                    }
                    className="inline-flex items-center gap-1 rounded px-1 py-0.5 text-[#B1BAC4] transition-colors hover:bg-white/[0.08] hover:text-[#E6EDF3]"
                  >
                    <FileText size={11} aria-hidden="true" className="shrink-0" />
                    <span>{notesOpen ? "Tutup catatan" : "Catatan"}</span>
                  </button>
                )}
              </div>
            )}

            {hasNotes && notesOpen && (
              <p className="mt-1.5 whitespace-pre-line rounded-md border border-white/[0.1] bg-black/25 px-2 py-1.5 text-xs leading-relaxed text-[#B1BAC4]">
                {task.notes}
              </p>
            )}
          </div>

          <button
            type="button"
            onClick={() => handleTrashTask(task)}
            disabled={isBusy}
            aria-label={`Hapus tugas ${task.title}`}
            title="Hapus tugas"
            className="mt-0.5 inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-md text-[#B1BAC4] opacity-0 transition-opacity hover:bg-red-500/15 hover:text-[#FCA5A5] active:bg-red-500/25 group-hover:opacity-100 group-focus-within:opacity-100 focus-visible:opacity-100 disabled:opacity-40"
          >
            <Trash2 size={13} aria-hidden="true" />
          </button>
        </div>
      </li>
    );
  };

  return (
    <div className="space-y-2.5">
      {projects.map((project) => {
        const isExpanded = expandedProjects[project.id] ?? true;
        const preset = resolveColorPreset(projectColors[project.id]);
        const isPaletteOpen = openPaletteProjectId === project.id;
        const activeTasks = tasks.filter(
          (t) => t.projectId === project.id && !t.completed
        );
        const activeIds = new Set(activeTasks.map((t) => t.id));

        const subtasksByParent = new Map<string, TaskItem[]>();
        const topLevelTasks: TaskItem[] = [];

        for (const task of activeTasks) {
          if (task.parentId && activeIds.has(task.parentId)) {
            const list = subtasksByParent.get(task.parentId) ?? [];
            list.push(task);
            subtasksByParent.set(task.parentId, list);
          } else {
            topLevelTasks.push(task);
          }
        }

        const sortedTopLevel = sortTasksByDueDate(topLevelTasks, today);

        return (
          <section
            key={project.id}
            aria-label={project.title}
            className={`rounded-xl border p-2 transition-colors ${preset.cardClass}`}
          >
            <div
              ref={isPaletteOpen ? activePaletteRef : undefined}
              className="relative flex items-center justify-between gap-1.5"
            >
              <button
                type="button"
                onClick={() => onToggleProject(project.id)}
                aria-expanded={isExpanded}
                className="flex min-w-0 flex-1 items-center gap-1.5 rounded-md px-1 py-1 text-left transition-colors hover:bg-white/[0.06] active:bg-white/[0.1]"
              >
                {isExpanded ? (
                  <ChevronDown
                    size={14}
                    aria-hidden="true"
                    className="shrink-0 text-[#B1BAC4]"
                  />
                ) : (
                  <ChevronRight
                    size={14}
                    aria-hidden="true"
                    className="shrink-0 text-[#B1BAC4]"
                  />
                )}
                <span className="truncate text-xs font-semibold text-[#E6EDF3]">
                  {project.title}
                </span>
              </button>

              <div className="flex shrink-0 items-center gap-1.5 pr-1">
                <button
                  type="button"
                  onClick={() =>
                    setOpenPaletteProjectId((prev) =>
                      prev === project.id ? null : project.id
                    )
                  }
                  aria-label={`Ubah warna proyek ${project.title}`}
                  aria-expanded={isPaletteOpen}
                  aria-haspopup="dialog"
                  title="Ubah warna project"
                  className="inline-flex h-6 w-6 items-center justify-center rounded-md border border-transparent transition-colors hover:border-white/[0.16] hover:bg-white/[0.08] active:bg-white/[0.14]"
                >
                  <span
                    aria-hidden="true"
                    className="h-2.5 w-2.5 rounded-full ring-1 ring-white/30"
                    style={{ backgroundColor: preset.dotColor }}
                  />
                </button>

                <span className="min-w-[1.25rem] text-right text-xs tabular-nums text-[#B1BAC4]">
                  {activeTasks.length}
                </span>
              </div>

              {isPaletteOpen && (
                <div
                  role="dialog"
                  aria-label={`Pilih warna untuk ${project.title}`}
                  className="absolute right-0 top-full z-20 mt-1.5 flex items-center gap-1.5 rounded-lg border border-white/[0.16] bg-[#161A22] p-2 shadow-lg"
                >
                  {PROJECT_COLOR_PRESETS.map((option) => {
                    const isSelected = option.id === preset.id;
                    return (
                      <button
                        key={option.id}
                        type="button"
                        onClick={() => {
                          onSetProjectColor(
                            project.id,
                            option.id === "default" ? null : option.id
                          );
                          setOpenPaletteProjectId(null);
                        }}
                        aria-label={`Warna ${option.label}`}
                        aria-pressed={isSelected}
                        title={option.label}
                        className={`inline-flex h-6 w-6 items-center justify-center rounded-full transition-transform hover:scale-110 active:scale-95 ${
                          isSelected
                            ? "ring-2 ring-[#E6EDF3] ring-offset-1 ring-offset-[#161A22]"
                            : "ring-1 ring-white/25"
                        }`}
                        style={{ backgroundColor: option.dotColor }}
                      >
                        {isSelected && (
                          <Check
                            size={12}
                            strokeWidth={2.75}
                            aria-hidden="true"
                            className="text-[#12151B]"
                          />
                        )}
                      </button>
                    );
                  })}
                </div>
              )}
            </div>

            {isExpanded && (
              <div className="mt-1">
                {sortedTopLevel.length === 0 ? (
                  <p className="px-2 py-1.5 text-xs text-[#B1BAC4]">
                    Semua tugas di proyek ini sudah selesai.
                  </p>
                ) : (
                  <ul className="space-y-0.5">
                    {sortedTopLevel.map((task) => {
                      const children = sortTasksByDueDate(
                        subtasksByParent.get(task.id) ?? [],
                        today
                      );
                      return (
                        <Fragment key={task.id}>
                          {renderTaskRow(task, false)}
                          {children.map((sub) => renderTaskRow(sub, true))}
                        </Fragment>
                      );
                    })}
                  </ul>
                )}
              </div>
            )}
          </section>
        );
      })}
    </div>
  );
}
