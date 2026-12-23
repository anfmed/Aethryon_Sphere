use std::mem::zeroed;
use std::path::Path;
use std::ptr::{null, null_mut};

use aethryon_core::{Error, Result};
use windows_sys::Win32::Foundation::{ERROR_SUCCESS, SYSTEMTIME};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// Year, month, day, hour, minute.
pub fn local_time() -> (u16, u16, u16, u16, u16) {
    // SAFETY: zeroed output structure.
    let mut t: SYSTEMTIME = unsafe { zeroed() };
    // SAFETY: `t` is live.
    unsafe { GetLocalTime(&mut t) };
    (t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute)
}

/// Opens a file, folder or shortcut with its default handler.
pub fn open(path: &Path) -> Result<()> {
    let file = crate::wide(&path.to_string_lossy());
    let verb = crate::wide("open");
    // SAFETY: NUL-terminated strings that outlive the call.
    let code = unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if code as usize <= 32 {
        return Err(Error::System(format!(
            "could not open (code {})",
            code as usize
        )));
    }
    Ok(())
}

/// Moves to the Recycle Bin. Windows asks first if the item would be destroyed instead.
pub fn recycle(path: &Path) -> Result<()> {
    if !path.is_absolute() || path.parent().is_none() {
        return Err(Error::Conflict("refusing to delete this path".into()));
    }
    let mut from = crate::wide(&path.to_string_lossy());
    from.push(0); // The list is double NUL terminated.
    // SAFETY: zero is valid for every field; the used ones are set below.
    let mut op: SHFILEOPSTRUCTW = unsafe { zeroed() };
    op.wFunc = FO_DELETE;
    op.pFrom = from.as_ptr();
    op.fFlags = (FOF_ALLOWUNDO | FOF_WANTNUKEWARNING | FOF_NOCONFIRMATION) as u16;
    // SAFETY: `op` and `from` are live for the call.
    let code = unsafe { SHFileOperationW(&mut op) };
    if code != 0 || op.fAnyOperationsAborted != 0 {
        return Err(Error::System(format!("not deleted (code {code})")));
    }
    Ok(())
}

/// Names of the current user's `Run` values.
pub fn user_startup_entries(key: &str) -> Result<Vec<String>> {
    let path = crate::wide(key);
    let mut handle: HKEY = null_mut();
    // SAFETY: valid strings and output pointer.
    let code = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, KEY_READ, &mut handle) };
    if code != ERROR_SUCCESS {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    let mut buffer = vec![0u16; 16 * 1024];
    for index in 0.. {
        let mut length = buffer.len() as u32;
        // SAFETY: `length` is the capacity of `buffer` in characters.
        let code = unsafe {
            RegEnumValueW(
                handle,
                index,
                buffer.as_mut_ptr(),
                &mut length,
                null(),
                null_mut(),
                null_mut(),
                null_mut(),
            )
        };
        if code != ERROR_SUCCESS {
            break;
        }
        names.push(String::from_utf16_lossy(&buffer[..length as usize]));
    }
    // SAFETY: handle opened above.
    unsafe { RegCloseKey(handle) };
    Ok(names)
}
