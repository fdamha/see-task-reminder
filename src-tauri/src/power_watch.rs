use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

use crate::window_ctrl;

pub const EVENT_POWER_SYNC_PAUSE: &str = "power-sync-pause";
pub const EVENT_POWER_SYNC_RESUME: &str = "power-sync-resume";
pub const EVENT_POWER_AUTO_POPUP: &str = "power-auto-popup";
pub const AUTO_POPUP_SECONDS: u32 = 15;

const WAKE_DEDUP_WINDOW: Duration = Duration::from_secs(2);

const WM_POWERBROADCAST_ID: u32 = 0x0218;
const PBT_APMSUSPEND_ID: usize = 0x0004;
const PBT_APMRESUMESUSPEND_ID: usize = 0x0007;

const WM_WTSSESSION_CHANGE_ID: u32 = 0x02B1;
const WTS_SESSION_LOCK_ID: usize = 0x0007;
const WTS_SESSION_UNLOCK_ID: usize = 0x0008;

const WM_SETTINGCHANGE_ID: u32 = 0x001A;
const SPI_SETWORKAREA_ID: usize = 0x002F;
const WM_DISPLAYCHANGE_ID: u32 = 0x007E;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerSignal {
    Pause,
    Resume,
}

pub fn classify_power_message(msg: u32, wparam: usize) -> Option<PowerSignal> {
    match (msg, wparam) {
        (WM_POWERBROADCAST_ID, PBT_APMSUSPEND_ID) => Some(PowerSignal::Pause),
        (WM_POWERBROADCAST_ID, PBT_APMRESUMESUSPEND_ID) => Some(PowerSignal::Resume),
        (WM_WTSSESSION_CHANGE_ID, WTS_SESSION_LOCK_ID) => Some(PowerSignal::Pause),
        (WM_WTSSESSION_CHANGE_ID, WTS_SESSION_UNLOCK_ID) => Some(PowerSignal::Resume),
        _ => None,
    }
}

pub fn is_display_or_workarea_change(msg: u32, wparam: usize) -> bool {
    matches!(
        (msg, wparam),
        (WM_DISPLAYCHANGE_ID, _) | (WM_SETTINGCHANGE_ID, SPI_SETWORKAREA_ID)
    )
}

pub struct WakeDeduplicator {
    last_resume: Option<Instant>,
    window: Duration,
}

impl WakeDeduplicator {
    pub fn new(window: Duration) -> Self {
        Self {
            last_resume: None,
            window,
        }
    }

    pub fn on_pause(&mut self) {
        self.last_resume = None;
    }

    pub fn should_trigger_resume(&mut self, now: Instant) -> bool {
        if let Some(prev) = self.last_resume {
            if now.saturating_duration_since(prev) < self.window {
                return false;
            }
        }
        self.last_resume = Some(now);
        true
    }
}

#[cfg(target_os = "windows")]
pub fn start(app: AppHandle) {
    let _ = std::thread::Builder::new()
        .name("power-watch".to_string())
        .spawn(move || win32::run_message_loop(app));
}

#[cfg(not(target_os = "windows"))]
pub fn start(_app: AppHandle) {}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn handle_signal(app: &AppHandle, dedup: &mut WakeDeduplicator, signal: PowerSignal, now: Instant) {
    match signal {
        PowerSignal::Pause => {
            dedup.on_pause();
            let _ = app.emit(EVENT_POWER_SYNC_PAUSE, ());
        }
        PowerSignal::Resume => {
            if !dedup.should_trigger_resume(now) {
                return;
            }
            let _ = app.emit(EVENT_POWER_SYNC_RESUME, ());
            if !app.state::<window_ctrl::WindowCtrlState>().is_focus_mode_active() {
                // Open without stealing keyboard focus so Focused(false) does not immediately collapse it.
                let _ = window_ctrl::set_sidebar_open(app, true, false);
                let _ = app.emit(EVENT_POWER_AUTO_POPUP, AUTO_POPUP_SECONDS);
            }
        }
    }
}

#[cfg(target_os = "windows")]
mod win32 {
    use std::cell::RefCell;
    use std::ptr;
    use std::time::Instant;

    use tauri::AppHandle;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::RemoteDesktop::{
        WTSRegisterSessionNotification, WTSUnRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW,
        TranslateMessage, MSG, WM_DESTROY, WNDCLASSW, WS_OVERLAPPED,
    };

    use super::{
        classify_power_message, handle_signal, is_display_or_workarea_change, WakeDeduplicator,
        WAKE_DEDUP_WINDOW,
    };
    use crate::window_ctrl;

    struct WatchContext {
        app: AppHandle,
        dedup: WakeDeduplicator,
    }

    thread_local! {
        static WATCH_CTX: RefCell<Option<WatchContext>> = const { RefCell::new(None) };
    }

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub(super) fn run_message_loop(app: AppHandle) {
        WATCH_CTX.with(|slot| {
            *slot.borrow_mut() = Some(WatchContext {
                app,
                dedup: WakeDeduplicator::new(WAKE_DEDUP_WINDOW),
            });
        });

        let class_name = to_wide_null("SeeTaskReminderPowerWatch");
        let window_name = to_wide_null("SeeTaskReminderPowerWatchWindow");

        unsafe {
            let hinstance = GetModuleHandleW(ptr::null());
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: ptr::null_mut(),
                hCursor: ptr::null_mut(),
                hbrBackground: ptr::null_mut(),
                lpszMenuName: ptr::null(),
                lpszClassName: class_name.as_ptr(),
            };
            RegisterClassW(&wc);

            // Must be a hidden top-level window; Windows does not broadcast WM_POWERBROADCAST to HWND_MESSAGE.
            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                window_name.as_ptr(),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                ptr::null_mut(),
                ptr::null_mut(),
                hinstance,
                ptr::null(),
            );

