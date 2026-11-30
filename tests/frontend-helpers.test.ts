import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  clampTaskText,
  computeSnoozeDueDate,
  countActiveTasks,
  daysUntilAutoDelete,
  getFailedTaskIds,
  hasActiveDraftOrTyping,
  MAX_NOTES_LENGTH,
  MAX_TITLE_LENGTH,
  parseNoteInlineEdit,
  parseNoteQuickAdd,
  parseTextLinks,
  parseTodoQuickAdd,
  resolveEscapeAction,
  resolveProjectColorId,
  shouldPauseAutoClose,
  transitionMorphPhase,
} from "../src/lib/tauriApi.ts";
import type { FailedOp, TaskItem } from "../src/types.ts";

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

describe("parseNoteInlineEdit", () => {
  it("splits line 1 as full title without truncating and remaining lines as notes", () => {
    assert.deepEqual(
      parseNoteInlineEdit(
        "Judul panjang lebih dari lima kata utuh\r\nBaris catatan 1\r\nBaris catatan 2"
      ),
      {
        title: "Judul panjang lebih dari lima kata utuh",
        notes: "Baris catatan 1\nBaris catatan 2",
      }
    );
  });

  it("returns empty notes when single-line so Note converts to To-Do", () => {
    assert.deepEqual(parseNoteInlineEdit("  Hanya judul sekarang  "), {
      title: "Hanya judul sekarang",
      notes: "",
    });
    assert.deepEqual(parseNoteInlineEdit("Judul\n   \n  "), {
      title: "Judul",
      notes: "",
    });
    assert.deepEqual(parseNoteInlineEdit("   "), { title: "", notes: "" });
  });
});

describe("computeSnoozeDueDate", () => {
  it("computes today, tomorrow, next-monday, and none accurately", () => {
    // 2026-11-30 is Monday
    const monday = new Date(2026, 10, 30, 10, 0, 0);
    assert.equal(computeSnoozeDueDate("today", monday), "2026-11-30");
    assert.equal(computeSnoozeDueDate("tomorrow", monday), "2026-12-01");
    assert.equal(computeSnoozeDueDate("next-monday", monday), "2026-12-07");
    assert.equal(computeSnoozeDueDate("none", monday), null);

    // 2026-11-29 is Sunday -> next Monday is 2026-11-30
    const sunday = new Date(2026, 10, 29, 23, 30, 0);
    assert.equal(computeSnoozeDueDate("next-monday", sunday), "2026-11-30");

    // 2026-12-03 is Thursday -> next Monday is 2026-12-07
    const thursday = new Date(2026, 11, 3, 9, 0, 0);
    assert.equal(computeSnoozeDueDate("next-monday", thursday), "2026-12-07");

    // 2026-12-05 is Saturday -> next Monday is 2026-12-07
    const saturday = new Date(2026, 11, 5, 9, 0, 0);
    assert.equal(computeSnoozeDueDate("next-monday", saturday), "2026-12-07");
  });
});

describe("parseTextLinks", () => {
  it("extracts http/https URLs and strips trailing punctuation", () => {
    const input =
      "Lihat (https://example.com/spec?v=2), lalu http://localhost:3000/docs! Dan 'https://foo.bar/x'.";
    const tokens = parseTextLinks(input);
    assert.equal(
      tokens.map((t) => t.text).join(""),
      input
    );
    const urls = tokens.filter((t) => t.type === "url");
    assert.deepEqual(urls, [
      {
        type: "url",
        text: "https://example.com/spec?v=2",
        target: "https://example.com/spec?v=2",
      },
      {
        type: "url",
        text: "http://localhost:3000/docs",
        target: "http://localhost:3000/docs",
      },
      {
        type: "url",
        text: "https://foo.bar/x",
        target: "https://foo.bar/x",
      },
    ]);
  });

  it("extracts drive and UNC file paths, allowing spaces only when quoted", () => {
    const input =
      'File C:\\Projects\\denah.dwg, \\\\server\\cad\\ref.pdf, "C:\\My Folder\\file.dwg", dan "\\\\server\\share\\my file.pdf".';
    const tokens = parseTextLinks(input);
    assert.equal(
      tokens.map((t) => t.text).join(""),
      input
    );
    const paths = tokens.filter((t) => t.type === "path");
    assert.deepEqual(paths, [
      {
        type: "path",
        text: "C:\\Projects\\denah.dwg",
        target: "C:\\Projects\\denah.dwg",
      },
      {
        type: "path",
        text: "\\\\server\\cad\\ref.pdf",
        target: "\\\\server\\cad\\ref.pdf",
      },
      {
        type: "path",
        text: '"C:\\My Folder\\file.dwg"',
        target: "C:\\My Folder\\file.dwg",
      },
      {
        type: "path",
        text: '"\\\\server\\share\\my file.pdf"',
        target: "\\\\server\\share\\my file.pdf",
      },
    ]);
  });

  it("stops unquoted paths at whitespace and ignores alphanumeric prefixes", () => {
    const input = "Unquoted C:\\My Folder\\file.dwg dan fooC:\\skip\\me";
    const tokens = parseTextLinks(input);
    assert.equal(
      tokens.map((t) => t.text).join(""),
      input
    );
    const paths = tokens.filter((t) => t.type === "path");
    assert.deepEqual(paths, [
      { type: "path", text: "C:\\My", target: "C:\\My" },
    ]);
  });
});

describe("getFailedTaskIds", () => {
  it("extracts tempId for createTask and taskId for other failed ops", () => {
    const failedOps: FailedOp[] = [
      {
        op: {
          type: "createTask",
          tempId: "offline-1",
          projectId: "p1",
          title: "Gagal",
          dueDate: null,
        },
        reason: "HTTP 400",
        failedAt: "2026-11-30T03:00:00Z",
      },
      {
        op: {
          type: "updateTask",
          projectId: "p1",
          taskId: "remote-2",
          title: "Edit",
        },
        reason: "HTTP 413",
        failedAt: "2026-11-30T03:01:00Z",
      },
      {
        op: {
          type: "completeTask",
          projectId: "p1",
          taskId: "remote-3",
        },
        reason: "HTTP 403",
        failedAt: "2026-11-30T03:02:00Z",
      },
    ];

    const ids = getFailedTaskIds(failedOps);
    assert.deepEqual([...ids].sort(), ["offline-1", "remote-2", "remote-3"]);
    assert.equal(getFailedTaskIds(null).size, 0);
    assert.equal(getFailedTaskIds(undefined).size, 0);
  });
});

describe("clampTaskText", () => {
  it("clamps title to 1024 and notes to 8192 while preserving null and empty notes", () => {
    const longTitle = "  " + "a".repeat(MAX_TITLE_LENGTH + 50) + "  ";
    const longNotes = "  " + "b".repeat(MAX_NOTES_LENGTH + 100) + "  ";

    const clamped = clampTaskText(longTitle, longNotes);
    assert.equal(clamped.title.length, MAX_TITLE_LENGTH);
    assert.equal(clamped.notes?.length, MAX_NOTES_LENGTH);

    assert.deepEqual(clampTaskText("  Judul  ", null), {
      title: "Judul",
      notes: null,
    });
    assert.deepEqual(clampTaskText("Judul", "   "), {
      title: "Judul",
      notes: "",
    });
  });
});
