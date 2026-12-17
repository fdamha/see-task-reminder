use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    App, AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, Position, Size,
    WebviewWindow, WindowEvent,
};

pub const EVENT_SIDEBAR_STATE_CHANGED: &str = "sidebar-state-changed";
pub const EVENT_SIDEBAR_WILL_CLOSE: &str = "sidebar-will-close";
pub const EVENT_QUICK_CAPTURE_OPENED: &str = "quick-capture-opened";
pub const EVENT_QUICK_CAPTURE_CLOSED: &str = "quick-capture-closed";
pub const EVENT_TRAY_SYNC_NOW: &str = "tray-sync-now";
pub const EVENT_TRAY_RELOGIN_GOOGLE: &str = "tray-relogin-google";
pub const EVENT_FOCUS_MODE_CHANGED: &str = "focus-mode-changed";
pub const EVENT_THEME_MODE_CHANGED: &str = "theme-mode-changed";
pub const EVENT_UPDATE_STATUS: &str = "update-status";
pub const EVENT_TRAY_INSTALL_UPDATE: &str = "tray-install-update";

const MAIN_WINDOW_LABEL: &str = "main";
const COLLAPSED_WIDTH_LOGICAL: f64 = 22.0;
const COLLAPSED_HEIGHT_LOGICAL: f64 = 144.0;
const EXPANDED_WIDTH_LOGICAL: f64 = 378.0;
const EXPANDED_HEIGHT_RATIO: f64 = 0.80;
const MIN_EXPANDED_HEIGHT_LOGICAL: f64 = 320.0;
const PANEL_HEIGHT_SKIP_THRESHOLD_LOGICAL: f64 = 4.0;
const HEIGHT_ANIM_DURATION: Duration = Duration::from_millis(180);
const HEIGHT_ANIM_FRAME_INTERVAL: Duration = Duration::from_millis(16);
const NOTCH_EDGE_MARGIN_RATIO: f64 = 0.15;
const DEFAULT_NOTCH_Y_RATIO: f64 = 0.5;
const QUICK_CAPTURE_WIDTH_LOGICAL: f64 = 378.0;
const QUICK_CAPTURE_HEIGHT_LOGICAL: f64 = 88.0;
const CLIPBOARD_MAX_CHARS: usize = 500;
const TRAY_BLUR_DEBOUNCE: Duration = Duration::from_millis(320);
const ANIMATED_CLOSE_FALLBACK_TIMEOUT: Duration = Duration::from_millis(260);
const FOCUS_MODE_ONE_HOUR: Duration = Duration::from_secs(3600);
#[cfg(target_os = "windows")]
const OUTSIDE_CLICK_POLL_INTERVAL: Duration = Duration::from_millis(30);
#[cfg(target_os = "windows")]
const FOCUS_POLL_INTERVAL: Duration = Duration::from_secs(2);

const TRAY_TOGGLE_ID: &str = "tray_toggle_sidebar";
const TRAY_FOCUS_1H_ID: &str = "tray_focus_1h";
const TRAY_FOCUS_INDEF_ID: &str = "tray_focus_until_off";
const TRAY_RESET_NOTCH_ID: &str = "tray_reset_notch";
const TRAY_OPEN_DATA_DIR_ID: &str = "tray_open_data_dir";
const TRAY_SYNC_ID: &str = "tray_sync_now";
const TRAY_RELOGIN_ID: &str = "tray_relogin_google";
const TRAY_THEME_SYSTEM_ID: &str = "tray_theme_system";
const TRAY_THEME_LIGHT_ID: &str = "tray_theme_light";
const TRAY_THEME_DARK_ID: &str = "tray_theme_dark";
const TRAY_AUTOSTART_ID: &str = "tray_autostart";
const TRAY_UPDATE_ID: &str = "tray_check_update";
const TRAY_VERSION_ID: &str = "tray_version";
const TRAY_QUIT_ID: &str = "tray_quit";

#[cfg(any(desktop, test))]
const AUTOSTART_INIT_MARKER: &str = ".autostart-initialized";
#[cfg(desktop)]
const UPDATER_INITIAL_DELAY: Duration = Duration::from_secs(15);
#[cfg(desktop)]
const UPDATER_CHECK_INTERVAL: Duration = Duration::from_secs(86_400);

