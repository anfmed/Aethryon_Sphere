//! Window host, Direct2D renderer and screen-reader bridge. Windows only.
#![cfg(windows)]

mod access;
mod clipboard;
mod host;
mod render;

pub use host::{App, Command, Options, Response, run};
pub use render::snapshot_png;

/// Plain text on the clipboard, owned by the given window.
pub fn clipboard_text(window: isize) -> Option<String> {
    clipboard::get(windows::Win32::Foundation::HWND(window as *mut _))
}

pub fn set_clipboard_text(window: isize, text: &str) {
    clipboard::set(windows::Win32::Foundation::HWND(window as *mut _), text);
}
