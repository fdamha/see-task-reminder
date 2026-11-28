import { useState, type FormEvent } from "react";
import { Plus } from "lucide-react";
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
  const canSubmit = !isDisabled && title.trim().length > 0 && effectiveProjectId.length > 0;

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
      className="flex items-center gap-1.5"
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
        className="min-w-0 flex-1 rounded-md border border-white/[0.14] bg-white/[0.06] px-2.5 py-1.5 text-sm text-[#E6EDF3] placeholder:text-[#B1BAC4] transition-colors focus:border-[#4EA8DE] disabled:opacity-50"
      />

      <label htmlFor="quick-add-project" className="sr-only">
        Pilih proyek
      </label>
      <select
        id="quick-add-project"
        value={effectiveProjectId}
        onChange={(e) => onSelectProject(e.target.value)}
        disabled={isDisabled}
        className="max-w-[104px] shrink-0 truncate rounded-md border border-white/[0.14] bg-white/[0.06] px-2 py-1.5 text-xs text-[#E6EDF3] transition-colors focus:border-[#4EA8DE] disabled:opacity-50"
      >
        {projects.map((project) => (
          <option
            key={project.id}
            value={project.id}
            className="bg-[#181C22] text-[#E6EDF3]"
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
        className="inline-flex h-[34px] w-[34px] shrink-0 items-center justify-center rounded-md border border-[#4EA8DE]/70 bg-[#4EA8DE]/20 text-[#E6EDF3] transition-colors hover:border-[#4EA8DE] hover:bg-[#4EA8DE]/30 active:bg-[#4EA8DE]/40 disabled:border-white/[0.1] disabled:bg-white/[0.04] disabled:text-[#B1BAC4]/60"
      >
        <Plus size={15} aria-hidden="true" />
      </button>
    </form>
  );
}
