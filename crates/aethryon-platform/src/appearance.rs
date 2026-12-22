//! User preferences that the design system follows.
use std::mem::{size_of, zeroed};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::Graphics::Gdi::GetSysColor;
use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows_sys::Win32::System::Threading::GetCurrentProcess;
use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SystemParametersInfoW};

#[derive(Debug, Default, Clone, Copy)]
pub struct Appearance {
    pub dark: bool,
    pub high_contrast: bool,
}

impl Appearance {
    pub fn query() -> Self {
        let key = crate::wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
        let name = crate::wide("AppsUseLightTheme");
        let mut light = 1u32;
        let mut size = 4u32;
        // SAFETY: strings are NUL-terminated; `light` is a 4-byte buffer as `size` says.
        let code = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_DWORD,
                null_mut(),
                (&raw mut light).cast(),
                &mut size,
            )
        };
        // SAFETY: an all-zero HIGHCONTRASTW is valid; its size field is set before use.
        let mut hc: HIGHCONTRASTW = unsafe { zeroed() };
        hc.cbSize = size_of::<HIGHCONTRASTW>() as u32;
        // SAFETY: `hc` is live and `cbSize` describes it.
        let ok = unsafe {
            SystemParametersInfoW(SPI_GETHIGHCONTRAST, hc.cbSize, (&raw mut hc).cast(), 0)
        };
        Self {
            dark: code == ERROR_SUCCESS && light == 0,
            high_contrast: ok != 0 && hc.dwFlags & HCF_HIGHCONTRASTON != 0,
        }
    }
}

/// RGB of a `COLOR_*` system colour index.
pub fn system_color(index: i32) -> (u8, u8, u8) {
    // SAFETY: no pointers are involved.
    let c = unsafe { GetSysColor(index) };
    (c as u8, (c >> 8) as u8, (c >> 16) as u8)
}

pub fn working_set_bytes() -> Option<usize> {
    // SAFETY: an all-zero counters structure is valid output storage.
    let mut pmc: PROCESS_MEMORY_COUNTERS = unsafe { zeroed() };
    let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    // SAFETY: the pseudo handle is always valid and `size` matches `pmc`.
    let ok = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, size) };
    (ok != 0).then_some(pmc.WorkingSetSize)
}
