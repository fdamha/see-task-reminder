import { Fragment, useEffect, useRef, useState } from "react";
import { getLocalDateString } from "../lib/tauriApi";
import type { Project, TaskItem } from "../types";

interface ProjectListProps {
  projects: Project[];
  tasks: TaskItem[];
  expandedProjects: Record<string, boolean>;
  onToggleProject: (projectId: string) => void;
  onCompleteTask: (taskId: string) => void | Promise<void>;
}

const COMPLETE_FEEDBACK_MS = 950;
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
  onToggleProject,
  onCompleteTask,
}: ProjectListProps) {
  const [expandedNotes, setExpandedNotes] = useState<Record<string, boolean>>({});
  const [completingIds, setCompletingIds] = useState<Record<string, boolean>>({});
  const timersRef = useRef<Map<string, number>>(new Map());
  const onCompleteRef = useRef(onCompleteTask);
  onCompleteRef.current = onCompleteTask;

  useEffect(() => {
    const timers = timersRef.current;
    return () => {
      timers.forEach((timerId, taskId) => {
        window.clearTimeout(timerId);
        void onCompleteRef.current(taskId);
      });
      timers.clear();
    };
  }, []);

  const today = getLocalDateString(0);
  const tomorrow = getLocalDateString(1);

  const handleCheckTask = (taskId: string) => {
    if (completingIds[taskId]) {
      return;
    }

    setCompletingIds((prev) => ({ ...prev, [taskId]: true }));
    const timerId = window.setTimeout(() => {
      timersRef.current.delete(taskId);
      void Promise.resolve(onCompleteRef.current(taskId)).finally(() => {
        setCompletingIds((prev) => {
          if (!prev[taskId]) {
            return prev;
          }
          const next = { ...prev };
          delete next[taskId];
          return next;
        });
      });
    }, COMPLETE_FEEDBACK_MS);

    timersRef.current.set(taskId, timerId);
  };

  const toggleNotes = (taskId: string) => {
    setExpandedNotes((prev) => ({ ...prev, [taskId]: !prev[taskId] }));
  };

  if (projects.length === 0) {
    return (
      <div className="rounded-md border border-[#2D333B] bg-[#1B1F24] px-3 py-4 text-xs text-[#9AA4B2]">
        Belum ada daftar proyek. Klik Refresh di atas untuk memuat ulang data.
      </div>
    );
  }

  const renderTaskRow = (task: TaskItem, isSubtask: boolean) => {
    const isCompleting = Boolean(completingIds[task.id]);
    const hasNotes = Boolean(task.notes && task.notes.trim().length > 0);
    const notesOpen = Boolean(expandedNotes[task.id]);
    const badge = formatDueBadge(task.dueDate, today, tomorrow);

    return (
      <li
        key={task.id}
        className={`rounded-md transition-colors hover:bg-[#1B1F24] ${
          isSubtask ? "ml-5 border-l border-[#2D333B] pl-2.5" : ""
        }`}
      >
        <div className="flex items-start gap-2 px-1.5 py-1.5">
          <input
            type="checkbox"
            checked={isCompleting}
            onChange={() => handleCheckTask(task.id)}
            disabled={isCompleting}
            aria-label={`Tandai selesai: ${task.title}`}
            className="mt-0.5 h-4 w-4 shrink-0 rounded border-[#636E7B] bg-[#121417] accent-[#4EA8DE]"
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
                      ? "text-[#9AA4B2] line-through"
                      : "text-[#E6EDF3]"
                  }`}
                >
                  {task.title}
                </span>
              </button>
            ) : (
              <span
                className={`block text-[13px] leading-snug ${
                  isCompleting ? "text-[#9AA4B2] line-through" : "text-[#E6EDF3]"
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
                        ? "font-medium text-[#F87171]"
                        : badge.urgency === "today"
                          ? "font-medium text-[#4EA8DE]"
                          : "text-[#9AA4B2]"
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
                    className="text-[#9AA4B2] underline decoration-[#636E7B] underline-offset-2 hover:text-[#E6EDF3]"
                  >
                    {notesOpen ? "Sembunyikan catatan" : "Catatan"}
                  </button>
                )}
              </div>
            )}

            {hasNotes && notesOpen && (
              <p className="mt-1.5 whitespace-pre-line rounded border border-[#2D333B] bg-[#121417] px-2 py-1.5 text-xs leading-relaxed text-[#9AA4B2]">
                {task.notes}
              </p>
            )}
          </div>
        </div>
      </li>
    );
  };

  return (
    <div className="space-y-2.5">
      {projects.map((project) => {
        const isExpanded = expandedProjects[project.id] ?? true;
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
            className="border-b border-[#2D333B] pb-2 last:border-b-0"
          >
            <button
              type="button"
              onClick={() => onToggleProject(project.id)}
              aria-expanded={isExpanded}
              className="flex w-full items-center justify-between gap-2 rounded px-1 py-1 text-left transition-colors hover:bg-[#1B1F24] active:bg-[#232931]"
            >
              <span className="flex min-w-0 items-center gap-1.5">
                <svg
                  aria-hidden="true"
                  viewBox="0 0 16 16"
                  className={`h-3.5 w-3.5 shrink-0 text-[#9AA4B2] transition-transform ${
                    isExpanded ? "rotate-90" : ""
                  }`}
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="1.75"
                  strokeLinecap="round"
                  strokeLinejoin="round"
                >
                  <path d="M6 3.5L10.5 8L6 12.5" />
                </svg>
                <span className="truncate text-xs font-semibold text-[#E6EDF3]">
                  {project.title}
                </span>
              </span>
              <span className="shrink-0 text-xs tabular-nums text-[#9AA4B2]">
                {activeTasks.length}
              </span>
            </button>

            {isExpanded && (
              <div className="mt-1">
                {sortedTopLevel.length === 0 ? (
                  <p className="px-2 py-1.5 text-xs text-[#9AA4B2]">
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
