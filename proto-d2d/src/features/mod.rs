//! Feature registry and contract. One feature = one folder here + one line in `all()`.
//! Features never call each other: they read `Shared` and talk back through `Action`.

use windows::core::{Interface, Result};
use windows::Win32::Graphics::Direct2D::{ID2D1DeviceContext, ID2D1SolidColorBrush};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteFontCollection, IDWriteTextFormat, DWRITE_FONT_WEIGHT,
    DWRITE_PARAGRAPH_ALIGNMENT, DWRITE_TEXT_ALIGNMENT,
};

use crate::data::{Shared, TaskChange};
use crate::paint;
use crate::theme::Theme;

mod cards;
mod focus;
mod header;
mod notch;
mod tabs;

/// Panel features in draw order; each one draws at `Frame::top` and moves it down.
pub fn all() -> Vec<Box<dyn Feature>> {
    vec![
        Box::new(header::Header::default()),
        Box::new(focus::Focus::default()),
        Box::new(tabs::Tabs::default()),
        Box::new(cards::Cards::default()),
        Box::new(notch::Notch::default()),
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

/// Open the inline title editor. `rect` is in window DIPs.
pub struct EditRequest {
    pub project_id: String,
    pub task_id: String,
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
    pub fonts: Option<IDWriteFontCollection>,
    /// Padded content edges (they slide while the panel opens).
    pub x0: f32,
    pub x1: f32,
    /// Next free y.
    pub top: f32,
    pub hover: Option<Hit>,
    pub hits: Vec<(Hit, [f32; 4])>,
    pub owner: usize,
}

impl Frame<'_> {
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

    /// A task was checked or renamed here (any feature may have caused it).
    fn task_changed(&mut self, _change: &TaskChange) {}

    fn draw(&mut self, f: &mut Frame, data: &Shared) -> Result<()>;

    /// `hit` is one this feature registered; `rect` is its area.
    fn click(&mut self, _hit: Hit, _rect: [f32; 4], _data: &Shared) -> Option<Action> {
        None
    }

    /// `y` in window DIPs. `Some(changed)` consumes the wheel.
    fn wheel(&mut self, _y: f32, _notches: f32, _horizontal: bool) -> Option<bool> {
        None
    }
}
