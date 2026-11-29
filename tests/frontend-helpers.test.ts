import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  countActiveTasks,
  countOverdueAndTodayTasks,
  shouldPauseAutoClose,
  transitionMorphPhase,
} from "../src/lib/tauriApi.ts";
import type { TaskItem } from "../src/types.ts";

function makeTask(overrides: Partial<TaskItem> = {}): TaskItem {
  return {
    id: "t-1",
    projectId: "p-1",
    title: "Tugas uji",
    notes: null,
    dueDate: null,
    parentId: null,
    completed: false,
    ...overrides,
  };
}

describe("countActiveTasks", () => {
  it("counts all incomplete tasks regardless of due date or notes", () => {
    const tasks: TaskItem[] = [
      makeTask({ id: "todo-due", dueDate: "2026-11-28" }),
      makeTask({ id: "note-no-due", notes: "Catatan penting", dueDate: null }),
      makeTask({ id: "future", dueDate: "2026-12-05" }),
      makeTask({ id: "done-1", completed: true }),
      makeTask({ id: "done-2", notes: "Selesai", completed: true }),
    ];

    assert.equal(countActiveTasks(tasks), 3);
    assert.equal(countActiveTasks([]), 0);
  });
});

describe("countOverdueAndTodayTasks", () => {
  it("counts active overdue and today tasks only", () => {
    const today = "2026-11-28";
    const tasks: TaskItem[] = [
      makeTask({ id: "overdue", dueDate: "2026-11-27" }),
      makeTask({ id: "today", dueDate: "2026-11-28" }),
      makeTask({ id: "today-iso", dueDate: "2026-11-28T00:00:00.000Z" }),
      makeTask({ id: "future", dueDate: "2026-11-29" }),
      makeTask({ id: "no-date", dueDate: null }),
      makeTask({ id: "completed-overdue", dueDate: "2026-11-20", completed: true }),
      makeTask({ id: "invalid-date", dueDate: "2026-11" }),
    ];

    assert.equal(countOverdueAndTodayTasks(tasks, today), 3);
  });
});

describe("shouldPauseAutoClose", () => {
  it("returns false when no pause condition is active", () => {
    assert.equal(
      shouldPauseAutoClose({
        isPinned: false,
        isHovered: false,
        isTyping: false,
        hasPendingUndo: false,
      }),
      false
    );
  });

  it("pauses when pinned, hovered, typing, or pending undo", () => {
    assert.equal(
      shouldPauseAutoClose({ isPinned: true, isHovered: false, isTyping: false }),
      true
    );
    assert.equal(
      shouldPauseAutoClose({ isPinned: false, isHovered: true, isTyping: false }),
      true
    );
    assert.equal(
      shouldPauseAutoClose({ isPinned: false, isHovered: false, isTyping: true }),
      true
    );
    assert.equal(
      shouldPauseAutoClose({
        isPinned: false,
        isHovered: false,
        isTyping: false,
        hasPendingUndo: true,
      }),
      true
    );
  });
});

describe("transitionMorphPhase", () => {
  it("transitions open -> closing -> closed and handles cancellations", () => {
    assert.equal(transitionMorphPhase("closed", "rustOpen"), "open");
    assert.equal(transitionMorphPhase("open", "startClosing"), "closing");
    assert.equal(transitionMorphPhase("closed", "startClosing"), "closed");
    assert.equal(transitionMorphPhase("closing", "cancelClosing"), "open");
    assert.equal(transitionMorphPhase("closing", "collapseFailed"), "open");
    assert.equal(transitionMorphPhase("closed", "cancelClosing"), "closed");
    assert.equal(transitionMorphPhase("closing", "rustClosed"), "closed");
    assert.equal(transitionMorphPhase("open", "rustClosed"), "closed");
  });
});
