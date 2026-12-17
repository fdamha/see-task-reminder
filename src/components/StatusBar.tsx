import type { UpdateStatus } from "../lib/tauriApi";

interface StatusBarProps {
  authExpired: boolean;
  offlineQueueCount: number;
  failedOpsCount: number;
  isOffline: boolean;
  isSyncing: boolean;
  isPinned: boolean;
  isFocusMode: boolean;
  lastSyncedAt: string | null;
  completedTodayCount: number;
  completedWeekCount: number;
  errorMessage: string | null;
  wakeSecondsLeft: number | null;
  updateStatus: UpdateStatus;
  restartConfirmPending: boolean;
  onRefresh: () => void;
  onTogglePin: () => void;
  onClose: () => void;
  onRelogin: () => void;
  onHoldWake: () => void;
  onRetryFailedOps: () => void;
  onDiscardFailedOps: () => void;
  onDismissError: () => void;
  onDownloadUpdate: () => void;
  onInstallUpdate: () => void;
}

const SHORT_DAYS = ["MIN", "SEN", "SEL", "RAB", "KAM", "JUM", "SAB"];
const SHORT_MONTHS = [
  "JAN",
  "FEB",
  "MAR",
  "APR",
  "MEI",
  "JUN",
  "JUL",
  "AGU",
  "SEP",
  "OKT",
  "NOV",
  "DES",
];

function formatTodayBadge(): string {
  const now = new Date();
  const dayName = SHORT_DAYS[now.getDay()] ?? "";
  const dayNum = now.getDate();
  const monthName = SHORT_MONTHS[now.getMonth()] ?? "";
  return `${dayName} ${dayNum} ${monthName}`;
}

function formatSyncTooltip(iso: string | null): string {
  if (!iso) {
    return "Belum pernah sinkron";
  }
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) {
    return "Memakai data lokal";
  }
  const hh = String(date.getHours()).padStart(2, "0");
  const mm = String(date.getMinutes()).padStart(2, "0");
  return `Terakhir sinkron ${hh}:${mm}`;
}