fn debug_tray_log(msg: &str) {
    #[cfg(debug_assertions)]
    {
        use std::io::Write;
        static LOG_LOCK: Mutex<()> = Mutex::new(());
        static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        let elapsed = START.get_or_init(Instant::now).elapsed().as_millis();
        let Some(base) = std::env::var_os("APPDATA") else {
            return;
        };
        let dir = std::path::PathBuf::from(base).join("SeeTaskReminder");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("tray-debug.log");
        let _guard = LOG_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        // shortcut: stop logging past 1 MB (no rotation); upgrade if the log is ever needed long-term.
        if std::fs::metadata(&path).map_or(false, |m| m.len() > 1_000_000) {
            return;
        }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(
                f,
                "[DEBUG-tray +{:>7}ms tid={:?}] {}",
                elapsed,
                std::thread::current().id(),
                msg
            );
            let _ = f.flush();
        }
    }
    #[cfg(not(debug_assertions))]
    let _ = msg;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum ManualFocusMode {
    #[default]
    Off,
    OneHour,
    UntilOff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PendingClose {
    seq: u64,
    restore_focus: bool,
    allow_when_pinned: bool,
}

#[derive(Clone, serde::Serialize)]
struct SidebarWillClosePayload {
    seq: u64,
    reason: &'static str,
}

#[derive(Clone, serde::Serialize)]
struct QuickCaptureOpenedPayload {
    prefill: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatusPayload {
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manual: Option<bool>,
}

impl Default for UpdateStatusPayload {
    fn default() -> Self {
        Self {
            status: "idle".to_string(),
            version: None,
            message: None,
            manual: None,
        }
    }
}

#[cfg(desktop)]
struct PendingUpdate {
    update: tauri_plugin_updater::Update,
    bytes: Option<Vec<u8>>,
}

pub struct WindowCtrlState {
    is_open: AtomicBool,
    is_quick_capture: AtomicBool,
    is_pinned: AtomicBool,
    main_hwnd: AtomicIsize,
    close_seq: AtomicU64,
    pending_close: Mutex<Option<PendingClose>>,
    last_blur_collapse: Mutex<Option<Instant>>,
    poll_wakeup: (Mutex<()>, Condvar),
    focus_mode_manual: AtomicBool,
    focus_mode_fullscreen: AtomicBool,
    focus_mode_kind: Mutex<(ManualFocusMode, Option<Instant>)>,
    notch_y_ratio: Mutex<f64>,
    expanded_height_logical: Mutex<Option<f64>>,
    current_height_logical: Mutex<Option<f64>>,
    height_anim_gen: AtomicU64,
    update_status: Mutex<UpdateStatusPayload>,
    update_op_in_flight: AtomicBool,
    #[cfg(desktop)]
    pending_update: Mutex<Option<PendingUpdate>>,
    // Gate tray menu handles out of unit tests so dropping WindowCtrlState does not link Comctl32 v6 without a manifest.
    #[cfg(not(test))]
    tray_update_item: Mutex<Option<MenuItem<tauri::Wry>>>,
    #[cfg(not(test))]
    tray_autostart_item: Mutex<Option<CheckMenuItem<tauri::Wry>>>,
    #[cfg(not(test))]
    tray_theme_items: Mutex<
        Option<(
            CheckMenuItem<tauri::Wry>,
            CheckMenuItem<tauri::Wry>,
            CheckMenuItem<tauri::Wry>,
        )>,
    >,
}

impl Default for WindowCtrlState {
    fn default() -> Self {
        Self {
            is_open: AtomicBool::new(false),
            is_quick_capture: AtomicBool::new(false),
            is_pinned: AtomicBool::new(false),
            main_hwnd: AtomicIsize::new(0),
            close_seq: AtomicU64::new(0),
            pending_close: Mutex::new(None),
            last_blur_collapse: Mutex::new(None),
            poll_wakeup: (Mutex::new(()), Condvar::new()),
            focus_mode_manual: AtomicBool::new(false),
            focus_mode_fullscreen: AtomicBool::new(false),
            focus_mode_kind: Mutex::new((ManualFocusMode::Off, None)),
            notch_y_ratio: Mutex::new(DEFAULT_NOTCH_Y_RATIO),
            expanded_height_logical: Mutex::new(None),
            current_height_logical: Mutex::new(None),
            height_anim_gen: AtomicU64::new(0),
            update_status: Mutex::new(UpdateStatusPayload::default()),
            update_op_in_flight: AtomicBool::new(false),
            #[cfg(desktop)]
            pending_update: Mutex::new(None),
            #[cfg(not(test))]
            tray_update_item: Mutex::new(None),
            #[cfg(not(test))]
            tray_autostart_item: Mutex::new(None),
            #[cfg(not(test))]
            tray_theme_items: Mutex::new(None),
        }
    }
}

static TRAY_FOCUS_ITEMS: Mutex<Option<(CheckMenuItem<tauri::Wry>, CheckMenuItem<tauri::Wry>)>> =
    Mutex::new(None);

fn sync_tray_focus_checkmarks(mode: ManualFocusMode) {
    // Skip tray menu calls in unit tests so the test harness does not link Comctl32 v6 symbols without a manifest.
    #[cfg(not(test))]
    if let Some((item_1h, item_indef)) = TRAY_FOCUS_ITEMS
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_ref()
    {
        let _ = item_1h.set_checked(mode == ManualFocusMode::OneHour);
        let _ = item_indef.set_checked(mode == ManualFocusMode::UntilOff);
    }
    #[cfg(test)]
    let _ = mode;
}

fn sync_tray_theme_checkmarks(app: &AppHandle, mode: &str) {
    #[cfg(not(test))]
    if let Some((item_system, item_light, item_dark)) = app
        .state::<WindowCtrlState>()
        .tray_theme_items
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .as_ref()
    {
        let _ = item_system.set_checked(mode == "system");
        let _ = item_light.set_checked(mode == "light");
        let _ = item_dark.set_checked(mode == "dark");
    }
    #[cfg(test)]
    let _ = (app, mode);
}

fn apply_theme_mode(app: &AppHandle, mode: &str) -> Result<(), String> {
    let valid = crate::storage::save_theme_mode(mode)?;
    sync_tray_theme_checkmarks(app, valid);
    let _ = app.emit(EVENT_THEME_MODE_CHANGED, valid);
    Ok(())
}

impl WindowCtrlState {
    pub fn is_open(&self) -> bool {
        self.is_open.load(Ordering::SeqCst)
    }

    pub fn is_quick_capture(&self) -> bool {
        self.is_quick_capture.load(Ordering::SeqCst)
    }

    pub fn is_pinned(&self) -> bool {
        self.is_pinned.load(Ordering::SeqCst)
    }

    pub fn set_pinned(&self, pinned: bool) -> bool {
        self.is_pinned.store(pinned, Ordering::SeqCst);
        if pinned {
            self.cancel_pending_close(None);
        }
        self.notify_poll_state();
        pinned
    }

    fn begin_pending_close(&self, restore_focus: bool, allow_when_pinned: bool) -> Option<u64> {
        if !self.is_open()
            || self.is_quick_capture()
            || (!allow_when_pinned && self.is_pinned())
        {
            return None;
        }
        let mut guard = self
            .pending_close
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if guard.is_some() {
            return None;
        }
        let seq = self.close_seq.fetch_add(1, Ordering::SeqCst) + 1;
        *guard = Some(PendingClose {
            seq,
            restore_focus,
            allow_when_pinned,
        });
        Some(seq)
    }

    fn has_pending_close(&self, seq: u64) -> bool {
        self.pending_close
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .is_some_and(|p| p.seq == seq)
    }

    fn has_any_pending_close(&self) -> bool {
        self.pending_close
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .is_some()
    }

    /// While a close is pending the window is not resized, but the requested height is kept
    /// so a cancelled close restores to it. Returns true when the request was deferred.
    fn defer_height_during_close(&self, logical_height: f64) -> bool {
        let guard = self
            .pending_close
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if guard.is_none() {
            return false;
        }
        // Held across the store so a concurrent cancel cannot restore a stale height.
        self.set_expanded_height_logical(Some(logical_height));
        true
    }

    /// Height must be restored after a cancel whenever the panel is still open and no new close
    /// is pending, even if the pending close was already dropped (e.g. by pinning).
    fn needs_height_restore_after_cancel(&self) -> bool {
        self.is_open() && !self.is_quick_capture() && !self.has_any_pending_close()
    }

    fn take_pending_close(&self, seq: u64) -> Option<PendingClose> {
        let mut guard = self
            .pending_close
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let pending = match *guard {
            Some(p) if p.seq == seq => {
                *guard = None;
                p
            }
            _ => return None,
        };
        drop(guard);
        if self.is_open() && (pending.allow_when_pinned || !self.is_pinned()) {
            Some(pending)
        } else {
            None
        }
    }

    fn cancel_pending_close(&self, seq: Option<u64>) -> bool {
        let mut guard = self
            .pending_close
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        match seq {
            Some(target_seq) => {
                if guard.is_some_and(|p| p.seq == target_seq) {
                    *guard = None;
                    self.close_seq.fetch_add(1, Ordering::SeqCst);
                    true
                } else {
                    false
                }
            }
            None => {
                let had_pending = guard.take().is_some();
                self.close_seq.fetch_add(1, Ordering::SeqCst);
                had_pending
            }
        }
    }

    fn set_main_hwnd(&self, hwnd: isize) {
        self.main_hwnd.store(hwnd, Ordering::SeqCst);
    }

    fn main_hwnd(&self) -> isize {
        self.main_hwnd.load(Ordering::SeqCst)
    }

    fn should_collapse_on_blur(&self) -> bool {
        (self.is_open() && !self.is_pinned()) || self.is_quick_capture()
    }

    #[cfg(target_os = "windows")]
    fn should_poll_outside_click(&self) -> bool {
        (self.is_open() && !self.is_pinned()) || self.is_quick_capture()
    }

    fn notify_poll_state(&self) {
        let _guard = self
            .poll_wakeup
            .0
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        self.poll_wakeup.1.notify_all();
    }

    fn swap_open(&self, open: bool) -> bool {
        let prev = self.is_open.swap(open, Ordering::SeqCst);
        self.notify_poll_state();
        prev
    }

    fn swap_quick_capture(&self, open: bool) -> bool {
        let prev = self.is_quick_capture.swap(open, Ordering::SeqCst);
        self.notify_poll_state();
        prev
    }

    fn record_blur_collapse(&self) {
        *self
            .last_blur_collapse
            .lock()
            .unwrap_or_else(|p| p.into_inner()) = Some(Instant::now());
    }

    fn collapsed_by_blur_recently(&self) -> bool {
        self.last_blur_collapse
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .is_some_and(|t| t.elapsed() < TRAY_BLUR_DEBOUNCE)
    }

    fn expire_manual_focus_if_needed(&self, now: Instant) -> bool {
        if !self.focus_mode_manual.load(Ordering::SeqCst) {
            return false;
        }
        let expired = {
            let mut guard = self
                .focus_mode_kind
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            if let (_, Some(deadline)) = *guard {
                if now >= deadline {
                    *guard = (ManualFocusMode::Off, None);
                    self.focus_mode_manual.store(false, Ordering::SeqCst);
                    true
                } else {
                    false
                }
            } else {
                false
            }
        };
        if expired {
            sync_tray_focus_checkmarks(ManualFocusMode::Off);
        }
        expired
    }

    fn set_manual_focus_at(
        &self,
        next: ManualFocusMode,
        now: Instant,
    ) -> (ManualFocusMode, bool) {
        self.expire_manual_focus_if_needed(now);
        let mut guard = self
            .focus_mode_kind
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        match next {
            ManualFocusMode::Off => {
                *guard = (ManualFocusMode::Off, None);
                self.focus_mode_manual.store(false, Ordering::SeqCst);
            }
            ManualFocusMode::OneHour => {
                *guard = (ManualFocusMode::OneHour, Some(now + FOCUS_MODE_ONE_HOUR));
                self.focus_mode_manual.store(true, Ordering::SeqCst);
            }
            ManualFocusMode::UntilOff => {
                *guard = (ManualFocusMode::UntilOff, None);
                self.focus_mode_manual.store(true, Ordering::SeqCst);
            }
        }
        drop(guard);
        (next, self.is_focus_mode_active_at(now))
    }

    fn toggle_manual_focus_at(
        &self,
        target: ManualFocusMode,
        now: Instant,
    ) -> (ManualFocusMode, bool) {
        self.expire_manual_focus_if_needed(now);
        let current = self
            .focus_mode_kind
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .0;
        let next = if current == target {
            ManualFocusMode::Off
        } else {
            target
        };
        self.set_manual_focus_at(next, now)
    }

    fn set_fullscreen_focus(&self, active: bool) {
        self.focus_mode_fullscreen.store(active, Ordering::SeqCst);
    }

    fn is_focus_mode_active_at(&self, now: Instant) -> bool {
        self.expire_manual_focus_if_needed(now);
        self.focus_mode_manual.load(Ordering::SeqCst)
            || self.focus_mode_fullscreen.load(Ordering::SeqCst)
    }

    pub fn is_focus_mode_active(&self) -> bool {
        self.is_focus_mode_active_at(Instant::now())
    }

    pub fn notch_y_ratio(&self) -> f64 {
        *self
            .notch_y_ratio
            .lock()
            .unwrap_or_else(|p| p.into_inner())
    }

    pub fn set_notch_y_ratio_mem(&self, ratio: f64) -> f64 {
        let clamped = crate::storage::clamp_notch_y_ratio(ratio);
        *self
            .notch_y_ratio
            .lock()
            .unwrap_or_else(|p| p.into_inner()) = clamped;
        clamped
    }

    pub fn expanded_height_logical(&self) -> Option<f64> {
        *self
            .expanded_height_logical
            .lock()
            .unwrap_or_else(|p| p.into_inner())
    }

    pub fn set_expanded_height_logical(&self, height: Option<f64>) {
        *self
            .expanded_height_logical
            .lock()
            .unwrap_or_else(|p| p.into_inner()) = height;
    }

    pub fn current_height_logical(&self) -> Option<f64> {
        *self
            .current_height_logical
            .lock()
            .unwrap_or_else(|p| p.into_inner())
    }

    pub fn set_current_height_logical(&self, height: Option<f64>) {
        *self
            .current_height_logical
            .lock()
            .unwrap_or_else(|p| p.into_inner()) = height;
    }

    fn bump_height_anim_gen(&self) -> u64 {
        self.height_anim_gen.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn can_apply_height_tween_frame(&self, anim_gen: u64) -> bool {
        self.height_anim_gen.load(Ordering::SeqCst) == anim_gen
            && self.is_open()
            && !self.is_quick_capture()
            && !self.has_any_pending_close()
    }
}

pub(crate) fn is_ignored_foreground_class(class_name: &str) -> bool {
    matches!(
        class_name,
        "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "Progman"
            | "WorkerW"
            | "NotifyIconOverflowWindow"
            | "TaskListThumbnailWnd"
    )
}

pub(crate) fn is_taskbar_or_tray_class(class_name: &str) -> bool {
    matches!(
        class_name,
        "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "NotifyIconOverflowWindow"
    )
}

pub(crate) fn is_fullscreen_notification_state(state: i32) -> bool {
    // QUNS_BUSY (2), QUNS_RUNNING_D3D_FULL_SCREEN (3), QUNS_PRESENTATION_MODE (4).
    matches!(state, 2 | 3 | 4)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkArea {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

fn normalized_scale(scale_factor: f64) -> f64 {
    if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    }
}

fn notch_y_clamped_to_work_area(work_area: WorkArea, height: u32, notch_y_ratio: f64) -> i32 {
    let ratio = crate::storage::clamp_notch_y_ratio(notch_y_ratio);
    let min_center = work_area.y as f64 + work_area.height as f64 * NOTCH_EDGE_MARGIN_RATIO;
    let max_center = work_area.y as f64 + work_area.height as f64 * (1.0 - NOTCH_EDGE_MARGIN_RATIO);
    let center_y = min_center + ratio * (max_center - min_center);
    let desired_y = (center_y - height as f64 / 2.0).round() as i32;
    let min_y = work_area.y;
    let max_y = work_area.y + work_area.height.saturating_sub(height) as i32;
    desired_y.clamp(min_y, max_y)
}

pub fn compute_collapsed_rect(
    work_area: WorkArea,
    scale_factor: f64,
    notch_y_ratio: f64,
) -> PhysicalRect {
    let scale = normalized_scale(scale_factor);
    let max_w = work_area.width.max(1);
    let max_h = work_area.height.max(1);
    let width = ((COLLAPSED_WIDTH_LOGICAL * scale).round() as u32).clamp(1, max_w);
    let height = ((COLLAPSED_HEIGHT_LOGICAL * scale).round() as u32).clamp(1, max_h);
    let x = work_area.x + work_area.width.saturating_sub(width) as i32;
    let y = notch_y_clamped_to_work_area(work_area, height, notch_y_ratio);

    PhysicalRect {
        x,
        y,
        width,
        height,
    }
}

pub fn ratio_from_cursor_y(work_area: WorkArea, cursor_y: i32) -> f64 {
    let min_center = work_area.y as f64 + work_area.height as f64 * NOTCH_EDGE_MARGIN_RATIO;
    let max_center = work_area.y as f64 + work_area.height as f64 * (1.0 - NOTCH_EDGE_MARGIN_RATIO);
    let span = max_center - min_center;
    if span <= 0.0 {
        return DEFAULT_NOTCH_Y_RATIO;
    }
    ((cursor_y as f64 - min_center) / span).clamp(0.0, 1.0)
}

pub fn compute_expanded_rect(
    work_area: WorkArea,
    scale_factor: f64,
    desired_logical_height: Option<f64>,
    notch_y_ratio: f64,
) -> PhysicalRect {
    let scale = normalized_scale(scale_factor);
    let max_w = work_area.width.max(1);
    let max_h = work_area.height.max(1);

    let width = ((EXPANDED_WIDTH_LOGICAL * scale).round() as u32).clamp(1, max_w);
    let max_allowed_h = (work_area.height as f64 * EXPANDED_HEIGHT_RATIO).round() as u32;
    let min_h = (MIN_EXPANDED_HEIGHT_LOGICAL * scale).round() as u32;
    let upper_h = max_allowed_h.max(min_h);
    let raw_h = match desired_logical_height {
        Some(h) if h.is_finite() && h > 0.0 => (h * scale).round() as u32,
        _ => max_allowed_h,
    };
    let height = raw_h.clamp(min_h, upper_h).min(max_h).max(1);

    let x = work_area.x + work_area.width.saturating_sub(width) as i32;
    let y = notch_y_clamped_to_work_area(work_area, height, notch_y_ratio);

    PhysicalRect {
        x,
        y,
        width,
        height,
    }
}

fn clamp_expanded_height_logical(
    work_area: WorkArea,
    scale_factor: f64,
    desired_logical_height: Option<f64>,
) -> f64 {
    let scale = normalized_scale(scale_factor);
    let max_work_logical = (work_area.height.max(1) as f64) / scale;
    let max_allowed_logical = (work_area.height as f64 * EXPANDED_HEIGHT_RATIO) / scale;
    let min_logical = MIN_EXPANDED_HEIGHT_LOGICAL;
    let upper_logical = max_allowed_logical.max(min_logical);
    let raw = match desired_logical_height {
        Some(h) if h.is_finite() && h > 0.0 => h,
        _ => max_allowed_logical,
    };
    raw.clamp(min_logical, upper_logical)
        .min(max_work_logical)
        .max(1.0 / scale)
}

fn resolve_panel_height_update(
    work_area: WorkArea,
    scale_factor: f64,
    current_logical_height: Option<f64>,
    requested_logical_height: f64,
) -> Option<f64> {
    if !requested_logical_height.is_finite() || requested_logical_height <= 0.0 {
        return None;
    }
    let current_clamped =
        clamp_expanded_height_logical(work_area, scale_factor, current_logical_height);
    let requested_clamped =
        clamp_expanded_height_logical(work_area, scale_factor, Some(requested_logical_height));
    if (requested_clamped - current_clamped).abs() < PANEL_HEIGHT_SKIP_THRESHOLD_LOGICAL {
        None
    } else {
        Some(requested_clamped)
    }
}

fn ease_out_cubic(t: f64) -> f64 {
    if !t.is_finite() {
        return 1.0;
    }
    let inv = 1.0 - t.clamp(0.0, 1.0);
    1.0 - inv * inv * inv
}

fn tween_height(start: f64, target: f64, t: f64) -> f64 {
    start + (target - start) * ease_out_cubic(t)
}

fn should_animate_panel_height(animate: Option<bool>, start: f64, target: f64) -> bool {
    animate.unwrap_or(false)
        && start.is_finite()
        && target.is_finite()
        && (target - start).abs() >= PANEL_HEIGHT_SKIP_THRESHOLD_LOGICAL
}

#[cfg(test)]
pub fn compute_dock_rect(work_area: WorkArea, scale_factor: f64, expanded: bool) -> PhysicalRect {
    if expanded {
        compute_expanded_rect(work_area, scale_factor, None, DEFAULT_NOTCH_Y_RATIO)
    } else {
        compute_collapsed_rect(work_area, scale_factor, DEFAULT_NOTCH_Y_RATIO)
    }
}

fn primary_work_area(window: &WebviewWindow) -> Result<(WorkArea, f64), String> {
    let monitor = if let Some(m) = window.primary_monitor().map_err(|e| e.to_string())? {
        m
    } else {
        window
            .current_monitor()
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "no monitor detected".to_string())?
    };

    let area = monitor.work_area();
    Ok((
        WorkArea {
            x: area.position.x,
            y: area.position.y,
            width: area.size.width,
            height: area.size.height,
        },
        monitor.scale_factor(),
    ))
}

fn apply_physical_rect(
    window: &WebviewWindow,
    rect: PhysicalRect,
    move_before_resize: bool,
) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    if let Ok(hwnd) = window.hwnd() {
        if win32::set_window_rect_atomic(hwnd.0 as isize, rect) {
            return Ok(());
        }
    }

    let size = Size::Physical(PhysicalSize::new(rect.width, rect.height));
    let pos = Position::Physical(PhysicalPosition::new(rect.x, rect.y));
    // Fallback / non-Windows: move before growing (and shrink before moving) to avoid spilling onto a right-hand monitor.
    if move_before_resize {
        window.set_position(pos).map_err(|e| e.to_string())?;
        window.set_size(size).map_err(|e| e.to_string())?;
    } else {
        window.set_size(size).map_err(|e| e.to_string())?;
        window.set_position(pos).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn apply_dock_geometry_inner(
    window: &WebviewWindow,
    expanded: bool,
    scale_override: Option<f64>,
    notch_y_ratio: f64,
    desired_logical_height: Option<f64>,
    skip_if_rect_eq: Option<PhysicalRect>,
) -> Result<PhysicalRect, String> {
    let (work_area, monitor_scale) = primary_work_area(window)?;
    let scale = scale_override.unwrap_or(monitor_scale);
    let rect = if expanded {
        compute_expanded_rect(work_area, scale, desired_logical_height, notch_y_ratio)
    } else {
        compute_collapsed_rect(work_area, scale, notch_y_ratio)
    };
    if skip_if_rect_eq != Some(rect) {
        apply_physical_rect(window, rect, expanded)?;
    }
    if expanded {
        let applied = clamp_expanded_height_logical(work_area, scale, desired_logical_height);
        window
            .state::<WindowCtrlState>()
            .set_current_height_logical(Some(applied));
    }
    Ok(rect)
}

fn apply_dock_geometry(
    window: &WebviewWindow,
    expanded: bool,
    scale_override: Option<f64>,
    notch_y_ratio: f64,
    desired_logical_height: Option<f64>,
) -> Result<(), String> {
    apply_dock_geometry_inner(
        window,
        expanded,
        scale_override,
        notch_y_ratio,
        desired_logical_height,
        None,
    )
    .map(|_| ())
}

pub fn filter_clipboard_prefill(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().count() > CLIPBOARD_MAX_CHARS {
        return None;
    }
    Some(trimmed.to_string())
}

pub fn compute_quick_capture_rect(
    work_area: WorkArea,
    scale_factor: f64,
    notch_center_y: i32,
) -> PhysicalRect {
    let scale = normalized_scale(scale_factor);
    let max_w = work_area.width.max(1);
    let max_h = work_area.height.max(1);
    let width = ((QUICK_CAPTURE_WIDTH_LOGICAL * scale).round() as u32).clamp(1, max_w);
    let height = ((QUICK_CAPTURE_HEIGHT_LOGICAL * scale).round() as u32).clamp(1, max_h);
    let x = work_area.x + work_area.width.saturating_sub(width) as i32;
    let min_y = work_area.y;
    let max_y = work_area.y + work_area.height.saturating_sub(height) as i32;
    let desired_y = notch_center_y - (height / 2) as i32;
    let y = desired_y.clamp(min_y, max_y);

    PhysicalRect {
        x,
        y,
        width,
        height,
    }
}

fn apply_quick_capture_geometry(
    window: &WebviewWindow,
    scale_override: Option<f64>,
    notch_y_ratio: f64,
) -> Result<(), String> {
    let (work_area, monitor_scale) = primary_work_area(window)?;
    let scale = scale_override.unwrap_or(monitor_scale);
    let notch = compute_collapsed_rect(work_area, scale, notch_y_ratio);
    let notch_center_y = notch.y + (notch.height / 2) as i32;
    let rect = compute_quick_capture_rect(work_area, scale, notch_center_y);
    apply_physical_rect(window, rect, true)
}

pub fn redock_current(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        let state = app.state::<WindowCtrlState>();
        state.bump_height_anim_gen();
        if state.is_quick_capture() {
            let _ = apply_quick_capture_geometry(&window, None, state.notch_y_ratio());
        } else {
            let _ = apply_dock_geometry(
                &window,
                state.is_open(),
                None,
                state.notch_y_ratio(),
                state.expanded_height_logical(),
            );
        }
    }
}

pub fn set_sidebar_open(app: &AppHandle, open: bool, focus_on_open: bool) -> Result<bool, String> {
    set_sidebar_open_inner(app, open, focus_on_open, !open)
}

fn set_sidebar_open_inner(
    app: &AppHandle,
    open: bool,
    focus_on_open: bool,
    restore_focus_on_close: bool,
) -> Result<bool, String> {
    debug_tray_log(&format!(
        "set_sidebar_open_inner(open={open}, focus_on_open={focus_on_open}, restore={restore_focus_on_close}) enter"
    ));
    let window = app
        .get_webview_window(MAIN_WINDOW_LABEL)
        .ok_or_else(|| "main window not found".to_string())?;
    let state = app.state::<WindowCtrlState>();
    state.cancel_pending_close(None);
    state.bump_height_anim_gen();
    debug_tray_log("set_sidebar_open_inner before apply_dock_geometry");
    apply_dock_geometry(
        &window,
        open,
        None,
        state.notch_y_ratio(),
        state.expanded_height_logical(),
    )?;
    debug_tray_log("set_sidebar_open_inner after apply_dock_geometry");
    let was_quick_capture = state.swap_quick_capture(false);
    let prev = state.swap_open(open);

    if open {
        if focus_on_open {
            debug_tray_log("set_sidebar_open_inner before unminimize/show/set_focus");
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
            debug_tray_log("set_sidebar_open_inner after set_focus");
        } else {
            // Avoid Win32 SW_SHOW activation so Peek and wake popups never steal focus from CAD/3D apps.
            #[cfg(target_os = "windows")]
            if let Ok(hwnd) = window.hwnd() {
                debug_tray_log("set_sidebar_open_inner before ShowWindow(SW_SHOWNOACTIVATE)");
                unsafe {
                    windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(
                        hwnd.0 as _,
                        windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE,
                    );
                }
                debug_tray_log("set_sidebar_open_inner after ShowWindow(SW_SHOWNOACTIVATE)");
            }
            #[cfg(not(target_os = "windows"))]
            {
                if window.is_minimized().unwrap_or(false) {
                    let _ = window.unminimize();
                }
                if !window.is_visible().unwrap_or(true) {
                    let _ = window.show();
                }
            }
        }
    } else {
        state.set_pinned(false);
        // Restore CAD foreground only on non-blur collapse after is_open is false.
        #[cfg(target_os = "windows")]
        if restore_focus_on_close {
            if let Ok(hwnd) = window.hwnd() {
                debug_tray_log("set_sidebar_open_inner before restore_previous_foreground");
                win32::restore_previous_foreground(hwnd.0 as isize);
                debug_tray_log("set_sidebar_open_inner after restore_previous_foreground");
            }
        }
        #[cfg(not(target_os = "windows"))]
        let _ = restore_focus_on_close;
    }

    if was_quick_capture {
        debug_tray_log("set_sidebar_open_inner before emit QUICK_CAPTURE_CLOSED");
        let _ = app.emit(EVENT_QUICK_CAPTURE_CLOSED, ());
    }
    if prev != open {
        debug_tray_log("set_sidebar_open_inner before emit SIDEBAR_STATE_CHANGED");
        let _ = app.emit(EVENT_SIDEBAR_STATE_CHANGED, open);
        debug_tray_log("set_sidebar_open_inner after emit SIDEBAR_STATE_CHANGED");
    }

    debug_tray_log("set_sidebar_open_inner exit");
    Ok(open)
}

pub fn open_quick_capture_inner(app: &AppHandle) -> Result<bool, String> {
    let window = app
        .get_webview_window(MAIN_WINDOW_LABEL)
        .ok_or_else(|| "main window not found".to_string())?;

    // Read clipboard strictly on Alt+Shift+N press, never on a timer or focus change.
    #[cfg(target_os = "windows")]
    let prefill = win32::read_clipboard_prefill().unwrap_or_default();
    #[cfg(not(target_os = "windows"))]
    let prefill = String::new();

    let state = app.state::<WindowCtrlState>();
    state.cancel_pending_close(None);
    state.bump_height_anim_gen();
    apply_quick_capture_geometry(&window, None, state.notch_y_ratio())?;

    let was_open = state.swap_open(false);
    state.set_pinned(false);
    state.swap_quick_capture(true);

    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();

    if was_open {
        let _ = app.emit(EVENT_SIDEBAR_STATE_CHANGED, false);
    }
    let _ = app.emit(
        EVENT_QUICK_CAPTURE_OPENED,
        QuickCaptureOpenedPayload { prefill },
    );
    Ok(true)
}

fn close_quick_capture_inner(app: &AppHandle, restore_focus: bool) -> Result<bool, String> {
    let window = app
        .get_webview_window(MAIN_WINDOW_LABEL)
        .ok_or_else(|| "main window not found".to_string())?;
    let state = app.state::<WindowCtrlState>();
    state.cancel_pending_close(None);
    state.bump_height_anim_gen();
    apply_dock_geometry(&window, false, None, state.notch_y_ratio(), None)?;

    let was_qc = state.swap_quick_capture(false);
    let was_open = state.swap_open(false);
    state.set_pinned(false);

    #[cfg(target_os = "windows")]
    if restore_focus {
        if let Ok(hwnd) = window.hwnd() {
            win32::restore_previous_foreground(hwnd.0 as isize);
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = restore_focus;

    if was_qc {
        let _ = app.emit(EVENT_QUICK_CAPTURE_CLOSED, ());
    }
    if was_open {
        let _ = app.emit(EVENT_SIDEBAR_STATE_CHANGED, false);
    }
    Ok(false)
}

fn request_animated_close(
    app: &AppHandle,
    reason: &'static str,
    restore_focus: bool,
    allow_when_pinned: bool,
) -> bool {
    let state = app.state::<WindowCtrlState>();
    if state.is_quick_capture() {
        let _ = close_quick_capture_inner(app, restore_focus);
        return true;
    }
    let Some(seq) = state.begin_pending_close(restore_focus, allow_when_pinned) else {
        return false;
    };
    state.bump_height_anim_gen();
    debug_tray_log(&format!(
        "request_animated_close emit seq={seq} reason={reason} restore={restore_focus}"
    ));
    if app
        .emit(
            EVENT_SIDEBAR_WILL_CLOSE,
            SidebarWillClosePayload { seq, reason },
        )
        .is_err()
    {
        if let Some(pending) = state.take_pending_close(seq) {
            let _ = set_sidebar_open_inner(app, false, false, pending.restore_focus);
        }
        return true;
    }

    // Force collapse if the webview hangs or drops confirmation so the window never sticks open.
    let app_fallback = app.clone();
    let _ = std::thread::Builder::new()
        .name("close-fallback".to_string())
        .spawn(move || {
            std::thread::sleep(ANIMATED_CLOSE_FALLBACK_TIMEOUT);
            if !app_fallback
                .state::<WindowCtrlState>()
                .has_pending_close(seq)
            {
                return;
            }
            let app_for_main = app_fallback.clone();
            let _ = app_fallback.run_on_main_thread(move || {
                let state = app_for_main.state::<WindowCtrlState>();
                if let Some(pending) = state.take_pending_close(seq) {
                    debug_tray_log(&format!(
                        "animated_close fallback forcing collapse seq={seq} restore={}",
                        pending.restore_focus
                    ));
                    let _ = set_sidebar_open_inner(
                        &app_for_main,
                        false,
                        false,
                        pending.restore_focus,
                    );
                }
            });
        });
    true
}

// Tauri's run_on_main_thread executes inline when already on the main thread; bounce via async_runtime
// so Win32 WndProc/WM_KILLFOCUS returns immediately before window/menu/focus changes run.
fn dispatch_on_main_thread<F>(app: &AppHandle, f: F)
where
    F: FnOnce(&AppHandle) + Send + 'static,
{
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let app_inner = app.clone();
        let _ = app.run_on_main_thread(move || f(&app_inner));
    });
}

fn schedule_blur_collapse(app: &AppHandle, reason: &'static str) {
    let state = app.state::<WindowCtrlState>();
    let should = state.should_collapse_on_blur();
    debug_tray_log(&format!(
        "schedule_blur_collapse reason={reason} should={should} is_open={} is_pinned={} is_qc={}",
        state.is_open(),
        state.is_pinned(),
        state.is_quick_capture()
    ));
    if !should {
        return;
    }
    // Record immediately so a tray left-click that triggered this blur won't bounce-reopen.
    state.record_blur_collapse();
    dispatch_on_main_thread(app, move |app_for_main| {
        debug_tray_log(&format!("run_on_main_thread(blur_collapse:{reason}) start"));
        request_animated_close(app_for_main, reason, false, false);
        debug_tray_log(&format!("run_on_main_thread(blur_collapse:{reason}) end"));
    });
    debug_tray_log("schedule_blur_collapse dispatched");
}

pub fn toggle_sidebar_inner(app: &AppHandle) -> Result<bool, String> {
    let state = app.state::<WindowCtrlState>();
    let is_open = state.is_open();
    let recent_blur = state.collapsed_by_blur_recently();
    debug_tray_log(&format!(
        "toggle_sidebar_inner is_open={is_open} recent_blur={recent_blur}"
    ));
    if !is_open && recent_blur {
        return Ok(false);
    }
    if is_open {
        request_animated_close(app, "toggle", true, true);
        return Ok(false);
    }
    set_sidebar_open(app, true, true)
}

pub fn setup(app: &App) -> Result<(), Box<dyn std::error::Error>> {
    debug_tray_log("window_ctrl::setup start");
    let window = app
        .get_webview_window(MAIN_WINDOW_LABEL)
        .ok_or("main window not found")?;

    let initial_ratio = crate::storage::load_notch_y_ratio();
    let state = app.state::<WindowCtrlState>();
    #[cfg(target_os = "windows")]
    if let Ok(hwnd) = window.hwnd() {
        state.set_main_hwnd(hwnd.0 as isize);
    }
    let clamped_ratio = state.set_notch_y_ratio_mem(initial_ratio);
    apply_dock_geometry(&window, false, None, clamped_ratio, None)?;

    let app_handle = app.handle().clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Focused(focused) => {
            debug_tray_log(&format!("WindowEvent::Focused({focused})"));
            if !*focused {
                // Defer geometry/emit off WM_KILLFOCUS so TrackPopupMenu/SetForegroundWindow never re-enters WndProc.
                schedule_blur_collapse(&app_handle, "blur");
            }
        }
        WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
            if let Some(win) = app_handle.get_webview_window(MAIN_WINDOW_LABEL) {
                let state = app_handle.state::<WindowCtrlState>();
                state.bump_height_anim_gen();
                if state.is_quick_capture() {
                    let _ = apply_quick_capture_geometry(
                        &win,
                        Some(*scale_factor),
                        state.notch_y_ratio(),
                    );
                } else {
                    let _ = apply_dock_geometry(
                        &win,
                        state.is_open(),
                        Some(*scale_factor),
                        state.notch_y_ratio(),
                        state.expanded_height_logical(),
                    );
                }
            }
        }
        _ => {}
    });

    #[cfg(all(desktop, not(debug_assertions)))]
    if let Ok(dir) = crate::storage::app_data_dir() {
        use tauri_plugin_autostart::ManagerExt;
        ensure_autostart_initialized_in_dir(
            &dir,
            || app.autolaunch().is_enabled().unwrap_or(false),
            || app.autolaunch().enable().is_ok(),
        );
    }

    setup_tray(app)?;

    #[cfg(desktop)]
    {
        setup_hotkey(app);
        start_updater_background_task(app.handle().clone());
    }

    #[cfg(target_os = "windows")]
    {
        win32::start_foreground_hook();
        win32::start_outside_click_poll(app.handle().clone());
        win32::start_focus_mode_watcher(app.handle().clone());
    }

    Ok(())
}

