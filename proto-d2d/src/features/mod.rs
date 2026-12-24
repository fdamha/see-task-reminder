//! Feature registry and contract. One feature = one folder here + one line in `all()`.
//! Features never call each other: they read `Shared` and talk back through `Action`.

use std::time::Instant;

use windows::core::{Interface, Result};
use windows::Win32::Graphics::Direct2D::{ID2D1DeviceContext, ID2D1SolidColorBrush};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteFontCollection, IDWriteTextFormat, DWRITE_FONT_WEIGHT,
    DWRITE_PARAGRAPH_ALIGNMENT, DWRITE_TEXT_ALIGNMENT,
};

use crate::data::{Shared, TaskChange};
use crate::filemem::FileView;
use crate::paint;
use crate::settings::Settings;
use crate::snooze;
use crate::theme::Theme;
use see_core::models::{AppLink, CardLayout};

mod capture;
mod cards;
mod category;
mod ctxmenu;
pub use ctxmenu::pick_folder;
mod datepicker;
mod palette;
mod filebox;
mod focus;
mod header;
mod notch;
mod popover;
mod quickadd;
mod reminder;
mod settings;
mod tabs;
mod toast;

/// Panel features in draw order; each one draws at `Frame::top` and moves it down.
pub fn all() -> Vec<Box<dyn Feature>> {
    vec![
        Box::new(header::Header::default()),
        Box::new(reminder::Banner::default()),
        Box::new(filebox::FileBox::default()),
        Box::new(focus::Focus::default()),
        Box::new(tabs::Tabs::default()),
        // quickadd before cards: it reserves the bottom row; toast after: it draws on top
        Box::new(quickadd::QuickAdd::default()),
        Box::new(cards::Cards::default()),
        Box::new(toast::Toast::default()),
        Box::new(notch::Notch::default()),
        // drawn only while `Shared::capture`
        Box::new(capture::Capture::default()),
        // overlays last: they draw on top, and get keys and clicks first
        Box::new(settings::SettingsPage::default()),
        Box::new(datepicker::DatePicker::default()),
        Box::new(palette::Palette::default()),
        Box::new(category::Category::default()),
        Box::new(ctxmenu::CtxMenu::default()),
    ]
}

/// A clickable area. `owner` is set by the frame; the rest is private to the feature.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hit {
    pub owner: usize,
    pub kind: u8,
    pub a: usize,
    pub b: usize,
}

/// What the inline editor is editing.
pub enum EditTarget {
    /// Title of one task.
    Title { project_id: String, task_id: String },
    /// Title and notes of a top-level task (multi-line: first line is the title).
    Card { project_id: String, task_id: String },
    /// A new subtask line; Enter adds it and keeps the editor open.
    NewSubtask { project_id: String, parent_id: String },
    /// The quick-add draft (multi-line: Shift+Enter).
    Draft,
    /// The quick-capture bar (one line).
    Capture,
}

/// Open the inline editor. `rect` is in window DIPs.
pub struct EditRequest {
    pub target: EditTarget,
    pub text: String,
    pub rect: [f32; 4],
    pub color: u32,
    /// Font the text is drawn with: display (Poppins semibold) or body (Inter), size in DIPs.
    pub display: bool,
    pub size: f32,
}

