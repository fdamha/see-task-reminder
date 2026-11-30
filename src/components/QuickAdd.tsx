import {
  useEffect,
  useRef,
  useState,
  type FormEvent,
  type KeyboardEvent,
  type RefObject,
} from "react";
import {
  MAX_NOTES_LENGTH,
  MAX_TITLE_LENGTH,
  parseTodoDateToken,
  PROJECT_COLOR_HEX,
  resolveProjectColorId,
  type ComposeMode,
} from "../lib/tauriApi";
import type { Project } from "../types";

interface QuickAddProps {
  projects: Project[];
  projectColors: Record<string, string>;
  activeCategory: string;
  targetProjectId: string;
  mode: ComposeMode;
  text: string;
  onModeChange: (mode: ComposeMode) => void;
  onTextChange: (text: string) => void;
  onCycleTargetProject: () => void;
  onSubmitNote: (projectId: string, rawText: string) => Promise<boolean>;
  onSubmitTodo: (
    projectId: string,
    rawText: string,
    dueDate?: string
  ) => Promise<boolean>;
  inputRef?: RefObject<HTMLTextAreaElement | null>;
  disabled?: boolean;
}

export function QuickAdd({
  projects,
  projectColors,
  activeCategory,
  targetProjectId,
  mode,
  text,
  onModeChange,
  onTextChange,
  onCycleTargetProject,
  onSubmitNote,
  onSubmitTodo,
  inputRef,
  disabled = false,
}: QuickAddProps) {
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [dismissedDateKey, setDismissedDateKey] = useState<string | null>(null);
  const internalTextareaRef = useRef<HTMLTextAreaElement | null>(null);
  const textareaRef = inputRef ?? internalTextareaRef;

  const firstLine = text.split(/\r?\n/, 1)[0] ?? "";
  const parsedDate = mode === "todo" ? parseTodoDateToken(firstLine) : null;
  const dateTokenKey = parsedDate
    ? `${parsedDate.rawToken.toLowerCase()}|${parsedDate.dueDate}`
    : null;
  const activeDateToken =
    parsedDate && dismissedDateKey !== dateTokenKey ? parsedDate : null;

  useEffect(() => {
    if (dismissedDateKey !== null && dismissedDateKey !== dateTokenKey) {
      setDismissedDateKey(null);
    }
  }, [dismissedDateKey, dateTokenKey]);

  const isGlobalTab =
    activeCategory === "all" || activeCategory === "completed";
  const showTargetPill = isGlobalTab && projects.length > 0;

  const targetIndex = isGlobalTab
    ? Math.max(
        0,
        projects.findIndex((p) => p.id === targetProjectId)
      )
    : Math.max(
        0,
        projects.findIndex((p) => p.id === activeCategory)
      );
  const targetProject = projects[targetIndex] ?? projects[0] ?? null;
  const effectiveProjectId = targetProject?.id ?? "";
  const targetHex = targetProject
    ? PROJECT_COLOR_HEX[
        resolveProjectColorId(targetProject.id, projectColors, targetIndex)
      ]
    : "#f4d18c";

  const isDisabled = disabled || isSubmitting || projects.length === 0;
  const canSubmit =
    !isDisabled && text.trim().length > 0 && effectiveProjectId.length > 0;

  const resizeTextarea = (el: HTMLTextAreaElement | null) => {
    if (!el) {
      return;
    }
    el.style.height = "auto";
    el.style.height = `${Math.min(el.scrollHeight, 72)}px`;
  };

  useEffect(() => {
    const el = textareaRef.current;
    if (!el) {
      return;
    }
    if (text.length === 0) {
      el.style.height = "28px";
    } else {
      resizeTextarea(el);
    }
  }, [text]);

  const submitEntry = async () => {
    const trimmed = text.trim();
    if (!trimmed || !effectiveProjectId || isSubmitting) {
      return;
    }

    setIsSubmitting(true);
    try {
      let saved = false;
      if (mode === "note") {
        saved = await onSubmitNote(effectiveProjectId, trimmed);
      } else if (activeDateToken) {
        const lines = text.split(/\r?\n/);
        const rest = lines.slice(1).join("\n");
        const cleanedRaw =
          rest.length > 0
            ? `${activeDateToken.cleanTitle}\n${rest}`
            : activeDateToken.cleanTitle;
        saved = await onSubmitTodo(
          effectiveProjectId,
          cleanedRaw,
          activeDateToken.dueDate
        );
      } else {
        saved = await onSubmitTodo(effectiveProjectId, trimmed);
      }
      if (saved) {
        onTextChange("");
        setDismissedDateKey(null);
        if (textareaRef.current) {
          textareaRef.current.style.height = "28px";
        }
      }
    } finally {
      setIsSubmitting(false);
    }
  };

  const handleSubmit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    void submitEntry();
  };

  const handleKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      void submitEntry();
    }
  };

  return (
    <form
      onSubmit={handleSubmit}
      className="shrink-0 space-y-1 rounded-xl bg-[#202226] p-1"
      aria-label="Tambah catatan atau tugas cepat"
    >
      {((showTargetPill && targetProject) || activeDateToken) && (
        <div className="flex items-center justify-between gap-1.5 px-1">
          <div className="flex min-w-0 items-center gap-1.5">
            {showTargetPill && targetProject && (
              <button
                type="button"
                onClick={onCycleTargetProject}
                disabled={isDisabled}
                title="Klik untuk ganti project tujuan"
                aria-label={`Target proyek ${targetProject.title}. Klik untuk ganti`}
                style={{ backgroundColor: targetHex }}
                className="inline-flex max-w-[140px] items-center gap-1 rounded-full px-2 py-0.5 text-[10px] font-bold text-[#1e1f22] transition hover:opacity-90 focus-visible:outline-2 focus-visible:outline-[#ecece8] disabled:opacity-50"
              >
                <span className="truncate">+ {targetProject.title}</span>
              </button>
            )}
            {activeDateToken && (
              <button
                type="button"
                onClick={() => setDismissedDateKey(dateTokenKey)}
                disabled={isDisabled}
                title="Klik untuk membatalkan token tanggal"
                aria-label={`Batalkan tanggal ${activeDateToken.label}`}
                className="inline-flex shrink-0 items-center gap-1 rounded-full bg-[#d9e3ac] px-2 py-0.5 text-[10px] font-bold text-[#1e1f22] transition hover:opacity-90 focus-visible:outline-2 focus-visible:outline-[#ecece8] disabled:opacity-50"
              >
                <span>{activeDateToken.label}</span>
                <span aria-hidden="true">×</span>
              </button>
            )}
          </div>
          {!activeDateToken && showTargetPill && (
            <span className="shrink-0 text-[9.5px] text-[#9ea3ae]">
              Shift+Enter baris baru
            </span>
          )}
        </div>
      )}

      <div className="flex items-end gap-1.5">
        <button
          type="button"
          onClick={() => onModeChange(mode === "note" ? "todo" : "note")}
          disabled={isDisabled}
          title={
            mode === "note"
              ? "Mode Catatan (klik untuk ganti ke To-Do)"
              : "Mode To-Do (klik untuk ganti ke Catatan)"
          }
          aria-label={
            mode === "note"
              ? "Mode Catatan. Klik untuk ganti ke To-Do"
              : "Mode To-Do. Klik untuk ganti ke Catatan"
          }
          aria-pressed={mode === "note"}
          style={{
            backgroundColor: mode === "note" ? "#f4d18c" : "#d9e3ac",
          }}
          className="flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-[#1e1f22] transition hover:opacity-90 active:scale-95 focus-visible:outline-2 focus-visible:outline-[#ecece8] disabled:opacity-50"
        >
          {mode === "note" ? (
            <svg
              className="h-3.5 w-3.5"
              viewBox="0 0 16 16"
              fill="currentColor"
              aria-hidden="true"
            >
              <path d="M3 1h7l3 3v11H3V1zm6.5 1.5V5H12L9.5 2.5zM5 7v1.5h6V7H5zm0 3v1.5h4V10H5z" />
            </svg>
          ) : (
            <svg
              className="h-3.5 w-3.5"
              viewBox="0 0 16 16"
              fill="currentColor"
              aria-hidden="true"
            >
              <path d="M8 1a7 7 0 1 0 0 14A7 7 0 0 0 8 1zm3.4 5.2L7.2 10.4 4.6 7.8l1.1-1.1 1.5 1.5 3.1-3.1 1.1 1.1z" />
            </svg>
          )}
        </button>

        <label htmlFor="quick-add-input" className="sr-only">
          {mode === "note"
            ? "Tulis catatan baru"
            : "Tulis tugas baru (baris 2 dan seterusnya menjadi subtask)"}
        </label>
        <textarea
          id="quick-add-input"
          ref={textareaRef}
          rows={1}
          maxLength={
            mode === "note"
              ? MAX_TITLE_LENGTH + 1 + MAX_NOTES_LENGTH
              : MAX_NOTES_LENGTH
          }
          value={text}
          onChange={(e) => {
            onTextChange(e.target.value);
            resizeTextarea(e.target);
          }}
          onKeyDown={handleKeyDown}
          placeholder={
            mode === "note"
              ? "Catatan (Enter kirim, Shift+Enter baris baru)..."
              : "To-Do (Enter kirim, Shift+Enter baris 2+ jadi subtask)..."
          }
          disabled={isDisabled}
          className="min-h-[28px] max-h-[72px] flex-1 resize-none select-text rounded-lg bg-[#16171a] px-2.5 py-1 text-xs leading-snug font-normal text-[#ecece8] placeholder:text-[#9ea3ae] outline-none focus-visible:outline-2 focus-visible:outline-[#ecece8] disabled:opacity-50"
        />

        <button
          type="submit"
          disabled={!canSubmit}
          aria-label={mode === "note" ? "Tambah catatan" : "Tambah tugas"}
          title="Tambah ke grid (Enter)"
          className="flex h-7 w-7 shrink-0 items-center justify-center rounded-full bg-[#ecece8] text-[#16171a] transition hover:bg-white active:scale-95 focus-visible:outline-2 focus-visible:outline-[#ecece8] disabled:bg-[#2e3138] disabled:text-[#7c818d]"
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
      </div>
    </form>
  );
}