            if hwnd.is_null() {
                eprintln!("power_watch: failed to create hidden listener window");
                WATCH_CTX.with(|slot| {
                    *slot.borrow_mut() = None;
                });
                return;
            }

            if WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) == 0 {
                eprintln!("power_watch: WTSRegisterSessionNotification failed");
            }

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        WATCH_CTX.with(|slot| {
            *slot.borrow_mut() = None;
        });
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_DESTROY {
            unsafe {
                WTSUnRegisterSessionNotification(hwnd);
            }
            return 0;
        }

        if is_display_or_workarea_change(msg, wparam) {
            WATCH_CTX.with(|slot| {
                if let Some(ctx) = slot.borrow().as_ref() {
                    window_ctrl::redock_current(&ctx.app);
                }
            });
        } else if let Some(signal) = classify_power_message(msg, wparam) {
            WATCH_CTX.with(|slot| {
                if let Some(ctx) = slot.borrow_mut().as_mut() {
                    handle_signal(&ctx.app, &mut ctx.dedup, signal, Instant::now());
                }
            });
        }

        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_power_and_session_messages() {
        const PBT_APMRESUMEAUTOMATIC_ID: usize = 0x0012;

        assert_eq!(
            classify_power_message(WM_POWERBROADCAST_ID, PBT_APMSUSPEND_ID),
            Some(PowerSignal::Pause)
        );
        assert_eq!(
            classify_power_message(WM_POWERBROADCAST_ID, PBT_APMRESUMEAUTOMATIC_ID),
            None
        );
        assert_eq!(
            classify_power_message(WM_POWERBROADCAST_ID, PBT_APMRESUMESUSPEND_ID),
            Some(PowerSignal::Resume)
        );
        assert_eq!(
            classify_power_message(WM_WTSSESSION_CHANGE_ID, WTS_SESSION_LOCK_ID),
            Some(PowerSignal::Pause)
        );
        assert_eq!(
            classify_power_message(WM_WTSSESSION_CHANGE_ID, WTS_SESSION_UNLOCK_ID),
            Some(PowerSignal::Resume)
        );
    }

    #[test]
    fn classifies_display_and_workarea_changes() {
        assert!(is_display_or_workarea_change(WM_DISPLAYCHANGE_ID, 0));
        assert!(is_display_or_workarea_change(WM_DISPLAYCHANGE_ID, 32));
        assert!(is_display_or_workarea_change(
            WM_SETTINGCHANGE_ID,
            SPI_SETWORKAREA_ID
        ));
        assert!(!is_display_or_workarea_change(WM_SETTINGCHANGE_ID, 0));
        assert!(!is_display_or_workarea_change(
            WM_POWERBROADCAST_ID,
            SPI_SETWORKAREA_ID
        ));
    }

    #[test]
    fn ignores_unknown_messages_and_wparams() {
        assert_eq!(classify_power_message(WM_POWERBROADCAST_ID, 0x000A), None);
        assert_eq!(classify_power_message(WM_WTSSESSION_CHANGE_ID, 0x0001), None);
        assert_eq!(classify_power_message(0x000F, PBT_APMSUSPEND_ID), None);
    }

    #[test]
    fn deduplicates_rapid_back_to_back_resumes() {
        let mut dedup = WakeDeduplicator::new(Duration::from_secs(2));
        let t0 = Instant::now();

        assert!(dedup.should_trigger_resume(t0));
        assert!(!dedup.should_trigger_resume(t0 + Duration::from_millis(200)));
        assert!(!dedup.should_trigger_resume(t0 + Duration::from_millis(1999)));
        assert!(dedup.should_trigger_resume(t0 + Duration::from_secs(2)));
    }

    #[test]
    fn pause_resets_resume_deduplication_window() {
        let mut dedup = WakeDeduplicator::new(Duration::from_secs(2));
        let t0 = Instant::now();

        assert!(dedup.should_trigger_resume(t0));
        dedup.on_pause();
        assert!(dedup.should_trigger_resume(t0 + Duration::from_millis(500)));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn win32_message_constants_match_windows_sys() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            PBT_APMRESUMESUSPEND, PBT_APMSUSPEND, SPI_SETWORKAREA, WM_DISPLAYCHANGE,
            WM_POWERBROADCAST, WM_SETTINGCHANGE, WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK,
            WTS_SESSION_UNLOCK,
        };

        assert_eq!(WM_POWERBROADCAST_ID, WM_POWERBROADCAST);
        assert_eq!(PBT_APMSUSPEND_ID, PBT_APMSUSPEND as usize);
        assert_eq!(PBT_APMRESUMESUSPEND_ID, PBT_APMRESUMESUSPEND as usize);
        assert_eq!(WM_WTSSESSION_CHANGE_ID, WM_WTSSESSION_CHANGE);
        assert_eq!(WTS_SESSION_LOCK_ID, WTS_SESSION_LOCK as usize);
        assert_eq!(WTS_SESSION_UNLOCK_ID, WTS_SESSION_UNLOCK as usize);
        assert_eq!(WM_DISPLAYCHANGE_ID, WM_DISPLAYCHANGE);
        assert_eq!(WM_SETTINGCHANGE_ID, WM_SETTINGCHANGE);
        assert_eq!(SPI_SETWORKAREA_ID, SPI_SETWORKAREA as usize);
    }
}
