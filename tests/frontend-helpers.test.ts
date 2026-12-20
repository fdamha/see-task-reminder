import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
  applyMoveTaskToList,
  buildCalendarMonthGrid,
  clampCardLayout,
  clampTaskText,
  computeAdjacentReorderTarget,
  computeMoveTargetForCardDrop,
  computeRowUnit,
  computeSnoozeDueDate,
  countActiveTasks,
  countCompletedStats,
  createDeferredAction,
  daysUntilAutoDelete,
  detectExternalTaskChanges,
  didCompleteLastSubtask,
  didExternalLayoutChange,
  evaluateSwipeMove,
  exceededPointerSlop,
  filterPaletteActions,
  filterTasksForPalette,
  formatMonthYearId,
  formatPickedDateToastLabel,
  buildInlineEditPatch,
  getInlineEditInitialText,
  getActiveHashAutocomplete,
  getEffectiveCardLayout,
  getLayoutToLockOnTaskChange,
  getFailedTaskIds,
  getNextCardLayoutPreset,
  getNotchUrgency,
  getSharpCardId,
  getTaskCardColorHex,
  getTaskCurrentPreviousId,
  hasActiveDraftOrTyping,
  isNoteTask,
  isTabDocked,
  MAX_NOTES_LENGTH,
  MAX_TITLE_LENGTH,
  mergeAllTabOrder,
  nextPlayOpenMorph,
  normalizeThemeMode,
  parseCommandPaletteQuery,
  parseNoteInlineEdit,
  parseNoteQuickAdd,
  parseQuickAddFirstLine,
  parseTextLinks,
  parseTodoDateToken,
  parseTodoQuickAdd,
  PROJECT_CARD_SHADES,
  PROJECT_COLOR_IDS,
  reorderIds,
  resolveEscapeAction,
  resolvePanelMorphClass,
  resolvePanelShortcut,
  resolveProjectColorId,
  resolveRestartAction,
  resolveSwipeAction,
  resolveTheme,
  shiftCalendarMonth,
  shouldAnimatePanelHeight,
  shouldHoverCancelClosing,
  shouldPauseAutoClose,
  snapResize,
  THEME_MODES,
  toggleStarTaskIds,
  transitionMorphPhase,
} from "../src/lib/tauriApi.ts";
import type { FailedOp, OfflineOp, Project, TaskItem } from "../src/types.ts";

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

describe("nextPlayOpenMorph & resolvePanelMorphClass", () => {
  it("plays open morph only on closed -> open, skips replay on cancelClosing, and replays on next open cycle", () => {
    let play = nextPlayOpenMorph("closed", "open", false);
    assert.equal(play, true);
    assert.equal(resolvePanelMorphClass("open", play), "sidebar-morph-open");

    play = nextPlayOpenMorph("open", "closing", play);
    assert.equal(play, false);
    assert.equal(
      resolvePanelMorphClass("closing", play),
      "sidebar-morph-closing"
    );

    play = nextPlayOpenMorph("closing", "open", play);
    assert.equal(play, false);
    assert.equal(resolvePanelMorphClass("open", play), "");

    play = nextPlayOpenMorph("open", "closed", play);
    assert.equal(play, false);
    assert.equal(resolvePanelMorphClass("closed", play), "");

    play = nextPlayOpenMorph("closed", "open", play);
    assert.equal(play, true);
    assert.equal(resolvePanelMorphClass("open", play), "sidebar-morph-open");
  });
});

describe("shouldHoverCancelClosing", () => {
  it("only cancels hover-triggered closing and ignores blur/outside-click/toggle", () => {
    assert.equal(shouldHoverCancelClosing("mouse-leave"), true);
    assert.equal(shouldHoverCancelClosing("blur"), false);
    assert.equal(shouldHoverCancelClosing("outside-click"), false);
    assert.equal(shouldHoverCancelClosing("toggle"), false);
    assert.equal(shouldHoverCancelClosing("manual"), false);
    assert.equal(shouldHoverCancelClosing(null), false);
  });
});