#[cfg(any(all(desktop, not(debug_assertions)), test))]
fn ensure_autostart_initialized_in_dir<E, F>(
    dir: &std::path::Path,
    is_enabled_fn: E,
    enable_fn: F,
) -> bool
where
    E: FnOnce() -> bool,
    F: FnOnce() -> bool,
{
    let marker = dir.join(AUTOSTART_INIT_MARKER);
    if matches!(
        std::fs::read_to_string(&marker).ok().as_deref().map(str::trim),
        Some("off")
    ) {
        return false;
    }
    if is_enabled_fn() {
        return false;
    }
    if !enable_fn() {
        return false;
    }
    let _ = std::fs::write(&marker, b"1");
    true
}

fn tray_update_label(status: &UpdateStatusPayload) -> String {
    match (status.status.as_str(), status.version.as_deref()) {
        ("available", Some(v)) => format!("Unduh Update v{v}"),
        ("downloading", Some(v)) => format!("Mengunduh v{v}..."),
        ("ready", Some(v)) => format!("Restart untuk Update v{v}"),
        _ => "Cek Update".to_string(),
    }
}

fn sync_tray_update_text(app: &AppHandle, status: &UpdateStatusPayload) {
    #[cfg(not(test))]
    {
        let label = tray_update_label(status);
        dispatch_on_main_thread(app, move |app_for_main| {
            let state = app_for_main.state::<WindowCtrlState>();
            if let Some(item) = state
                .tray_update_item
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .as_ref()
            {
                let _ = item.set_text(&label);
            }
        });
    }
    #[cfg(test)]
    {
        let _ = (app, status);
    }
}

