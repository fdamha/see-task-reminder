import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  countActiveTasks,
  daysUntilAutoDelete,
  hasActiveDraftOrTyping,
  parseNoteQuickAdd,
  parseTodoQuickAdd,
  resolveEscapeAction,
  resolveProjectColorId,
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
    completedAt: null,
    ...overrides,
  };
}

describe("countActiveTasks", () => {
  it("counts all incomplete top-level tasks and orphan active subtasks", () => {
    const tasks: TaskItem[] = [
      makeTask({ id: "todo-due", dueDate: "2026-11-28" }),
      makeTask({ id: "note-no-due", notes: "Catatan penting", dueDate: null }),
      makeTask({ id: "future", dueDate: "2026-12-05" }),
      makeTask({ id: "subtask-1", parentId: "todo-due" }),
      makeTask({ id: "orphan-subtask", parentId: "missing-parent" }),
      makeTask({ id: "done-orphan", parentId: "missing-parent", completed: true }),
      makeTask({ id: "done-1", completed: true }),
      makeTask({ id: "done-2", notes: "Selesai", completed: true }),
    ];

    assert.equal(countActiveTasks(tasks), 4);
    assert.equal(countActiveTasks([]), 0);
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
    assert.equal(
      shouldPauseAutoClose({
        isPinned: false,
        isHovered: false,
        isTyping: false,
        hasPendingComplete: true,
      }),
      true
    );
    assert.equal(
      shouldPauseAutoClose({
        isPinned: false,
        isHovered: false,
        isTyping: false,
        hasOpenMenu: true,
      }),
      true
    );
  });
});

describe("daysUntilAutoDelete", () => {
  it("computes remaining days and returns null for missing or invalid timestamps", () => {
    const now = Date.parse("2026-11-29T12:00:00Z");
    assert.equal(daysUntilAutoDelete("2026-11-29T10:00:00Z", now), 7);
    assert.equal(daysUntilAutoDelete("2026-11-27T10:00:00Z", now), 5);
    assert.equal(daysUntilAutoDelete("2026-11-23T10:00:00Z", now), 1);
    assert.equal(daysUntilAutoDelete("2026-11-20T10:00:00Z", now), 1);
    assert.equal(daysUntilAutoDelete(null, now), null);
    assert.equal(daysUntilAutoDelete("", now), null);
    assert.equal(daysUntilAutoDelete("invalid", now), null);
  });
});

