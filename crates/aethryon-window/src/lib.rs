//! Window host, Direct2D renderer and screen-reader bridge. Windows only.
#![cfg(windows)]

mod access;
mod clipboard;
mod host;
mod render;

pub use host::{App, Command, Options, Response, run};
pub use render::snapshot_png;
