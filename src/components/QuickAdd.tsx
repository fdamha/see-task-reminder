import {
  useEffect,
  useRef,
  useState,
  type FormEvent,
  type KeyboardEvent,
  type RefObject,
} from "react";
import {
  getActiveHashAutocomplete,
  MAX_NOTES_LENGTH,
  MAX_TITLE_LENGTH,
  parseQuickAddFirstLine,
  PROJECT_COLOR_HEX,
  resolveProjectColorId,
  type ComposeMode,
} from "../lib/tauriApi";
import type { Project } from "../types";

export interface QuickAddSubmitOptions {
  starred?: boolean;
}

interface QuickAddProps {
  projects: Project[];
  projectColors: Record<string, string>;
  activeCategory: string;
  targetProjectId: string;
  mode: ComposeMode;
  text: string;
  closeOverlaysSignal?: number;
  onModeChange: (mode: ComposeMode) => void;
  onTextChange: (text: string) => void;
  onCycleTargetProject: () => void;
  onSubmitNote: (
    projectId: string,
    rawText: string,
    options?: QuickAddSubmitOptions
  ) => Promise<boolean>;
  onSubmitTodo: (
    projectId: string,
    rawText: string,
    dueDate?: string,
    options?: QuickAddSubmitOptions
  ) => Promise<boolean>;
  onAutocompleteOpenChange?: (isOpen: boolean) => void;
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
  closeOverlaysSignal = 0,
  onModeChange,
  onTextChange,
  onCycleTargetProject,
  onSubmitNote,
  onSubmitTodo,
  onAutocompleteOpenChange,
  inputRef,
  disabled = false,
}: QuickAddProps) {
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [dismissedDateKey, setDismissedDateKey] = useState<string | null>(null);
  const [dismissedCategoryKey, setDismissedCategoryKey] = useState<
    string | null
  >(null);
  const [dismissedStar, setDismissedStar] = useState(false);
  const [cursorPos, setCursorPos] = useState(0);
  const [dismissedHashKey, setDismissedHashKey] = useState<string | null>(null);
  const [highlightedIndex, setHighlightedIndex] = useState(0);
  const internalTextareaRef = useRef<HTMLTextAreaElement | null>(null);
  const textareaRef = inputRef ?? internalTextareaRef;
  const onAutocompleteOpenChangeRef = useRef(onAutocompleteOpenChange);
  onAutocompleteOpenChangeRef.current = onAutocompleteOpenChange;

  const firstLine = text.split(/\r?\n/, 1)[0] ?? "";
  const rawParsed = parseQuickAddFirstLine(firstLine, projects, {
    parseDate: mode === "todo",
  });
  const dateTokenKey = rawParsed.date
    ? `${rawParsed.date.rawToken.toLowerCase()}|${rawParsed.date.dueDate}`
    : null;
  const categoryTokenKey = rawParsed.category
    ? `${rawParsed.category.rawToken.toLowerCase()}|${rawParsed.category.project.id}`
    : null;
  const isDateDismissed =
    dateTokenKey !== null && dismissedDateKey === dateTokenKey;
  const isCategoryDismissed =
    categoryTokenKey !== null && dismissedCategoryKey === categoryTokenKey;
  const isStarDismissed = rawParsed.starred && dismissedStar;

  const parsed = parseQuickAddFirstLine(firstLine, projects, {
    parseDate: mode === "todo",
    dismissCategory: isCategoryDismissed,
    dismissDate: isDateDismissed,
    dismissStar: isStarDismissed,
  });

  const activeDateToken =
    parsed.date && !isDateDismissed ? parsed.date : null;
  const activeCategoryToken =
    parsed.category && !isCategoryDismissed ? parsed.category : null;
  const activeStarToken = parsed.starred && !isStarDismissed;

  useEffect(() => {
    if (dismissedDateKey !== null && dismissedDateKey !== dateTokenKey) {
      setDismissedDateKey(null);
    }
  }, [dismissedDateKey, dateTokenKey]);

  useEffect(() => {
    if (
      dismissedCategoryKey !== null &&
      dismissedCategoryKey !== categoryTokenKey
    ) {
      setDismissedCategoryKey(null);
    }
  }, [dismissedCategoryKey, categoryTokenKey]);

  useEffect(() => {
    if (dismissedStar && !rawParsed.starred) {
      setDismissedStar(false);
    }
  }, [dismissedStar, rawParsed.starred]);

  const hashAutocomplete = getActiveHashAutocomplete(text, cursorPos, projects);
  const currentHashKey = hashAutocomplete
    ? `${hashAutocomplete.start}:${hashAutocomplete.query}`
    : null;
  const isAutocompleteOpen = Boolean(
    hashAutocomplete &&
      hashAutocomplete.matches.length > 0 &&
      dismissedHashKey !== currentHashKey
  );
  const autocompleteMatches = isAutocompleteOpen
    ? hashAutocomplete?.matches ?? []
    : [];
  const safeHighlightIndex =
    autocompleteMatches.length > 0
      ? Math.min(highlightedIndex, autocompleteMatches.length - 1)
      : 0;

  useEffect(() => {
    if (dismissedHashKey !== null && dismissedHashKey !== currentHashKey) {
      setDismissedHashKey(null);
    }
  }, [dismissedHashKey, currentHashKey]);

  useEffect(() => {
    setHighlightedIndex(0);
  }, [currentHashKey]);

  useEffect(() => {
    if (closeOverlaysSignal > 0 && currentHashKey !== null) {
      setDismissedHashKey(currentHashKey);
    }
  }, [closeOverlaysSignal, currentHashKey]);

  useEffect(() => {
    onAutocompleteOpenChangeRef.current?.(isAutocompleteOpen);
  }, [isAutocompleteOpen]);

  useEffect(() => {
    return () => {
      onAutocompleteOpenChangeRef.current?.(false);
    };
  }, []);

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
  const effectiveProjectId =
    activeCategoryToken?.project.id ?? targetProject?.id ?? "";
  const targetHex = targetProject
    ? PROJECT_COLOR_HEX[
        resolveProjectColorId(targetProject.id, projectColors, targetIndex)
      ]
    : "#f4d18c";

  const activeCategoryHex = activeCategoryToken
    ? (() => {
        const idx = Math.max(
          0,
          projects.findIndex((p) => p.id === activeCategoryToken.project.id)
        );
        return PROJECT_COLOR_HEX[
          resolveProjectColorId(
            activeCategoryToken.project.id,
            projectColors,
            idx
          )
        ];
      })()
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
  }, [text, textareaRef]);

  const selectAutocompleteProject = (project: Project) => {
    if (!hashAutocomplete) {
      return;
    }
    const compactTag = project.title.trim().replace(/\s+/g, "");
    const before = text.slice(0, hashAutocomplete.start);
    const after = text.slice(hashAutocomplete.end);
    const needsSpace = after.length === 0 || !/^\s/.test(after);
    const insertion = `#${compactTag}${needsSpace ? " " : ""}`;
    const nextText = `${before}${insertion}${after}`;
    const nextCursor = before.length + insertion.length;

    onTextChange(nextText);
    setCursorPos(nextCursor);
    setDismissedCategoryKey(null);
    setDismissedHashKey(null);

    window.requestAnimationFrame(() => {
      const el = textareaRef.current;
      if (el) {
        el.focus();
        el.setSelectionRange(nextCursor, nextCursor);
        resizeTextarea(el);
      }
    });
  };

  const submitEntry = async () => {
    const trimmed = text.trim();
    if (!trimmed || !effectiveProjectId || isSubmitting) {
      return;
    }

    const lines = text.split(/\r?\n/);
    const rest = lines.slice(1).join("\n");
    const cleanedFirstLine = parsed.cleanTitle;
    const cleanedRaw =
      rest.length > 0 ? `${cleanedFirstLine}\n${rest}` : cleanedFirstLine;
    const submitOptions: QuickAddSubmitOptions = activeStarToken
      ? { starred: true }
      : {};

    setIsSubmitting(true);
    try {
      let saved = false;
      if (mode === "note") {
        saved = await onSubmitNote(effectiveProjectId, cleanedRaw, submitOptions);
      } else {
        saved = await onSubmitTodo(
          effectiveProjectId,
          cleanedRaw,
          activeDateToken?.dueDate,
          submitOptions
        );
      }
      if (saved) {
        onTextChange("");
        setCursorPos(0);
        setDismissedDateKey(null);
        setDismissedCategoryKey(null);
        setDismissedStar(false);
        setDismissedHashKey(null);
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
    if (isAutocompleteOpen && autocompleteMatches.length > 0) {
      if (event.key === "ArrowDown") {
        event.preventDefault();
        setHighlightedIndex((prev) => (prev + 1) % autocompleteMatches.length);
        return;
      }
      if (event.key === "ArrowUp") {
        event.preventDefault();
        setHighlightedIndex(
          (prev) =>
            (prev - 1 + autocompleteMatches.length) % autocompleteMatches.length
        );
        return;
      }
      if (
        (event.key === "Enter" && !event.shiftKey) ||
        event.key === "Tab"
      ) {
        event.preventDefault();
        const chosen = autocompleteMatches[safeHighlightIndex];
        if (chosen) {
          selectAutocompleteProject(chosen);
        }
        return;
      }
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        if (currentHashKey !== null) {
          setDismissedHashKey(currentHashKey);
        }
        return;
      }
    }

    if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      void submitEntry();
    }
  };

  const hasAnyChip = Boolean(
    (showTargetPill && targetProject && !activeCategoryToken) ||
      activeCategoryToken ||
      activeDateToken ||
      activeStarToken
  );

  return (
    <form
      onSubmit={handleSubmit}
      className="relative shrink-0 space-y-1 rounded-xl bg-[#202226] p-1"
      aria-label="Tambah catatan atau tugas cepat"
    >
      {isAutocompleteOpen && autocompleteMatches.length > 0 && (
        <div
          role="listbox"
          aria-label="Pilih kategori"
          className="absolute right-0 bottom-full left-0 z-30 mb-1 max-h-36 overflow-y-auto rounded-xl border border-white/12 bg-[#202226] p-1"
        >
          {autocompleteMatches.map((project, idx) => {
            const origIdx = Math.max(
              0,
              projects.findIndex((p) => p.id === project.id)
            );
            const dotHex =
              PROJECT_COLOR_HEX[
                resolveProjectColorId(project.id, projectColors, origIdx)
              ];
            const isHighlighted = idx === safeHighlightIndex;
            return (
              <button
                key={project.id}
                type="button"
                role="option"
                aria-selected={isHighlighted}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => selectAutocompleteProject(project)}
                className={`flex w-full items-center gap-2 rounded-lg px-2 py-1 text-left text-[11px] font-semibold transition focus-visible:outline-2 focus-visible:outline-[#ecece8] ${
                  isHighlighted
                    ? "bg-[#2e3138] text-white"
                    : "text-[#ecece8] hover:bg-white/8"
                }`}
              >
                <span
                  className="h-2 w-2 shrink-0 rounded-full"
                  style={{ backgroundColor: dotHex }}
                  aria-hidden="true"
                />
                <span className="truncate">{project.title}</span>
              </button>
            );
          })}
        </div>
      )}

      {hasAnyChip && (
        <div className="flex items-center justify-between gap-1.5 px-1">
          <div className="flex min-w-0 flex-wrap items-center gap-1">
            {showTargetPill && targetProject && !activeCategoryToken && (
              <button
                type="button"
                onClick={onCycleTargetProject}
                disabled={isDisabled}
                title="Klik untuk ganti project tujuan"
                aria-label={`Target proyek ${targetProject.title}. Klik untuk ganti`}
                style={{ backgroundColor: targetHex }}
                className="inline-flex max-w-[140px] items-center gap-1 rounded-full px-2 py-0.5 text-[10px] font-bold text-[#1e1f22] transition hover:opacity-90 focus-visible:outline-2 focus-visible:outline-[#ecece8] disabled:opacity-50"
              >
                <span className="fade-text">+ {targetProject.title}</span>
              </button>
            )}
            {activeCategoryToken && (
              <button
                type="button"
                onClick={() => setDismissedCategoryKey(categoryTokenKey)}
                disabled={isDisabled}
                title="Klik untuk membatalkan token kategori"
                aria-label={`Batalkan kategori ${activeCategoryToken.project.title}`}
                style={{ backgroundColor: activeCategoryHex }}
                className="inline-flex max-w-[140px] shrink-0 items-center gap-1 rounded-full px-2 py-0.5 text-[10px] font-bold text-[#1e1f22] transition hover:opacity-90 focus-visible:outline-2 focus-visible:outline-[#ecece8] disabled:opacity-50"
              >
                <span className="fade-text">
                  #{activeCategoryToken.project.title}
                </span>
                <svg
                  className="h-2.5 w-2.5 shrink-0"
                  viewBox="0 0 16 16"
                  fill="currentColor"
                  aria-hidden="true"
                >
                  <path d="M4.2 2.8L8 6.6l3.8-3.8 1.4 1.4L9.4 8l3.8 3.8-1.4 1.4L8 9.4l-3.8 3.8-1.4-1.4L6.6 8 2.8 4.2l1.4-1.4z" />
                </svg>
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
                <svg
                  className="h-2.5 w-2.5 shrink-0"
                  viewBox="0 0 16 16"
                  fill="currentColor"
                  aria-hidden="true"
                >
                  <path d="M4.2 2.8L8 6.6l3.8-3.8 1.4 1.4L9.4 8l3.8 3.8-1.4 1.4L8 9.4l-3.8 3.8-1.4-1.4L6.6 8 2.8 4.2l1.4-1.4z" />
                </svg>
              </button>
            )}
            {activeStarToken && (
              <button
                type="button"
                onClick={() => setDismissedStar(true)}
                disabled={isDisabled}
                title="Klik untuk membatalkan tanda bintang"
                aria-label="Batalkan bintang Fokus hari ini"
                className="inline-flex shrink-0 items-center gap-1 rounded-full bg-[#f4d18c] px-2 py-0.5 text-[10px] font-bold text-[#1e1f22] transition hover:opacity-90 focus-visible:outline-2 focus-visible:outline-[#ecece8] disabled:opacity-50"
              >
                <svg
                  className="h-2.5 w-2.5 shrink-0"
                  viewBox="0 0 16 16"
                  fill="currentColor"
                  aria-hidden="true"
                >
                  <path d="M8 1.3l2.06 4.18 4.61.67-3.34 3.25.79 4.6L8 11.83 3.88 14l.79-4.6L1.33 6.15l4.61-.67L8 1.3z" />
                </svg>
                <span>Fokus</span>
                <svg
                  className="h-2.5 w-2.5 shrink-0"
                  viewBox="0 0 16 16"
                  fill="currentColor"
                  aria-hidden="true"
                >
                  <path d="M4.2 2.8L8 6.6l3.8-3.8 1.4 1.4L9.4 8l3.8 3.8-1.4 1.4L8 9.4l-3.8 3.8-1.4-1.4L6.6 8 2.8 4.2l1.4-1.4z" />
                </svg>
              </button>
            )}
          </div>
          {!activeDateToken &&
            !activeCategoryToken &&
            !activeStarToken &&
            showTargetPill && (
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
            setCursorPos(e.target.selectionStart ?? e.target.value.length);
            resizeTextarea(e.target);
          }}
          onClick={(e) => {
            setCursorPos(e.currentTarget.selectionStart ?? text.length);
          }}
          onKeyUp={(e) => {
            setCursorPos(e.currentTarget.selectionStart ?? text.length);
          }}
          onKeyDown={handleKeyDown}
          placeholder={
            mode === "note"
              ? "Catatan · #kategori · ! bintang"
              : "To-Do · #kategori · besok · !"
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
