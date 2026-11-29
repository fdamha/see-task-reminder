use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    App, AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, Position, Size,
    WebviewWindow, WindowEvent,
};

pub const EVENT_SIDEBAR_STATE_CHANGED: &str = "sidebar-state-changed";
pub const EVENT_TRAY_SYNC_NOW: &str = "tray-sync-now";
pub const EVENT_TRAY_RELOGIN_GOOGLE: &str = "tray-relogin-google";

const MAIN_WINDOW_LABEL: &str = "main";
const COLLAPSED_WIDTH_LOGICAL: f64 = 22.0;
const COLLAPSED_HEIGHT_LOGICAL: f64 = 144.0;
const EXPANDED_WIDTH_LOGICAL: f64 = 378.0;
const EXPANDED_HEIGHT_RATIO: f64 = 0.80;
const MIN_EXPANDED_HEIGHT_LOGICAL: f64 = 320.0;
const TRAY_BLUR_DEBOUNCE: Duration = Duration::from_millis(250);

const TRAY_TOGGLE_ID: &str = "tray_toggle_sidebar";
const TRAY_SYNC_ID: &str = "tray_sync_now";
const TRAY_RELOGIN_ID: &str = "tray_relogin_google";
const TRAY_QUIT_ID: &str = "tray_quit";

#[derive(Default)]
pub struct WindowCtrlState {
    is_open: AtomicBool,
    is_pinned: AtomicBool,
    last_blur_collapse: Mutex<Option<Instant>>,
}

impl WindowCtrlState {
    pub fn is_open(&self) -> bool {
        self.is_open.load(Ordering::SeqCst)
    }

    pub fn is_pinned(&self) -> bool {
        self.is_pinned.load(Ordering::SeqCst)
    }

    pub fn set_pinned(&self, pinned: bool) -> bool {
        self.is_pinned.store(pinned, Ordering::SeqCst);
        pinned
    }

    fn should_collapse_on_blur(&self) -> bool {
        self.is_open() && !self.is_pinned()
    }