fn set_update_status(app: &AppHandle, status: UpdateStatusPayload) {
    {
        let state = app.state::<WindowCtrlState>();
        *state
            .update_status
            .lock()
            .unwrap_or_else(|p| p.into_inner()) = status.clone();
    }
    sync_tray_update_text(app, &status);
    let _ = app.emit(EVENT_UPDATE_STATUS, &status);
}

struct UpdateOpGuard<'a>(&'a AtomicBool);

impl<'a> UpdateOpGuard<'a> {
    fn try_acquire(flag: &'a AtomicBool) -> Option<Self> {
        if flag.swap(true, Ordering::SeqCst) {
            None
        } else {
            Some(Self(flag))
        }
    }
}

impl Drop for UpdateOpGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
const UPDATE_TOAST_ID: i32 = 105;
const UPDATE_ERROR_MAX_CHARS: usize = 80;

fn truncate_update_message(msg: &str, max_chars: usize) -> String {
    let normalized = msg.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = normalized.chars();
    let _: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_none() {
        return normalized;
    }
    let keep = max_chars.saturating_sub(3);
    let head: String = normalized.chars().take(keep).collect();
    format!("{}...", head.trim_end())
}

fn format_update_error_toast(prefix: &str, msg: &str) -> String {
    let short = truncate_update_message(msg, UPDATE_ERROR_MAX_CHARS);
    if short.is_empty() {
        prefix.to_string()
    } else {
        format!("{prefix}: {short}")
    }
}

#[cfg(target_os = "windows")]
#[cfg_attr(not(desktop), allow(dead_code))]
fn show_update_toast(app: &AppHandle, body: &str) {
    if app.state::<WindowCtrlState>().is_open() {
        return;
    }
    use tauri_plugin_notification::NotificationExt;
    let _ = app
        .notification()
        .builder()
        .id(UPDATE_TOAST_ID)
        .title("See Task Reminder")
        .body(body)
        .show();
}

#[cfg(not(target_os = "windows"))]
#[allow(dead_code)]
fn show_update_toast(_app: &AppHandle, _body: &str) {}

#[cfg(desktop)]
fn record_update_check_error(
    app: &AppHandle,
    silent: bool,
    msg: String,
) -> Result<UpdateStatusPayload, String> {
    if !silent {
        set_update_status(
            app,
            UpdateStatusPayload {
                status: "error".to_string(),
                version: None,
                message: Some(msg.clone()),
                manual: None,
            },
        );
    }
    Err(msg)
}

#[cfg(desktop)]
async fn check_for_update_inner(
    app: &AppHandle,
    silent: bool,
) -> Result<UpdateStatusPayload, String> {
    use tauri_plugin_updater::UpdaterExt;

    let state = app.state::<WindowCtrlState>();
    let _guard = match UpdateOpGuard::try_acquire(&state.update_op_in_flight) {
        Some(g) => g,
        None => {
            return Ok(state
                .update_status
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone());
        }
    };

    let current = state
        .update_status
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clone();
    if matches!(current.status.as_str(), "downloading" | "ready")
        || (silent && current.status == "available")
    {
        return Ok(current);
    }

    let updater = match app.updater() {
        Ok(u) => u,
        Err(err) => return record_update_check_error(app, silent, err.to_string()),
    };
    match updater.check().await {
        Ok(Some(update)) => {
            let version = update.version.clone();
            *state
                .pending_update
                .lock()
                .unwrap_or_else(|p| p.into_inner()) = Some(PendingUpdate {
                update,
                bytes: None,
            });
            let payload = UpdateStatusPayload {
                status: "available".to_string(),
                version: Some(version),
                message: None,
                manual: (!silent).then_some(true),
            };
            set_update_status(app, payload.clone());
            Ok(payload)
        }
        Ok(None) => {
            if silent {
                Ok(current)
            } else {
                let payload = UpdateStatusPayload {
                    status: "upToDate".to_string(),
                    version: None,
                    message: None,
                    manual: None,
                };
                set_update_status(app, payload.clone());
                Ok(payload)
            }
        }
        Err(err) => record_update_check_error(app, silent, err.to_string()),
    }
}

#[cfg(desktop)]
async fn download_update_inner(app: &AppHandle) -> Result<UpdateStatusPayload, String> {
    let state = app.state::<WindowCtrlState>();
    let _guard = match UpdateOpGuard::try_acquire(&state.update_op_in_flight) {
        Some(g) => g,
        None => {
            return Ok(state
                .update_status
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone());
        }
    };

    let pending = state
        .pending_update
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .take();
    let Some(mut pending) = pending else {
        return Err("Tidak ada update yang tersedia".to_string());
    };
    if pending.bytes.is_some() {
        *state
            .pending_update
            .lock()
            .unwrap_or_else(|p| p.into_inner()) = Some(pending);
        return Ok(state
            .update_status
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone());
    }

    let version = pending.update.version.clone();
    set_update_status(
        app,
        UpdateStatusPayload {
            status: "downloading".to_string(),
            version: Some(version.clone()),
            message: None,
            manual: None,
        },
    );

    match pending.update.download(|_, _| {}, || {}).await {
        Ok(bytes) => {
            pending.bytes = Some(bytes);
            *state
                .pending_update
                .lock()
                .unwrap_or_else(|p| p.into_inner()) = Some(pending);
            let payload = UpdateStatusPayload {
                status: "ready".to_string(),
                version: Some(version),
                message: None,
                manual: None,
            };
            set_update_status(app, payload.clone());
            Ok(payload)
        }
        Err(err) => {
            let msg = err.to_string();
            *state
                .pending_update
                .lock()
                .unwrap_or_else(|p| p.into_inner()) = Some(pending);
            set_update_status(
                app,
                UpdateStatusPayload {
                    status: "available".to_string(),
                    version: Some(version),
                    message: Some(msg.clone()),
                    manual: None,
                },
            );
            Err(msg)
        }
    }
}

#[cfg(desktop)]
fn install_update_inner(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<WindowCtrlState>();
    let _guard = UpdateOpGuard::try_acquire(&state.update_op_in_flight)
        .ok_or_else(|| "Proses update sedang berjalan".to_string())?;

    let pending = state
        .pending_update
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .take();
    match pending {
        Some(PendingUpdate {
            update,
            bytes: Some(bytes),
        }) => {
            if let Err(err) = update.install(&bytes) {
                *state
                    .pending_update
                    .lock()
                    .unwrap_or_else(|p| p.into_inner()) = Some(PendingUpdate {
                    update,
                    bytes: Some(bytes),
                });
                return Err(err.to_string());
            }
            app.exit(0);
            Ok(())
        }
        other => {
            *state
                .pending_update
                .lock()
                .unwrap_or_else(|p| p.into_inner()) = other;
            Err("Update belum selesai diunduh".to_string())
        }
    }
}

#[cfg(desktop)]
fn start_updater_background_task(app: AppHandle) {
    let _ = std::thread::Builder::new()
        .name("updater-watch".to_string())
        .spawn(move || {
            std::thread::sleep(UPDATER_INITIAL_DELAY);
            loop {
                let handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = check_for_update_inner(&handle, true).await;
                });
                std::thread::sleep(UPDATER_CHECK_INTERVAL);
            }
        });
}

fn handle_tray_menu_event(app: &AppHandle, id: &str) {
    debug_tray_log(&format!("handle_tray_menu_event id={id}"));
    match id {
        TRAY_TOGGLE_ID => {
            let _ = toggle_sidebar_inner(app);
        }
        TRAY_FOCUS_1H_ID => {
            let state = app.state::<WindowCtrlState>();
            let (next_mode, active) =
                state.toggle_manual_focus_at(ManualFocusMode::OneHour, Instant::now());
            sync_tray_focus_checkmarks(next_mode);
            let _ = app.emit(EVENT_FOCUS_MODE_CHANGED, active);
        }
        TRAY_FOCUS_INDEF_ID => {
            let state = app.state::<WindowCtrlState>();
            let (next_mode, active) =
                state.toggle_manual_focus_at(ManualFocusMode::UntilOff, Instant::now());
            sync_tray_focus_checkmarks(next_mode);
            let _ = app.emit(EVENT_FOCUS_MODE_CHANGED, active);
        }
        TRAY_RESET_NOTCH_ID => {
            let state = app.state::<WindowCtrlState>();
            let ratio = state.set_notch_y_ratio_mem(DEFAULT_NOTCH_Y_RATIO);
            let _ = crate::storage::save_notch_y_ratio(ratio);
            if !state.is_open() {
                redock_current(app);
            }
        }
        TRAY_OPEN_DATA_DIR_ID => {
            if let Ok(path) = crate::storage::get_data_dir() {
                use tauri_plugin_opener::OpenerExt;
                let _ = app.opener().reveal_item_in_dir(path);
            }
        }
        TRAY_SYNC_ID => {
            let _ = app.emit(EVENT_TRAY_SYNC_NOW, ());
        }
        TRAY_RELOGIN_ID => {
            let _ = app.emit(EVENT_TRAY_RELOGIN_GOOGLE, ());
        }
        TRAY_THEME_SYSTEM_ID | TRAY_THEME_LIGHT_ID | TRAY_THEME_DARK_ID => {
            let mode = match id {
                TRAY_THEME_SYSTEM_ID => "system",
                TRAY_THEME_LIGHT_ID => "light",
                _ => "dark",
            };
            if let Err(e) = apply_theme_mode(app, mode) {
                debug_tray_log(&format!("apply_theme_mode({mode}) failed: {e}"));
                eprintln!("failed to apply theme mode {mode}: {e}");
                sync_tray_theme_checkmarks(app, &crate::storage::load_theme_mode());
            }
        }
        TRAY_AUTOSTART_ID => {
            #[cfg(desktop)]
            {
                use tauri_plugin_autostart::ManagerExt;
                let currently_enabled = app.autolaunch().is_enabled().unwrap_or(false);
                let toggled = if currently_enabled {
                    app.autolaunch().disable().map(|_| "off")
                } else {
                    app.autolaunch().enable().map(|_| "1")
                };
                if let Ok(marker_state) = toggled {
                    if let Ok(dir) = crate::storage::app_data_dir() {
                        let _ = std::fs::write(dir.join(AUTOSTART_INIT_MARKER), marker_state);
                    }
                }
                let next_enabled = app
                    .autolaunch()
                    .is_enabled()
                    .unwrap_or(!currently_enabled);
                #[cfg(not(test))]
                if let Some(item) = app
                    .state::<WindowCtrlState>()
                    .tray_autostart_item
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .as_ref()
                {
                    let _ = item.set_checked(next_enabled);
                }
                #[cfg(test)]
                let _ = next_enabled;
            }
        }
        TRAY_UPDATE_ID => {
            #[cfg(desktop)]
            {
                let current_status = app
                    .state::<WindowCtrlState>()
                    .update_status
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .status
                    .clone();
                if current_status == "ready" {
                    let _ = app.emit(EVENT_TRAY_INSTALL_UPDATE, ());
                } else {
                    let app_clone = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let state = app_clone.state::<WindowCtrlState>();
                        if state.update_op_in_flight.load(Ordering::SeqCst)
                            || current_status == "downloading"
                        {
                            let live_status = state
                                .update_status
                                .lock()
                                .unwrap_or_else(|p| p.into_inner())
                                .status
                                .clone();
                            let msg = if live_status == "downloading"
                                || current_status == "downloading"
                            {
                                "Sedang mengunduh update..."
                            } else {
                                "Sedang memeriksa update..."
                            };
                            show_update_toast(&app_clone, msg);
                            return;
                        }

                        match current_status.as_str() {
                            "available" => match download_update_inner(&app_clone).await {
                                Ok(payload) => match payload.status.as_str() {
                                    "ready" => {
                                        let msg = match payload.version.as_deref() {
                                            Some(v) => format!(
                                                "Update v{v} siap · Buka panel untuk restart"
                                            ),
                                            None => "Update siap · Buka panel untuk restart"
                                                .to_string(),
                                        };
                                        show_update_toast(&app_clone, &msg);
                                    }
                                    "downloading" => {
                                        show_update_toast(
                                            &app_clone,
                                            "Sedang mengunduh update...",
                                        );
                                    }
                                    _ => {}
                                },
                                Err(msg) => {
                                    show_update_toast(
                                        &app_clone,
                                        &format_update_error_toast("Gagal unduh update", &msg),
                                    );
                                }
                            },
                            _ => match check_for_update_inner(&app_clone, false).await {
                                Ok(payload) => match payload.status.as_str() {
                                    "available" => {
                                        let msg = match payload.version.as_deref() {
                                            Some(v) => format!("Update v{v} tersedia"),
                                            None => "Update baru tersedia".to_string(),
                                        };
                                        show_update_toast(&app_clone, &msg);
                                    }
                                    "upToDate" => {
                                        show_update_toast(&app_clone, "Sudah versi terbaru");
                                    }
                                    "idle" => {
                                        show_update_toast(
                                            &app_clone,
                                            "Sedang memeriksa update...",
                                        );
                                    }
                                    "error" => {
                                        show_update_toast(
                                            &app_clone,
                                            &format_update_error_toast(
                                                "Gagal cek update",
                                                payload.message.as_deref().unwrap_or(""),
                                            ),
                                        );
                                    }
                                    "downloading" => {
                                        show_update_toast(
                                            &app_clone,
                                            "Sedang mengunduh update...",
                                        );
                                    }
                                    _ => {}
                                },
                                Err(msg) => {
                                    show_update_toast(
                                        &app_clone,
                                        &format_update_error_toast("Gagal cek update", &msg),
                                    );
                                }
                            },
                        }
                    });
                }
            }
        }
        TRAY_QUIT_ID => {
            app.exit(0);
        }
        _ => {}
    }
}

