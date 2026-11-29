import { useState, type FormEvent } from "react";
import type { Project } from "../types";

interface QuickAddProps {
  projects: Project[];
  selectedProjectId: string;
  onSelectProject: (projectId: string) => void;
  onAddTask: (projectId: string, title: string) => Promise<boolean>;
  disabled?: boolean;
}

export function QuickAdd({
  projects,
  selectedProjectId,
  onSelectProject,
  onAddTask,
  disabled = false,
}: QuickAddProps) {
  const [title, setTitle] = useState("");
  const [isSubmitting, setIsSubmitting] = useState(false);

  const effectiveProjectId =
    projects.find((p) => p.id === selectedProjectId)?.id ??
    projects[0]?.id ??
    "";

  const isDisabled = disabled || isSubmitting || projects.length === 0;
  const canSubmit =
    !isDisabled && title.trim().length > 0 && effectiveProjectId.length > 0;

  const handleSubmit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const trimmed = title.trim();
    if (!trimmed || !effectiveProjectId || isSubmitting) {
      return;
    }

    setIsSubmitting(true);
    try {
      const saved = await onAddTask(effectiveProjectId, trimmed);
      if (saved) {
        setTitle("");
      }
    } finally {
      setIsSubmitting(false);
    }
  };

  return (
    <form
      onSubmit={handleSubmit}
      className="flex shrink-0 items-center gap-1.5 rounded-xl bg-[#202226] p-1"
      aria-label="Tambah tugas cepat"
    >
      <label htmlFor="quick-add-input" className="sr-only">
        Judul tugas baru untuk hari ini
      </label>
      <input
        id="quick-add-input"
        type="text"
        value={title}
        onChange={(e) => setTitle(e.target.value)}
        placeholder="Tambah tugas hari ini..."
        disabled={isDisabled}
        className="min-w-0 flex-1 rounded-lg bg-[#16171a] px-2.5 py-1.5 text-xs text-[#ecece8] placeholder:text-[#9ea3ae] transition focus-visible:outline-2 focus-visible:outline-[#ecece8] disabled:opacity-50"
      />

      <label htmlFor="quick-add-project" className="sr-only">
        Pilih proyek
      </label>
      <select
        id="quick-add-project"
        value={effectiveProjectId}
        onChange={(e) => onSelectProject(e.target.value)}
        disabled={isDisabled}
        className="max-w-[96px] shrink-0 truncate rounded-lg bg-[#16171a] px-2 py-1.5 text-[11px] font-medium text-[#ecece8] transition focus-visible:outline-2 focus-visible:outline-[#ecece8] disabled:opacity-50"
      >
        {projects.map((project) => (
          <option
            key={project.id}
            value={project.id}
            className="bg-[#202226] text-[#ecece8]"
          >
            {project.title}
          </option>
        ))}
      </select>

      <button
        type="submit"
        disabled={!canSubmit}
        aria-label="Tambah tugas"
        title="Tambah tugas hari ini (Enter)"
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
    </form>
  );
}
