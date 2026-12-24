#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg_attr(not(windows), allow(dead_code))]
mod app;
#[cfg(windows)]
mod backend;
#[cfg_attr(not(windows), allow(dead_code))]
mod events;
#[cfg_attr(not(windows), allow(dead_code))]
mod perf;

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    backend::run()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("aethryon-system runs on Windows only");
}