    fn swap_open(&self, open: bool) -> bool {
        self.is_open.swap(open, Ordering::SeqCst)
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

pub fn compute_dock_rect(work_area: WorkArea, scale_factor: f64, expanded: bool) -> PhysicalRect {
    let scale = if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    };
    let max_w = work_area.width.max(1);
    let max_h = work_area.height.max(1);

    let (width, height) = if expanded {
        let w = ((EXPANDED_WIDTH_LOGICAL * scale).round() as u32).clamp(1, max_w);
        let desired_h = (work_area.height as f64 * EXPANDED_HEIGHT_RATIO).round() as u32;
        let min_h = (MIN_EXPANDED_HEIGHT_LOGICAL * scale).round() as u32;
        let h = desired_h.max(min_h).min(max_h).max(1);
        (w, h)
    } else {
        let w = ((COLLAPSED_WIDTH_LOGICAL * scale).round() as u32).clamp(1, max_w);
        let h = ((COLLAPSED_HEIGHT_LOGICAL * scale).round() as u32).clamp(1, max_h);
        (w, h)
    };

    let x = work_area.x + work_area.width.saturating_sub(width) as i32;
    let y = work_area.y + (work_area.height.saturating_sub(height) / 2) as i32;

    PhysicalRect {
        x,
        y,
        width,
        height,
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

fn apply_dock_geometry(
    window: &WebviewWindow,
    expanded: bool,
    scale_override: Option<f64>,
) -> Result<(), String> {
    let (work_area, monitor_scale) = primary_work_area(window)?;
    let scale = scale_override.unwrap_or(monitor_scale);
    let rect = compute_dock_rect(work_area, scale, expanded);

    let size = Size::Physical(PhysicalSize::new(rect.width, rect.height));
    let pos = Position::Physical(PhysicalPosition::new(rect.x, rect.y));
    // Move before growing (and shrink before moving) so the window never spills onto a right-hand monitor.
    if expanded {
        window.set_position(pos).map_err(|e| e.to_string())?;
        window.set_size(size).map_err(|e| e.to_string())?;
    } else {
        window.set_size(size).map_err(|e| e.to_string())?;
        window.set_position(pos).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn redock_current(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        let open = app.state::<WindowCtrlState>().is_open();
        let _ = apply_dock_geometry(&window, open, None);
    }
}

pub fn set_sidebar_open(app: &AppHandle, open: bool, focus_on_open: bool) -> Result<bool, String> {
    let window = app
        .get_webview_window(MAIN_WINDOW_LABEL)
        .ok_or_else(|| "main window not found".to_string())?;
    apply_dock_geometry(&window, open, None)?;

    let state = app.state::<WindowCtrlState>();
    let prev = state.swap_open(open);

    if open {
        if focus_on_open {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        } else {
            // Avoid Win32 SW_SHOW activation so Peek and wake popups never steal focus from CAD/3D apps.
            #[cfg(target_os = "windows")]
            if let Ok(hwnd) = window.hwnd() {
                unsafe {
                    windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(
                        hwnd.0 as _,
                        windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE,
                    );
                }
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
    }

    if prev != open {
        let _ = app.emit(EVENT_SIDEBAR_STATE_CHANGED, open);
    }

    Ok(open)
}

pub fn toggle_sidebar_inner(app: &AppHandle) -> Result<bool, String> {
    let state = app.state::<WindowCtrlState>();
    let is_open = state.is_open();
    if !is_open && state.collapsed_by_blur_recently() {
        return Ok(false);
    }
    let next = !is_open;
    set_sidebar_open(app, next, next)
}

pub fn setup(app: &App) -> Result<(), Box<dyn std::error::Error>> {
    let window = app
        .get_webview_window(MAIN_WINDOW_LABEL)
        .ok_or("main window not found")?;

    apply_dock_geometry(&window, false, None)?;

    let app_handle = app.handle().clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Focused(false) => {
            let state = app_handle.state::<WindowCtrlState>();
            if state.should_collapse_on_blur() {
                state.record_blur_collapse();
                let _ = set_sidebar_open(&app_handle, false, false);
            }
        }
        WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
            if let Some(win) = app_handle.get_webview_window(MAIN_WINDOW_LABEL) {
                let open = app_handle.state::<WindowCtrlState>().is_open();
                let _ = apply_dock_geometry(&win, open, Some(*scale_factor));
            }
        }
        _ => {}
    });

    setup_tray(app)?;

    #[cfg(desktop)]
    setup_hotkey(app);

    Ok(())
}

fn setup_tray(app: &App) -> tauri::Result<()> {
    let toggle = MenuItem::with_id(app, TRAY_TOGGLE_ID, "Buka/Tutup Sidebar", true, None::<&str>)?;
    let sync = MenuItem::with_id(app, TRAY_SYNC_ID, "Sync Sekarang", true, None::<&str>)?;
    let relogin = MenuItem::with_id(
        app,
        TRAY_RELOGIN_ID,
        "Login Ulang Google",
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, TRAY_QUIT_ID, "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&toggle, &sync, &relogin, &quit])?;

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            TRAY_TOGGLE_ID => {
                let _ = toggle_sidebar_inner(app);
            }
            TRAY_SYNC_ID => {
                let _ = app.emit(EVENT_TRAY_SYNC_NOW, ());
            }
            TRAY_RELOGIN_ID => {
                let _ = app.emit(EVENT_TRAY_RELOGIN_GOOGLE, ());
            }
            TRAY_QUIT_ID => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let _ = toggle_sidebar_inner(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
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
}

#[tauri::command]
pub fn expand_sidebar(app: AppHandle, focus: bool) -> Result<bool, String> {
    set_sidebar_open(&app, true, focus)
}

#[tauri::command]
pub fn collapse_sidebar(app: AppHandle) -> Result<bool, String> {
    set_sidebar_open(&app, false, false)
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
}
