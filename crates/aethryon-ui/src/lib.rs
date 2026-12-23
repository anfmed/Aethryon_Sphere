//! Aethryon design system: tokens, widgets, focus and input, with no OS dependency.
//! Widgets produce a draw list that a renderer turns into pixels.
#![forbid(unsafe_code)]

mod draw;
mod icons;
mod list;
mod text;
pub mod theme;
mod ui;

pub use draw::{Cmd, Rect};
pub use icons::Icon;
pub use list::List;
pub use text::TextBuffer;
pub use ui::{Action, EditorLine, EditorView, Key, Kind, LINE, Ui, Widget};
