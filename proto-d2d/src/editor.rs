//! Inline text editor: a small focusable popup hosting a RichEdit control,
//! placed over the task title. The panel itself stays WS_EX_NOACTIVATE.
use std::cell::Cell;
use std::sync::Once;

use windows::core::{w, Error, Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontIndirectW, DeleteObject, GetDC, GetTextMetricsW, ReleaseDC,
    SelectObject, CLEARTYPE_QUALITY, DEFAULT_CHARSET, FW_NORMAL, FW_SEMIBOLD, UpdateWindow, HFONT, LOGFONTW, TEXTMETRICW,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, LoadLibraryW};
use windows::Win32::UI::Controls::RichEdit::{
    CFM_COLOR, CHARFORMATW, EM_EXLIMITTEXT, EM_SETBKGNDCOLOR, EM_SETCHARFORMAT, EM_SETSCROLLPOS, EM_SETTEXTMODE,
    SCF_DEFAULT, TM_PLAINTEXT,
};
use windows::Win32::UI::Controls::{EM_GETLINECOUNT, EM_SETMARGINS, EM_SETSEL};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, SetFocus, VIRTUAL_KEY, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_SHIFT, VK_TAB, VK_UP};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetForegroundWindow, SetWindowPos, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, RegisterClassExW,
    SendMessageW, SetForegroundWindow, ShowWindow, ES_AUTOVSCROLL, ES_MULTILINE, WM_KEYUP, WM_PASTE, SW_SHOW, WM_CHAR, WM_GETTEXT,
    WM_GETTEXTLENGTH, WM_KEYDOWN, WM_KILLFOCUS, WM_SETFONT, WM_SETTEXT, WNDCLASSEXW, WS_CHILD,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};

use crate::features::Key;
use crate::window::{push_event, Event};

const POPUP_CLASS: PCWSTR = w!("SeeProtoD2DEditor");
const SUBCLASS_ID: usize = 1;
/// The draft box stops growing here and scrolls inside.
const MAX_DRAFT_LINES: i32 = 8;
const MAX_CHARS: isize = 256;
/// Title (1024) plus notes (8192) typed into the quick-add draft.
const MAX_DRAFT_CHARS: isize = 9216;

const fn rgb(hex: u32) -> COLORREF {
    let (r, g, b) = ((hex >> 16) & 0xFF, (hex >> 8) & 0xFF, hex & 0xFF);
    COLORREF((b << 16) | (g << 8) | r)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Single,
    /// Multi-line (Shift+Enter), grows downward.
    Multi,
    /// Quick-add draft: multi-line, reports EditChanged, grows upward.
    Draft,
}

struct State {
    owner: HWND,
    done: Cell<bool>,
    /// The category list is up: arrows, Enter, Tab and Esc belong to it.
    suggesting: Cell<bool>,
    /// The Tab that picked must not also type a tab; the list is already gone by then.
    eat_tab: Cell<bool>,
    popup: HWND,
    width: i32,
    /// Height of the covered title and of one text line.
    min_h: i32,
    line_h: i32,
    mode: Mode,
    left: i32,
    bottom: i32,
}

