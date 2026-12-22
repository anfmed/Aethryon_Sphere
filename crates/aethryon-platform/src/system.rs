use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::ptr::null;

use aethryon_core::{Error, Result};
use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows_sys::Win32::System::SystemInformation::{
    GlobalMemoryStatusEx, MEMORYSTATUSEX, OSVERSIONINFOW,
};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Shell::IsUserAnAdmin;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CMONITORS};

#[derive(Debug)]
pub struct SystemInfo {
    pub major: u32,
    pub build: u32,
    pub memory_mb: u64,
    pub monitors: i32,
    pub elevated: bool,
}

impl SystemInfo {
    pub fn query() -> Result<Self> {
        // SAFETY: an all-zero OSVERSIONINFOW is valid; its size field is set before use.
        let mut os: OSVERSIONINFOW = unsafe { zeroed() };
        os.dwOSVersionInfoSize = size_of::<OSVERSIONINFOW>() as u32;
        // SAFETY: `os` is a live, correctly sized structure.
        if unsafe { RtlGetVersion(&mut os) } < 0 {
            return Err(Error::System("RtlGetVersion failed".into()));
        }
        // SAFETY: an all-zero MEMORYSTATUSEX is valid; its length is set before use.
        let mut mem: MEMORYSTATUSEX = unsafe { zeroed() };
        mem.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        // SAFETY: `mem` is a live, correctly sized structure.
        if unsafe { GlobalMemoryStatusEx(&mut mem) } == 0 {
            return Err(Error::System("GlobalMemoryStatusEx failed".into()));
        }
        Ok(Self {
            major: os.dwMajorVersion,
            build: os.dwBuildNumber,
            memory_mb: mem.ullTotalPhys / (1024 * 1024),
            // SAFETY: no pointers are passed.
            monitors: unsafe { GetSystemMetrics(SM_CMONITORS) },
            // SAFETY: takes no arguments.
            elevated: unsafe { IsUserAnAdmin() } != 0,
        })
    }

    /// Windows 10 (and 11, which also reports major 10) or later.
    pub fn is_supported(&self) -> bool {
        self.major >= 10
    }
}

/// Best effort: fails harmlessly on builds older than 1703.
pub fn enable_dpi_awareness() {
    // SAFETY: the argument is a documented constant.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// Per-user data directory; never needs elevation.
pub fn data_dir() -> Result<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("Aethryon"))
        .ok_or_else(|| Error::System("LOCALAPPDATA is not set".into()))
}

/// Held for as long as this is the only instance in the session.
pub struct InstanceLock(HANDLE);

impl InstanceLock {
    pub fn acquire(name: &str) -> Result<Self> {
        let name = crate::wide(&format!("Local\\{name}"));
        // SAFETY: `name` is NUL-terminated and outlives the call.
        let handle = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
        // SAFETY: reads the calling thread's last error, set by the call above.
        let last = unsafe { GetLastError() };
        if handle.is_null() {
            return Err(Error::System(format!("CreateMutexW failed: {last}")));
        }
        let lock = Self(handle);
        if last == ERROR_ALREADY_EXISTS {
            return Err(Error::Conflict("Aethryon is already running".into()));
        }
        Ok(lock)
    }
}

impl Drop for InstanceLock {
    fn drop(&mut self) {
        // SAFETY: the handle is owned by this value and closed exactly once.
        unsafe { CloseHandle(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_a_supported_system() {
        let info = SystemInfo::query().unwrap();
        assert!(info.is_supported() && info.memory_mb > 0);
    }

    #[test]
    fn second_lock_is_refused() {
        let name = format!("aethryon-test-{}", std::process::id());
        let first = InstanceLock::acquire(&name).unwrap();
        assert!(InstanceLock::acquire(&name).is_err());
        drop(first);
        assert!(InstanceLock::acquire(&name).is_ok());
    }
}