fn setup_tray(app: &App) -> tauri::Result<()> {
    let toggle = MenuItem::with_id(app, TRAY_TOGGLE_ID, "Buka/Tutup Sidebar", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let focus_1h = CheckMenuItem::with_id(
        app,
        TRAY_FOCUS_1H_ID,
        "Mode Fokus: 1 jam",
        true,
        false,
        None::<&str>,
    )?;
    let focus_indef = CheckMenuItem::with_id(
        app,
        TRAY_FOCUS_INDEF_ID,
        "Mode Fokus: Sampai dimatikan",
        true,
        false,
        None::<&str>,
    )?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let reset_notch = MenuItem::with_id(
        app,
        TRAY_RESET_NOTCH_ID,
        "Reset posisi notch",
        true,
        None::<&str>,
    )?;
    let open_data_dir = MenuItem::with_id(
        app,
        TRAY_OPEN_DATA_DIR_ID,
        "Buka folder data",
        true,
        None::<&str>,
    )?;
    let sync = MenuItem::with_id(app, TRAY_SYNC_ID, "Sync Sekarang", true, None::<&str>)?;
    let relogin = MenuItem::with_id(
        app,
        TRAY_RELOGIN_ID,
        "Login Ulang Google",
        true,
        None::<&str>,
    )?;
    let sep3 = PredefinedMenuItem::separator(app)?;
    let initial_theme = crate::storage::load_theme_mode();
    let theme_system = CheckMenuItem::with_id(
        app,
        TRAY_THEME_SYSTEM_ID,
        "Ikuti sistem",
        true,
        initial_theme == "system",
        None::<&str>,
    )?;
    let theme_light = CheckMenuItem::with_id(
        app,
        TRAY_THEME_LIGHT_ID,
        "Terang",
        true,
        initial_theme == "light",
        None::<&str>,
    )?;
    let theme_dark = CheckMenuItem::with_id(
        app,
        TRAY_THEME_DARK_ID,
        "Gelap",
        true,
        initial_theme == "dark",
        None::<&str>,
    )?;
    let theme_submenu = Submenu::with_items(
        app,
        "Tema",
        true,
        &[&theme_system, &theme_light, &theme_dark],
    )?;
    #[cfg(desktop)]
    let initial_autostart = {
        use tauri_plugin_autostart::ManagerExt;
        app.autolaunch().is_enabled().unwrap_or(false)
    };
    #[cfg(not(desktop))]
    let initial_autostart = false;
    let autostart_item = CheckMenuItem::with_id(
        app,
        TRAY_AUTOSTART_ID,
        "Jalankan saat Windows mulai",
        true,
        initial_autostart,
        None::<&str>,
    )?;
    let update_item = MenuItem::with_id(app, TRAY_UPDATE_ID, "Cek Update", true, None::<&str>)?;
    let version_item = MenuItem::with_id(
        app,
        TRAY_VERSION_ID,
        format!("v{}", app.package_info().version),
        false,
        None::<&str>,
    )?;
    let sep4 = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, TRAY_QUIT_ID, "Quit", true, None::<&str>)?;

    *TRAY_FOCUS_ITEMS
        .lock()
        .unwrap_or_else(|p| p.into_inner()) = Some((focus_1h.clone(), focus_indef.clone()));
    #[cfg(not(test))]
    {
        let state = app.state::<WindowCtrlState>();
        *state
            .tray_update_item
            .lock()
            .unwrap_or_else(|p| p.into_inner()) = Some(update_item.clone());
        *state
            .tray_autostart_item
            .lock()
            .unwrap_or_else(|p| p.into_inner()) = Some(autostart_item.clone());
        *state
            .tray_theme_items
            .lock()
            .unwrap_or_else(|p| p.into_inner()) = Some((
            theme_system.clone(),
            theme_light.clone(),
            theme_dark.clone(),
        ));
    }

    let menu = Menu::with_items(
        app,
        &[
            &toggle,
            &sep1,
            &focus_1h,
            &focus_indef,
            &sep2,
            &reset_notch,
            &open_data_dir,
            &sync,
            &relogin,
            &sep3,
            &theme_submenu,
            &autostart_item,
            &update_item,
            &version_item,
            &sep4,
            &quit,
        ],
    )?;

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            debug_tray_log(&format!("on_menu_event raw id={}", event.id.as_ref()));
            // Post off tray WndProc/TrackPopupMenu so window/menu/exit calls never re-enter Win32 modal loops.
            let id = event.id.clone();
            dispatch_on_main_thread(app, move |app_for_main| {
                debug_tray_log(&format!("run_on_main_thread(menu) start id={}", id.as_ref()));
                handle_tray_menu_event(app_for_main, id.as_ref());
                debug_tray_log("run_on_main_thread(menu) end");
            });
            debug_tray_log("on_menu_event dispatched");
        })
        .on_tray_icon_event(|tray, event| {
            match &event {
                TrayIconEvent::Click {
                    button,
                    button_state,
                    ..
                } => {
                    debug_tray_log(&format!(
                        "on_tray_icon_event Click button={button:?} state={button_state:?}"
                    ));
                }
                TrayIconEvent::DoubleClick { button, .. } => {
                    debug_tray_log(&format!("on_tray_icon_event DoubleClick button={button:?}"));
                }
                _ => {}
            }
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                dispatch_on_main_thread(tray.app_handle(), |app_for_main| {
                    debug_tray_log("run_on_main_thread(tray_left_up) start");
                    let toggle_res = toggle_sidebar_inner(app_for_main);
                    debug_tray_log(&format!("run_on_main_thread(tray_left_up) end res={toggle_res:?}"));
                });
                debug_tray_log("on_tray_icon_event dispatched");
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    let built = builder.build(app);
    debug_tray_log(&format!("setup_tray builder.build ok={}", built.is_ok()));
    built?;
    Ok(())
}

#[cfg(desktop)]
fn setup_hotkey(app: &App) {
    use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

    let shortcut = Shortcut::new(Some(Modifiers::ALT | Modifiers::SHIFT), Code::KeyT);
    // Do not abort startup if another app already holds Alt+Shift+T; tray and hover still work.
    if let Err(err) = app
        .global_shortcut()
        .on_shortcut(shortcut, |app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                let _ = toggle_sidebar_inner(app);
            }
        })
    {
        eprintln!("failed to register global shortcut Alt+Shift+T: {err}");
    }

    let qc_shortcut = Shortcut::new(Some(Modifiers::ALT | Modifiers::SHIFT), Code::KeyN);
    if let Err(err) = app
        .global_shortcut()
        .on_shortcut(qc_shortcut, |app, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                let _ = open_quick_capture_inner(app);
            }
        })
    {
        eprintln!("failed to register global shortcut Alt+Shift+N: {err}");
    }
}

fn should_block_expand_in_focus_mode(
    focus: bool,
    user_initiated: bool,
    focus_mode_active: bool,
) -> bool {
    !focus && !user_initiated && focus_mode_active
}

#[tauri::command]
pub fn expand_sidebar(
    app: AppHandle,
    focus: bool,
    user_initiated: Option<bool>,
) -> Result<bool, String> {
    if should_block_expand_in_focus_mode(
        focus,
        user_initiated.unwrap_or(false),
        app.state::<WindowCtrlState>().is_focus_mode_active(),
    ) {
        return Ok(false);
    }
    set_sidebar_open(&app, true, focus)
}

#[tauri::command]
pub fn collapse_sidebar(app: AppHandle) -> Result<bool, String> {
    set_sidebar_open(&app, false, false)
}

#[tauri::command]
pub fn confirm_animated_collapse(app: AppHandle, seq: u64) -> Result<bool, String> {
    let state = app.state::<WindowCtrlState>();
    let Some(pending) = state.take_pending_close(seq) else {
        return Ok(state.is_open());
    };
    set_sidebar_open_inner(&app, false, false, pending.restore_focus)
}

#[tauri::command]
pub fn cancel_animated_collapse(app: AppHandle, seq: u64) -> bool {
    let state = app.state::<WindowCtrlState>();
    let cancelled = state.cancel_pending_close(Some(seq));
    if state.needs_height_restore_after_cancel() {
        if let Some(target) = state.expanded_height_logical() {
            if state.current_height_logical() != Some(target) {
                let _ = set_panel_height_inner(&app, target, Some(true));
            }
        }
    }
    cancelled
}

#[tauri::command]
pub fn toggle_sidebar(app: AppHandle) -> Result<bool, String> {
    toggle_sidebar_inner(&app)
}

#[tauri::command]
pub fn get_sidebar_open(state: tauri::State<'_, WindowCtrlState>) -> bool {
    state.is_open()
}

#[tauri::command]
pub fn set_pinned(state: tauri::State<'_, WindowCtrlState>, pinned: bool) -> bool {
    state.set_pinned(pinned)
}

#[tauri::command]
pub fn get_pinned(state: tauri::State<'_, WindowCtrlState>) -> bool {
    state.is_pinned()
}

#[tauri::command]
pub fn get_focus_mode(state: tauri::State<'_, WindowCtrlState>) -> bool {
    state.is_focus_mode_active()
}

#[tauri::command]
pub fn set_focus_mode(app: AppHandle, mode: String) -> Result<bool, String> {
    let target = match mode.as_str() {
        "off" => ManualFocusMode::Off,
        "1h" => ManualFocusMode::OneHour,
        "indefinite" => ManualFocusMode::UntilOff,
        _ => return Err(format!("Mode fokus tidak dikenal: {mode}")),
    };
    let state = app.state::<WindowCtrlState>();
    let (next_mode, active) = state.set_manual_focus_at(target, Instant::now());
    sync_tray_focus_checkmarks(next_mode);
    let _ = app.emit(EVENT_FOCUS_MODE_CHANGED, active);
    Ok(active)
}

#[tauri::command]
pub fn set_theme_mode(app: AppHandle, mode: String) -> Result<(), String> {
    apply_theme_mode(&app, &mode)
}

#[tauri::command]
pub fn close_quick_capture(app: AppHandle) -> Result<bool, String> {
    close_quick_capture_inner(&app, true)
}

#[tauri::command]
pub fn move_notch_to_cursor(app: AppHandle, persist: bool) -> Result<f64, String> {
    let state = app.state::<WindowCtrlState>();
    if state.is_open() || state.is_quick_capture() {
        return Ok(state.notch_y_ratio());
    }
    let window = app
        .get_webview_window(MAIN_WINDOW_LABEL)
        .ok_or_else(|| "main window not found".to_string())?;
    let (work_area, scale) = primary_work_area(&window)?;

    #[cfg(target_os = "windows")]
    let ratio = match win32::get_cursor_y() {
        Some(cursor_y) => ratio_from_cursor_y(work_area, cursor_y),
        None => state.notch_y_ratio(),
    };
    #[cfg(not(target_os = "windows"))]
    let ratio = state.notch_y_ratio();

    let clamped = state.set_notch_y_ratio_mem(ratio);
    let rect = compute_collapsed_rect(work_area, scale, clamped);
    window
        .set_position(Position::Physical(PhysicalPosition::new(rect.x, rect.y)))
        .map_err(|e| e.to_string())?;
    if persist {
        crate::storage::save_notch_y_ratio(clamped)?;
    }
    Ok(clamped)
}

fn spawn_height_tween(
    app: AppHandle,
    anim_gen: u64,
    start: f64,
    target: f64,
    initial_rect: PhysicalRect,
) -> bool {
    let last_rect = Arc::new(Mutex::new(Some(initial_rect)));
    std::thread::Builder::new()
        .name("height-tween".to_string())
        .spawn(move || {
            let started = Instant::now();
            loop {
                std::thread::sleep(HEIGHT_ANIM_FRAME_INTERVAL);
                if !app
                    .state::<WindowCtrlState>()
                    .can_apply_height_tween_frame(anim_gen)
                {
                    return;
                }
                let elapsed = started.elapsed();
                let is_final = elapsed >= HEIGHT_ANIM_DURATION;
                let h = if is_final {
                    target
                } else {
                    let t = elapsed.as_secs_f64() / HEIGHT_ANIM_DURATION.as_secs_f64();
                    tween_height(start, target, t)
                };
                let app_for_main = app.clone();
                let last_rect_main = Arc::clone(&last_rect);
                let _ = app.run_on_main_thread(move || {
                    let state = app_for_main.state::<WindowCtrlState>();
                    if !state.can_apply_height_tween_frame(anim_gen) {
                        return;
                    }
                    let Some(window) = app_for_main.get_webview_window(MAIN_WINDOW_LABEL) else {
                        return;
                    };
                    let prev = *last_rect_main.lock().unwrap_or_else(|p| p.into_inner());
                    if let Ok(applied_rect) = apply_dock_geometry_inner(
                        &window,
                        true,
                        None,
                        state.notch_y_ratio(),
                        Some(h),
                        prev,
                    ) {
                        *last_rect_main.lock().unwrap_or_else(|p| p.into_inner()) =
                            Some(applied_rect);
                    }
                });
                if is_final {
                    return;
                }
            }
        })
        .is_ok()
}

