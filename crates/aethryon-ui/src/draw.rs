use crate::theme::Color;

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    pub fn inset(&self, dx: f32, dy: f32) -> Self {
        Self::new(
            self.x + dx,
            self.y + dy,
            self.w - 2.0 * dx,
            self.h - 2.0 * dy,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Cmd {
    /// A translucent fill.
    Glass {
        rect: Rect,
        radius: f32,
        color: Color,
        alpha: f32,
    },
    /// Left-to-right linear gradient.
    Gradient {
        rect: Rect,
        radius: f32,
        from: Color,
        to: Color,
    },
    Fill {
        rect: Rect,
        radius: f32,
        color: Color,
    },
    Stroke {
        rect: Rect,
        radius: f32,
        color: Color,
        width: f32,
    },
    Line {
        from: (f32, f32),
        to: (f32, f32),
        color: Color,
        width: f32,
    },
    /// Single line, vertically centred, clipped to `rect`.
    Text {
        rect: Rect,
        text: String,
        color: Color,
        size: f32,
        bold: bool,
        align: Align,
    },
    /// An image file scaled to fit inside `rect`.
    Image {
        rect: Rect,
        path: std::path::PathBuf,
    },
    /// Editable text. `caret` and `marked` are byte offsets.
    Field {
        rect: Rect,
        text: String,
        color: Color,
        selection: Color,
        on_selection: Color,
        caret: Option<usize>,
        marked: (usize, usize),
        /// Fixed-width font, so columns line up.
        mono: bool,
    },
}
