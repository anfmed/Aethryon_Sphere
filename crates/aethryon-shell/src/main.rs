//! `aethryon-shell` supervises a bar beside the Windows taskbar; Explorer is never replaced.
//! `--bar` runs the bar itself, `--launcher` the application search.
#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
mod backend;
#[cfg_attr(not(windows), allow(dead_code))]
mod desks;
#[cfg_attr(not(windows), allow(dead_code))]
mod model;
#[cfg_attr(not(windows), allow(dead_code))]
mod panel;
#[cfg_attr(not(windows), allow(dead_code))]
mod views;

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    match std::env::args().nth(1).as_deref() {
        Some("--bar") => backend::bar(),
        Some("--launcher") => backend::launcher(),
        Some("--panel") => backend::panel(),
        _ => backend::supervise(),
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("aethryon-shell runs on Windows only");
}
