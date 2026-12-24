//! Aethryon design system: tokens, widgets, focus and input, with no OS dependency.
//! Widgets produce a draw list that a renderer turns into pixels.
#![forbid(unsafe_code)]

mod draw;
mod icons;
mod list;
pub mod preview;
mod text;
pub mod theme;
mod ui;

pub use draw::{Align, Cmd, Rect};
pub use icons::Icon;
pub use list::List;
pub use text::TextBuffer;
pub use ui::{
    Action, CAPTION_CLOSE, CAPTION_MAX, CAPTION_MIN, Cell, EditorLine, EditorView, Key, KeyStyle,
    Kind, LINE, RowData, TITLEBAR, Ui, Widget,
};
