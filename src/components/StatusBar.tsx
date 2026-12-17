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
  onOpenPalette?: () => void;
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
  onOpenPalette,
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
  const syncState: "syncing" | "failed" | "offline" | "queue" | "synced" | "local" =
    isSyncing
      ? "syncing"
      : failedOpsCount > 0
        ? "failed"
        : isOffline
          ? "offline"
          : offlineQueueCount > 0
            ? "queue"
            : lastSyncedAt
              ? "synced"
              : "local";

  const statusText =
    syncState === "failed"
      ? `Gagal (${failedOpsCount})`
      : syncState === "offline"
        ? offlineQueueCount > 0
          ? `Offline (${offlineQueueCount})`
          : "Offline"
        : syncState === "queue"
          ? `Antrean (${offlineQueueCount})`
          : null;

  const syncTone =
    syncState === "syncing"
      ? "text-st-info"
      : syncState === "failed"
        ? "text-st-stuck"
        : syncState === "offline" || syncState === "queue"
          ? "text-st-warn"
          : syncState === "synced"
            ? "text-st-ok"
            : "text-muted";

  const syncTooltip =
    syncState === "syncing"
      ? "Sedang menyinkronkan..."
      : syncState === "failed"
        ? `${failedOpsCount} perubahan gagal · Klik untuk sinkronkan`
        : syncState === "offline"
          ? offlineQueueCount > 0
            ? `Offline · ${offlineQueueCount} antrean · Klik untuk sinkronkan`
            : "Offline · Klik untuk sinkronkan"
          : syncState === "queue"
            ? `${offlineQueueCount} perubahan dalam antrean · Klik untuk sinkronkan`
            : `${formatSyncTooltip(lastSyncedAt)} · Klik untuk sinkronkan`;

  const syncStateLabel =
    statusText ??
    (syncState === "syncing"
      ? "Menyinkronkan"
      : syncState === "synced"
        ? "Tersinkron"
        : "Lokal");

  const todayLabel = formatTodayBadge();

  return (
    <header
      aria-label="Bilah status dan kontrol"
      className="shrink-0 space-y-1.5 border-b border-hairline-soft pb-1.5"
    >
      <h1 className="sr-only">Daftar Catatan dan Tugas</h1>

      <div className="flex items-center gap-1.5">
        <div className="flex min-w-0 flex-1 items-center gap-1.5 rounded-xl bg-surface px-2.5 py-1.5">
          <span className="shrink-0 font-display text-[10.5px] font-semibold tracking-tight text-ink">
            {todayLabel}
          </span>
          <button
            type="button"
            onClick={onRefresh}
            disabled={isSyncing}
            aria-label={`${syncStateLabel}. Sinkronkan sekarang`}
            title={syncTooltip}
            className={`relative flex min-w-0 items-center gap-1 rounded-lg px-1 py-0.5 text-[10.5px] font-semibold tracking-tight transition hover:bg-ink/10 active:bg-ink/15 focus-visible:outline-2 focus-visible:outline-ink disabled:opacity-60 after:absolute after:-inset-1 after:content-[''] ${syncTone}`}
          >
            {syncState === "syncing" ? (
              <svg
                className={`h-3.5 w-3.5 shrink-0 ${isFocusMode ? "" : "sync-ring-spin"}`}
                viewBox="0 0 16 16"
                fill="currentColor"
                aria-hidden="true"
              >
                <path d="M8 2a6 6 0 0 1 5.2 3H11v2h5V2h-2v1.8A8 8 0 0 0 0 8h2a6 6 0 0 1 6-6zm6 6a6 6 0 0 1-11.2 3H5V9H0v5h2v-1.8A8 8 0 0 0 16 8h-2z" />
              </svg>
            ) : syncState === "failed" ? (
              <svg
                className="h-3.5 w-3.5 shrink-0"
                viewBox="0 0 16 16"
                fill="currentColor"
                aria-hidden="true"
              >
                <path
                  fillRule="evenodd"
                  clipRule="evenodd"
                  d="M8.86 1.5a1 1 0 0 0-1.72 0L1.14 12.5a1 1 0 0 0 .86 1.5h12a1 1 0 0 0 .86-1.5L8.86 1.5zM8 5a.75.75 0 0 1 .75.75v3.5a.75.75 0 0 1-1.5 0v-3.5A.75.75 0 0 1 8 5zm0 7.25a.875.875 0 1 0 0-1.75.875.875 0 0 0 0 1.75z"
                />
              </svg>
            ) : syncState === "offline" ? (
              <svg
                className="h-3.5 w-3.5 shrink-0"
                viewBox="0 0 16 16"
                fill="currentColor"
                aria-hidden="true"
              >
                <path
                  fillRule="evenodd"
                  clipRule="evenodd"
                  d="M8 1a7 7 0 1 0 0 14A7 7 0 0 0 8 1zM4 7.25a.75.75 0 0 0 0 1.5h8a.75.75 0 0 0 0-1.5H4z"
                />
              </svg>
            ) : syncState === "queue" ? (
              <svg
                className="h-3.5 w-3.5 shrink-0"
                viewBox="0 0 16 16"
                fill="currentColor"
                aria-hidden="true"
              >
                <path
                  fillRule="evenodd"
                  clipRule="evenodd"
                  d="M8 1a7 7 0 1 0 0 14A7 7 0 0 0 8 1zm.75 3.5a.75.75 0 0 0-1.5 0v3.75c0 .2.08.39.22.53l2.25 2.25a.75.75 0 1 0 1.06-1.06L8.75 7.94V4.5z"
                />
              </svg>
            ) : syncState === "synced" ? (
              <svg
                className="h-3.5 w-3.5 shrink-0"
                viewBox="0 0 16 16"
                fill="currentColor"
                aria-hidden="true"
              >
                <path
                  fillRule="evenodd"
                  clipRule="evenodd"
                  d="M8 1a7 7 0 1 0 0 14A7 7 0 0 0 8 1zm3.78 5.28a.75.75 0 0 0-1.06-1.06L7 8.94 5.28 7.22a.75.75 0 0 0-1.06 1.06l2.25 2.25a.75.75 0 0 0 1.06 0l4.25-4.25z"
                />
              </svg>
            ) : (
              <svg
                className="h-3.5 w-3.5 shrink-0"
                viewBox="0 0 16 16"
                fill="currentColor"
                aria-hidden="true"
              >
                <path
                  fillRule="evenodd"
                  clipRule="evenodd"
                  d="M3 2a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V4a2 2 0 0 0-2-2H3zm2 7.5a1 1 0 1 0 0 2h6a1 1 0 1 0 0-2H5z"
                />
              </svg>
            )}
            {statusText && <span className="fade-text">{statusText}</span>}
          </button>
          <span
            title={`${completedTodayCount} selesai hari ini · ${completedWeekCount} minggu ini`}
            aria-label={`${completedTodayCount} selesai hari ini, ${completedWeekCount} selesai minggu ini`}
            className="ml-auto shrink-0 rounded-full bg-surface-strong px-1.5 py-0.5 font-display text-[10px] font-semibold tracking-tight text-st-ok tabular-nums"
          >
            ✓ {completedTodayCount}
          </span>
          {updateStatus.status === "available" && (
            <button
              type="button"
              onClick={onDownloadUpdate}
              aria-label={`Update${updateStatus.version ? ` v${updateStatus.version}` : ""} tersedia · Klik untuk unduh`}
              title={`Update${updateStatus.version ? ` v${updateStatus.version}` : ""} tersedia · Klik untuk unduh`}
              className="relative flex h-4 w-4 shrink-0 cursor-pointer items-center justify-center rounded-full transition hover:bg-ink/10 focus-visible:outline-2 focus-visible:outline-ink after:absolute after:-inset-2 after:content-['']"
            >
              <span
                aria-hidden="true"
                className="h-2 w-2 rounded-full bg-[#38bdf8]"
              />
            </button>
          )}
        </div>

        <div className="flex shrink-0 items-center gap-1 rounded-xl bg-surface p-1">
          {onOpenPalette && (
            <button
              type="button"
              onClick={onOpenPalette}
              aria-label="Cari tugas atau perintah"
              title="Cari tugas atau perintah (Ctrl+K)"
              className="relative flex h-7 w-7 items-center justify-center rounded-full bg-surface-strong text-ink transition hover:bg-surface-hover active:bg-surface-press focus-visible:outline-2 focus-visible:outline-ink after:absolute after:-inset-0.5 after:content-['']"
            >
              <svg
                className="h-3.5 w-3.5"
                viewBox="0 0 16 16"
                fill="currentColor"
                aria-hidden="true"
              >
                <path
                  fillRule="evenodd"
                  clipRule="evenodd"
                  d="M11.5 7a4.5 4.5 0 1 1-9 0 4.5 4.5 0 0 1 9 0zm-.82 4.74a6 6 0 1 1 1.06-1.06l3.04 3.04a.75.75 0 1 1-1.06 1.06l-3.04-3.04z"
                />
              </svg>
            </button>
          )}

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
            className={`relative flex h-7 w-7 items-center justify-center rounded-full transition focus-visible:outline-2 focus-visible:outline-ink after:absolute after:-inset-0.5 after:content-[''] ${
              isPinned
                ? "bg-[#f4d18c] text-on-card hover:bg-[#ecc474]"
                : "bg-surface-strong text-ink hover:bg-surface-hover active:bg-surface-press"
            }`}
          >
            <svg
              className={`h-3.5 w-3.5 transition-transform duration-200 ${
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
            className="relative flex h-7 w-7 items-center justify-center rounded-full bg-surface-strong text-ink transition hover:bg-[#f3b9aa] hover:text-on-card active:bg-[#eba896] focus-visible:outline-2 focus-visible:outline-ink after:absolute after:-inset-0.5 after:content-['']"
          >
            <svg
              className="h-3.5 w-3.5"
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
          className="flex items-center gap-2 rounded-xl bg-surface-strong px-2.5 py-1.5 text-[10.5px] font-medium text-muted"
        >
          <span
            aria-hidden="true"
            className="h-2 w-2 shrink-0 rounded-full bg-st-info"
          />
          <span className="fade-text">
            Mengunduh update
            {updateStatus.version ? ` v${updateStatus.version}` : ""}...
          </span>
        </div>
      )}

      {updateStatus.status === "ready" && (
        <div
          role="status"
          aria-live="polite"
          className="flex items-center justify-between gap-2 rounded-xl bg-st-ok/15 px-2.5 py-1.5 text-xs text-st-ok"
        >
          <span className="fade-text text-[10.5px] font-bold">
            {restartConfirmPending
              ? "Draft belum tersimpan · Klik lagi"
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
            className="shrink-0 cursor-pointer rounded-full bg-ink px-2.5 py-0.5 font-display text-[10px] font-semibold text-canvas transition hover:opacity-90 focus-visible:outline-2 focus-visible:outline-ink"
          >
            {restartConfirmPending ? "Restart" : "Restart sekarang"}
          </button>
        </div>
      )}

      {authExpired && (
        <div
          role="alert"
          className="flex items-center justify-between gap-2 rounded-xl bg-tint-danger px-2.5 py-1.5 text-xs text-st-stuck"
        >
          <span className="fade-text text-[10.5px] font-bold">
            Sesi Google habis
          </span>
          <button
            type="button"
            onClick={onRelogin}
            aria-label="Login ulang Google"
            className="shrink-0 rounded-full bg-ink px-2.5 py-0.5 font-display text-[10px] font-semibold text-canvas transition hover:opacity-90 focus-visible:outline-2 focus-visible:outline-ink"
          >
            Login ulang
          </button>
        </div>
      )}

      {wakeSecondsLeft !== null && wakeSecondsLeft > 0 && (
        <div
          role="status"
          aria-live="polite"
          className="flex items-center justify-between gap-2 rounded-xl bg-[#f4d18c] px-2.5 py-1.5 text-xs text-on-card"
        >
          <div className="flex min-w-0 items-center gap-2">
            <span className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-on-card text-[#f4d18c]">
              <svg
                className="h-2.5 w-2.5"
                viewBox="0 0 16 16"
                fill="currentColor"
                aria-hidden="true"
              >
                <path d="M8 1a4 4 0 0 0-4 4v3.5L2.5 10.5V12h11v-1.5L12 8.5V5a4 4 0 0 0-4-4zm-2 12a2 2 0 1 0 4 0H6z" />
              </svg>
            </span>
            <span className="fade-text text-[11px] font-bold tracking-wide tabular-nums">
              Waktunya cek tugas · {wakeSecondsLeft}s
            </span>
          </div>
          <button
            type="button"
            onClick={onHoldWake}
            aria-label="Tahan panel tetap terbuka"
            className="shrink-0 rounded-full bg-on-card px-2.5 py-0.5 font-display text-[10px] font-semibold uppercase text-[#f4d18c] transition hover:opacity-90 focus-visible:outline-2 focus-visible:outline-on-card"
          >
            Tahan
          </button>
        </div>
      )}

      {failedOpsCount > 0 && (
        <div
          role="alert"
          className="flex items-center justify-between gap-2 rounded-xl bg-tint-danger-deep px-2.5 py-1.5 text-xs text-st-stuck"
        >
          <span className="fade-text text-[10.5px] font-bold tabular-nums">
            {failedOpsCount} perubahan gagal
          </span>
          <div className="flex shrink-0 items-center gap-1">
            <button
              type="button"
              onClick={onRetryFailedOps}
              disabled={isSyncing}
              aria-label="Coba lagi perubahan yang gagal"
              className="rounded-full bg-[#f3b9aa] px-2 py-0.5 font-display text-[10px] font-semibold text-on-card transition hover:opacity-90 focus-visible:outline-2 focus-visible:outline-ink disabled:opacity-50"
            >
              Coba lagi
            </button>
            <button
              type="button"
              onClick={onDiscardFailedOps}
              disabled={isSyncing}
              aria-label="Buang perubahan yang gagal"
              className="rounded-full bg-tint-danger px-2 py-0.5 font-display text-[10px] font-semibold text-st-stuck transition hover:bg-tint-danger-strong focus-visible:outline-2 focus-visible:outline-ink disabled:opacity-50"
            >
              Buang
            </button>
          </div>
        </div>
      )}

      {errorMessage && (
        <div
          role="alert"
          className="flex items-start justify-between gap-2 rounded-xl bg-tint-danger-deep px-2.5 py-1.5 text-[11px] text-st-stuck"
        >
          <span className="min-w-0 flex-1">{errorMessage}</span>
          <button
            type="button"
            onClick={onDismissError}
            aria-label="Tutup pesan error"
            title="Tutup pesan error"
            className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-tint-danger text-st-stuck transition hover:bg-tint-danger-strong focus-visible:outline-2 focus-visible:outline-ink"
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