/// What a click asks the parent to do.
pub enum Action {
    Sync,
    TogglePin,
    Close,
    SelectTab(String),
    SetDone { project_id: String, task_id: String, done: bool },
    Edit(EditRequest),
    /// Create a task (with optional subtasks).
    Add(NewTask),
    /// Hide now, delete for real when the undo toast expires.
    Delete { project_id: String, task_id: String },
    /// Bring the just-deleted task back.
    Undo,
    /// Show the context menu of a card.
    Menu(MenuRequest),
    /// The user chose something in the card menu.
    Picked(Box<MenuRequest>, Pick),
    /// Link a task to a file or an app, or remove its links.
    Link { req: Box<MenuRequest>, link: Link },
    /// Choose a file for this task in the Windows dialog.
    PickFile(Box<MenuRequest>),
    /// The same for a project folder.
    PickProject(Box<MenuRequest>),
    /// Show the settings page.
    OpenSettings,
    /// "system", "light" or "dark".
    SetTheme(String),
    SetSettings(Settings),
    /// Save the size of one card on one tab; `None` = back to automatic.
    SetLayout { tab: String, task_id: String, layout: Option<CardLayout> },
    /// Save the card order of the "Semua" tab (top-level task ids).
    SetOrder(Vec<String>),
    /// New list of starred ("Fokus hari ini") task ids, at most 3.
    SetStarred(Vec<String>),
    /// Delete every completed task (the feature already asked for confirmation).
    ClearCompleted,
    RetryFailed,
    DiscardFailed,
    Login,
    /// Switch to the task's category and scroll to its card.
    ShowTask(String),
    OpenUrl(String),
    /// A card was released outside the list: `main` resolves the tab under the pointer.
    DropCard { project_id: String, task_id: String },
    CreateProject(String),
    DeleteProject(String),
    RenameProject { project_id: String, title: String },
    SetProjectColor { project_id: String, color: String },
    SetDue { project_id: String, task_id: String, due: Option<String> },
    /// Set or clear (`None`) the HH:MM of one task.
    SetTime { task_id: String, time: Option<String> },
    /// "Nanti" on the reminder: all of it, until the next moment.
    RemindLater,
    /// "Sudah tahu" for one task.
    RemindAck(String),
    /// An answer to the notes of the file in front.
    File(FileAnswer),
    /// The folder (full file path) the user says the file in front came from.
    PickFolder(String),
    /// "Sedang kerjakan ini": this linked file, or `None` to stop.
    Work(Option<String>),
    /// The same, choosing the file in the Windows dialog.
    PickWork,
    /// Open the calendar for one task.
    PickDate { project_id: String, task_id: String, current: Option<String> },
    OpenPalette,
    ArrangeLayout,
    Focus(FocusPick),
    OpenDataDir,
    CheckUpdate,
    /// Category popover: `None` = new category, else colour and delete for that project.
    CategoryMenu(Option<String>),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum FileAnswer {
    /// "Sudah tahu".
    Ack,
    /// "Nanti".
    Later,
    /// "Set waktu".
    Until(chrono::NaiveDateTime),
}

/// An entry of the card menu.
pub enum Pick {
    ToggleDone,
    Edit,
    AddSubtask,
    Snooze(snooze::Choice),
    Copy,
    Delete,
    /// `None` = automatic.
    Size(Option<(u8, u8)>),
    Arrange,
    Link(Link),
    PickFile,
    PickProject,
}

/// What a task gets linked to; all kinds are kept on this laptop only.
#[derive(Clone, PartialEq, Debug)]
pub enum Link {
    File(String),
    /// A project folder: the note belongs to every work file in it.
    Folder(String),
    App(AppLink),
    /// Remove all of them.
    Clear,
}

/// The last part of a folder path.
pub fn folder_label(dir: &str) -> &str {
    let dir = dir.trim_end_matches('\\');
    dir.rsplit('\\').next().unwrap_or(dir)
}

/// The 📎 of the input boxes while it is on, taken from the file in front when it was turned on.
#[derive(Clone, PartialEq, Debug)]
pub struct Clip {
    pub id: String,
    pub name: String,
    /// Project folder of that file, when it is surely known.
    pub folder: Option<String>,
    /// Second step of the button: attach to the folder, not to the file.
    pub project: bool,
}

impl Clip {
    /// One press: off, the file, its project (if the folder is known), off.
    pub fn next(on: Option<Self>, view: Option<&FileView>) -> Option<Self> {
        match on {
            None => view.map(|v| Self { id: v.id.clone(), name: v.label(), folder: v.project.clone(), project: false }),
            Some(c) if !c.project && c.folder.is_some() => Some(Self { project: true, ..c }),
            Some(_) => None,
        }
    }

    pub fn label(&self) -> String {
        match self.folder.as_deref().filter(|_| self.project) {
            Some(dir) => format!("Proyek: {}", folder_label(dir)),
            None => self.name.clone(),
        }
    }

    pub fn link(&self) -> Link {
        match self.folder.as_ref().filter(|_| self.project) {
            Some(dir) => Link::Folder(dir.clone()),
            None => Link::File(self.id.clone()),
        }
    }

    /// What the next press does.
    pub fn tip(&self) -> &'static str {
        match (self.project, &self.folder) {
            (false, Some(_)) => "Klik: tempelkan ke folder proyek",
            _ => "Klik: lepas tautan",
        }
    }
}

/// Focus mode as picked in the palette.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum FocusPick {
    Hour,
    Always,
    Off,
}

/// A right-clicked card: what its menu needs to act.
pub struct MenuRequest {
    pub project_id: String,
    pub task_id: String,
    pub done: bool,
    /// Text for "Salin Teks".
    pub copy: String,
    pub edit: EditRequest,
    /// `None` when the card takes no subtask (already done).
    pub add_subtask: Option<EditRequest>,
    /// Saved size (col_span, row_span) on this tab; `None` = automatic.
    pub size: Option<(u8, u8)>,
    /// The recognised file in front: (id, name).
    pub file: Option<(String, String)>,
    /// The app that was last in front.
    pub app: Option<AppLink>,
    /// Finds the task again if its temporary id is replaced meanwhile.
    pub title: String,
    /// The task already has a file or app link.
    pub linked: bool,
}