describe("parseNoteQuickAdd", () => {
  it("uses first 5 words as title and full text as notes for single-line input", () => {
    assert.deepEqual(
      parseNoteQuickAdd("  Pastikan pintu airlock pakai interlock mekanis hari ini  "),
      {
        title: "Pastikan pintu airlock pakai interlock",
        notes: "Pastikan pintu airlock pakai interlock mekanis hari ini",
        subtasks: [],
      }
    );
    assert.deepEqual(parseNoteQuickAdd("Catatan singkat"), {
      title: "Catatan singkat",
      notes: "Catatan singkat",
      subtasks: [],
    });
  });

  it("splits first line as title and remaining lines as notes for multi-line input without bullets", () => {
    assert.deepEqual(
      parseNoteQuickAdd("Isolasi Zona B\r\nCek ducting HEPA H14\r\nKoordinasi ME"),
      {
        title: "Isolasi Zona B",
        notes: "Cek ducting HEPA H14\nKoordinasi ME",
        subtasks: [],
      }
    );
    assert.deepEqual(parseNoteQuickAdd("Judul saja\n   \n  "), {
      title: "Judul saja",
      notes: "Judul saja",
      subtasks: [],
    });
    assert.deepEqual(parseNoteQuickAdd("   "), {
      title: "",
      notes: "",
      subtasks: [],
    });
  });

  it("extracts - and * bullet lines as subtasks alongside body notes", () => {
    assert.deepEqual(
      parseNoteQuickAdd(
        "Nyobain Subtask Nih\r\nJadi mau aku coba kek\r\n- Subtask 1\r\n  * Subtask 2  "
      ),
      {
        title: "Nyobain Subtask Nih",
        notes: "Jadi mau aku coba kek",
        subtasks: ["Subtask 1", "Subtask 2"],
      }
    );
  });

  it("sets notes to empty string when lines 2+ contain only bullet subtasks", () => {
    assert.deepEqual(
      parseNoteQuickAdd("Belanja mingguan\n- Susu\n* Roti tawar"),
      {
        title: "Belanja mingguan",
        notes: "",
        subtasks: ["Susu", "Roti tawar"],
      }
    );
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

describe("parseTodoDateToken", () => {
  // 2026-11-30 is Monday
  const monday = new Date(2026, 10, 30, 10, 0, 0);

  it("parses hari ini, besok, lusa, and +N case-insensitively at end of line", () => {
    assert.deepEqual(parseTodoDateToken("Kirim gambar Hari Ini", monday), {
      cleanTitle: "Kirim gambar",
      dueDate: "2026-11-30",
      label: "Hari ini · 30 Nov",
      rawToken: "Hari Ini",
    });
    assert.deepEqual(parseTodoDateToken("Revisi denah BESOK", monday), {
      cleanTitle: "Revisi denah",
      dueDate: "2026-12-01",
      label: "Besok · 1 Des",
      rawToken: "BESOK",
    });
    assert.deepEqual(parseTodoDateToken("Cek RAB lusa", monday), {
      cleanTitle: "Cek RAB",
      dueDate: "2026-12-02",
      label: "Lusa · 2 Des",
      rawToken: "lusa",
    });
    assert.deepEqual(parseTodoDateToken("Follow up vendor +5", monday), {
      cleanTitle: "Follow up vendor",
      dueDate: "2026-12-05",
      label: "+5h · 5 Des",
      rawToken: "+5",
    });
    assert.equal(parseTodoDateToken("Test batas +0", monday), null);
    assert.equal(parseTodoDateToken("Test batas +366", monday), null);
  });

  it("parses weekdays senin-minggu strictly after today (1..7 days ahead)", () => {
    // Monday -> next Monday is +7 days (2026-12-07)
    assert.deepEqual(parseTodoDateToken("Rapat rutin senin", monday), {
      cleanTitle: "Rapat rutin",
      dueDate: "2026-12-07",
      label: "Senin · 7 Des",
      rawToken: "senin",
    });
    assert.deepEqual(parseTodoDateToken("Cek shop drawing Selasa", monday), {
      cleanTitle: "Cek shop drawing",
      dueDate: "2026-12-01",
      label: "Selasa · 1 Des",
      rawToken: "Selasa",
    });
    assert.deepEqual(parseTodoDateToken("Kirim spec rabu", monday), {
      cleanTitle: "Kirim spec",
      dueDate: "2026-12-02",
      label: "Rabu · 2 Des",
      rawToken: "rabu",
    });
    assert.deepEqual(parseTodoDateToken("Cek MEP kamis", monday), {
      cleanTitle: "Cek MEP",
      dueDate: "2026-12-03",
      label: "Kamis · 3 Des",
      rawToken: "kamis",
    });
    assert.deepEqual(parseTodoDateToken("Submit progres jumat", monday), {
      cleanTitle: "Submit progres",
      dueDate: "2026-12-04",
      label: "Jumat · 4 Des",
      rawToken: "jumat",
    });
    assert.deepEqual(parseTodoDateToken("Backup model sabtu", monday), {
      cleanTitle: "Backup model",
      dueDate: "2026-12-05",
      label: "Sabtu · 5 Des",
      rawToken: "sabtu",
    });
    assert.deepEqual(parseTodoDateToken("Review mingguan minggu", monday), {
      cleanTitle: "Review mingguan",
      dueDate: "2026-12-06",
      label: "Minggu · 6 Des",
      rawToken: "minggu",
    });
  });

  it("parses tgl N in same month, wraps to next month, and skips months without day N", () => {
    // Same month (today is Nov 30 -> tgl 30 stays Nov 30)
    assert.deepEqual(parseTodoDateToken("Tagihan tgl 30", monday), {
      cleanTitle: "Tagihan",
      dueDate: "2026-11-30",
      label: "30 Nov",
      rawToken: "tgl 30",
    });
    // Past day in current month -> wraps to next month (Dec 15)
    assert.deepEqual(parseTodoDateToken("Bayar listrik tgl 15", monday), {
      cleanTitle: "Bayar listrik",
      dueDate: "2026-12-15",
      label: "15 Des",
      rawToken: "tgl 15",
    });
    // Feb 10, 2026 + tgl 31 -> Feb has 28 days, wraps to March 31
    const feb10 = new Date(2026, 1, 10, 9, 0, 0);
    assert.deepEqual(parseTodoDateToken("Laporan akhir tgl 31", feb10), {
      cleanTitle: "Laporan akhir",
      dueDate: "2026-03-31",
      label: "31 Mar",
      rawToken: "tgl 31",
    });
    // Dec 25, 2026 + tgl 5 -> wraps to Jan 5, 2027
    const dec25 = new Date(2026, 11, 25, 9, 0, 0);
    assert.deepEqual(parseTodoDateToken("Kickoff tgl 5", dec25), {
      cleanTitle: "Kickoff",
      dueDate: "2027-01-05",
      label: "5 Jan",
      rawToken: "tgl 5",
    });
    assert.equal(parseTodoDateToken("Invalid tgl 0", monday), null);
    assert.equal(parseTodoDateToken("Invalid tgl 32", monday), null);
  });

  it("ignores mid-line tokens and rejects tokens that would leave an empty title", () => {
    assert.equal(parseTodoDateToken("Meeting besok pagi", monday), null);
    assert.equal(parseTodoDateToken("Jadwal senin depan revisi", monday), null);
    assert.equal(parseTodoDateToken("besok", monday), null);
    assert.equal(parseTodoDateToken("   hari ini   ", monday), null);
    assert.equal(parseTodoDateToken("+3", monday), null);
    assert.equal(parseTodoDateToken("tgl 15", monday), null);
    assert.equal(parseTodoDateToken("   ", monday), null);
  });
});

describe("getNotchUrgency", () => {
  const today = "2026-11-30";

  it("prioritizes overdue over today over neutral and ignores completed tasks", () => {
    assert.equal(getNotchUrgency([], today), "neutral");
    assert.equal(
      getNotchUrgency(
        [
          makeTask({ id: "done-old", dueDate: "2026-11-20", completed: true }),
          makeTask({ id: "done-today", dueDate: today, completed: true }),
          makeTask({ id: "future", dueDate: "2026-12-05" }),
          makeTask({ id: "no-due", dueDate: null }),
        ],
        today
      ),
      "neutral"
    );
    assert.equal(
      getNotchUrgency(
        [
          makeTask({ id: "done-old", dueDate: "2026-11-20", completed: true }),
          makeTask({ id: "today-1", dueDate: today }),
          makeTask({ id: "future", dueDate: "2026-12-05" }),
        ],
        today
      ),
      "today"
    );
    assert.equal(
      getNotchUrgency(
        [
          makeTask({ id: "today-1", dueDate: today }),
          makeTask({ id: "overdue-1", dueDate: "2026-11-29" }),
        ],
        today
      ),
      "overdue"
    );
  });
});

describe("detectExternalTaskChanges", () => {
  it("detects new tasks and edits to title, notes, dueDate, or completed while ignoring deletions and unchanged items", () => {
    const prev: TaskItem[] = [
      makeTask({ id: "same", title: "Sama", notes: "Isi", dueDate: "2026-11-30" }),
      makeTask({ id: "edited-title", title: "Lama" }),
      makeTask({ id: "edited-notes", notes: "Catatan lama" }),
      makeTask({ id: "edited-due", dueDate: "2026-11-30" }),
      makeTask({ id: "edited-done", completed: false }),
      makeTask({ id: "deleted-externally", title: "Dihapus di HP" }),
    ];
    const next: TaskItem[] = [
      makeTask({ id: "same", title: "Sama", notes: "Isi", dueDate: "2026-11-30" }),
      makeTask({ id: "edited-title", title: "Baru" }),
      makeTask({ id: "edited-notes", notes: "Catatan baru" }),
      makeTask({ id: "edited-due", dueDate: "2026-12-01" }),
      makeTask({ id: "edited-done", completed: true }),
      makeTask({ id: "added-externally", title: "Tambah dari HP" }),
    ];

    assert.deepEqual(
      detectExternalTaskChanges(prev, next).sort(),
      [
        "added-externally",
        "edited-done",
        "edited-due",
        "edited-notes",
        "edited-title",
      ]
    );
  });

  it("excludes tasks created by our own just-flushed offline CreateTask ops", () => {
    const prev: TaskItem[] = [
      makeTask({
        id: "offline-1",
        projectId: "p-1",
        title: "Tugas offline",
        notes: "Catatan lokal",
        dueDate: "2026-11-30",
      }),
    ];
    const next: TaskItem[] = [
      makeTask({
        id: "google-real-1",
        projectId: "p-1",
        title: "Tugas offline",
        notes: "Catatan lokal",
        dueDate: "2026-11-30",
      }),
      makeTask({
        id: "google-ext-2",
        projectId: "p-1",
        title: "Tugas dari HP",
      }),
    ];
    const flushed: OfflineOp[] = [
      {
        type: "createTask",
        tempId: "offline-1",
        projectId: "p-1",
        title: "Tugas offline",
        notes: "Catatan lokal",
        dueDate: "2026-11-30",
      },
    ];

    assert.deepEqual(detectExternalTaskChanges(prev, next, flushed), [
      "google-ext-2",
    ]);
  });
});

describe("didExternalLayoutChange", () => {
  it("detects external deletions, top-level reorders, and cross-list projectId moves", () => {
    const t1 = makeTask({ id: "t-1", projectId: "p-1", title: "Satu" });
    const t2 = makeTask({ id: "t-2", projectId: "p-1", title: "Dua" });
    const sub1 = makeTask({ id: "s-1", projectId: "p-1", parentId: "t-1", title: "Sub" });

    assert.equal(didExternalLayoutChange([t1, sub1, t2], [t1, sub1, t2]), false);
    assert.equal(
      didExternalLayoutChange(
        [t1, sub1, t2],
        [t1, { ...sub1, title: "Sub edit" }, t2]
      ),
      false
    );
    // Deletion of a task (including subtask) triggers layout change.
    assert.equal(didExternalLayoutChange([t1, sub1, t2], [t1, sub1]), true);
    assert.equal(didExternalLayoutChange([t1, sub1, t2], [t1, t2]), true);
    // Top-level reorder triggers layout change.
    assert.equal(didExternalLayoutChange([t1, sub1, t2], [t2, t1, sub1]), true);
    // Cross-list move (projectId change) triggers layout change.
    assert.equal(
      didExternalLayoutChange(
        [t1, sub1, t2],
        [t1, sub1, { ...t2, projectId: "p-2" }]
      ),
      true
    );
  });
});

describe("exceededPointerSlop", () => {
  it("returns false within or at the 4px threshold and true strictly beyond 4px", () => {
    assert.equal(exceededPointerSlop(10, 20, 10, 20), false);
    assert.equal(exceededPointerSlop(10, 20, 14, 20), false);
    assert.equal(exceededPointerSlop(10, 20, 10, 24), false);
    assert.equal(exceededPointerSlop(10, 20, 12, 23), false); // sqrt(13) < 4
    assert.equal(exceededPointerSlop(10, 20, 15, 20), true);
    assert.equal(exceededPointerSlop(10, 20, 10, 25), true);
    assert.equal(exceededPointerSlop(10, 20, 13, 23), true); // sqrt(18) > 4
  });
});

function parseHexRgb(hex: string): [number, number, number] {
  assert.match(hex, /^#[0-9a-fA-F]{6}$/, `Invalid hex color: ${hex}`);
  const value = Number.parseInt(hex.slice(1), 16);
  return [(value >> 16) & 0xff, (value >> 8) & 0xff, value & 0xff];
}

function relativeLuminance([r, g, b]: [number, number, number]): number {
  const linearize = (channel: number) => {
    const c = channel / 255;
    return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
  };
  return 0.2126 * linearize(r) + 0.7152 * linearize(g) + 0.0722 * linearize(b);
}

function wcagContrastRatio(
  fg: [number, number, number],
  bg: [number, number, number]
): number {
  const l1 = relativeLuminance(fg);
  const l2 = relativeLuminance(bg);
  const lighter = Math.max(l1, l2);
  const darker = Math.min(l1, l2);
  return (lighter + 0.05) / (darker + 0.05);
}

function alphaBlend(
  fg: [number, number, number],
  bg: [number, number, number],
  alpha: number
): [number, number, number] {
  return [
    alpha * fg[0] + (1 - alpha) * bg[0],
    alpha * fg[1] + (1 - alpha) * bg[1],
    alpha * fg[2] + (1 - alpha) * bg[2],
  ];
}

describe("getTaskCardColorHex & PROJECT_CARD_SHADES", () => {
  it("maps taskId deterministically and distributes across multiple shades", () => {
    for (const colorId of PROJECT_COLOR_IDS) {
      const shades = PROJECT_CARD_SHADES[colorId];
      assert.ok(shades.length >= 3 && shades.length <= 4);

      const first = getTaskCardColorHex(colorId, "task-alpha-123");
      assert.equal(getTaskCardColorHex(colorId, "task-alpha-123"), first);
      assert.ok(shades.includes(first));

      const seen = new Set<string>();
      for (let i = 0; i < 40; i += 1) {
        const hex = getTaskCardColorHex(colorId, `task-sample-${i}`);
        assert.ok(shades.includes(hex));
        seen.add(hex);
      }
      assert.ok(
        seen.size >= 3,
        `Expected ${colorId} to distribute across >= 3 shades, got ${seen.size}`
      );
    }

    assert.ok(
      PROJECT_CARD_SHADES.amber.includes(getTaskCardColorHex(undefined, "t-1"))
    );
    assert.ok(
      PROJECT_CARD_SHADES.amber.includes(getTaskCardColorHex("unknown", "t-1"))
    );
  });

  it("meets WCAG AA (>= 4.5:1) for every shade against #1e1f22 at 100% and 75% alpha", () => {
    const ink = parseHexRgb("#1e1f22");
    for (const colorId of PROJECT_COLOR_IDS) {
      for (const shadeHex of PROJECT_CARD_SHADES[colorId]) {
        const bg = parseHexRgb(shadeHex);
        const ratio100 = wcagContrastRatio(ink, bg);
        const ratio75 = wcagContrastRatio(alphaBlend(ink, bg, 0.75), bg);
        assert.ok(
          ratio100 >= 4.5,
          `${colorId} ${shadeHex} failed 100% contrast: ${ratio100.toFixed(2)}`
        );
        assert.ok(
          ratio75 >= 4.5,
          `${colorId} ${shadeHex} failed 75% alpha contrast: ${ratio75.toFixed(2)}`
        );
      }
    }
  });
});

describe("resolveRestartAction", () => {
  it("requires second click confirmation when a draft is active", () => {
    assert.equal(
      resolveRestartAction({ hasDraft: true, alreadyConfirmed: false }),
      "confirm-draft"
    );
    assert.equal(
      resolveRestartAction({ hasDraft: true, alreadyConfirmed: true }),
      "install"
    );
    assert.equal(
      resolveRestartAction({ hasDraft: false, alreadyConfirmed: false }),
      "install"
    );
    assert.equal(
      resolveRestartAction({ hasDraft: false, alreadyConfirmed: true }),
      "install"
    );
  });
});

describe("countCompletedStats", () => {
  it("counts top-level tasks completed today and within the current Monday-start local week", () => {
    // Wednesday 2026-12-02 15:00 local time (Monday of this week is 2026-11-30)
    const wed = new Date(2026, 11, 2, 15, 0, 0);
    const todayMorning = new Date(2026, 11, 2, 8, 30, 0).toISOString();
    const todayLate = new Date(2026, 11, 2, 23, 59, 0).toISOString();
    const mondayMorning = new Date(2026, 10, 30, 0, 5, 0).toISOString();
    const prevSundayLate = new Date(2026, 10, 29, 23, 55, 0).toISOString();

    const tasks: TaskItem[] = [
      makeTask({ id: "t-today-1", completed: true, completedAt: todayMorning }),
      makeTask({ id: "t-today-2", completed: true, completedAt: todayLate }),
      makeTask({ id: "t-monday", completed: true, completedAt: mondayMorning }),
      makeTask({ id: "t-prev-sun", completed: true, completedAt: prevSundayLate }),
      // Subtask of existing parent is not double-counted
      makeTask({
        id: "sub-today",
        parentId: "t-today-1",
        completed: true,
        completedAt: todayMorning,
      }),
      // Orphan subtask IS counted (consistent with countActiveTasks)
      makeTask({
        id: "orphan-sub",
        parentId: "missing-parent",
        completed: true,
        completedAt: todayMorning,
      }),
      // Incomplete or invalid completedAt are ignored
      makeTask({ id: "active", completed: false, completedAt: todayMorning }),
      makeTask({ id: "null-ts", completed: true, completedAt: null }),
      makeTask({ id: "bad-ts", completed: true, completedAt: "not-a-date" }),
    ];

    assert.deepEqual(countCompletedStats(tasks, wed), { today: 3, week: 4 });
    assert.deepEqual(countCompletedStats([], wed), { today: 0, week: 0 });
  });

  it("treats Sunday as the last day of the Monday-start local week", () => {
    // Sunday 2026-12-06 14:00 local time (Monday of this week is 2026-11-30)
    const sun = new Date(2026, 11, 6, 14, 0, 0);
    const mondayStart = new Date(2026, 10, 30, 9, 0, 0).toISOString();
    const sundayNow = new Date(2026, 11, 6, 10, 0, 0).toISOString();
    const prevWeekSun = new Date(2026, 10, 29, 20, 0, 0).toISOString();

    const tasks: TaskItem[] = [
      makeTask({ id: "mon", completed: true, completedAt: mondayStart }),
      makeTask({ id: "sun", completed: true, completedAt: sundayNow }),
      makeTask({ id: "old", completed: true, completedAt: prevWeekSun }),
    ];

    assert.deepEqual(countCompletedStats(tasks, sun), { today: 1, week: 2 });
  });
});

describe("didCompleteLastSubtask", () => {
  it("returns parentId only when checking off the last incomplete subtask of an active parent", () => {
    const parent = makeTask({ id: "p-1", completed: false });
    const subDone = makeTask({ id: "s-1", parentId: "p-1", completed: true });
    const subLast = makeTask({ id: "s-2", parentId: "p-1", completed: false });
    const subOther = makeTask({ id: "s-3", parentId: "p-1", completed: false });

    // Checking off s-2 when s-1 is already done -> last subtask completed!
    assert.equal(
      didCompleteLastSubtask([parent, subDone, subLast], subLast),
      "p-1"
    );

    // Checking off s-2 when s-3 is still incomplete -> not the last
    assert.equal(
      didCompleteLastSubtask([parent, subDone, subLast, subOther], subLast),
      null
    );

    // Unchecking an already-completed subtask -> null
    assert.equal(
      didCompleteLastSubtask([parent, subDone], subDone),
      null
    );

    // Parent already completed -> null
    const doneParent = makeTask({ id: "p-1", completed: true });
    assert.equal(
      didCompleteLastSubtask([doneParent, subLast], subLast),
      null
    );

    // Top-level task or orphan subtask -> null
    assert.equal(didCompleteLastSubtask([parent], parent), null);
    const orphan = makeTask({ id: "s-orphan", parentId: "missing", completed: false });
    assert.equal(didCompleteLastSubtask([orphan], orphan), null);
  });
});

describe("calendar & mini date picker helpers", () => {
  it("supports next-week in computeSnoozeDueDate", () => {
    const monday = new Date(2026, 10, 30, 10, 0, 0);
    assert.equal(computeSnoozeDueDate("next-week", monday), "2026-12-07");
    const wed = new Date(2026, 11, 2, 10, 0, 0);
    assert.equal(computeSnoozeDueDate("next-week", wed), "2026-12-09");
  });

  it("builds Monday-first month grid with today and selected flags", () => {
    // December 2026 starts on Tuesday (Dec 1) and has 31 days (ends Thursday)
    const cells = buildCalendarMonthGrid(2026, 11, "2026-12-01", "2026-12-15");
    assert.equal(cells.length % 7, 0);
    assert.equal(cells.length, 35);
    // First cell is Monday Nov 30, 2026 (out of current month)
    assert.deepEqual(cells[0], {
      dateStr: "2026-11-30",
      day: 30,
      inCurrentMonth: false,
      isToday: false,
      isSelected: false,
    });
    // Second cell is Tuesday Dec 1, 2026 (today)
    assert.deepEqual(cells[1], {
      dateStr: "2026-12-01",
      day: 1,
      inCurrentMonth: true,
      isToday: true,
      isSelected: false,
    });
    const selectedCell = cells.find((c) => c.dateStr === "2026-12-15");
    assert.equal(selectedCell?.isSelected, true);
    assert.equal(selectedCell?.inCurrentMonth, true);
    // Last cell is Sunday Jan 3, 2027
    assert.equal(cells[34].dateStr, "2027-01-03");
    assert.equal(cells[34].inCurrentMonth, false);
  });

  it("shifts months across year boundaries and formats Indonesian labels", () => {
    assert.deepEqual(shiftCalendarMonth(2026, 0, -1), {
      year: 2025,
      monthIndex: 11,
    });
    assert.deepEqual(shiftCalendarMonth(2026, 11, 1), {
      year: 2027,
      monthIndex: 0,
    });
    assert.equal(formatMonthYearId(2026, 11), "Desember 2026");
    assert.equal(formatMonthYearId(2026, 0), "Januari 2026");

    assert.equal(
      formatPickedDateToastLabel(null, "2026-12-01", "2026-12-02"),
      "Tanggal dihapus"
    );
    assert.equal(
      formatPickedDateToastLabel("2026-12-01", "2026-12-01", "2026-12-02"),
      "Dijadwalkan hari ini"
    );
    assert.equal(
      formatPickedDateToastLabel("2026-12-02", "2026-12-01", "2026-12-02"),
      "Dijadwalkan besok"
    );
    assert.equal(
      formatPickedDateToastLabel("2026-12-15", "2026-12-01", "2026-12-02"),
      "Dijadwalkan 15 Des"
    );
  });
});

describe("command palette helpers", () => {
  it("parses task mode vs action mode (> prefix)", () => {
    assert.deepEqual(parseCommandPaletteQuery("  Revisi CAD "), {
      mode: "tasks",
      query: "revisi cad",
    });
    assert.deepEqual(parseCommandPaletteQuery(" >  Mode Fokus  "), {
      mode: "actions",
      query: "mode fokus",
    });
    assert.deepEqual(parseCommandPaletteQuery(">"), {
      mode: "actions",
      query: "",
    });
  });

  it("filters parent tasks by title and notes case-insensitively, prioritizing active title matches", () => {
    const tasks: TaskItem[] = [
      makeTask({ id: "t-notes", title: "Belanja", notes: "Cek denah HEPA" }),
      makeTask({ id: "t-title", title: "Denah lantai 2", notes: null }),
      makeTask({ id: "t-done", title: "Denah lama", completed: true }),
      makeTask({ id: "t-sub", title: "Denah subtask", parentId: "t-title" }),
      makeTask({ id: "t-other", title: "Kirim invoice", notes: "Vendor A" }),
    ];

    const matched = filterTasksForPalette(tasks, "denah");
    assert.deepEqual(
      matched.map((t) => t.id),
      ["t-title", "t-notes", "t-done"]
    );
    assert.deepEqual(
      filterTasksForPalette(tasks, "vendor").map((t) => t.id),
      ["t-other"]
    );
  });

  it("filters palette actions across label and keywords", () => {
    const actions = [
      { id: "pin", label: "Pin panel", keywords: "sematkan tahan" },
      { id: "sync", label: "Sync sekarang", keywords: "refresh google" },
      { id: "data", label: "Buka folder data", keywords: "appdata explorer" },
    ];
    assert.deepEqual(
      filterPaletteActions(actions, "appdata").map((a) => a.id),
      ["data"]
    );
    assert.deepEqual(
      filterPaletteActions(actions, "sync google").map((a) => a.id),
      ["sync"]
    );
    assert.equal(filterPaletteActions(actions, "").length, 3);
  });
});

describe("resolvePanelShortcut & tiered Escape with palette/date-picker", () => {
  it("treats Command Palette and Date Picker as Layer 1 overlays in resolveEscapeAction", () => {
    assert.equal(
      resolveEscapeAction({
        isOpen: true,
        isComposing: false,
        repeat: false,
        hasOpenOverlay: false,
        hasCommandPalette: true,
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
        hasOpenOverlay: true,
        isQuickAddFocused: false,
        isPinned: false,
      }),
      "close-overlay"
    );
  });

  it("resolves Ctrl+K, Ctrl+Z, 1-9, N, and Space only under valid panel states", () => {
    const base = {
      key: "n",
      ctrlKey: false,
      altKey: false,
      shiftKey: false,
      metaKey: false,
      isComposing: false,
      repeat: false,
      isPanelOpen: true,
      isCommandPaletteOpen: false,
      isQuickCaptureOpen: false,
      isTypingTarget: false,
      isArranging: false,
      isCardFocused: false,
      categoryCount: 4,
    };

    // Ctrl+K works even when typing in Quick-Add, but ignored when closed or in Quick Capture
    assert.deepEqual(
      resolvePanelShortcut({ ...base, key: "k", ctrlKey: true, isTypingTarget: true }),
      { type: "toggle-command-palette" }
    );
    assert.deepEqual(
      resolvePanelShortcut({ ...base, key: "k", ctrlKey: true, isPanelOpen: false }),
      { type: "none" }
    );
    assert.deepEqual(
      resolvePanelShortcut({ ...base, key: "k", ctrlKey: true, isQuickCaptureOpen: true }),
      { type: "none" }
    );

    // Ctrl+Z / Meta+Z triggers panel undo only when panel is open and unobstructed
    assert.deepEqual(
      resolvePanelShortcut({ ...base, key: "z", ctrlKey: true }),
      { type: "undo" }
    );
    assert.deepEqual(
      resolvePanelShortcut({ ...base, key: "Z", metaKey: true }),
      { type: "undo" }
    );
    assert.deepEqual(
      resolvePanelShortcut({ ...base, key: "z", ctrlKey: true, isPanelOpen: false }),
      { type: "none" }
    );
    assert.deepEqual(
      resolvePanelShortcut({ ...base, key: "z", ctrlKey: true, isTypingTarget: true }),
      { type: "none" }
    );
    assert.deepEqual(
      resolvePanelShortcut({ ...base, key: "z", ctrlKey: true, isCommandPaletteOpen: true }),
      { type: "none" }
    );
    assert.deepEqual(
      resolvePanelShortcut({ ...base, key: "z", ctrlKey: true, isQuickCaptureOpen: true }),
      { type: "none" }
    );
    assert.deepEqual(
      resolvePanelShortcut({ ...base, key: "z", ctrlKey: true, isArranging: true }),
      { type: "none" }
    );
    assert.deepEqual(
      resolvePanelShortcut({ ...base, key: "z", ctrlKey: true, shiftKey: true }),
      { type: "none" }
    );
    assert.deepEqual(
      resolvePanelShortcut({ ...base, key: "z", ctrlKey: true, altKey: true }),
      { type: "none" }
    );
    assert.deepEqual(
      resolvePanelShortcut({ ...base, key: "z", ctrlKey: true, repeat: true }),
      { type: "none" }
    );

    // 1-9 switch categories within bounds
    assert.deepEqual(resolvePanelShortcut({ ...base, key: "1" }), {
      type: "select-category",
      index: 0,
    });
    assert.deepEqual(resolvePanelShortcut({ ...base, key: "4" }), {
      type: "select-category",
      index: 3,
    });
    assert.deepEqual(resolvePanelShortcut({ ...base, key: "5" }), {
      type: "none",
    });

    // N focuses Quick-Add unless typing, palette open, or modifier held
    assert.deepEqual(resolvePanelShortcut({ ...base, key: "N" }), {
      type: "focus-quick-add",
    });
    assert.deepEqual(
      resolvePanelShortcut({ ...base, key: "n", isTypingTarget: true }),
      { type: "none" }
    );
    assert.deepEqual(
      resolvePanelShortcut({ ...base, key: "n", isCommandPaletteOpen: true }),
      { type: "none" }
    );
    assert.deepEqual(
      resolvePanelShortcut({ ...base, key: "n", altKey: true }),
      { type: "none" }
    );

    // Space toggles only when a parent card itself is focused
    assert.deepEqual(
      resolvePanelShortcut({ ...base, key: " ", isCardFocused: true }),
      { type: "toggle-focused-card" }
    );
    assert.deepEqual(
      resolvePanelShortcut({ ...base, key: " ", isCardFocused: false }),
      { type: "none" }
    );
  });
});

describe("toggleStarTaskIds", () => {
  it("stars up to max 3 without eviction and unstarring removes the id", () => {
    assert.deepEqual(toggleStarTaskIds([], "t1"), {
      nextIds: ["t1"],
      evictedId: null,
      isStarred: true,
    });
    assert.deepEqual(toggleStarTaskIds(["t1", "t2"], "t3"), {
      nextIds: ["t1", "t2", "t3"],
      evictedId: null,
      isStarred: true,
    });
    assert.deepEqual(toggleStarTaskIds(["t1", "t2", "t3"], "t2"), {
      nextIds: ["t1", "t3"],
      evictedId: null,
      isStarred: false,
    });
  });

  it("evicts the oldest star when starring a 4th task", () => {
    assert.deepEqual(toggleStarTaskIds(["t1", "t2", "t3"], "t4"), {
      nextIds: ["t2", "t3", "t4"],
      evictedId: "t1",
      isStarred: true,
    });
  });

  it("deduplicates existing ids before toggling", () => {
    assert.deepEqual(toggleStarTaskIds(["t1", "t1", "t2"], "t3"), {
      nextIds: ["t1", "t2", "t3"],
      evictedId: null,
      isStarred: true,
    });
  });
});

describe("parseQuickAddFirstLine", () => {
  // 2026-11-30 is Monday
  const monday = new Date(2026, 10, 30, 10, 0, 0);
  const projects: Project[] = [
    { id: "p-belanja", title: "Belanja" },
    { id: "p-kerja", title: "Kerja Harian" },
    { id: "p-kantor", title: "Kantor Utama" },
  ];

  it("parses #kategori, F5 date token, and ! star in any trailing order", () => {
    const r1 = parseQuickAddFirstLine(
      "Beli susu #belanja besok !",
      projects,
      { parseDate: true, now: monday }
    );
    assert.equal(r1.cleanTitle, "Beli susu");
    assert.equal(r1.category?.project.id, "p-belanja");
    assert.equal(r1.date?.dueDate, "2026-12-01");
    assert.equal(r1.starred, true);

    const r2 = parseQuickAddFirstLine(
      "Beli susu besok ! #BELANJA",
      projects,
      { parseDate: true, now: monday }
    );
    assert.equal(r2.cleanTitle, "Beli susu");
    assert.equal(r2.category?.project.id, "p-belanja");
    assert.equal(r2.date?.dueDate, "2026-12-01");
    assert.equal(r2.starred, true);

    const r3 = parseQuickAddFirstLine(
      "Revisi denah ! #kerjaharian +3",
      projects,
      { parseDate: true, now: monday }
    );
    assert.equal(r3.cleanTitle, "Revisi denah");
    assert.equal(r3.category?.project.id, "p-kerja");
    assert.equal(r3.date?.dueDate, "2026-12-03");
    assert.equal(r3.starred, true);
  });

  it("matches unambiguous prefix or word, and keeps unknown or ambiguous #tags in title", () => {
    const prefix = parseQuickAddFirstLine("Cek invoice #bel", projects);
    assert.equal(prefix.cleanTitle, "Cek invoice");
    assert.equal(prefix.category?.project.id, "p-belanja");

    const word = parseQuickAddFirstLine("Cek laporan #harian", projects);
    assert.equal(word.cleanTitle, "Cek laporan");
    assert.equal(word.category?.project.id, "p-kerja");

    // #k matches both Kerja Harian and Kantor Utama -> ambiguous, stays in title
    const ambiguous = parseQuickAddFirstLine("Cek #k segera", projects);
    assert.equal(ambiguous.cleanTitle, "Cek #k segera");
    assert.equal(ambiguous.category, null);

    const unknown = parseQuickAddFirstLine("Beli #foo besok", projects, {
      parseDate: true,
      now: monday,
    });
    assert.equal(unknown.cleanTitle, "Beli #foo");
    assert.equal(unknown.category, null);
    assert.equal(unknown.date?.dueDate, "2026-12-01");
  });

  it("ignores exclamation attached to a word and respects parseDate: false for notes", () => {
    const attached = parseQuickAddFirstLine("Penting! besok", projects, {
      parseDate: false,
      now: monday,
    });
    assert.equal(attached.cleanTitle, "Penting! besok");
    assert.equal(attached.starred, false);
    assert.equal(attached.date, null);

    const noteStar = parseQuickAddFirstLine("Catatan rapat #kerja !", projects, {
      parseDate: false,
      now: monday,
    });
    assert.equal(noteStar.cleanTitle, "Catatan rapat");
    assert.equal(noteStar.category?.project.id, "p-kerja");
    assert.equal(noteStar.starred, true);
  });

  it("restores dismissed tokens into cleanTitle while keeping detection metadata", () => {
    const dismissed = parseQuickAddFirstLine(
      "Beli susu #belanja besok !",
      projects,
      {
        parseDate: true,
        now: monday,
        dismissCategory: true,
        dismissStar: true,
      }
    );
    assert.equal(dismissed.cleanTitle, "Beli susu #belanja !");
    assert.equal(dismissed.category?.project.id, "p-belanja");
    assert.equal(dismissed.date?.dueDate, "2026-12-01");
    assert.equal(dismissed.starred, true);
  });

  it("never strips tokens if the remaining title would become empty", () => {
    const onlyTag = parseQuickAddFirstLine("#belanja", projects);
    assert.equal(onlyTag.cleanTitle, "#belanja");
    assert.equal(onlyTag.category, null);

    const onlyStar = parseQuickAddFirstLine("!", projects);
    assert.equal(onlyStar.cleanTitle, "!");
    assert.equal(onlyStar.starred, false);
  });
});

describe("getActiveHashAutocomplete", () => {
  const projects: Project[] = [
    { id: "p1", title: "Belanja" },
    { id: "p2", title: "Kerja Harian" },
  ];

  it("returns matching projects on line 1 and null on line 2+", () => {
    const all = getActiveHashAutocomplete("Beli susu #", 11, projects);
    assert.equal(all?.query, "");
    assert.equal(all?.start, 10);
    assert.equal(all?.end, 11);
    assert.equal(all?.matches.length, 2);

    const filtered = getActiveHashAutocomplete("Beli #bel", 9, projects);
    assert.equal(filtered?.query, "bel");
    assert.deepEqual(
      filtered?.matches.map((p) => p.id),
      ["p1"]
    );

    const line2 = getActiveHashAutocomplete("Baris 1\n#bel", 12, projects);
    assert.equal(line2, null);
  });
});

describe("evaluateSwipeMove", () => {
  it("stays pending inside deadzone, locks when horizontal dominates (>1.5x dy at >=14px), and cancels on vertical scroll or active text selection", () => {
    assert.equal(evaluateSwipeMove(0, 0), "pending");
    assert.equal(evaluateSwipeMove(13, 0), "pending");
    assert.equal(evaluateSwipeMove(-13, 4), "pending");
    assert.equal(evaluateSwipeMove(14, 10), "pending");

    assert.equal(evaluateSwipeMove(14, 0), "lock");
    assert.equal(evaluateSwipeMove(-14, 9), "lock");
    assert.equal(evaluateSwipeMove(16, 10), "lock");
    assert.equal(evaluateSwipeMove(25, 14), "lock");

    assert.equal(evaluateSwipeMove(0, 14), "cancel");
    assert.equal(evaluateSwipeMove(6, -14), "cancel");
    assert.equal(evaluateSwipeMove(15, 14), "cancel");
    assert.equal(
      evaluateSwipeMove(20, 0, { hasTextSelection: true }),
      "cancel"
    );
  });
});

describe("resolveSwipeAction", () => {
  it("resolves complete on >=40% right swipe, snooze-tomorrow on >=40% left swipe, and none below threshold or invalid widths", () => {
    // 200px card -> threshold is 80px
    assert.equal(resolveSwipeAction(0, 200), "none");
    assert.equal(resolveSwipeAction(79.9, 200), "none");
    assert.equal(resolveSwipeAction(-79.9, 200), "none");

    assert.equal(resolveSwipeAction(80, 200), "complete");
    assert.equal(resolveSwipeAction(150, 200), "complete");

    assert.equal(resolveSwipeAction(-80, 200), "snooze-tomorrow");
    assert.equal(resolveSwipeAction(-140, 200), "snooze-tomorrow");

    // 1-column To-Do card (~170px -> threshold 68px)
    assert.equal(resolveSwipeAction(67, 170), "none");
    assert.equal(resolveSwipeAction(68, 170), "complete");
    assert.equal(resolveSwipeAction(-68, 170), "snooze-tomorrow");

    // Invalid or zero width never triggers
    assert.equal(resolveSwipeAction(0, 0), "none");
    assert.equal(resolveSwipeAction(50, 0), "none");
    assert.equal(resolveSwipeAction(-50, -10), "none");
    assert.equal(resolveSwipeAction(Number.NaN, 200), "none");
  });
});

describe("move & reorder helpers", () => {
  it("getTaskCurrentPreviousId returns active top-level predecessor in the same project", () => {
    const tasks: TaskItem[] = [
      makeTask({ id: "done-0", projectId: "p1", completed: true }),
      makeTask({ id: "p1-a", projectId: "p1" }),
      makeTask({ id: "p1-a-sub", projectId: "p1", parentId: "p1-a" }),
      makeTask({ id: "p1-done", projectId: "p1", completed: true }),
      makeTask({ id: "p1-b", projectId: "p1" }),
      makeTask({ id: "p2-x", projectId: "p2" }),
    ];

    assert.equal(getTaskCurrentPreviousId(tasks, "p1-a"), null);
    assert.equal(getTaskCurrentPreviousId(tasks, "p1-b"), "p1-a");
    assert.equal(getTaskCurrentPreviousId(tasks, "p2-x"), null);
    assert.equal(getTaskCurrentPreviousId(tasks, "missing"), null);
  });

  it("computeMoveTargetForCardDrop computes same-list and cross-list moves and suppresses no-ops", () => {
    const visible: TaskItem[] = [
      makeTask({ id: "p1-a", projectId: "p1" }),
      makeTask({ id: "p1-b", projectId: "p1" }),
      makeTask({ id: "p1-c", projectId: "p1" }),
      makeTask({ id: "p2-x", projectId: "p2" }),
      makeTask({ id: "p2-y", projectId: "p2" }),
    ];

    // Self or missing targets -> null
    assert.equal(computeMoveTargetForCardDrop(visible, "p1-a", "p1-a", "after"), null);
    assert.equal(computeMoveTargetForCardDrop(visible, "p1-a", "missing", "after"), null);

    // No-op moves -> null
    assert.equal(computeMoveTargetForCardDrop(visible, "p1-a", "p1-b", "before"), null);
    assert.equal(computeMoveTargetForCardDrop(visible, "p1-b", "p1-a", "after"), null);

    // Same-list moves
    assert.deepEqual(computeMoveTargetForCardDrop(visible, "p1-c", "p1-a", "before"), {
      destinationProjectId: null,
      previousTaskId: null,
    });
    assert.deepEqual(computeMoveTargetForCardDrop(visible, "p1-a", "p1-b", "after"), {
      destinationProjectId: null,
      previousTaskId: "p1-b",
    });
    assert.deepEqual(computeMoveTargetForCardDrop(visible, "p1-c", "p1-b", "before"), {
      destinationProjectId: null,
      previousTaskId: "p1-a",
    });

    // Cross-list moves (in Semua tab)
    assert.deepEqual(computeMoveTargetForCardDrop(visible, "p1-b", "p2-x", "before"), {
      destinationProjectId: "p2",
      previousTaskId: null,
    });
    assert.deepEqual(computeMoveTargetForCardDrop(visible, "p1-b", "p2-x", "after"), {
      destinationProjectId: "p2",
      previousTaskId: "p2-x",
    });
    assert.deepEqual(computeMoveTargetForCardDrop(visible, "p2-y", "p1-b", "before"), {
      destinationProjectId: "p1",
      previousTaskId: "p1-a",
    });
  });

  it("computeMoveTargetForCardDrop with index-based edge moves right neighbor, 2 rows down, and past 2x1 note cards", () => {
    const indexEdge = (cards: TaskItem[], draggedId: string, targetId: string) =>
      cards.findIndex((t) => t.id === targetId) >
      cards.findIndex((t) => t.id === draggedId)
        ? "after"
        : "before";

    // Right neighbor in same row: [a, b, c, d] -> drag a onto b
    const gridCards: TaskItem[] = [
      makeTask({ id: "a", projectId: "p1" }),
      makeTask({ id: "b", projectId: "p1" }),
      makeTask({ id: "c", projectId: "p1" }),
      makeTask({ id: "d", projectId: "p1" }),
      makeTask({ id: "e", projectId: "p1" }),
      makeTask({ id: "f", projectId: "p1" }),
    ];
    const rightTarget = computeMoveTargetForCardDrop(
      gridCards,
      "a",
      "b",
      indexEdge(gridCards, "a", "b")
    );
    assert.ok(rightTarget);
    assert.deepEqual(
      applyMoveTaskToList(
        gridCards,
        "a",
        rightTarget.destinationProjectId,
        rightTarget.previousTaskId
      ).map((t) => t.id),
      ["b", "a", "c", "d", "e", "f"]
    );

    // 2 rows down in 2-column grid: drag a (row 0) onto e (row 2)
    const twoRowsTarget = computeMoveTargetForCardDrop(
      gridCards,
      "a",
      "e",
      indexEdge(gridCards, "a", "e")
    );
    assert.ok(twoRowsTarget);
    assert.deepEqual(
      applyMoveTaskToList(
        gridCards,
        "a",
        twoRowsTarget.destinationProjectId,
        twoRowsTarget.previousTaskId
      ).map((t) => t.id),
      ["b", "c", "d", "e", "a", "f"]
    );

    // Past a 2x1 note card: [a, note, b, c] -> drag a onto note and onto b, and c onto note
    const withNote: TaskItem[] = [
      makeTask({ id: "a", projectId: "p1" }),
      makeTask({ id: "note", projectId: "p1", notes: "Catatan 2x1" }),
      makeTask({ id: "b", projectId: "p1" }),
      makeTask({ id: "c", projectId: "p1" }),
    ];
    const pastNoteDown = computeMoveTargetForCardDrop(
      withNote,
      "a",
      "b",
      indexEdge(withNote, "a", "b")
    );
    assert.ok(pastNoteDown);
    assert.deepEqual(
      applyMoveTaskToList(
        withNote,
        "a",
        pastNoteDown.destinationProjectId,
        pastNoteDown.previousTaskId
      ).map((t) => t.id),
      ["note", "b", "a", "c"]
    );

    const pastNoteUp = computeMoveTargetForCardDrop(
      withNote,
      "c",
      "note",
      indexEdge(withNote, "c", "note")
    );
    assert.ok(pastNoteUp);
    assert.deepEqual(
      applyMoveTaskToList(
        withNote,
        "c",
        pastNoteUp.destinationProjectId,
        pastNoteUp.previousTaskId
      ).map((t) => t.id),
      ["a", "c", "note", "b"]
    );
  });

  it("computeAdjacentReorderTarget moves one step up or down across visible cards", () => {
    const visible: TaskItem[] = [
      makeTask({ id: "t1", projectId: "p1" }),
      makeTask({ id: "t2", projectId: "p1" }),
      makeTask({ id: "t3", projectId: "p2" }),
    ];

    assert.equal(computeAdjacentReorderTarget(visible, "t1", "up"), null);
    assert.equal(computeAdjacentReorderTarget(visible, "t3", "down"), null);
    assert.deepEqual(computeAdjacentReorderTarget(visible, "t2", "up"), {
      destinationProjectId: null,
      previousTaskId: null,
    });
    assert.deepEqual(computeAdjacentReorderTarget(visible, "t1", "down"), {
      destinationProjectId: null,
      previousTaskId: "t2",
    });
    assert.deepEqual(computeAdjacentReorderTarget(visible, "t3", "up"), {
      destinationProjectId: "p1",
      previousTaskId: "t1",
    });
  });

  it("applyMoveTaskToList repositions parent and subtasks and updates projectId on cross-list move", () => {
    const tasks: TaskItem[] = [
      makeTask({ id: "p1-a", projectId: "p1" }),
      makeTask({ id: "p1-a-sub", projectId: "p1", parentId: "p1-a" }),
      makeTask({ id: "p1-b", projectId: "p1" }),
      makeTask({ id: "p2-x", projectId: "p2" }),
      makeTask({ id: "p2-y", projectId: "p2" }),
    ];

    const reordered = applyMoveTaskToList(tasks, "p1-b", null, null);
    assert.deepEqual(
      reordered.map((t) => t.id),
      ["p1-b", "p1-a", "p1-a-sub", "p2-x", "p2-y"]
    );

    const movedCrossList = applyMoveTaskToList(reordered, "p1-a", "p2", "p2-x");
    assert.deepEqual(
      movedCrossList.map((t) => [t.id, t.projectId]),
      [
        ["p1-b", "p1"],
        ["p2-x", "p2"],
        ["p1-a", "p2"],
        ["p1-a-sub", "p2"],
        ["p2-y", "p2"],
      ]
    );

    const movedToEmpty = applyMoveTaskToList(movedCrossList, "p1-b", "p3", null);
    assert.deepEqual(
      movedToEmpty.map((t) => [t.id, t.projectId]),
      [
        ["p2-x", "p2"],
        ["p1-a", "p2"],
        ["p1-a-sub", "p2"],
        ["p2-y", "p2"],
        ["p1-b", "p3"],
      ]
    );
  });
});

describe("isNoteTask", () => {
  it("returns true only when notes is non-empty after trim and dueDate is absent", () => {
    assert.equal(isNoteTask({ notes: "Detail catatan", dueDate: null }), true);
    assert.equal(
      isNoteTask({ notes: "Keterangan", dueDate: "2026-12-01" }),
      false
    );
    assert.equal(isNoteTask({ notes: null, dueDate: null }), false);
    assert.equal(isNoteTask({ notes: "   \n  ", dueDate: null }), false);
  });
});

describe("bento layout helpers", () => {
  it("clampCardLayout clamps colSpan and rowSpan to 1..2", () => {
    assert.deepEqual(clampCardLayout({ colSpan: 0, rowSpan: -2 }), {
      colSpan: 1,
      rowSpan: 1,
    });
    assert.deepEqual(clampCardLayout({ colSpan: 3, rowSpan: 5 }), {
      colSpan: 2,
      rowSpan: 2,
    });
    assert.deepEqual(clampCardLayout({ colSpan: Number.NaN, rowSpan: 2 }), {
      colSpan: 1,
      rowSpan: 2,
    });
  });

  it("getEffectiveCardLayout resolves per-tab overrides and falls back to G5 defaults", () => {
    const noteTask = makeTask({
      id: "n1",
      notes: "  Detail catatan  ",
      dueDate: null,
    });
    const todoWithNotesAndDue = makeTask({
      id: "t-notes-due",
      notes: "  Keterangan tugas  ",
      dueDate: "2026-12-01",
    });
    const emptyNoteTodo = makeTask({ id: "t1", notes: "   " });
    const plainTodo = makeTask({ id: "t2", notes: null });

    assert.deepEqual(getEffectiveCardLayout(noteTask, "all"), {
      colSpan: 2,
      rowSpan: 1,
    });
    assert.deepEqual(getEffectiveCardLayout(todoWithNotesAndDue, "all"), {
      colSpan: 1,
      rowSpan: 1,
    });
    assert.deepEqual(getEffectiveCardLayout(emptyNoteTodo, "all"), {
      colSpan: 1,
      rowSpan: 1,
    });
    assert.deepEqual(getEffectiveCardLayout(plainTodo, "all"), {
      colSpan: 1,
      rowSpan: 1,
    });

    const cardLayouts = {
      all: { t2: { colSpan: 2 as const, rowSpan: 2 as const } },
      p1: { t2: { colSpan: 1 as const, rowSpan: 2 as const } },
    };
    assert.deepEqual(getEffectiveCardLayout(plainTodo, "all", cardLayouts), {
      colSpan: 2,
      rowSpan: 2,
    });
    assert.deepEqual(getEffectiveCardLayout(plainTodo, "p1", cardLayouts), {
      colSpan: 1,
      rowSpan: 2,
    });
    assert.deepEqual(getEffectiveCardLayout(plainTodo, "p2", cardLayouts), {
      colSpan: 1,
      rowSpan: 1,
    });
  });

  it("mergeAllTabOrder returns visibleIds when empty, places new tasks at top, ignores missing, and dedups", () => {
    assert.deepEqual(mergeAllTabOrder(undefined, ["a", "b", "c"]), ["a", "b", "c"]);
    assert.deepEqual(mergeAllTabOrder([], ["a", "b", "c"]), ["a", "b", "c"]);

    assert.deepEqual(
      mergeAllTabOrder(
        ["c", "deleted", "a", "c"],
        ["new-1", "a", "new-2", "b", "c"]
      ),
      ["new-1", "new-2", "b", "c", "a"]
    );
  });

  it("reorderIds moves items across positions and updates allTabOrder locally without creating MoveTask ops", () => {
    assert.deepEqual(reorderIds(["a", "b", "c", "d"], "a", "c"), [
      "b",
      "c",
      "a",
      "d",
    ]);
    assert.deepEqual(reorderIds(["a", "b", "c", "d"], "d", "b"), [
      "a",
      "d",
      "b",
      "c",
    ]);
    assert.deepEqual(reorderIds(["a", "b", "c"], "b", "b"), ["a", "b", "c"]);
    assert.deepEqual(reorderIds(["a", "b", "c"], "missing", "a"), [
      "a",
      "b",
      "c",
    ]);

    const visibleInSemua = ["p1-a", "p2-x", "p1-b", "p2-y"];
    const baseOrder = mergeAllTabOrder(undefined, visibleInSemua);
    const nextAllTabOrder = reorderIds(baseOrder, "p2-y", "p1-a");
    assert.deepEqual(nextAllTabOrder, ["p2-y", "p1-a", "p2-x", "p1-b"]);

    const offlineQueue: OfflineOp[] = [];
    assert.equal(
      offlineQueue.some((op) => op.type === "moveTask"),
      false
    );
    assert.deepEqual(
      mergeAllTabOrder(nextAllTabOrder, ["new-top", ...visibleInSemua]),
      ["new-top", "p2-y", "p1-a", "p2-x", "p1-b"]
    );
  });

  it("computeRowUnit takes smallest positive valid height, clamps 48..80, and falls back to 56", () => {
    assert.equal(computeRowUnit([]), 56);
    assert.equal(computeRowUnit([0, -10, Number.NaN]), 56);
    assert.equal(computeRowUnit([30, 62]), 48);
    assert.equal(computeRowUnit([95, 110]), 80);
    assert.equal(computeRowUnit([72, 54, 68]), 54);
  });

  it("snapResize snaps at half-cell thresholds and clamps to 1..2", () => {
    const colW = 170;
    const rowU = 56;

    // 1x1 expanding right/down
    assert.deepEqual(
      snapResize({ colSpan: 1, rowSpan: 1 }, 84, 27, colW, rowU),
      { colSpan: 1, rowSpan: 1 }
    );
    assert.deepEqual(
      snapResize({ colSpan: 1, rowSpan: 1 }, 85, 28, colW, rowU),
      { colSpan: 2, rowSpan: 2 }
    );
    assert.deepEqual(
      snapResize({ colSpan: 1, rowSpan: 1 }, 500, 500, colW, rowU),
      { colSpan: 2, rowSpan: 2 }
    );

    // 2x2 shrinking left/up
    assert.deepEqual(
      snapResize({ colSpan: 2, rowSpan: 2 }, -84, -27, colW, rowU),
      { colSpan: 2, rowSpan: 2 }
    );
    assert.deepEqual(
      snapResize({ colSpan: 2, rowSpan: 2 }, -85, -28, colW, rowU),
      { colSpan: 1, rowSpan: 1 }
    );
    assert.deepEqual(
      snapResize({ colSpan: 2, rowSpan: 2 }, -500, -500, colW, rowU),
      { colSpan: 1, rowSpan: 1 }
    );
  });

  it("getNextCardLayoutPreset cycles 1x1 -> 2x1 -> 1x2 -> 2x2 -> 1x1", () => {
    assert.deepEqual(getNextCardLayoutPreset({ colSpan: 1, rowSpan: 1 }), {
      colSpan: 2,
      rowSpan: 1,
    });
    assert.deepEqual(getNextCardLayoutPreset({ colSpan: 2, rowSpan: 1 }), {
      colSpan: 1,
      rowSpan: 2,
    });
    assert.deepEqual(getNextCardLayoutPreset({ colSpan: 1, rowSpan: 2 }), {
      colSpan: 2,
      rowSpan: 2,
    });
    assert.deepEqual(getNextCardLayoutPreset({ colSpan: 2, rowSpan: 2 }), {
      colSpan: 1,
      rowSpan: 1,
    });
  });

  it("treats isArranging as Layer 1 Escape and pauses auto-close", () => {
    assert.equal(
      resolveEscapeAction({
        isOpen: true,
        isComposing: false,
        repeat: false,
        hasOpenOverlay: false,
        isArranging: true,
        isQuickAddFocused: true,
        isPinned: false,
      }),
      "close-overlay"
    );
    assert.equal(
      shouldPauseAutoClose({
        isPinned: false,
        isHovered: false,
        isTyping: false,
        isArranging: true,
      }),
      true
    );
  });
});

describe("createDeferredAction", () => {
  it("invokes scheduled callback once after delay", (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const deferred = createDeferredAction(300);
    let calls = 0;

    deferred.schedule(() => {
      calls += 1;
    });
    t.mock.timers.tick(299);
    assert.equal(calls, 0);

    t.mock.timers.tick(1);
    assert.equal(calls, 1);

    t.mock.timers.tick(300);
    assert.equal(calls, 1);
  });

  it("does not invoke callback if cancelled before delay", (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const deferred = createDeferredAction(300);
    let calls = 0;

    deferred.schedule(() => {
      calls += 1;
    });
    t.mock.timers.tick(150);
    deferred.cancel();
    t.mock.timers.tick(500);
    assert.equal(calls, 0);
  });

  it("only invokes the latest callback when scheduled consecutively", (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const deferred = createDeferredAction(300);
    const invoked: string[] = [];

    deferred.schedule(() => invoked.push("first"));
    t.mock.timers.tick(100);
    deferred.schedule(() => invoked.push("second"));

    t.mock.timers.tick(299);
    assert.deepEqual(invoked, []);

    t.mock.timers.tick(1);
    assert.deepEqual(invoked, ["second"]);
  });

  it("flush runs the pending callback immediately and only once", (t) => {
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const deferred = createDeferredAction(300);
    let calls = 0;

    deferred.schedule(() => {
      calls += 1;
    });
    deferred.flush();
    assert.equal(calls, 1);

    t.mock.timers.tick(500);
    assert.equal(calls, 1);
  });
});

describe("getLayoutToLockOnTaskChange", () => {
  const todo = makeTask({ id: "x", notes: null, dueDate: null });

  it("locks width when a date flips a note to a to-do and vice versa", () => {
    const note = makeTask({ id: "n", notes: "isi", dueDate: null });
    assert.deepEqual(
      getLayoutToLockOnTaskChange(note, "all", undefined, {
        dueDate: "2026-12-20",
      }),
      { colSpan: 2, rowSpan: 1 }
    );
    const dated = makeTask({ id: "d", notes: "isi", dueDate: "2026-12-20" });
    assert.deepEqual(
      getLayoutToLockOnTaskChange(dated, "proj", undefined, { dueDate: null }),
      { colSpan: 1, rowSpan: 1 }
    );
    assert.equal(
      getLayoutToLockOnTaskChange(note, "completed", undefined, {
        dueDate: "2026-12-20",
      }),
      null
    );
  });

  it("locks the pre-edit layout when notes flip the default width", () => {
    assert.deepEqual(
      getLayoutToLockOnTaskChange(todo, "all", undefined, { notes: "baru" }),
      { colSpan: 1, rowSpan: 1 }
    );
    const note = makeTask({ id: "y", notes: "isi", dueDate: null });
    assert.deepEqual(
      getLayoutToLockOnTaskChange(note, "all", undefined, { notes: "" }),
      { colSpan: 2, rowSpan: 1 }
    );
  });

  it("still locks when a layout is saved only in another tab", () => {
    const saved = {
      other: { x: { colSpan: 2 as const, rowSpan: 1 as const } },
    };
    assert.deepEqual(
      getLayoutToLockOnTaskChange(todo, "all", saved, { notes: "baru" }),
      { colSpan: 1, rowSpan: 1 }
    );
  });

  it("returns null for saved layouts, unchanged width, and completed tab", () => {
    const saved = { all: { x: { colSpan: 2 as const, rowSpan: 1 as const } } };
    assert.equal(
      getLayoutToLockOnTaskChange(todo, "all", saved, { notes: "baru" }),
      null
    );
    const dated = makeTask({ id: "z", notes: null, dueDate: "2026-12-01" });
    assert.equal(
      getLayoutToLockOnTaskChange(dated, "all", undefined, { notes: "baru" }),
      null
    );
    assert.equal(
      getLayoutToLockOnTaskChange(todo, "completed", undefined, {
        notes: "baru",
      }),
      null
    );
  });
});

describe("normalizeThemeMode", () => {
  it("keeps valid theme modes and falls back to system for missing or invalid values", () => {
    assert.deepEqual([...THEME_MODES], ["system", "light", "dark"]);
    assert.equal(normalizeThemeMode("system"), "system");
    assert.equal(normalizeThemeMode("light"), "light");
    assert.equal(normalizeThemeMode("dark"), "dark");
    assert.equal(normalizeThemeMode("  DARK "), "dark");
    assert.equal(normalizeThemeMode("Light"), "light");
    assert.equal(normalizeThemeMode("invalid"), "system");
    assert.equal(normalizeThemeMode(""), "system");
    assert.equal(normalizeThemeMode(null), "system");
    assert.equal(normalizeThemeMode(undefined), "system");
    assert.equal(normalizeThemeMode(42), "system");
  });
});

describe("resolveTheme", () => {
  it("resolves light, dark, and system modes against systemPrefersDark", () => {
    assert.equal(resolveTheme("light", true), "light");
    assert.equal(resolveTheme("light", false), "light");
    assert.equal(resolveTheme("dark", true), "dark");
    assert.equal(resolveTheme("dark", false), "dark");
    assert.equal(resolveTheme("system", true), "dark");
    assert.equal(resolveTheme("system", false), "light");
  });
});

describe("isTabDocked", () => {
  it("docks below threshold, undocks at or above threshold + hysteresis, and holds state in between", () => {
    // Below threshold: always docked
    assert.equal(isTabDocked(25, 26, false), true);
    assert.equal(isTabDocked(-10, 26, false), true);
    assert.equal(isTabDocked(25, 26, true), true);

    // Hysteresis zone [26, 30): stays undocked if wasDocked=false, stays docked if wasDocked=true
    assert.equal(isTabDocked(26, 26, false), false);
    assert.equal(isTabDocked(29, 26, false), false);
    assert.equal(isTabDocked(26, 26, true), true);
    assert.equal(isTabDocked(29, 26, true), true);

    // At or above threshold + hysteresis (30): always undocked
    assert.equal(isTabDocked(30, 26, false), false);
    assert.equal(isTabDocked(30, 26, true), false);
    assert.equal(isTabDocked(35, 26, true), false);
  });
});

describe("shouldAnimatePanelHeight", () => {
  it("animates only when not first after open, reduced motion is off, and focus mode is off", () => {
    assert.equal(
      shouldAnimatePanelHeight({
        firstAfterOpen: false,
        reducedMotion: false,
        focusMode: false,
      }),
      true
    );
    assert.equal(
      shouldAnimatePanelHeight({
        firstAfterOpen: true,
        reducedMotion: false,
        focusMode: false,
      }),
      false
    );
    assert.equal(
      shouldAnimatePanelHeight({
        firstAfterOpen: false,
        reducedMotion: true,
        focusMode: false,
      }),
      false
    );
    assert.equal(
      shouldAnimatePanelHeight({
        firstAfterOpen: false,
        reducedMotion: false,
        focusMode: true,
      }),
      false
    );
  });
});

describe("buildInlineEditPatch", () => {
  const task = makeTask({ title: "Judul", notes: "Detail" });

  it("clears notes, changes only title, and drops empty-title edits", () => {
    assert.deepEqual(buildInlineEditPatch(task, "Judul", true), { notes: "" });
    assert.deepEqual(buildInlineEditPatch(task, "Baru\nDetail", true), { title: "Baru" });
    assert.equal(buildInlineEditPatch(task, "  \nDetail", true), null);
    assert.equal(buildInlineEditPatch(task, "Judul\nDetail", true), null);
  });

  it("title-only mode ignores notes and clamps lengths", () => {
    assert.deepEqual(buildInlineEditPatch(task, "Baru", false), { title: "Baru" });
    assert.equal(buildInlineEditPatch(task, "Judul", false), null);
    const long = buildInlineEditPatch(task, "a".repeat(MAX_TITLE_LENGTH + 5) + "\n" + "b".repeat(MAX_NOTES_LENGTH + 5), true);
    assert.equal(long?.title?.length, MAX_TITLE_LENGTH);
    assert.equal(long?.notes?.length, MAX_NOTES_LENGTH);
  });
  it("handles null and whitespace notes when adding or keeping text", () => {
    const noNotes = makeTask({ title: "Judul", notes: null });
    assert.deepEqual(buildInlineEditPatch(noNotes, "Judul\nBaru", true), {
      notes: "Baru",
    });
    assert.equal(buildInlineEditPatch(noNotes, "Judul", true), null);

    const blankNotes = makeTask({ title: "Judul", notes: "  \n " });
    assert.equal(buildInlineEditPatch(blankNotes, "Judul\n  ", true), null);
    assert.deepEqual(buildInlineEditPatch(task, "Judul\n  ", true), {
      notes: "",
    });
  });
});

describe("getInlineEditInitialText", () => {
  it("joins title and notes, but subtasks use the title only", () => {
    assert.equal(
      getInlineEditInitialText(makeTask({ title: "A", notes: " B " })),
      "A\nB"
    );
    assert.equal(
      getInlineEditInitialText(
        makeTask({ title: "A", notes: "B", parentId: "p" })
      ),
      "A"
    );
  });

  it("returns title only when notes are null or whitespace", () => {
    assert.equal(
      getInlineEditInitialText(makeTask({ title: "A", notes: null })),
      "A"
    );
    assert.equal(
      getInlineEditInitialText(makeTask({ title: "A", notes: "  \n " })),
      "A"
    );
  });
});

describe("getSharpCardId", () => {
  const tasks: TaskItem[] = [
    makeTask({ id: "c1" }),
    makeTask({ id: "c2" }),
    makeTask({ id: "sub1", parentId: "c1" }),
    makeTask({ id: "hidden" }),
  ];
  const visibleIds = ["c1", "c2"];

  it("returns null when not editing", () => {
    assert.equal(getSharpCardId(null, tasks, visibleIds), null);
  });

  it("returns the edited card id when editing a visible top-level card", () => {
    assert.equal(getSharpCardId("c2", tasks, visibleIds), "c2");
  });

  it("returns the parent id when editing a subtask of a visible card", () => {
    assert.equal(getSharpCardId("sub1", tasks, visibleIds), "c1");
  });

  it("returns null for an unknown task id", () => {
    assert.equal(getSharpCardId("missing", tasks, visibleIds), null);
  });

  it("returns null when the sharp card is not visible", () => {
    assert.equal(getSharpCardId("hidden", tasks, visibleIds), null);
    assert.equal(getSharpCardId("sub1", tasks, ["c2"]), null);
  });
});