export function StatusBar({
  authExpired,
  offlineQueueCount,
  failedOpsCount,
  isOffline,
  isSyncing,
  isPinned,
  isFocusMode,
  lastSyncedAt,
  completedTodayCount,
  completedWeekCount,
  errorMessage,
  wakeSecondsLeft,
  updateStatus,
  restartConfirmPending,
  onRefresh,
  onTogglePin,
  onClose,
  onRelogin,
  onHoldWake,
  onRetryFailedOps,
  onDiscardFailedOps,
  onDismissError,
  onDownloadUpdate,
  onInstallUpdate,
}: StatusBarProps) {
  const statusLabel = isSyncing
    ? "Sinkron..."
    : isOffline
      ? offlineQueueCount > 0
        ? `Offline (${offlineQueueCount})`
        : "Offline"
      : offlineQueueCount > 0
        ? `Antrean (${offlineQueueCount})`
        : lastSyncedAt
          ? "Tersinkron"
          : "Lokal";

  const dotColor = isSyncing
    ? "bg-[#b7d4f6]"
    : failedOpsCount > 0
      ? "bg-[#f3b9aa]"
      : isOffline || offlineQueueCount > 0 || authExpired
        ? "bg-[#f4d18c]"
        : "bg-[#9ec97f]";

  const todayLabel = formatTodayBadge();

  return (
    <header
      aria-label="Bilah status dan kontrol"
      className="shrink-0 space-y-1.5 border-b border-white/[0.06] pb-1.5"
    >
      <h1 className="sr-only">Daftar Catatan dan Tugas</h1>

      <div className="grid grid-cols-12 gap-1.5">
        <div
          className="col-span-8 flex min-w-0 items-center gap-1.5 rounded-xl bg-[#202226] px-2.5 py-1.5"
          title={formatSyncTooltip(lastSyncedAt)}
        >
          {isSyncing ? (
            <svg
              aria-hidden="true"
              viewBox="0 0 16 16"
              fill="none"
              className={`h-2.5 w-2.5 shrink-0 text-[#b7d4f6] ${
                isFocusMode ? "" : "sync-ring-spin"
              }`}
            >
              <circle
                cx="8"
                cy="8"
                r="5.5"
                stroke="currentColor"
                strokeOpacity="0.25"
                strokeWidth="1.8"
              />
              <circle
                cx="8"
                cy="8"
                r="5.5"
                stroke="currentColor"
                strokeWidth="1.8"
                strokeLinecap="round"
                strokeDasharray="24 12"
              />
            </svg>
          ) : (
            <span
              aria-hidden="true"
              className={`h-2 w-2 shrink-0 rounded-full ${dotColor}`}
            />
          )}
          <div className="flex min-w-0 flex-1 items-center gap-1.5 truncate text-[10.5px] font-semibold tracking-tight">
            <span className="shrink-0 font-bold text-[#ecece8]">
              {todayLabel}
            </span>
            <span aria-hidden="true" className="text-[#7c818d]">
              ·
            </span>
            <span className="truncate text-[#b4b8c2]">{statusLabel}</span>
          </div>
          <span
            title={`${completedTodayCount} selesai hari ini · ${completedWeekCount} minggu ini`}
            aria-label={`${completedTodayCount} selesai hari ini, ${completedWeekCount} selesai minggu ini`}
            className="shrink-0 text-[10px] font-bold tracking-tight text-[#d9e3ac] tabular-nums"
          >
            ✓ {completedTodayCount}
          </span>
          {updateStatus.status === "available" && (
            <button
              type="button"
              onClick={onDownloadUpdate}
              aria-label={`Update${updateStatus.version ? ` v${updateStatus.version}` : ""} tersedia · Klik untuk unduh`}
              title={`Update${updateStatus.version ? ` v${updateStatus.version}` : ""} tersedia · Klik untuk unduh`}
              className="flex h-4 w-4 shrink-0 cursor-pointer items-center justify-center rounded-full transition hover:bg-white/10 focus-visible:outline-2 focus-visible:outline-[#ecece8]"
            >
              <span
                aria-hidden="true"
                className="h-2 w-2 rounded-full bg-[#38bdf8]"
              />
            </button>
          )}
        </div>

        <div className="col-span-4 flex items-center justify-evenly gap-1 rounded-xl bg-[#202226] p-1">
          <button
            type="button"
            onClick={onRefresh}
            disabled={isSyncing}
            aria-label="Sync Sekarang"
            title={isSyncing ? "Sedang menyinkronkan..." : "Sync Sekarang"}
            className="flex h-6 w-6 items-center justify-center rounded-full bg-[#2e3138] text-[#ecece8] transition hover:bg-[#3b3f48] active:bg-[#464b55] focus-visible:outline-2 focus-visible:outline-[#ecece8] disabled:opacity-50"
          >
            <svg
              className={`h-3 w-3 ${isSyncing && !isFocusMode ? "sync-ring-spin" : ""}`}
              viewBox="0 0 16 16"
              fill="currentColor"
              aria-hidden="true"
            >
              <path d="M8 2a6 6 0 0 1 5.2 3H11v2h5V2h-2v1.8A8 8 0 0 0 0 8h2a6 6 0 0 1 6-6zm6 6a6 6 0 0 1-11.2 3H5V9H0v5h2v-1.8A8 8 0 0 0 16 8h-2z" />
            </svg>
          </button>

          <button
            type="button"
            onClick={onTogglePin}
            aria-pressed={isPinned}
            aria-label={isPinned ? "Lepas pin panel" : "Pin panel"}
            title={
              isPinned
                ? "Dipin. Klik untuk melepas pin"
                : "Pin panel agar tetap terbuka"
            }
            className={`flex h-6 w-6 items-center justify-center rounded-full transition focus-visible:outline-2 focus-visible:outline-[#ecece8] ${
              isPinned
                ? "bg-[#f4d18c] text-[#1e1f22] hover:bg-[#ecc474]"
                : "bg-[#2e3138] text-[#ecece8] hover:bg-[#3b3f48] active:bg-[#464b55]"
            }`}
          >
            <svg
              className={`h-3 w-3 transition-transform duration-200 ${
                isPinned ? "-rotate-20" : ""
              }`}
              viewBox="0 0 16 16"
              fill="currentColor"
              aria-hidden="true"
            >
              <path d="M9.8 1.5l4.7 4.7-1.4 1.4-1-.4-2.6 2.6.5 2.5-1.4 1.4-2.7-2.7-3.4 3.5-1-1 3.5-3.4L2.3 7.4 3.7 6l2.5.5 2.6-2.6-.4-1 1.4-1.4z" />
            </svg>
          </button>

          <button
            type="button"
            onClick={onClose}
            aria-label="Tutup panel"
            title="Tutup panel (Alt+Shift+T)"
            className="flex h-6 w-6 items-center justify-center rounded-full bg-[#2e3138] text-[#ecece8] transition hover:bg-[#f3b9aa] hover:text-[#1e1f22] active:bg-[#eba896] focus-visible:outline-2 focus-visible:outline-[#ecece8]"
          >
            <svg
              className="h-3 w-3"
              viewBox="0 0 16 16"
              fill="currentColor"
              aria-hidden="true"
            >
              <path d="M4.2 2.8L8 6.6l3.8-3.8 1.4 1.4L9.4 8l3.8 3.8-1.4 1.4L8 9.4l-3.8 3.8-1.4-1.4L6.6 8 2.8 4.2l1.4-1.4z" />
            </svg>
          </button>
        </div>
      </div>

      {updateStatus.status === "downloading" && (
        <div
          role="status"
          aria-live="polite"
          className="flex items-center gap-2 rounded-xl bg-[#202226] px-2.5 py-1.5 text-[10.5px] font-medium text-[#b7d4f6]"
        >
          <span
            aria-hidden="true"
            className="h-2 w-2 shrink-0 rounded-full bg-[#b7d4f6]"
          />
          <span className="truncate">
            Mengunduh update
            {updateStatus.version ? ` v${updateStatus.version}` : ""}...
          </span>
        </div>
      )}

      {updateStatus.status === "ready" && (
        <div
          role="status"
          aria-live="polite"
          className="flex items-center justify-between gap-2 rounded-xl bg-[#a7e3d6] px-2.5 py-1.5 text-xs text-[#1e1f22]"
        >
          <span className="truncate text-[10.5px] font-bold">
            {restartConfirmPending
              ? "Ada draft belum tersimpan · Klik lagi untuk restart"
              : `Update${updateStatus.version ? ` v${updateStatus.version}` : ""} siap · Restart sekarang`}
          </span>
          <button
            type="button"
            onClick={onInstallUpdate}
            aria-label={
              restartConfirmPending
                ? "Konfirmasi restart untuk memasang update"
                : "Restart sekarang untuk memasang update"
            }
            className="shrink-0 cursor-pointer rounded-full bg-[#1e1f22] px-2.5 py-0.5 text-[10px] font-bold text-[#a7e3d6] transition hover:opacity-90 focus-visible:outline-2 focus-visible:outline-[#1e1f22]"
          >
            {restartConfirmPending ? "Restart" : "Restart sekarang"}
          </button>
        </div>
      )}

      {authExpired && (
        <div
          role="alert"
          className="flex items-center justify-between gap-2 rounded-xl bg-[#f3b9aa] px-2.5 py-1.5 text-xs text-[#1e1f22]"
        >
          <span className="truncate text-[10.5px] font-bold">
            Sesi Google habis
          </span>
          <button
            type="button"
            onClick={onRelogin}
            aria-label="Login ulang Google"
            className="shrink-0 rounded-full bg-[#1e1f22] px-2.5 py-0.5 text-[10px] font-bold text-[#f3b9aa] transition hover:opacity-90 focus-visible:outline-2 focus-visible:outline-[#1e1f22]"
          >
            Login ulang
          </button>
        </div>
      )}

      {wakeSecondsLeft !== null && wakeSecondsLeft > 0 && (
        <div
          role="status"
          aria-live="polite"
          className="flex items-center justify-between gap-2 rounded-xl bg-[#f4d18c] px-2.5 py-1.5 text-xs text-[#1e1f22]"
        >
          <div className="flex min-w-0 items-center gap-2">
            <span className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-[#1e1f22] text-[#f4d18c]">
              <svg
                className="h-2.5 w-2.5"
                viewBox="0 0 16 16"
                fill="currentColor"
                aria-hidden="true"
              >
                <path d="M8 1a4 4 0 0 0-4 4v3.5L2.5 10.5V12h11v-1.5L12 8.5V5a4 4 0 0 0-4-4zm-2 12a2 2 0 1 0 4 0H6z" />
              </svg>
            </span>
            <span className="truncate text-[11px] font-bold tracking-wide tabular-nums">
              Waktunya cek tugas · {wakeSecondsLeft}s
            </span>
          </div>
          <button
            type="button"
            onClick={onHoldWake}
            aria-label="Tahan panel tetap terbuka"
            className="shrink-0 rounded-full bg-[#1e1f22] px-2.5 py-0.5 text-[10px] font-bold uppercase text-[#f4d18c] transition hover:opacity-90 focus-visible:outline-2 focus-visible:outline-[#1e1f22]"
          >
            Tahan
          </button>
        </div>
      )}

      {failedOpsCount > 0 && (
        <div
          role="alert"
          className="flex items-center justify-between gap-2 rounded-xl bg-[#2a191b] px-2.5 py-1.5 text-xs text-[#f3b9aa]"
        >
          <span className="truncate text-[10.5px] font-bold tabular-nums">
            {failedOpsCount} perubahan gagal
          </span>
          <div className="flex shrink-0 items-center gap-1">
            <button
              type="button"
              onClick={onRetryFailedOps}
              disabled={isSyncing}
              aria-label="Coba lagi perubahan yang gagal"
              className="rounded-full bg-[#f3b9aa] px-2 py-0.5 text-[10px] font-bold text-[#1e1f22] transition hover:opacity-90 focus-visible:outline-2 focus-visible:outline-[#ecece8] disabled:opacity-50"
            >
              Coba lagi
            </button>
            <button
              type="button"
              onClick={onDiscardFailedOps}
              disabled={isSyncing}
              aria-label="Buang perubahan yang gagal"
              className="rounded-full bg-[#3e2226] px-2 py-0.5 text-[10px] font-semibold text-[#f3b9aa] transition hover:bg-[#522d32] focus-visible:outline-2 focus-visible:outline-[#ecece8] disabled:opacity-50"
            >
              Buang
            </button>
          </div>
        </div>
      )}

      {errorMessage && (
        <div
          role="alert"
          className="flex items-start justify-between gap-2 rounded-xl bg-[#2a191b] px-2.5 py-1.5 text-[11px] text-[#f3b9aa]"
        >
          <span className="min-w-0 flex-1">{errorMessage}</span>
          <button
            type="button"
            onClick={onDismissError}
            aria-label="Tutup pesan error"
            title="Tutup pesan error"
            className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-[#3e2226] text-[#f3b9aa] transition hover:bg-[#522d32] focus-visible:outline-2 focus-visible:outline-[#ecece8]"
          >
            <svg
              className="h-2.5 w-2.5"
              viewBox="0 0 16 16"
              fill="currentColor"
              aria-hidden="true"
            >
              <path d="M4.2 2.8L8 6.6l3.8-3.8 1.4 1.4L9.4 8l3.8 3.8-1.4 1.4L8 9.4l-3.8 3.8-1.4-1.4L6.6 8 2.8 4.2l1.4-1.4z" />
            </svg>
          </button>
        </div>
      )}
    </header>
  );
}