/// Grow or shrink with the wrapped line count, never below the covered title.
fn fit(edit: HWND, state: &State) {
    // SAFETY: edit and state.popup are live windows on this thread.
    unsafe {
        let lines = SendMessageW(edit, EM_GETLINECOUNT, None, None).0.max(1) as i32;
        let shown = if state.mode == Mode::Draft { lines.min(MAX_DRAFT_LINES) } else { lines };
        let h = (shown * state.line_h).max(state.min_h);
        let _ = if state.mode == Mode::Draft {
            SetWindowPos(state.popup, None, state.left, state.bottom - h, state.width, h, SWP_NOZORDER | SWP_NOACTIVATE)
        } else {
            SetWindowPos(state.popup, None, 0, 0, state.width, h, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE)
        };
        let _ = SetWindowPos(edit, None, 0, 0, state.width, h, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
        // it may have scrolled before it grew
        if state.mode == Mode::Draft && lines <= MAX_DRAFT_LINES {
            let top = POINT::default();
            SendMessageW(edit, EM_SETSCROLLPOS, None, Some(LPARAM((&top as *const POINT) as isize)));
        }
    }
}

pub struct Editor {
    popup: HWND,
    edit: HWND,
    font: HFONT,
    prev_fg: HWND,
    state: Box<State>,
}

impl Editor {
    /// `rect` is in screen pixels. Takes keyboard focus, text preselected.
    /// Enter / losing activation -> Event::EditDone { commit: true }, Esc -> false,
    /// queued with crate::window::push_event(owner, ..). `enter` tells Enter apart from blur.
    /// With `Mode::Multi` / `Mode::Draft`, Shift+Enter is a new line; `Mode::Draft` also grows upward and queues Event::EditChanged.
    pub fn open(owner: HWND, rect: RECT, scale: f32, text: &str, (bg, fg): (u32, u32), display: bool, size: f32, mode: Mode) -> Result<Editor> {
        static INIT: Once = Once::new();
        INIT.call_once(|| {
            // SAFETY: loads system RichEdit library once for the process lifetime.
            let _ = unsafe { LoadLibraryW(w!("Msftedit.dll")) };
        });

        // SAFETY: None returns the current executable module handle.
        let hinstance: HINSTANCE = unsafe { GetModuleHandleW(None)? }.into();
        ensure_popup_class(hinstance)?;

        // SAFETY: reads the current foreground window handle before we activate the popup.
        let prev_fg = unsafe { GetForegroundWindow() };

        // a few spare pixels: GDI runs slightly wider than DirectWrite
        let w = (rect.right - rect.left + (4.0 * scale) as i32).max(1);
        let h = (rect.bottom - rect.top).max(1);
        // SAFETY: popup class is registered; owner is a valid window handle on this thread.
        let popup = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                POPUP_CLASS,
                PCWSTR::null(),
                WS_POPUP,
                rect.left,
                rect.top,
                w,
                h,
                Some(owner),
                None,
                Some(hinstance),
                None,
            )?
        };

        let mut lf = LOGFONTW::default();
        lf.lfHeight = -(size * scale).round() as i32;
        lf.lfWeight = if display { FW_SEMIBOLD.0 } else { FW_NORMAL.0 } as i32;
        lf.lfCharSet = DEFAULT_CHARSET;
        lf.lfQuality = CLEARTYPE_QUALITY;
        for (dst, src) in lf.lfFaceName.iter_mut().zip((if display { "Poppins SemiBold" } else { "Inter" }).encode_utf16()) {
            *dst = src;
        }
        // SAFETY: lf is fully initialized on the stack; font is destroyed on error or in Drop.
        let font = unsafe { CreateFontIndirectW(&lf) };
        let line_h = measure_line_height(popup, font, h);
        let edit_style = WS_CHILD
            | WS_VISIBLE
            | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE((ES_MULTILINE | if mode == Mode::Draft { ES_AUTOVSCROLL } else { 0 }) as u32);
        // SAFETY: Msftedit.dll was loaded; popup is a valid parent window on this thread.
        let edit = match unsafe {
            CreateWindowExW(
                Default::default(),
                w!("RICHEDIT50W"),
                PCWSTR::null(),
                edit_style,
                0,
                0,
                w,
                h,
                Some(popup),
                None,
                Some(hinstance),
                None,
            )
        } {
            Ok(hwnd) => hwnd,
            Err(e) => {
                // SAFETY: cleans up popup and font created above when child creation fails.
                unsafe {
                    let _ = DestroyWindow(popup);
                    if !font.is_invalid() {
                        let _ = DeleteObject(font.into());
                    }
                }
                return Err(e);
            }
        };

        let cf = CHARFORMATW {
            cbSize: std::mem::size_of::<CHARFORMATW>() as u32,
            dwMask: CFM_COLOR,
            crTextColor: rgb(fg),
            ..Default::default()
        };
        let initial = HSTRING::from(text);
        // SAFETY: edit is a valid RICHEDIT50W control on this thread; pointers stay alive for each SendMessageW.
        unsafe {
            SendMessageW(edit, EM_SETTEXTMODE, Some(WPARAM(TM_PLAINTEXT.0 as usize)), Some(LPARAM(0)));
            SendMessageW(edit, EM_EXLIMITTEXT, Some(WPARAM(0)), Some(LPARAM(if mode != Mode::Single { MAX_DRAFT_CHARS } else { MAX_CHARS })));
            SendMessageW(edit, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
            SendMessageW(edit, EM_SETBKGNDCOLOR, Some(WPARAM(0)), Some(LPARAM(rgb(bg).0 as isize)));
            SendMessageW(
                edit,
                EM_SETCHARFORMAT,
                Some(WPARAM(SCF_DEFAULT as usize)),
                Some(LPARAM((&cf as *const CHARFORMATW) as isize)),
            );
            SendMessageW(edit, WM_SETTEXT, Some(WPARAM(0)), Some(LPARAM(initial.as_ptr() as isize)));
            SendMessageW(edit, EM_SETMARGINS, Some(WPARAM(3)), Some(LPARAM(0)));
            // title + notes: caret at the end, so typing cannot wipe both
            let start = if mode == Mode::Multi { i32::MAX as usize } else { 0 };
            let end = if mode == Mode::Multi { i32::MAX as isize } else { -1 };
            SendMessageW(edit, EM_SETSEL, Some(WPARAM(start)), Some(LPARAM(end)));
        }
        let mut state = Box::new(State {
            owner,
            done: Cell::new(false),
            suggesting: Cell::new(false),
            eat_tab: Cell::new(false),
            popup,
            width: w,
            min_h: h,
            line_h: line_h.max(1),
            mode,
            left: rect.left,
            bottom: rect.bottom,
        });
        fit(edit, &state);
        // SAFETY: popup and edit are live windows on this thread.
        unsafe {
            let _ = ShowWindow(popup, SW_SHOW);
            let _ = SetForegroundWindow(popup);
            let _ = SetFocus(Some(edit));
            // paint at once, so no blank frame covers the title
            let _ = UpdateWindow(edit);
        }

        let ref_data = (&mut *state as *mut State) as usize;
        // SAFETY: edit is valid on this thread; state stays heap-allocated until after RemoveWindowSubclass in Drop.
        if !unsafe { SetWindowSubclass(edit, Some(subclass_proc), SUBCLASS_ID, ref_data) }.as_bool() {
            // SAFETY: cleans up handles if subclassing fails before Editor is constructed.
            unsafe {
                let _ = DestroyWindow(popup);
                if !font.is_invalid() {
                    let _ = DeleteObject(font.into());
                }
            }
            return Err(Error::from_thread());
        }

        Ok(Editor { popup, edit, font, prev_fg, state })
    }

    pub fn prev_fg(&self) -> HWND {
        self.prev_fg
    }

    pub fn set_prev_fg(&mut self, hwnd: HWND) {
        self.prev_fg = hwnd;
    }

    pub fn popup(&self) -> HWND {
        self.popup
    }

    /// The editor is being closed: the focus loss it is about to get must not end the next one.
    pub fn retire(&self) {
        self.state.done.set(true);
    }

    /// Pixels the box stands taller than the one line it opened on.
    pub fn grown(&self) -> i32 {
        // SAFETY: self.edit is a valid child window on this thread.
        let lines = unsafe { SendMessageW(self.edit, EM_GETLINECOUNT, None, None) }.0.max(1) as i32;
        (lines.min(MAX_DRAFT_LINES) * self.state.line_h - self.state.min_h).max(0)
    }

    pub fn set_suggesting(&self, on: bool) {
        self.state.suggesting.set(on);
    }

    pub fn caret_end(&self) {
        // SAFETY: self.edit is a valid child window on this thread.
        unsafe { SendMessageW(self.edit, EM_SETSEL, Some(WPARAM(i32::MAX as usize)), Some(LPARAM(i32::MAX as isize))) };
    }

    pub fn text(&self) -> String {
        // SAFETY: self.edit is a valid child window on this thread.
        let len = unsafe { SendMessageW(self.edit, WM_GETTEXTLENGTH, Some(WPARAM(0)), Some(LPARAM(0))) }.0;
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 1];
        // SAFETY: buf has space for len UTF-16 code units plus the null terminator.
        let copied = unsafe {
            SendMessageW(
                self.edit,
                WM_GETTEXT,
                Some(WPARAM(buf.len())),
                Some(LPARAM(buf.as_mut_ptr() as isize)),
            )
        }
        .0;
        let n = (copied.max(0) as usize).min(buf.len());
        String::from_utf16_lossy(&buf[..n])
    }
}