describe("resolveProjectColorId", () => {
  it("uses valid saved preset and falls back deterministically by index", () => {
    const colors = { p1: "plum", p2: "invalid" };
    assert.equal(resolveProjectColorId("p1", colors, 0), "plum");
    assert.equal(resolveProjectColorId("p2", colors, 1), "blue");
    assert.equal(resolveProjectColorId("p3", colors, 0), "amber");
    assert.equal(resolveProjectColorId("p4", colors, 6), "amber");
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

describe("parseNoteQuickAdd", () => {
  it("uses first 5 words as title and full text as notes for single-line input", () => {
    assert.deepEqual(
      parseNoteQuickAdd("  Pastikan pintu airlock pakai interlock mekanis hari ini  "),
      {
        title: "Pastikan pintu airlock pakai interlock",
        notes: "Pastikan pintu airlock pakai interlock mekanis hari ini",
      }
    );
    assert.deepEqual(parseNoteQuickAdd("Catatan singkat"), {
      title: "Catatan singkat",
      notes: "Catatan singkat",
    });
  });

  it("splits first line as title and remaining lines as notes for multi-line input", () => {
    assert.deepEqual(
      parseNoteQuickAdd("Isolasi Zona B\r\nCek ducting HEPA H14\r\nKoordinasi ME"),
      {
        title: "Isolasi Zona B",
        notes: "Cek ducting HEPA H14\nKoordinasi ME",
      }
    );
    assert.deepEqual(parseNoteQuickAdd("Judul saja\n   \n  "), {
      title: "Judul saja",
      notes: "Judul saja",
    });
    assert.deepEqual(parseNoteQuickAdd("   "), { title: "", notes: "" });
  });
});

describe("parseTodoQuickAdd", () => {
  it("returns empty subtasks for single-line todo", () => {
    assert.deepEqual(parseTodoQuickAdd("  Beli kopi Arabika  "), {
      title: "Beli kopi Arabika",
      subtasks: [],
    });
    assert.deepEqual(parseTodoQuickAdd("   "), { title: "", subtasks: [] });
  });

  it("extracts non-empty lines 2+ as subtasks and strips dash/star prefixes", () => {
    assert.deepEqual(
      parseTodoQuickAdd(
        "Revisi denah CAD lantai 2\n- Grid AS 1-4\n\n* Potongan B-B\r\n  Elevasi tangga  \n-   "
      ),
      {
        title: "Revisi denah CAD lantai 2",
        subtasks: ["Grid AS 1-4", "Potongan B-B", "Elevasi tangga"],
      }
    );
  });
});

describe("hasActiveDraftOrTyping", () => {
  it("returns false when idle with empty draft even if an input was focused", () => {
    assert.equal(
      hasActiveDraftOrTyping({
        nowMs: 5000,
        lastKeystrokeAt: 0,
        quickAddText: "   ",
        editingDraft: null,
      }),
      false
    );
    assert.equal(
      hasActiveDraftOrTyping({
        nowMs: 5000,
        lastKeystrokeAt: 3500,
        quickAddText: "",
        editingDraft: null,
      }),
      false
    );
  });

  it("returns true within 1.5s typing grace or when quickAdd or editing draft is non-empty", () => {
    assert.equal(
      hasActiveDraftOrTyping({
        nowMs: 5000,
        lastKeystrokeAt: 3501,
        quickAddText: "",
        editingDraft: null,
      }),
      true
    );
    assert.equal(
      hasActiveDraftOrTyping({
        nowMs: 5000,
        lastKeystrokeAt: 0,
        quickAddText: "Draft catatan",
        editingDraft: null,
      }),
      true
    );
    assert.equal(
      hasActiveDraftOrTyping({
        nowMs: 5000,
        lastKeystrokeAt: 0,
        quickAddText: "",
        editingDraft: { taskId: "t-1", text: "Edit" },
      }),
      true
    );
  });
});

describe("resolveEscapeAction", () => {
  it("ignores Escape when closed, composing, repeating, or pinned with no inner layer", () => {
    assert.equal(
      resolveEscapeAction({
        isOpen: false,
        isComposing: false,
        repeat: false,
        hasOpenOverlay: true,
        isQuickAddFocused: true,
        isPinned: false,
      }),
      "ignore"
    );
    assert.equal(
      resolveEscapeAction({
        isOpen: true,
        isComposing: true,
        repeat: false,
        hasOpenOverlay: true,
        isQuickAddFocused: true,
        isPinned: false,
      }),
      "ignore"
    );
    assert.equal(
      resolveEscapeAction({
        isOpen: true,
        isComposing: false,
        repeat: true,
        hasOpenOverlay: true,
        isQuickAddFocused: true,
        isPinned: false,
      }),
      "ignore"
    );
    assert.equal(
      resolveEscapeAction({
        isOpen: true,
        isComposing: false,
        repeat: false,
        hasOpenOverlay: false,
        isQuickAddFocused: false,
        isPinned: true,
      }),
      "ignore"
    );
  });

  it("resolves layers in strict order: overlay -> blur quick-add -> close panel", () => {
    assert.equal(
      resolveEscapeAction({
        isOpen: true,
        isComposing: false,
        repeat: false,
        hasOpenOverlay: true,
        isQuickAddFocused: true,
        isPinned: true,
      }),
      "close-overlay"
    );
    assert.equal(
      resolveEscapeAction({
        isOpen: true,
        isComposing: false,
        repeat: false,
        hasOpenOverlay: false,
        isQuickAddFocused: true,
        isPinned: true,
      }),
      "blur-quick-add"
    );
    assert.equal(
      resolveEscapeAction({
        isOpen: true,
        isComposing: false,
        repeat: false,
        hasOpenOverlay: false,
        isQuickAddFocused: false,
        isPinned: false,
      }),
      "close-panel"
    );
  });
});
