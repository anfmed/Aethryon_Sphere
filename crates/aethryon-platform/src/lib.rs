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