impl Drop for Editor {
    fn drop(&mut self) {
        // Guard against reentrant WM_KILLFOCUS / subclass callbacks during teardown.
        self.state.done.set(true);
        // SAFETY: reads foreground state, removes subclass before destroying window, frees font,
        // and restores previous foreground window only if our popup still owns it.
        unsafe {
            let was_fg = GetForegroundWindow() == self.popup;
            let _ = RemoveWindowSubclass(self.edit, Some(subclass_proc), SUBCLASS_ID);
            let _ = DestroyWindow(self.popup);
            if !self.font.is_invalid() {
                let _ = DeleteObject(self.font.into());
            }
            if was_fg && !self.prev_fg.is_invalid() && self.prev_fg != self.popup {
                // back to the panel itself: it gets no blur to excuse
                if self.prev_fg != self.state.owner {
                    crate::system::handing_back();
                }
                let _ = SetForegroundWindow(self.prev_fg);
            }
        }
    }
}

fn ensure_popup_class(hinstance: HINSTANCE) -> Result<()> {
    static REGISTERED: Once = Once::new();
    let mut err = None;
    REGISTERED.call_once(|| {
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(popup_proc),
            hInstance: hinstance,
            lpszClassName: POPUP_CLASS,
            ..Default::default()
        };
        // SAFETY: wc is properly initialized and POPUP_CLASS is a static wide string.
        if unsafe { RegisterClassExW(&wc) } == 0 {
            err = Some(Error::from_thread());
        }
    });
    err.map_or(Ok(()), Err)
}

