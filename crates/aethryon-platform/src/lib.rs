//! All Win32 access goes through this crate. Empty on other systems.
#![cfg(windows)]

mod registry;
mod system;

pub use registry::UserRegistryString;
pub use system::{InstanceLock, SystemInfo, data_dir, enable_dpi_awareness};

/// NUL-terminated UTF-16 for Win32 calls.
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
mod appearance;
pub use appearance::{Appearance, system_color, working_set_bytes};
mod admin;
mod capture;
mod copy;
mod dialogs;
mod perf;
mod process;
mod pty;
mod services;
mod shell;
mod windows;
pub use admin::{
    Device, Listing, Volume, devices, recent_events, registry_list, set_service_running, volumes,
};
pub use capture::{Screen, capture_screen, clipboard_is_private, clipboard_sequence};
pub use copy::copy_file;
pub use dialogs::{pick_file, replace_file};
pub use perf::{Counters, memory_use};
pub use process::{Process, end_process, processes};
pub use pty::Pty;
pub use services::{Service, services};
pub use shell::{local_time, open, recycle, user_startup_entries};
pub use windows::{
    TopWindow, WindowAction, act_on_window, dock_bottom, foreground_window, popup_menu,
    screen_width_dips, show_window, top_windows, undock, volume,
};

/// Text up to the first NUL.
fn narrow(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

/// # Safety
/// `p` must be null or point to a NUL-terminated UTF-16 string.
unsafe fn from_ptr(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut length = 0;
    // SAFETY: the caller guarantees a terminator.
    while unsafe { *p.add(length) } != 0 {
        length += 1;
    }
    // SAFETY: `length` characters were just read.
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, length) })
}
