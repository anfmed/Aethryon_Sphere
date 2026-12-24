//! Top-level windows of the desktop.
use std::mem::{size_of, size_of_val, zeroed};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmGetWindowAttribute,
    DwmSetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    KEYEVENTF_KEYUP, VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP, keybd_event,
};
use windows_sys::Win32::UI::Shell::{
    ABE_BOTTOM, ABM_NEW, ABM_QUERYPOS, ABM_REMOVE, ABM_SETPOS, APPBARDATA, SHAppBarMessage,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopWindow {
    pub handle: isize,
    pub title: String,
}

#[derive(Debug, Clone, Copy)]
pub enum WindowAction {
    Activate,
    Minimize,
    Maximize,
    SnapLeft,
    SnapRight,
    /// Asks the window to close; it may prompt to save.
    Close,
}

unsafe extern "system" fn collect(hwnd: HWND, list: LPARAM) -> i32 {
    // SAFETY: `list` is the vector passed by `top_windows`, alive during enumeration.
    let list = unsafe { &mut *(list as *mut Vec<TopWindow>) };
    // SAFETY: queries on a window handle supplied by the system, into live buffers.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        let mut cloaked = 0u32;
        DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), 4);
        if IsWindowVisible(hwnd) == 0
            || !GetWindow(hwnd, GW_OWNER).is_null()
            || style & WS_EX_TOOLWINDOW != 0
            || cloaked != 0
        {
            return 1;
        }
        let mut title = [0u16; 256];
        let length = GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32);
        if length > 0 {
            list.push(TopWindow {
                handle: hwnd as isize,
                title: String::from_utf16_lossy(&title[..length as usize]),
            });
        }
    }
    1
}

/// Windows a taskbar would list.
pub fn top_windows() -> Vec<TopWindow> {
    let mut list: Vec<TopWindow> = Vec::new();
    // SAFETY: the callback only uses the pointer during this call.
    unsafe { EnumWindows(Some(collect), (&raw mut list) as LPARAM) };
    list
}

pub fn foreground_window() -> isize {
    // SAFETY: no arguments.
    unsafe { GetForegroundWindow() as isize }
}

pub fn act_on_window(handle: isize, action: WindowAction) {
    let hwnd = handle as HWND;
    // SAFETY: these calls fail harmlessly for stale handles.
    unsafe {
        if IsWindow(hwnd) == 0 {
            return;
        }
        match action {
            WindowAction::Activate => {
                if IsIconic(hwnd) != 0 {
                    ShowWindowAsync(hwnd, SW_RESTORE);
                }
                SetForegroundWindow(hwnd);
            }
            WindowAction::Minimize => {
                ShowWindowAsync(hwnd, SW_MINIMIZE);
            }
            WindowAction::Maximize => {
                ShowWindowAsync(hwnd, SW_MAXIMIZE);
            }
            WindowAction::Close => {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
            WindowAction::SnapLeft | WindowAction::SnapRight => {
                let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                let mut info: MONITORINFO = zeroed();
                info.cbSize = size_of::<MONITORINFO>() as u32;
                if GetMonitorInfoW(monitor, &mut info) == 0 {
                    return;
                }
                let work: RECT = info.rcWork;
                let half = (work.right - work.left) / 2;
                let left = matches!(action, WindowAction::SnapLeft);
                let x = if left { work.left } else { work.right - half };
                ShowWindowAsync(hwnd, SW_RESTORE);
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    x,
                    work.top,
                    half,
                    work.bottom - work.top,
                    SWP_NOZORDER | SWP_ASYNCWINDOWPOS,
                );
            }
        }
    }
}

/// Native popup menu at the pointer; returns the chosen index.
pub fn popup_menu(owner: isize, items: &[&str]) -> Option<usize> {
    // SAFETY: the menu is created, used and destroyed here; strings outlive each call.
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return None;
        }
        for (i, item) in items.iter().enumerate() {
            let text = crate::wide(item);
            AppendMenuW(menu, MF_STRING, i + 1, text.as_ptr());
        }
        let mut at: POINT = zeroed();
        GetCursorPos(&mut at);
        SetForegroundWindow(owner as HWND);
        let flags = TPM_RETURNCMD | TPM_BOTTOMALIGN;
        let chosen = TrackPopupMenu(menu, flags, at.x, at.y, 0, owner as HWND, null());
        DestroyMenu(menu);
        usize::try_from(chosen).ok()?.checked_sub(1)
    }
}

/// Gap around the floating dock, in pixels.
const MARGIN: i32 = 8;

/// Reserves a strip at the bottom of the primary monitor and moves the window into it.
pub fn dock_bottom(handle: isize, height: i32) {
    // SAFETY: the structure is fully set up; calls only affect our own window.
    unsafe {
        let mut data: APPBARDATA = zeroed();
        data.cbSize = size_of::<APPBARDATA>() as u32;
        data.hWnd = handle as HWND;
        SHAppBarMessage(ABM_NEW, &mut data);
        data.uEdge = ABE_BOTTOM;
        data.rc.right = GetSystemMetrics(SM_CXSCREEN);
        data.rc.bottom = GetSystemMetrics(SM_CYSCREEN);
        data.rc.top = data.rc.bottom - height - 2 * MARGIN;
        SHAppBarMessage(ABM_QUERYPOS, &mut data);
        data.rc.top = data.rc.bottom - height - 2 * MARGIN;
        SHAppBarMessage(ABM_SETPOS, &mut data);
        let r = data.rc;
        SetWindowPos(
            data.hWnd,
            HWND_TOPMOST,
            r.left + MARGIN,
            r.top + MARGIN,
            r.right - r.left - 2 * MARGIN,
            height,
            SWP_NOACTIVATE,
        );
        // Rounded corners where Windows supports them (11); ignored elsewhere.
        let round = DWMWCP_ROUND;
        DwmSetWindowAttribute(
            data.hWnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&raw const round).cast(),
            size_of_val(&round) as u32,
        );
    }
}

pub fn undock(handle: isize) {
    // SAFETY: removing an unregistered bar is harmless.
    unsafe {
        let mut data: APPBARDATA = zeroed();
        data.cbSize = size_of::<APPBARDATA>() as u32;
        data.hWnd = handle as HWND;
        SHAppBarMessage(ABM_REMOVE, &mut data);
    }
}

/// Primary screen width in device-independent pixels for the window's DPI.
pub fn screen_width_dips(handle: isize) -> f32 {
    // SAFETY: no pointers; a stale handle yields 0, handled below.
    let (width, dpi) = unsafe {
        (
            GetSystemMetrics(SM_CXSCREEN),
            GetDpiForWindow(handle as HWND),
        )
    };
    width as f32 * 96.0 / if dpi == 0 { 96.0 } else { dpi as f32 }
}

/// Hides or shows a window without activating it.
pub fn show_window(handle: isize, visible: bool) {
    let command = if visible { SW_SHOWNA } else { SW_HIDE };
    // SAFETY: fails harmlessly for stale handles.
    unsafe {
        if IsWindow(handle as HWND) != 0 {
            ShowWindowAsync(handle as HWND, command);
        }
    }
}

/// Presses a volume key: -1 quieter, 0 mute, 1 louder.
pub fn volume(step: i32) {
    let key = match step {
        0 => VK_VOLUME_MUTE,
        s if s < 0 => VK_VOLUME_DOWN,
        _ => VK_VOLUME_UP,
    };
    // SAFETY: synthesises one press and release.
    unsafe {
        keybd_event(key as u8, 0, 0, 0);
        keybd_event(key as u8, 0, KEYEVENTF_KEYUP, 0);
    }
}
