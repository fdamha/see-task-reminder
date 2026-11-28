interface StatusBarProps {
  authExpired: boolean;
  offlineQueueCount: number;
  isOffline: boolean;
  isSyncing: boolean;
  lastSyncedAt: string | null;
  errorMessage: string | null;
  onRefresh: () => void;
  onRelogin: () => void;
  onDismissError: () => void;
}

function formatSyncTime(iso: string | null): string {
  if (!iso) {
    return "Belum sinkron";
  }
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) {
    return "Data lokal";
  }
  const hh = String(date.getHours()).padStart(2, "0");
  const mm = String(date.getMinutes()).padStart(2, "0");
  return `Sinkron ${hh}:${mm}`;
}

export function StatusBar({
  authExpired,
  offlineQueueCount,
  isOffline,
  isSyncing,
  lastSyncedAt,
  errorMessage,
  onRefresh,
  onRelogin,
  onDismissError,
}: StatusBarProps) {
  const statusLabel = isOffline
    ? offlineQueueCount > 0
      ? `Offline, ${offlineQueueCount} antrean tertunda`
      : "Offline, memakai cache lokal"
    : offlineQueueCount > 0
      ? `${offlineQueueCount} antrean menunggu sinkron`
      : formatSyncTime(lastSyncedAt);

  return (
    <section aria-label="Status sinkronisasi" className="space-y-2">
      {authExpired && (
        <div
          role="alert"
          className="flex items-center justify-between gap-2 rounded-md border border-[#78561A] bg-[#2A2212] px-2.5 py-2 text-xs text-[#FCD34D]"
        >
          <span>Sesi Google habis, login ulang</span>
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
          className="flex items-start justify-between gap-2 rounded-md border border-[#7F2F2F] bg-[#2A1618] px-2.5 py-2 text-xs text-[#FCA5A5]"
        >
          <span>{errorMessage}</span>
          <button
            type="button"
            onClick={onDismissError}
            aria-label="Tutup pesan error"
            className="shrink-0 rounded px-1.5 py-0.5 text-[#FCA5A5] hover:bg-[#3E2023]"
          >
            Tutup
          </button>
        </div>
      )}

      <div className="flex items-center justify-between gap-2 text-xs text-[#9AA4B2]">
        <div className="flex min-w-0 items-center gap-1.5">
          {(isOffline || offlineQueueCount > 0) && (
            <span
              aria-hidden="true"
              className="h-2 w-2 shrink-0 rounded-full bg-[#F59E0B]"
            />
          )}
          <span className="truncate">{statusLabel}</span>
        </div>

        <button
          type="button"
          onClick={onRefresh}
          disabled={isSyncing}
          aria-label="Sinkron sekarang"
          className="inline-flex shrink-0 items-center gap-1 rounded border border-[#636E7B] bg-[#1B1F24] px-2 py-0.5 text-xs font-medium text-[#E6EDF3] transition-colors hover:border-[#4EA8DE] hover:bg-[#232931] active:bg-[#2B333D] disabled:opacity-50"
        >
          <svg
            aria-hidden="true"
            viewBox="0 0 16 16"
            className={`h-3 w-3 ${isSyncing ? "animate-spin" : ""}`}
            fill="none"
            stroke="currentColor"
            strokeWidth="1.75"
            strokeLinecap="round"
            strokeLinejoin="round"
          >
            <path d="M13.5 8a5.5 5.5 0 1 1-1.4-3.7" />
            <path d="M13.5 3v2.5H11" />
          </svg>
          <span>{isSyncing ? "Sinkron..." : "Refresh"}</span>
        </button>
      </div>
    </section>
  );
}