fn set_panel_height_inner(
    app: &AppHandle,
    logical_height: f64,
    animate: Option<bool>,
) -> Result<(), String> {
    let state = app.state::<WindowCtrlState>();
    if !state.is_open() || state.is_quick_capture() {
        return Ok(());
    }
    if !logical_height.is_finite() || logical_height <= 0.0 {
        return Ok(());
    }
    let window = app
        .get_webview_window(MAIN_WINDOW_LABEL)
        .ok_or_else(|| "main window not found".to_string())?;
    let (work_area, scale) = primary_work_area(&window)?;
    let clamped_height = clamp_expanded_height_logical(work_area, scale, Some(logical_height));
    if state.defer_height_during_close(clamped_height) {
        return Ok(());
    }
    let prev_target = state.expanded_height_logical();
    let start_opt = state.current_height_logical().or(prev_target);
    let start_clamped = clamp_expanded_height_logical(work_area, scale, start_opt);
    let Some(next_height) =
        resolve_panel_height_update(work_area, scale, Some(start_clamped), clamped_height)
    else {
        if prev_target
            .is_some_and(|t| (t - start_clamped).abs() >= PANEL_HEIGHT_SKIP_THRESHOLD_LOGICAL)
        {
            state.bump_height_anim_gen();
            state.set_expanded_height_logical(Some(start_clamped));
        }
        return Ok(());
    };
    state.set_expanded_height_logical(Some(next_height));
    let anim_gen = state.bump_height_anim_gen();
    if should_animate_panel_height(animate, start_clamped, next_height) {
        let initial_rect =
            compute_expanded_rect(work_area, scale, Some(start_clamped), state.notch_y_ratio());
        if spawn_height_tween(app.clone(), anim_gen, start_clamped, next_height, initial_rect) {
            return Ok(());
        }
    }
    apply_dock_geometry(
        &window,
        true,
        None,
        state.notch_y_ratio(),
        Some(next_height),
    )
}

#[tauri::command]
pub fn set_panel_height(
    app: AppHandle,
    logical_height: f64,
    animate: Option<bool>,
) -> Result<(), String> {
    set_panel_height_inner(&app, logical_height, animate)
}

#[tauri::command]
pub fn get_update_state(state: tauri::State<'_, WindowCtrlState>) -> UpdateStatusPayload {
    state
        .update_status
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clone()
}

#[tauri::command]
pub async fn check_for_update(app: AppHandle) -> Result<UpdateStatusPayload, String> {
    #[cfg(desktop)]
    {
        check_for_update_inner(&app, false).await
    }
    #[cfg(not(desktop))]
    {
        let _ = app;
        Err("Updater tidak tersedia di platform ini".to_string())
    }
}

#[tauri::command]
pub async fn download_update(app: AppHandle) -> Result<UpdateStatusPayload, String> {
    #[cfg(desktop)]
    {
        download_update_inner(&app).await
    }
    #[cfg(not(desktop))]
    {
        let _ = app;
        Err("Updater tidak tersedia di platform ini".to_string())
    }
}

#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    #[cfg(desktop)]
    {
        install_update_inner(&app)
    }
    #[cfg(not(desktop))]
    {
        let _ = app;
        Err("Updater tidak tersedia di platform ini".to_string())
    }
}

#[cfg(target_os = "windows")]
mod win32 {
    use std::ptr;
    use std::sync::atomic::{AtomicIsize, Ordering};