/// A task typed into quick-add.
#[derive(Clone, Debug, PartialEq)]
pub struct NewTask {
    pub project_id: String,
    pub title: String,
    pub notes: Option<String>,
    /// Local YYYY-MM-DD.
    pub due: Option<String>,
    /// Local HH:MM, kept on this laptop only.
    pub time: Option<String>,
    /// File or project folder the note is attached to ("📎"), kept on this laptop only.
    pub file: Option<Link>,
    pub subtasks: Vec<String>,
    /// The text as typed, to give it back if the write is refused.
    pub raw: String,
    /// Star it ("Fokus hari ini") once created.
    pub starred: bool,
}

/// Keys the panel forwards while it has keyboard focus.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    Space,
    Enter,
    Delete,
    /// Apps key or Shift+F10: the context menu of the selected card.
    Menu,
    /// `S`: star the selected card.
    Star,
    /// Offered to features before Esc closes the panel.
    Escape,
}

#[derive(Clone, Copy)]
pub enum Face {
    Display,
    Body,
}

/// Everything a feature needs to draw one frame.
pub struct Frame<'a> {
    pub dc: &'a ID2D1DeviceContext,
    pub dw: &'a IDWriteFactory,
    /// Solid brush; set the color before every use.
    pub brush: ID2D1SolidColorBrush,
    pub theme: &'static Theme,
    /// Pixels per DIP, to snap moving content to whole pixels.
    pub scale: f32,
    pub fonts: Option<IDWriteFontCollection>,
    /// Padded content edges (they slide while the panel opens).
    pub x0: f32,
    pub x1: f32,
    /// Next free y.
    pub top: f32,
    /// Lowest free y; a feature pinned to the bottom moves it up.
    pub bottom: f32,
    pub hover: Option<Hit>,
    /// 0 -> 1 during the 100 ms after `hover` changed: multiply hover highlights by it.
    pub hover_t: f32,
    pub hits: Vec<(Hit, [f32; 4])>,
    pub owner: usize,
    /// Tooltip text of hit areas; see `Frame::tip`.
    pub tips: Vec<(Hit, &'static str)>,
}

impl Frame<'_> {
    /// Give the hit registered last a tooltip.
    pub fn tip(&mut self, text: &'static str) {
        if let Some((hit, _)) = self.hits.last() {
            self.tips.push((*hit, text));
        }
    }

    pub fn format(
        &self,
        face: Face,
        weight: DWRITE_FONT_WEIGHT,
        size: f32,
        h_align: DWRITE_TEXT_ALIGNMENT,
        v_align: DWRITE_PARAGRAPH_ALIGNMENT,
        wrap: bool,
        ellipsis: bool,
    ) -> Result<IDWriteTextFormat> {
        let family = match (&self.fonts, face) {
            (None, _) => "Segoe UI",
            (_, Face::Display) => "Poppins",
            (_, Face::Body) => "Inter",
        };
        paint::make_format(self.dw, family, self.fonts.as_ref(), weight, size, h_align, v_align, wrap, ellipsis)
    }

    /// Register a clickable area of the feature being drawn (later ones win).
    pub fn hit(&mut self, kind: u8, a: usize, b: usize, rect: [f32; 4]) {
        self.hits.push((Hit { owner: self.owner, kind, a, b }, rect));
    }

    /// (kind, a, b) under the pointer, if it belongs to the feature being drawn.
    pub fn hovered(&self) -> Option<(u8, usize, usize)> {
        self.hover.filter(|h| h.owner == self.owner).map(|h| (h.kind, h.a, h.b))
    }
}

pub fn font_collection(fonts: &crate::fonts::Fonts) -> Option<IDWriteFontCollection> {
    fonts.collection.as_ref().and_then(|c| c.cast().ok())
}

pub trait Feature {
    /// Drawn while the panel is closed (the notch) instead of while it is open.
    fn collapsed(&self) -> bool {
        false
    }

    /// New cache from sync.
    fn data_changed(&mut self, _data: &Shared) {}

    /// `data.active` changed.
    fn tab_changed(&mut self, _data: &Shared) {}

    /// The file in front is now (`true`) or no longer the one the user picked by hand.
    fn manual_changed(&mut self, _on: bool) {}

    /// A task was checked or renamed here (any feature may have caused it).
    fn task_changed(&mut self, _change: &TaskChange) {}

    /// Drawn only while the quick-capture bar is up (`Shared::capture`).
    fn capture(&self) -> bool {
        false
    }

    /// The capture bar just opened; `Some(Action::Edit)` with `EditTarget::Capture`.
    fn open_capture(&mut self, _prefill: &str, _data: &Shared) -> Option<Action> {
        None
    }

    /// True while frames are still needed (an animation is running). Must end.
    fn animating(&self) -> bool {
        false
    }