unsafe extern "system" fn popup_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: plain forward to the default window procedure.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn measure_line_height(hwnd: HWND, font: HFONT, fallback: i32) -> i32 {
    if font.is_invalid() {
        return fallback;
    }
    // SAFETY: gets popup DC, temporarily selects font, reads metrics, restores and releases DC.
    unsafe {
        let hdc = GetDC(Some(hwnd));
        if hdc.is_invalid() {
            return fallback;
        }
        let old = SelectObject(hdc, font.into());
        let mut tm = TEXTMETRICW::default();
        let ok = GetTextMetricsW(hdc, &mut tm).as_bool();
        SelectObject(hdc, old);
        ReleaseDC(Some(hwnd), hdc);
        if ok && tm.tmHeight > 0 { tm.tmHeight } else { fallback }
    }
}

fn finish(ref_data: usize, commit: bool, enter: bool) {
    // SAFETY: ref_data points to Editor::state, alive until after RemoveWindowSubclass in Drop.
    let state = unsafe { &*(ref_data as *const State) };
    if !state.done.replace(true) {
        push_event(state.owner, Event::EditDone { commit, enter });
    }
}

/// Enter pressed now means a new line (Shift+Enter in multi-line modes).
fn newline(ref_data: usize) -> bool {
    // SAFETY: as in finish(); GetKeyState has no preconditions.
    unsafe { (*(ref_data as *const State)).mode != Mode::Single && GetKeyState(VK_SHIFT.0 as i32) < 0 }
}

/// Hand the key to the category list if it is up; `false` = the editor keeps it.
fn to_list(ref_data: usize, key: VIRTUAL_KEY) -> bool {
    // SAFETY: as in finish(); GetKeyState has no preconditions.
    let (state, shift) = unsafe { (&*(ref_data as *const State), GetKeyState(VK_SHIFT.0 as i32) < 0) };
    let key_out = match key {
        VK_UP if !shift => Key::Up,
        VK_DOWN if !shift => Key::Down,
        VK_RETURN if !shift => Key::Enter,
        VK_TAB => Key::Enter,
        VK_ESCAPE => Key::Escape,
        _ => return false,
    };
    if !state.suggesting.get() {
        return false;
    }
    state.eat_tab.set(key == VK_TAB);
    push_event(state.owner, Event::SuggestKey(key_out));
    true
}

unsafe extern "system" fn subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _uid: usize,
    ref_data: usize,
) -> LRESULT {
    match msg {
        WM_KEYDOWN => match VIRTUAL_KEY(wparam.0 as u16) {
            // bit 30: auto-repeat. A held Enter that picked a suggestion must not also send.
            VK_RETURN if lparam.0 & (1 << 30) != 0 && !newline(ref_data) => LRESULT(0),
            VK_ESCAPE if lparam.0 & (1 << 30) != 0 => LRESULT(0),
            key if to_list(ref_data, key) => LRESULT(0),
            VK_RETURN if !newline(ref_data) => {
                finish(ref_data, true, true);
                LRESULT(0)
            }
            VK_ESCAPE => {
                finish(ref_data, false, false);
                LRESULT(0)
            }
            // SAFETY: forwards unhandled key events to the original RichEdit proc.
            _ => unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) },
        },
        // SAFETY: as in finish().
        WM_CHAR if wparam.0 == '\t' as usize && unsafe { (*(ref_data as *const State)).eat_tab.replace(false) } => LRESULT(0),
        // Swallow Enter/Esc chars so RichEdit does not emit a system beep.
        WM_CHAR if (wparam.0 == '\r' as usize && !newline(ref_data)) || wparam.0 == '\x1b' as usize => LRESULT(0),
        WM_KILLFOCUS => {
            finish(ref_data, true, false);
            // SAFETY: lets RichEdit complete its own focus-loss cleanup.
            unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
        }
        WM_KEYUP | WM_PASTE => {
            // SAFETY: forwards to the original proc; ref_data is Editor::state (see finish).
            unsafe {
                let r = DefSubclassProc(hwnd, msg, wparam, lparam);
                let state = &*(ref_data as *const State);
                fit(hwnd, state);
                if state.mode == Mode::Draft && !state.done.get() {
                    push_event(state.owner, Event::EditChanged);
                }
                r
            }
        }
        // SAFETY: forwards all other messages to the original RichEdit proc.
        _ => unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) },
    }
}