    use tauri::{AppHandle, Emitter, Manager};
    use windows_sys::Win32::Foundation::{HWND, POINT, RECT, S_OK};
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, GetClipboardData, OpenClipboard,
    };
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON,
    };
    use windows_sys::Win32::UI::Shell::{
        SHQueryUserNotificationState, QUERY_USER_NOTIFICATION_STATE,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, GetAncestor, GetClassNameW, GetCursorPos, GetForegroundWindow,
        GetMessageW, GetWindowRect, GetWindowThreadProcessId, IsWindow, SetForegroundWindow,
        SetWindowPos, TranslateMessage, WindowFromPoint, EVENT_SYSTEM_FOREGROUND, GA_ROOT, MSG,
        SWP_NOACTIVATE, SWP_NOCOPYBITS, SWP_NOZORDER, WINEVENT_OUTOFCONTEXT,
        WINEVENT_SKIPOWNPROCESS,
    };

    use super::{
        debug_tray_log, filter_clipboard_prefill, is_fullscreen_notification_state,
        is_ignored_foreground_class, is_taskbar_or_tray_class, schedule_blur_collapse,
        PhysicalRect, WindowCtrlState, EVENT_FOCUS_MODE_CHANGED, FOCUS_POLL_INTERVAL,
        OUTSIDE_CLICK_POLL_INTERVAL,
    };

    static LAST_FOREIGN_HWND: AtomicIsize = AtomicIsize::new(0);

    pub(super) fn set_window_rect_atomic(hwnd: isize, rect: PhysicalRect) -> bool {
        if hwnd == 0 {
            return false;
        }
        let Ok(width) = i32::try_from(rect.width) else {
            return false;
        };
        let Ok(height) = i32::try_from(rect.height) else {
            return false;
        };
        // Single SetWindowPos avoids an intermediate DWM frame between move and resize without stealing focus or z-order; SWP_NOCOPYBITS discards stale client bits at (0,0).
        // shortcut: keeps SWP_NOCOPYBITS during height-only tween (may trigger full WebView2 repaint per frame), drop it for same-width moves if flicker shows up.
        unsafe {
            SetWindowPos(
                hwnd as HWND,
                ptr::null_mut(),
                rect.x,
                rect.y,
                width,
                height,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOCOPYBITS,
            ) != 0
        }
    }

    pub(super) fn get_cursor_y() -> Option<i32> {
        let mut pt = POINT { x: 0, y: 0 };
        if unsafe { GetCursorPos(&mut pt) } != 0 {
            Some(pt.y)
        } else {
            None
        }
    }

    pub(super) fn read_clipboard_prefill() -> Option<String> {
        const CF_UNICODETEXT: u32 = 13;
        const MAX_UTF16_SCAN: usize = 2048;
        unsafe {
            if OpenClipboard(ptr::null_mut()) == 0 {
                return None;
            }
            let result = (|| {
                let handle = GetClipboardData(CF_UNICODETEXT);
                if handle.is_null() {
                    return None;
                }
                let ptr = GlobalLock(handle as _) as *const u16;
                if ptr.is_null() {
                    return None;
                }
                let mut len = 0usize;
                while len < MAX_UTF16_SCAN && *ptr.add(len) != 0 {
                    len += 1;
                }
                let has_null = len < MAX_UTF16_SCAN;
                let text = if has_null {
                    String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
                } else {
                    String::new()
                };
                GlobalUnlock(handle as _);
                if !has_null {
                    return None;
                }
                filter_clipboard_prefill(&text)
            })();
            CloseClipboard();
            result
        }
    }

    unsafe fn window_class_name(hwnd: HWND) -> String {
        let mut buf = [0u16; 128];
        let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        if len <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..len as usize])
    }

    unsafe fn record_if_foreign_window(hwnd: HWND) {
        if hwnd.is_null() {
            return;
        }
        let root = unsafe {
            let r = GetAncestor(hwnd, GA_ROOT);
            if r.is_null() { hwnd } else { r }
        };
        let mut pid: u32 = 0;
        unsafe { GetWindowThreadProcessId(root, &mut pid) };
        if pid == 0 || pid == unsafe { GetCurrentProcessId() } {
            return;
        }
        let class_name = unsafe { window_class_name(root) };
        if !is_ignored_foreground_class(&class_name) {
            LAST_FOREIGN_HWND.store(root as isize, Ordering::SeqCst);
        }
    }

    unsafe extern "system" fn win_event_proc(
        _hook: HWINEVENTHOOK,
        _event: u32,
        hwnd: HWND,
        _id_object: i32,
        _id_child: i32,
        _event_thread: u32,
        _event_time: u32,
    ) {
        unsafe { record_if_foreign_window(hwnd) };
    }

    pub(super) fn start_foreground_hook() {
        let _ = std::thread::Builder::new()
            .name("foreground-hook".to_string())
            .spawn(|| unsafe {
                record_if_foreign_window(GetForegroundWindow());
                let hook = SetWinEventHook(
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_FOREGROUND,
                    ptr::null_mut(),
                    Some(win_event_proc),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                );
                if hook.is_null() {
                    eprintln!("window_ctrl: SetWinEventHook failed");
                    return;
                }
                let mut msg: MSG = std::mem::zeroed();
                while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                UnhookWinEvent(hook);
            });
    }

    pub(super) fn restore_previous_foreground(sidebar_hwnd: isize) {
        unsafe {
            let sidebar = sidebar_hwnd as HWND;
            let fg = GetForegroundWindow();
            if fg.is_null() {
                return;
            }
            let fg_root = GetAncestor(fg, GA_ROOT);
            if fg != sidebar && fg_root != sidebar {
                return;
            }
            let prev = LAST_FOREIGN_HWND.load(Ordering::SeqCst) as HWND;
            if !prev.is_null() && prev != sidebar && IsWindow(prev) != 0 {
                SetForegroundWindow(prev);
            }
        }
    }

    fn is_any_mouse_button_down() -> bool {
        // High bit (0x8000) indicates the button is currently pressed; never rely on LSB.
        unsafe {
            (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) != 0
                || (GetAsyncKeyState(VK_RBUTTON as i32) as u16 & 0x8000) != 0
                || (GetAsyncKeyState(VK_MBUTTON as i32) as u16 & 0x8000) != 0
        }
    }

    unsafe fn is_outside_collapsible_click(sidebar: HWND, current_pid: u32) -> bool {
        let mut pt = POINT { x: 0, y: 0 };
        if unsafe { GetCursorPos(&mut pt) } == 0 {
            return false;
        }
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if unsafe { GetWindowRect(sidebar, &mut rect) } == 0 {
            return false;
        }
        if pt.x >= rect.left && pt.x < rect.right && pt.y >= rect.top && pt.y < rect.bottom {
            return false;
        }

        let under = unsafe { WindowFromPoint(pt) };
        if !under.is_null() {
            let mut pid: u32 = 0;
            unsafe { GetWindowThreadProcessId(under, &mut pid) };
            // Ignore IME or WebView2 popups owned by our own process.
            if pid == current_pid {
                return false;
            }
            let under_class = unsafe { window_class_name(under) };
            if is_taskbar_or_tray_class(&under_class) {
                return false;
            }
            let root = unsafe { GetAncestor(under, GA_ROOT) };
            if !root.is_null() && root != under {
                let root_class = unsafe { window_class_name(root) };
                if is_taskbar_or_tray_class(&root_class) {
                    return false;
                }
            }
        }
        true
    }

    pub(super) fn start_outside_click_poll(app: AppHandle) {
        let _ = std::thread::Builder::new()
            .name("outside-click-poll".to_string())
            .spawn(move || {
                let current_pid = unsafe { GetCurrentProcessId() };
                loop {
                    let state = app.state::<WindowCtrlState>();
                    let (lock, cvar) = &state.poll_wakeup;
                    let mut guard = lock.lock().unwrap_or_else(|p| p.into_inner());
                    while !state.should_poll_outside_click() {
                        guard = cvar.wait(guard).unwrap_or_else(|p| p.into_inner());
                    }

                    // Sample initial button state so the click that opened the notch does not re-trigger collapse.
                    let mut was_down = is_any_mouse_button_down();
                    while state.should_poll_outside_click() {
                        let (next_guard, _) = cvar
                            .wait_timeout(guard, OUTSIDE_CLICK_POLL_INTERVAL)
                            .unwrap_or_else(|p| p.into_inner());
                        guard = next_guard;
                        if !state.should_poll_outside_click() {
                            break;
                        }

                        let down = is_any_mouse_button_down();
                        if down && !was_down {
                            let hwnd = state.main_hwnd();
                            // Drop poll_wakeup lock before Win32 checks so main-thread notify_poll_state never deadlocks.
                            drop(guard);
                            let should_collapse = hwnd != 0
                                && unsafe { is_outside_collapsible_click(hwnd as HWND, current_pid) };
                            if should_collapse {
                                debug_tray_log("outside_click_poll triggering schedule_blur_collapse");
                                schedule_blur_collapse(&app, "outside-click");
                            }
                            guard = lock.lock().unwrap_or_else(|p| p.into_inner());
                        }
                        was_down = down;
                    }
                }
            });
    }

    pub(super) fn start_focus_mode_watcher(app: AppHandle) {
        let _ = std::thread::Builder::new()
            .name("focus-mode-watch".to_string())
            .spawn(move || {
                let mut last_active: Option<bool> = None;
                loop {
                    let state = app.state::<WindowCtrlState>();
                    let mut quns: QUERY_USER_NOTIFICATION_STATE = 0;
                    let fullscreen = unsafe {
                        SHQueryUserNotificationState(&mut quns) == S_OK
                            && is_fullscreen_notification_state(quns)
                    };
                    state.set_fullscreen_focus(fullscreen);

                    let active = state.is_focus_mode_active();
                    if last_active != Some(active) {
                        last_active = Some(active);
                        let _ = app.emit(EVENT_FOCUS_MODE_CHANGED, active);
                    }
                    std::thread::sleep(FOCUS_POLL_INTERVAL);
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collapsed_rect_at_100_dpi() {
        let work_area = WorkArea {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040,
        };
        let rect = compute_dock_rect(work_area, 1.0, false);
        assert_eq!(
            rect,
            PhysicalRect {
                x: 1898,
                y: 448,
                width: 22,
                height: 144,
            }
        );
    }

    #[test]
    fn expanded_rect_at_100_dpi() {
        let work_area = WorkArea {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040,
        };
        let rect = compute_dock_rect(work_area, 1.0, true);
        assert_eq!(
            rect,
            PhysicalRect {
                x: 1542,
                y: 104,
                width: 378,
                height: 832,
            }
        );
    }

    #[test]
    fn dpi_125_and_150_scaling() {
        let work_area_125 = WorkArea {
            x: 0,
            y: 0,
            width: 1920,
            height: 1030,
        };
        let collapsed_125 = compute_dock_rect(work_area_125, 1.25, false);
        assert_eq!(collapsed_125.width, 28);
        assert_eq!(collapsed_125.height, 180);
        assert_eq!(collapsed_125.x, 1892);
        assert_eq!(collapsed_125.y, 425);

        let expanded_150 = compute_dock_rect(
            WorkArea {
                x: 0,
                y: 0,
                width: 2560,
                height: 1380,
            },
            1.5,
            true,
        );
        assert_eq!(expanded_150.width, 567);
        assert_eq!(expanded_150.height, 1104);
        assert_eq!(expanded_150.x, 1993);
        assert_eq!(expanded_150.y, 138);
    }

    #[test]
    fn pin_state_blocks_blur_collapse_until_unpinned() {
        let state = WindowCtrlState::default();
        assert!(!state.is_pinned());
        assert!(!state.should_collapse_on_blur());

        state.swap_open(true);
        assert!(state.should_collapse_on_blur());

        assert!(state.set_pinned(true));
        assert!(state.is_pinned());
        assert!(!state.should_collapse_on_blur());

        assert!(!state.set_pinned(false));
        assert!(!state.is_pinned());
        assert!(state.should_collapse_on_blur());
    }

    #[test]
    fn blur_collapse_debounce_prevents_immediate_tray_reopen() {
        let state = WindowCtrlState::default();
        assert!(!state.collapsed_by_blur_recently());

        state.swap_open(true);
        assert!(state.should_collapse_on_blur());

        state.record_blur_collapse();
        assert!(state.collapsed_by_blur_recently());

        state.swap_open(false);
        assert!(!state.should_collapse_on_blur());

        state.swap_quick_capture(true);
        assert!(state.should_collapse_on_blur());
    }

    #[test]
    fn nonzero_work_area_offset_and_clamping() {
        let work_area = WorkArea {
            x: 60,
            y: 40,
            width: 1860,
            height: 1000,
        };
        let rect = compute_dock_rect(work_area, 1.0, true);
        assert_eq!(rect.x, 60 + 1860 - 378);
        assert_eq!(rect.y, 40 + 100);
        assert_eq!(rect.width, 378);
        assert_eq!(rect.height, 800);

        let tiny = WorkArea {
            x: 0,
            y: 0,
            width: 300,
            height: 200,
        };
        let clamped = compute_dock_rect(tiny, 1.0, true);
        assert_eq!(clamped.width, 300);
        assert_eq!(clamped.height, 200);
        assert_eq!(clamped.x, 0);
        assert_eq!(clamped.y, 0);
    }

    #[test]
    fn ignores_shell_and_taskbar_window_classes() {
        for class in [
            "Shell_TrayWnd",
            "Shell_SecondaryTrayWnd",
            "Progman",
            "WorkerW",
            "NotifyIconOverflowWindow",
            "TaskListThumbnailWnd",
        ] {
            assert!(is_ignored_foreground_class(class));
        }
        assert!(!is_ignored_foreground_class("AfxFrameOrView140u"));
        assert!(!is_ignored_foreground_class("Chrome_WidgetWin_1"));
        assert!(!is_ignored_foreground_class(""));

        assert!(is_taskbar_or_tray_class("Shell_TrayWnd"));
        assert!(is_taskbar_or_tray_class("Shell_SecondaryTrayWnd"));
        assert!(is_taskbar_or_tray_class("NotifyIconOverflowWindow"));
        assert!(!is_taskbar_or_tray_class("WorkerW"));
    }

    #[test]
    fn focus_mode_handles_manual_expiry_and_fullscreen() {
        let state = WindowCtrlState::default();
        let t0 = Instant::now();
        assert!(!state.is_focus_mode_active_at(t0));

        // 1-hour manual mode activates and expires after 3600s.
        let (mode, active) = state.toggle_manual_focus_at(ManualFocusMode::OneHour, t0);
        assert_eq!(mode, ManualFocusMode::OneHour);
        assert!(active);
        assert!(state.is_focus_mode_active_at(t0 + Duration::from_secs(3599)));
        assert!(!state.is_focus_mode_active_at(t0 + Duration::from_secs(3600)));

        // Until-off mode stays active until toggled off.
        let (mode, active) = state.toggle_manual_focus_at(ManualFocusMode::UntilOff, t0);
        assert_eq!(mode, ManualFocusMode::UntilOff);
        assert!(active);
        assert!(state.is_focus_mode_active_at(t0 + Duration::from_secs(86400)));
        let (mode, active) = state.toggle_manual_focus_at(ManualFocusMode::UntilOff, t0);
        assert_eq!(mode, ManualFocusMode::Off);
        assert!(!active);

        // Fullscreen auto-detect activates independently of manual mode.
        state.set_fullscreen_focus(true);
        assert!(state.is_focus_mode_active_at(t0));
        state.set_fullscreen_focus(false);
        assert!(!state.is_focus_mode_active_at(t0));
    }

    #[test]
    fn classifies_fullscreen_notification_states() {
        assert!(!is_fullscreen_notification_state(1)); // QUNS_NOT_PRESENT
        assert!(is_fullscreen_notification_state(2)); // QUNS_BUSY
        assert!(is_fullscreen_notification_state(3)); // QUNS_RUNNING_D3D_FULL_SCREEN
        assert!(is_fullscreen_notification_state(4)); // QUNS_PRESENTATION_MODE
        assert!(!is_fullscreen_notification_state(5)); // QUNS_ACCEPTS_NOTIFICATIONS
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn quns_constants_match_windows_sys() {
        use windows_sys::Win32::UI::Shell::{
            QUNS_ACCEPTS_NOTIFICATIONS, QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE,
            QUNS_RUNNING_D3D_FULL_SCREEN,
        };
        assert!(!is_fullscreen_notification_state(QUNS_NOT_PRESENT));
        assert!(is_fullscreen_notification_state(QUNS_BUSY));
        assert!(is_fullscreen_notification_state(QUNS_RUNNING_D3D_FULL_SCREEN));
        assert!(is_fullscreen_notification_state(QUNS_PRESENTATION_MODE));
        assert!(!is_fullscreen_notification_state(QUNS_ACCEPTS_NOTIFICATIONS));
    }

    #[test]
    fn filter_clipboard_prefill_enforces_char_limit_and_trimming() {
        assert_eq!(filter_clipboard_prefill(""), None);
        assert_eq!(filter_clipboard_prefill("   \r\n\t  "), None);
        assert_eq!(
            filter_clipboard_prefill("  Revisi denah lantai 2  "),
            Some("Revisi denah lantai 2".to_string())
        );

        let exact_500 = "a".repeat(500);
        assert_eq!(
            filter_clipboard_prefill(&format!("  {exact_500}  ")),
            Some(exact_500)
        );

        let over_500 = "a".repeat(501);
        assert_eq!(filter_clipboard_prefill(&over_500), None);

        // Multi-byte Unicode characters count by char count, not byte length.
        let unicode_500 = "✓".repeat(500);
        assert_eq!(unicode_500.len(), 1500);
        assert_eq!(
            filter_clipboard_prefill(&unicode_500),
            Some(unicode_500)
        );
        let unicode_501 = "✓".repeat(501);
        assert_eq!(filter_clipboard_prefill(&unicode_501), None);
    }

    #[test]
    fn compute_quick_capture_rect_aligns_to_notch_and_clamps_to_work_area() {
        let work_area = WorkArea {
            x: 0,
            y: 40,
            width: 1920,
            height: 1000,
        };

        // Centered on notch Y = 540 at 100% DPI -> 378x88, y = 496.
        let centered = compute_quick_capture_rect(work_area, 1.0, 540);
        assert_eq!(
            centered,
            PhysicalRect {
                x: 1542,
                y: 496,
                width: 378,
                height: 88,
            }
        );

        // Clamped near top edge of work area.
        let top = compute_quick_capture_rect(work_area, 1.0, 50);
        assert_eq!(top.y, 40);
        assert_eq!(top.height, 88);

        // Clamped near bottom edge of work area.
        let bottom = compute_quick_capture_rect(work_area, 1.0, 1030);
        assert_eq!(bottom.y, 40 + 1000 - 88);

        // 125% DPI scaling: 378 * 1.25 = 472.5 -> 473, 88 * 1.25 = 110.
        let dpi_125 = compute_quick_capture_rect(work_area, 1.25, 540);
        assert_eq!(dpi_125.width, 473);
        assert_eq!(dpi_125.height, 110);
        assert_eq!(dpi_125.x, 1920 - 473);
        assert_eq!(dpi_125.y, 540 - 55);
    }

    #[test]
    fn collapsed_notch_y_clamps_to_15_percent_work_area_bounds() {
        let work_area = WorkArea {
            x: 0,
            y: 40,
            width: 1920,
            height: 1000,
        };
        // 15% top center = 40 + 150 = 190 -> y = 190 - 72 = 118
        let top = compute_collapsed_rect(work_area, 1.0, 0.0);
        assert_eq!(top.y, 118);
        assert_eq!(top.y + (top.height / 2) as i32, 190);

        // 50% center = 40 + 500 = 540 -> y = 540 - 72 = 468
        let mid = compute_collapsed_rect(work_area, 1.0, 0.5);
        assert_eq!(mid.y, 468);
        assert_eq!(mid.y + (mid.height / 2) as i32, 540);

        // 85% bottom center = 40 + 850 = 890 -> y = 890 - 72 = 818
        let bottom = compute_collapsed_rect(work_area, 1.0, 1.0);
        assert_eq!(bottom.y, 818);
        assert_eq!(bottom.y + (bottom.height / 2) as i32, 890);

        // Out-of-range and NaN ratios clamp cleanly.
        assert_eq!(compute_collapsed_rect(work_area, 1.0, -0.5), top);
        assert_eq!(compute_collapsed_rect(work_area, 1.0, 2.0), bottom);
        assert_eq!(compute_collapsed_rect(work_area, 1.0, f64::NAN), mid);

        // 125% DPI: height = 180, half = 90.
        let top_125 = compute_collapsed_rect(work_area, 1.25, 0.0);
        assert_eq!(top_125.height, 180);
        assert_eq!(top_125.y, 190 - 90);
        let bottom_125 = compute_collapsed_rect(work_area, 1.25, 1.0);
        assert_eq!(bottom_125.y, 890 - 90);

        // Cursor-to-ratio inverse clamps at 15% top/bottom bounds.
        assert!((ratio_from_cursor_y(work_area, 0) - 0.0).abs() < 1e-9);
        assert!((ratio_from_cursor_y(work_area, 190) - 0.0).abs() < 1e-9);
        assert!((ratio_from_cursor_y(work_area, 540) - 0.5).abs() < 1e-9);
        assert!((ratio_from_cursor_y(work_area, 890) - 1.0).abs() < 1e-9);
        assert!((ratio_from_cursor_y(work_area, 1200) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn adaptive_expanded_height_clamps_between_320_and_80_percent_and_follows_notch_clamped() {
        let work_area = WorkArea {
            x: 20,
            y: 40,
            width: 1900,
            height: 1000,
        };
        // Below 320px clamps to 320px and centers vertically when notch is at 0.5.
        let small = compute_expanded_rect(work_area, 1.0, Some(180.0), 0.5);
        assert_eq!(small.height, 320);
        assert_eq!(small.y, 40 + (1000 - 320) / 2);

        // In-range height is honored and vertically centered when notch is at 0.5.
        let medium = compute_expanded_rect(work_area, 1.0, Some(520.0), 0.5);
        assert_eq!(medium.height, 520);
        assert_eq!(medium.y, 40 + (1000 - 520) / 2);

        // Above 80% (800px) clamps to 800px and centers vertically at 0.5.
        let tall = compute_expanded_rect(work_area, 1.0, Some(1200.0), 0.5);
        assert_eq!(tall.height, 800);
        assert_eq!(tall.y, 40 + (1000 - 800) / 2);

        // Notch at top (0.0 -> center 190): 320px centers at 190 -> y = 30, clamped to work_area.y (40).
        let top_small = compute_expanded_rect(work_area, 1.0, Some(320.0), 0.0);
        assert_eq!(top_small.y, 40);

        // Notch at bottom (1.0 -> center 890): 320px centers at 890 -> y = 730, clamped to 40 + 1000 - 320 = 720.
        let bottom_small = compute_expanded_rect(work_area, 1.0, Some(320.0), 1.0);
        assert_eq!(bottom_small.y, 720);

        // 125% DPI: min = 400px, max 80% = 800px, requested 500 logical = 625px.
        let dpi_small = compute_expanded_rect(work_area, 1.25, Some(200.0), 0.5);
        assert_eq!(dpi_small.height, 400);
        assert_eq!(dpi_small.y, 40 + (1000 - 400) / 2);

        let dpi_mid = compute_expanded_rect(work_area, 1.25, Some(500.0), 0.5);
        assert_eq!(dpi_mid.height, 625);
        assert_eq!(dpi_mid.y, (540.0_f64 - 625.0 / 2.0).round() as i32);

        let dpi_tall = compute_expanded_rect(work_area, 1.25, Some(900.0), 0.5);
        assert_eq!(dpi_tall.height, 800);
        assert_eq!(dpi_tall.y, 40 + (1000 - 800) / 2);
    }

    #[test]
    fn focus_mode_blocks_non_user_unfocused_expand_but_allows_user_click() {
        // Non-user-initiated focus=false (e.g. Wake popup) is blocked in Focus Mode.
        assert!(should_block_expand_in_focus_mode(false, false, true));
        // User-initiated notch click with focus=false bypasses Focus Mode guard.
        assert!(!should_block_expand_in_focus_mode(false, true, true));
        // Focused expand (e.g. hotkey/tray) is never blocked.
        assert!(!should_block_expand_in_focus_mode(true, false, true));
        assert!(!should_block_expand_in_focus_mode(true, true, true));
        // Outside Focus Mode, nothing is blocked.
        assert!(!should_block_expand_in_focus_mode(false, false, false));
        assert!(!should_block_expand_in_focus_mode(false, true, false));
    }

    #[test]
    fn tray_update_label_matches_status_transitions() {
        assert_eq!(tray_update_label(&UpdateStatusPayload::default()), "Cek Update");
        assert_eq!(
            tray_update_label(&UpdateStatusPayload {
                status: "available".to_string(),
                version: Some("0.3.0".to_string()),
                message: None,
                manual: None,
            }),
            "Unduh Update v0.3.0"
        );
        assert_eq!(
            tray_update_label(&UpdateStatusPayload {
                status: "downloading".to_string(),
                version: Some("0.3.0".to_string()),
                message: None,
                manual: None,
            }),
            "Mengunduh v0.3.0..."
        );
        assert_eq!(
            tray_update_label(&UpdateStatusPayload {
                status: "ready".to_string(),
                version: Some("0.3.0".to_string()),
                message: None,
                manual: None,
            }),
            "Restart untuk Update v0.3.0"
        );
        assert_eq!(
            tray_update_label(&UpdateStatusPayload {
                status: "upToDate".to_string(),
                version: None,
                message: None,
                manual: None,
            }),
            "Cek Update"
        );
    }

    #[test]
    fn truncate_and_format_update_error_toast_keeps_messages_compact() {
        assert_eq!(
            truncate_update_message("  network\n  timeout  ", 80),
            "network timeout"
        );
        let exact_80 = "a".repeat(80);
        assert_eq!(truncate_update_message(&exact_80, 80), exact_80);

        let over_80 = "é".repeat(85);
        let truncated = truncate_update_message(&over_80, 80);
        assert_eq!(truncated.chars().count(), 80);
        assert!(truncated.ends_with("..."));

        assert_eq!(
            format_update_error_toast("Gagal cek update", "   "),
            "Gagal cek update"
        );
        assert_eq!(
            format_update_error_toast("Gagal unduh update", "HTTP 502"),
            "Gagal unduh update: HTTP 502"
        );
    }

    #[test]
    fn autostart_init_marker_runs_once_then_respects_user_toggle() {
        let dir = std::env::temp_dir().join(format!(
            "see-task-reminder-autostart-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let marker = dir.join(AUTOSTART_INIT_MARKER);

        let mut calls = 0;
        let failed = ensure_autostart_initialized_in_dir(&dir, || false, || {
            calls += 1;
            false
        });
        assert!(!failed);
        assert_eq!(calls, 1);
        assert!(!marker.exists());

        let first = ensure_autostart_initialized_in_dir(&dir, || false, || {
            calls += 1;
            true
        });
        assert!(first);
        assert_eq!(calls, 2);
        assert_eq!(std::fs::read_to_string(&marker).unwrap(), "1");

        let already_on = ensure_autostart_initialized_in_dir(&dir, || true, || {
            calls += 1;
            true
        });
        assert!(!already_on);
        assert_eq!(calls, 2);

        let healed = ensure_autostart_initialized_in_dir(&dir, || false, || {
            calls += 1;
            true
        });
        assert!(healed);
        assert_eq!(calls, 3);
        assert_eq!(std::fs::read_to_string(&marker).unwrap(), "1");

        std::fs::write(&marker, b"off").unwrap();
        let user_off = ensure_autostart_initialized_in_dir(&dir, || false, || {
            calls += 1;
            true
        });
        assert!(!user_off);
        assert_eq!(calls, 3);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn set_manual_focus_switches_explicitly_without_toggling_off() {
        let state = WindowCtrlState::default();
        let t0 = Instant::now();

        let (mode, active) = state.set_manual_focus_at(ManualFocusMode::OneHour, t0);
        assert_eq!(mode, ManualFocusMode::OneHour);
        assert!(active);

        let (mode2, active2) = state.set_manual_focus_at(ManualFocusMode::OneHour, t0);
        assert_eq!(mode2, ManualFocusMode::OneHour);
        assert!(active2);

        let (mode3, active3) = state.set_manual_focus_at(ManualFocusMode::Off, t0);
        assert_eq!(mode3, ManualFocusMode::Off);
        assert!(!active3);
    }

    #[test]
    fn pending_close_requires_open_unpinned_and_is_idempotent() {
        let state = WindowCtrlState::default();
        assert_eq!(state.begin_pending_close(false, false), None);

        state.swap_open(true);
        state.set_pinned(true);
        assert_eq!(state.begin_pending_close(false, false), None);

        // Explicit toggle can start a pending close even when pinned, and stays idempotent.
        let toggle_seq = state.begin_pending_close(true, true).unwrap();
        assert_eq!(state.begin_pending_close(true, true), None);
        assert_eq!(
            state.take_pending_close(toggle_seq),
            Some(PendingClose {
                seq: toggle_seq,
                restore_focus: true,
                allow_when_pinned: true,
            })
        );

        state.set_pinned(false);
        state.swap_quick_capture(true);
        assert_eq!(state.begin_pending_close(false, false), None);
    }

    #[test]
    fn height_requested_during_pending_close_is_kept_and_restored_after_pin_cancel() {
        let state = WindowCtrlState::default();
        state.swap_open(true);
        assert!(!state.defer_height_during_close(500.0));
        assert_eq!(state.expanded_height_logical(), None);

        let seq = state.begin_pending_close(false, false).unwrap();
        assert!(!state.needs_height_restore_after_cancel());
        assert!(state.defer_height_during_close(480.0));
        assert_eq!(state.expanded_height_logical(), Some(480.0));

        // Pin drops the pending close first; the frontend cancel with the old seq still restores.
        state.set_pinned(true);
        assert!(!state.cancel_pending_close(Some(seq)));
        assert!(state.needs_height_restore_after_cancel());
    }

    #[test]
    fn pending_close_confirm_checks_seq_and_is_idempotent() {
        let state = WindowCtrlState::default();
        state.swap_open(true);

        let seq = state.begin_pending_close(false, false).unwrap();
        assert!(state.has_pending_close(seq));
        assert!(!state.has_pending_close(seq + 1));

        // Wrong seq is a no-op and keeps pending close intact.
        assert_eq!(state.take_pending_close(seq + 99), None);
        assert!(state.has_pending_close(seq));

        // Matching seq consumes pending close exactly once.
        assert_eq!(
            state.take_pending_close(seq),
            Some(PendingClose {
                seq,
                restore_focus: false,
                allow_when_pinned: false,
            })
        );
        assert!(!state.has_pending_close(seq));
        assert_eq!(state.take_pending_close(seq), None);
    }

    #[test]
    fn pending_close_cancel_and_pin_advance_seq_and_block_stale_confirm() {
        let state = WindowCtrlState::default();
        state.swap_open(true);

        let seq1 = state.begin_pending_close(false, false).unwrap();
        assert!(!state.cancel_pending_close(Some(seq1 + 1)));
        assert!(state.has_pending_close(seq1));

        assert!(state.cancel_pending_close(Some(seq1)));
        assert!(!state.has_pending_close(seq1));
        assert_eq!(state.take_pending_close(seq1), None);

        // Cancel incremented close_seq, so the next pending close gets a strictly newer seq.
        let seq2 = state.begin_pending_close(true, false).unwrap();
        assert!(seq2 > seq1 + 1);

        // Pinning cancels any in-flight close and invalidates its seq.
        state.set_pinned(true);
        assert!(!state.has_pending_close(seq2));
        assert_eq!(state.take_pending_close(seq2), None);
    }

    #[test]
    fn panel_height_update_skips_within_4px_threshold_and_applies_at_or_above() {
        let work_area = WorkArea {
            x: 0,
            y: 0,
            width: 1920,
            height: 1040,
        };
        // Within < 4 logical px of current height -> skip resize.
        assert_eq!(resolve_panel_height_update(work_area, 1.0, Some(500.0), 500.0), None);
        assert_eq!(resolve_panel_height_update(work_area, 1.0, Some(500.0), 503.9), None);
        assert_eq!(resolve_panel_height_update(work_area, 1.0, Some(500.0), 496.1), None);

        // At or above 4 logical px -> apply clamped height.
        assert_eq!(
            resolve_panel_height_update(work_area, 1.0, Some(500.0), 504.0),
            Some(504.0)
        );
        assert_eq!(
            resolve_panel_height_update(work_area, 1.0, Some(500.0), 496.0),
            Some(496.0)
        );

        // First open (current = None -> 80% = 832.0): clamped tall or near-max request skips double resize.
        assert_eq!(resolve_panel_height_update(work_area, 1.0, None, 950.0), None);
        assert_eq!(resolve_panel_height_update(work_area, 1.0, None, 829.0), None);
        assert_eq!(
            resolve_panel_height_update(work_area, 1.0, None, 600.0),
            Some(600.0)
        );

        // Lower bound clamping (320.0) is applied before threshold comparison.
        assert_eq!(resolve_panel_height_update(work_area, 1.0, Some(322.0), 180.0), None);
        assert_eq!(
            resolve_panel_height_update(work_area, 1.0, Some(325.0), 180.0),
            Some(320.0)
        );

        // 125% DPI: max 80% of 1000px = 800 physical = 640 logical.
        let wa_125 = WorkArea {
            x: 0,
            y: 0,
            width: 1920,
            height: 1000,
        };
        assert_eq!(resolve_panel_height_update(wa_125, 1.25, None, 700.0), None);
        assert_eq!(
            resolve_panel_height_update(wa_125, 1.25, None, 635.0),
            Some(635.0)
        );

        // Invalid heights always skip.
        assert_eq!(resolve_panel_height_update(work_area, 1.0, Some(500.0), 0.0), None);
        assert_eq!(resolve_panel_height_update(work_area, 1.0, Some(500.0), -10.0), None);
        assert_eq!(resolve_panel_height_update(work_area, 1.0, Some(500.0), f64::NAN), None);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn atomic_set_window_rect_rejects_null_hwnd_and_overflow_for_fallback() {
        assert!(!win32::set_window_rect_atomic(
            0,
            PhysicalRect {
                x: 1542,
                y: 104,
                width: 378,
                height: 832,
            }
        ));
        assert!(!win32::set_window_rect_atomic(
            1,
            PhysicalRect {
                x: 0,
                y: 0,
                width: u32::MAX,
                height: 100,
            }
        ));
    }

    #[test]
    fn ease_out_cubic_hits_endpoints_clamps_and_is_monotonic() {
        assert_eq!(ease_out_cubic(0.0), 0.0);
        assert_eq!(ease_out_cubic(1.0), 1.0);
        assert_eq!(ease_out_cubic(-0.5), 0.0);
        assert_eq!(ease_out_cubic(1.5), 1.0);
        assert!((ease_out_cubic(0.5) - 0.875).abs() < 1e-12);

        let mut prev = ease_out_cubic(0.0);
        for step in 1..=20 {
            let cur = ease_out_cubic(step as f64 / 20.0);
            assert!(cur >= prev);
            prev = cur;
        }
    }

    #[test]
    fn tween_height_hits_endpoints_and_is_monotonic_both_directions() {
        assert_eq!(tween_height(400.0, 700.0, 0.0), 400.0);
        assert_eq!(tween_height(400.0, 700.0, 1.0), 700.0);
        assert_eq!(tween_height(400.0, 700.0, -0.2), 400.0);
        assert_eq!(tween_height(400.0, 700.0, 1.5), 700.0);

        let mut prev_up = tween_height(400.0, 700.0, 0.0);
        for step in 1..=20 {
            let cur = tween_height(400.0, 700.0, step as f64 / 20.0);
            assert!(cur >= prev_up);
            prev_up = cur;
        }
        assert_eq!(prev_up, 700.0);

        let mut prev_down = tween_height(700.0, 400.0, 0.0);
        for step in 1..=20 {
            let cur = tween_height(700.0, 400.0, step as f64 / 20.0);
            assert!(cur <= prev_down);
            prev_down = cur;
        }
        assert_eq!(prev_down, 400.0);
    }

    #[test]
    fn should_animate_panel_height_respects_flag_and_threshold() {
        assert!(!should_animate_panel_height(None, 400.0, 600.0));
        assert!(!should_animate_panel_height(Some(false), 400.0, 600.0));
        assert!(!should_animate_panel_height(Some(true), 400.0, 400.0));
        assert!(!should_animate_panel_height(Some(true), 400.0, 403.9));
        assert!(!should_animate_panel_height(Some(true), 400.0, 396.1));
        assert!(!should_animate_panel_height(Some(true), f64::NAN, 600.0));

        assert!(should_animate_panel_height(Some(true), 400.0, 404.0));
        assert!(should_animate_panel_height(Some(true), 400.0, 396.0));
        assert!(should_animate_panel_height(Some(true), 400.0, 720.0));
    }

    #[test]
    fn height_anim_gen_and_pending_close_gate_tween_frames() {
        let state = WindowCtrlState::default();
        let anim_gen = state.bump_height_anim_gen();
        assert!(!state.can_apply_height_tween_frame(anim_gen));

        state.swap_open(true);
        assert!(state.can_apply_height_tween_frame(anim_gen));

        let seq = state.begin_pending_close(false, false).unwrap();
        assert!(!state.can_apply_height_tween_frame(anim_gen));
        state.cancel_pending_close(Some(seq));
        assert!(state.can_apply_height_tween_frame(anim_gen));

        state.swap_quick_capture(true);
        assert!(!state.can_apply_height_tween_frame(anim_gen));
        state.swap_quick_capture(false);
        assert!(state.can_apply_height_tween_frame(anim_gen));

        let next_gen = state.bump_height_anim_gen();
        assert!(!state.can_apply_height_tween_frame(anim_gen));
        assert!(state.can_apply_height_tween_frame(next_gen));
    }
}
