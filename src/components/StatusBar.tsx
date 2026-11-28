import { Pin, PinOff, RefreshCw, X } from "lucide-react";

interface StatusBarProps {
  authExpired: boolean;
  offlineQueueCount: number;
  isOffline: boolean;
  isSyncing: boolean;
  isPinned: boolean;
  lastSyncedAt: string | null;
  errorMessage: string | null;
  onRefresh: () => void;
  onTogglePin: () => void;
  onClose: () => void;
  onRelogin: () => void;
  onDismissError: () => void;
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
  isOffline,
  isSyncing,
  isPinned,
  lastSyncedAt,
  errorMessage,
  onRefresh,
  onTogglePin,
  onClose,
  onRelogin,
  onDismissError,
}: StatusBarProps) {
  const statusLabel = isSyncing
    ? "Sinkronisasi..."
    : isOffline
      ? offlineQueueCount > 0
        ? `Offline (${offlineQueueCount})`
        : "Offline"
      : offlineQueueCount > 0
        ? `Antrean (${offlineQueueCount})`
        : lastSyncedAt
          ? "Tersinkron"
          : "Belum sinkron";

  const dotClass = isSyncing
    ? "bg-[#4EA8DE]"
    : isOffline || offlineQueueCount > 0 || authExpired
      ? "bg-[#F59E0B]"
      : "bg-[#3FB950]";

  const iconButtonBase =
    "inline-flex h-7 w-7 items-center justify-center rounded-md border text-[#E6EDF3] transition-colors disabled:opacity-50";

  return (
    <header aria-label="Bilah status dan kontrol" className="space-y-2">
      <h1 className="sr-only">Daftar Tugas</h1>

      <div className="flex items-center justify-between gap-2 border-b border-white/[0.1] pb-2">
        <div
          className="flex min-w-0 items-center gap-1.5 text-xs text-[#B1BAC4]"
          title={formatSyncTooltip(lastSyncedAt)}
        >
          <span
            aria-hidden="true"
            className={`h-2 w-2 shrink-0 rounded-full ${dotClass}`}
          />
          <span className="truncate font-medium">{statusLabel}</span>
        </div>

        <div className="flex shrink-0 items-center gap-1">
          <button
            type="button"
            onClick={onRefresh}
            disabled={isSyncing}
            aria-label="Sinkron sekarang"
            title={isSyncing ? "Sedang menyinkronkan..." : "Sinkron sekarang"}
            className={`${iconButtonBase} border-white/[0.12] bg-white/[0.06] hover:border-[#4EA8DE]/80 hover:bg-white/[0.11] active:bg-white/[0.16]`}
          >
            <RefreshCw
              size={14}
              aria-hidden="true"
              className={isSyncing ? "animate-spin" : ""}
            />
          </button>

          <button
            type="button"
            onClick={onTogglePin}
            aria-pressed={isPinned}
            aria-label={
              isPinned
                ? "Lepas pin sidebar"
                : "Pin sidebar agar tetap terbuka"
            }
            title={
              isPinned
                ? "Dipin. Klik untuk melepas pin"
                : "Pin sidebar agar tetap terbuka"
            }
            className={`${iconButtonBase} ${
              isPinned
                ? "border-[#4EA8DE] bg-[#4EA8DE]/20 text-[#E6EDF3] hover:bg-[#4EA8DE]/30 active:bg-[#4EA8DE]/35"
                : "border-white/[0.12] bg-white/[0.06] hover:border-[#4EA8DE]/80 hover:bg-white/[0.11] active:bg-white/[0.16]"
            }`}
          >
            {isPinned ? (
              <PinOff size={14} aria-hidden="true" />
            ) : (
              <Pin size={14} aria-hidden="true" />
            )}
          </button>

          <button
            type="button"
            onClick={onClose}
            aria-label="Tutup sidebar"
            title="Tutup sidebar (Alt+Shift+T)"
            className={`${iconButtonBase} border-white/[0.12] bg-white/[0.06] hover:border-[#4EA8DE]/80 hover:bg-white/[0.11] active:bg-white/[0.16]`}
          >
            <X size={14} aria-hidden="true" />
          </button>
        </div>
      </div>

      {authExpired && (
        <div
          role="alert"
          className="flex items-center justify-between gap-2 rounded-md border border-[#78561A] bg-[#2A2212]/95 px-2.5 py-2 text-xs text-[#FCD34D]"
        >
          <span>Sesi Google habis. Login ulang</span>
          <button
            type="button"
            onClick={onRelogin}
            className="shrink-0 rounded border border-[#A67C2E] bg-[#3B2F18] px-2 py-0.5 font-medium text-[#FCD34D] transition-colors hover:bg-[#4A3B1E] active:bg-[#574524]"
          >
            Login ulang
          </button>
        </div>
      )}

      {errorMessage && (
        <div
          role="alert"
          className="flex items-start justify-between gap-2 rounded-md border border-[#7F2F2F] bg-[#2A1618]/95 px-2.5 py-2 text-xs text-[#FCA5A5]"
        >
          <span className="min-w-0 flex-1">{errorMessage}</span>
          <button
            type="button"
            onClick={onDismissError}
            aria-label="Tutup pesan error"
            title="Tutup pesan error"
            className="inline-flex h-5 w-5 shrink-0 items-center justify-center rounded text-[#FCA5A5] transition-colors hover:bg-[#3E2023] active:bg-[#4F282C]"
          >
            <X size={13} aria-hidden="true" />
          </button>
        </div>
      )}
    </header>
  );
}
