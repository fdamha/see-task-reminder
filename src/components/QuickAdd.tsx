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
        disabled={disabled || isSubmitting || projects.length === 0}
        className="min-w-0 flex-1 rounded-md border border-[#636E7B] bg-[#1B1F24] px-2.5 py-1.5 text-sm text-[#E6EDF3] placeholder:text-[#9AA4B2] focus:border-[#4EA8DE] disabled:opacity-50"
      />

      <label htmlFor="quick-add-project" className="sr-only">
        Pilih proyek
      </label>
      <select
        id="quick-add-project"
        value={effectiveProjectId}
        onChange={(e) => onSelectProject(e.target.value)}
        disabled={disabled || isSubmitting || projects.length === 0}
        className="max-w-[116px] shrink-0 truncate rounded-md border border-[#636E7B] bg-[#1B1F24] px-2 py-1.5 text-xs text-[#E6EDF3] focus:border-[#4EA8DE] disabled:opacity-50"
      >
        {projects.map((project) => (
          <option key={project.id} value={project.id}>
            {project.title}
          </option>
        ))}
      </select>
    </form>
  );
}
