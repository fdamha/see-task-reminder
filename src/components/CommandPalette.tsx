import { useEffect, useMemo, useRef, useState } from "react";
import {
  filterPaletteActions,
  filterTasksForPalette,
  parseCommandPaletteQuery,
  PROJECT_COLOR_HEX,
  resolveProjectColorId,
} from "../lib/tauriApi";
import type { Project, TaskItem } from "../types";

export interface PaletteActionItem {
  id: string;
  label: string;
  hint?: string;
  keywords?: string;
  colorHex?: string;
  onExecute: () => void;
}

interface CommandPaletteProps {
  isOpen: boolean;
  isFocusMode: boolean;
  projects: Project[];
  projectColors: Record<string, string>;
  tasks: TaskItem[];
  actions: PaletteActionItem[];
  onClose: () => void;
  onSelectTask: (task: TaskItem) => void;
}

export function CommandPalette({
  isOpen,
  isFocusMode,
  projects,
  projectColors,
  tasks,
  actions,
  onClose,
  onSelectTask,
}: CommandPaletteProps) {
  const [rawQuery, setRawQuery] = useState("");
  const [selectedIndex, setSelectedIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);
  const listRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!isOpen) {
      setRawQuery("");
      setSelectedIndex(0);
      return;
    }
    const frame = window.requestAnimationFrame(() => {
      inputRef.current?.focus();
    });
    return () => window.cancelAnimationFrame(frame);
  }, [isOpen]);

  const projectMeta = useMemo(() => {
    const map = new Map<string, { title: string; hex: string }>();
    projects.forEach((project, idx) => {
      const colorId = resolveProjectColorId(project.id, projectColors, idx);
      map.set(project.id, {
        title: project.title,
        hex: PROJECT_COLOR_HEX[colorId],
      });
    });
    return map;
  }, [projects, projectColors]);

  const parsed = useMemo(() => parseCommandPaletteQuery(rawQuery), [rawQuery]);

  const matchedTasks = useMemo(
    () =>
      parsed.mode === "tasks" ? filterTasksForPalette(tasks, parsed.query) : [],
    [parsed.mode, parsed.query, tasks]
  );

  const matchedActions = useMemo(
    () =>
      parsed.mode === "actions"
        ? filterPaletteActions(actions, parsed.query)
        : [],
    [actions, parsed.mode, parsed.query]
  );

  const itemCount =
    parsed.mode === "tasks" ? matchedTasks.length : matchedActions.length;

  useEffect(() => {
    setSelectedIndex(0);
  }, [rawQuery, isOpen]);

  useEffect(() => {
    if (!isOpen || itemCount === 0) {
      return;
    }
    const activeBtn = listRef.current?.querySelector<HTMLElement>(
      `[data-palette-idx="${selectedIndex}"]`
    );
    activeBtn?.scrollIntoView({ block: "nearest" });
  }, [isOpen, itemCount, selectedIndex]);

  if (!isOpen) {
    return null;
  }

  const executeSelected = () => {
    if (itemCount === 0) {
      return;
    }
    const clampedIdx = Math.min(selectedIndex, itemCount - 1);
    if (parsed.mode === "tasks") {
      const target = matchedTasks[clampedIdx];
      if (target) {
        onClose();
        onSelectTask(target);
      }
      return;
    }
    const action = matchedActions[clampedIdx];
    if (action) {
      onClose();
      action.onExecute();
    }
  };

  const handleInputKeyDown = (event: React.KeyboardEvent<HTMLInputElement>) => {
    if (event.nativeEvent.isComposing) {
      return;
    }
    if (event.key === "ArrowDown") {
      event.preventDefault();
      if (itemCount > 0) {
        setSelectedIndex((prev) => (prev + 1) % itemCount);
      }
      return;
    }
    if (event.key === "ArrowUp") {
      event.preventDefault();
      if (itemCount > 0) {
        setSelectedIndex((prev) => (prev - 1 + itemCount) % itemCount);
      }
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      executeSelected();
    }
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Command palette"
      onClick={(event) => {
        if (event.target === event.currentTarget) {
          onClose();
        }
      }}
      className="absolute inset-0 z-50 flex items-start justify-center rounded-[24px] bg-scrim p-2.5 pt-9"
    >
      <div
        className={`flex max-h-[82%] w-full flex-col overflow-hidden rounded-2xl border border-hairline bg-popover text-ink ${
          !isFocusMode ? "palette-in" : ""
        }`}
      >
        <div className="flex items-center gap-2 border-b border-hairline px-2.5 py-2">
          <svg
            className="h-3.5 w-3.5 shrink-0 text-muted"
            viewBox="0 0 16 16"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.75"
            strokeLinecap="round"
            aria-hidden="true"
          >
            <circle cx="7" cy="7" r="4.5" />
            <path d="M10.5 10.5L14 14" />
          </svg>
          <label htmlFor="command-palette-input" className="sr-only">
            Cari tugas atau jalankan aksi dengan awalan tanda lebih besar
          </label>
          <input
            id="command-palette-input"
            ref={inputRef}
            type="text"
            value={rawQuery}
            onChange={(e) => setRawQuery(e.target.value)}
            onKeyDown={handleInputKeyDown}
            placeholder="Cari tugas atau ketik > untuk aksi..."
            className="min-w-0 flex-1 select-text bg-transparent text-xs text-ink placeholder:text-muted-2 outline-none"
          />
          <button
            type="button"
            onClick={onClose}
            aria-label="Tutup command palette"
            className="rounded-md bg-surface-strong px-1.5 py-0.5 text-[9.5px] font-semibold text-muted transition hover:bg-surface-hover hover:text-ink focus-visible:outline-2 focus-visible:outline-ink"
          >
            Esc
          </button>
        </div>

        <div
          ref={listRef}
          role="listbox"
          aria-label={
            parsed.mode === "tasks" ? "Hasil pencarian tugas" : "Daftar aksi"
          }
          className="bento-scroll flex-1 overflow-y-auto p-1.5"
        >
          {itemCount === 0 ? (
            <div className="px-2.5 py-5 text-center text-[11px] text-muted">
              {parsed.mode === "tasks"
                ? "Tidak ada tugas yang cocok."
                : "Tidak ada aksi yang cocok."}
            </div>
          ) : parsed.mode === "tasks" ? (
            <div className="flex flex-col gap-0.5">
              {matchedTasks.map((task, idx) => {
                const isSelected = idx === selectedIndex;
                const meta = projectMeta.get(task.projectId);
                const notesPreview = task.notes?.trim();
                return (
                  <button
                    key={task.id}
                    type="button"
                    role="option"
                    aria-selected={isSelected}
                    data-palette-idx={idx}
                    onMouseEnter={() => setSelectedIndex(idx)}
                    onClick={() => {
                      onClose();
                      onSelectTask(task);
                    }}
                    className={`flex w-full items-start gap-2 rounded-xl px-2.5 py-1.5 text-left transition focus-visible:outline-2 focus-visible:outline-ink ${
                      isSelected ? "bg-surface-hover" : "hover:bg-surface-strong"
                    }`}
                  >
                    <span
                      className="mt-1 h-2 w-2 shrink-0 rounded-full"
                      style={{ backgroundColor: meta?.hex ?? "#f4d18c" }}
                      aria-hidden="true"
                    />
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-1.5">
                        <span
                          title={task.title}
                          className={`fade-text text-[11.5px] font-semibold text-ink ${
                            task.completed ? "line-through opacity-75" : ""
                          }`}
                        >
                          {task.title}
                        </span>
                        <span className="max-w-[96px] shrink-0 fade-text text-[9.5px] font-medium text-muted">
                          {task.completed
                            ? "Selesai"
                            : (meta?.title ?? "Tugas")}
                        </span>
                      </div>
                      {notesPreview && (
                        <p className="mt-0.5 truncate text-[10px] text-muted">
                          {notesPreview}
                        </p>
                      )}
                    </div>
                  </button>
                );
              })}
            </div>
          ) : (
            <div className="flex flex-col gap-0.5">
              {matchedActions.map((action, idx) => {
                const isSelected = idx === selectedIndex;
                return (
                  <button
                    key={action.id}
                    type="button"
                    role="option"
                    aria-selected={isSelected}
                    data-palette-idx={idx}
                    onMouseEnter={() => setSelectedIndex(idx)}
                    onClick={() => {
                      onClose();
                      action.onExecute();
                    }}
                    className={`flex w-full items-center justify-between gap-2 rounded-xl px-2.5 py-1.5 text-left transition focus-visible:outline-2 focus-visible:outline-ink ${
                      isSelected ? "bg-surface-hover" : "hover:bg-surface-strong"
                    }`}
                  >
                    <div className="flex min-w-0 flex-1 items-center gap-2">
                      {action.colorHex && (
                        <span
                          className="h-2 w-2 shrink-0 rounded-full"
                          style={{ backgroundColor: action.colorHex }}
                          aria-hidden="true"
                        />
                      )}
                      <span className="text-[11.5px] font-medium leading-snug text-ink">
                        {action.label}
                      </span>
                    </div>
                    {action.hint && (
                      <span className="shrink-0 text-[9.5px] text-muted">
                        {action.hint}
                      </span>
                    )}
                  </button>
                );
              })}
            </div>
          )}
        </div>

        <div className="flex items-center justify-between border-t border-hairline px-2.5 py-1.5 text-[9.5px] text-muted">
          <span>
            {parsed.mode === "tasks"
              ? "Ketik > untuk mode aksi"
              : "Mode aksi aktif"}
          </span>
          <span>Panah · Enter</span>
        </div>
      </div>
    </div>
  );
}