    /// When something drawn still (no frames) next has to disappear.
    fn expires(&self) -> Option<Instant> {
        None
    }

    /// Panel height (DIPs) that would fit this feature's content, as of the last draw.
    /// `None` = no opinion. Overlays win over the features below them.
    fn desired_height(&self) -> Option<f32> {
        None
    }

    /// The panel must not get shorter than this (an open menu).
    fn min_height(&self) -> f32 {
        0.0
    }

    /// The panel just started opening.
    fn panel_opened(&mut self) {}

    /// Scroll to and highlight one card (its tab is already selected).
    fn show_task(&mut self, _task_id: &str, _data: &Shared) {}

    /// Show the calendar near (x, y).
    fn open_date(&mut self, _project_id: String, _task_id: String, _current: Option<String>, _x: f32, _y: f32) {}

    fn open_palette(&mut self) {}

    /// Show the category popover near (x, y); `None` = new category.
    fn open_category(&mut self, _project_id: Option<String>, _x: f32, _y: f32) {}

    /// Typed character while the panel has keyboard focus ('\u{8}' = Backspace).
    /// `Some` consumes it.
    fn char_input(&mut self, _c: char, _data: &Shared) -> Option<Option<Action>> {
        None
    }

    /// The tab a hit of the tab strip stands for.
    fn tab_of(&self, _hit: Hit, _data: &Shared) -> Option<String> {
        None
    }

    /// The press-drag in progress is carrying a card.
    fn carrying(&self) -> bool {
        false
    }

    /// Start typing in the quick-add box.
    fn focus_input(&mut self, _data: &Shared) -> Option<Action> {
        None
    }

    /// Show the card menu with its top-left near (x, y), window DIPs.
    fn open_menu(&mut self, _req: MenuRequest, _x: f32, _y: f32) {}

    /// Show the settings page.
    fn open_settings(&mut self) {}

    /// The feature that shows the card and snooze menus.
    fn modal_host(&self) -> bool {
        false
    }

    /// An overlay that needs the keyboard is open (menu, settings).
    fn modal(&self) -> bool {
        false
    }

    /// Close any overlay (panel closing or window deactivated).
    fn dismiss(&mut self) {}

    /// Enter "Atur Tata Letak" mode.
    fn start_arrange(&mut self) {}

    /// True when the held press is still a plain click (the pointer never moved).
    fn clicks_through(&self) -> bool {
        false
    }

    /// True while the panel must not auto-close (arrange mode).
    fn holds_open(&self) -> bool {
        false
    }

    /// Left button went down on a `hit` of this feature. `true` = it wants `drag`/`release`
    /// (and then gets no `click` for this press). Positions are window DIPs.
    fn press(&mut self, _hit: Hit, _x: f32, _y: f32, _data: &Shared) -> bool {
        false
    }

    /// Pointer moved while pressed; `true` = redraw.
    fn drag(&mut self, _x: f32, _y: f32) -> bool {
        false
    }

    /// Button released after `press` returned true.
    fn release(&mut self, _x: f32, _y: f32, _data: &Shared) -> Option<Action> {
        None
    }

    fn draw(&mut self, f: &mut Frame, data: &Shared) -> Result<()>;

    /// `hit` is one this feature registered; `rect` is its area.
    fn click(&mut self, _hit: Hit, _rect: [f32; 4], _data: &Shared) -> Option<Action> {
        None
    }

    /// Right click on a `hit` of this feature.
    fn context(&mut self, _hit: Hit, _data: &Shared) -> Option<Action> {
        None
    }

    /// A key while the panel has focus. `Some` consumes it (the panel then redraws).
    fn key(&mut self, _key: Key, _data: &Shared) -> Option<Option<Action>> {
        None
    }

    /// The draft editor changed (`submit` false) or the user pressed Enter (`submit` true).
    /// Only the feature that asked for `EditTarget::Draft` reacts.
    fn draft(&mut self, _text: &str, _submit: bool, _data: &Shared) -> Option<Action> {
        None
    }

    /// A list under the draft box is up and takes the arrows, Enter, Tab and Esc.
    fn suggesting(&self, _data: &Shared) -> bool {
        false
    }

    /// One of those keys (Tab arrives as `Enter`).
    fn suggest_key(&mut self, _key: Key, _data: &Shared) {}

    /// A click on `hit` must leave the draft editor open.
    fn keeps_editor(&self, _hit: Hit) -> bool {
        false
    }

    /// A submitted draft could not be written; give the text back.
    fn draft_rejected(&mut self, _raw: &str) {}

    /// `y` in window DIPs. `Some(changed)` consumes the wheel.
    fn wheel(&mut self, _y: f32, _notches: f32, _horizontal: bool) -> Option<bool> {
        None
    }
}
