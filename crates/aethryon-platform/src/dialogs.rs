//! Standard file pickers and safe file replacement.
use std::io;
use std::mem::{size_of, zeroed};
use std::path::{Path, PathBuf};
use std::ptr::null;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Storage::FileSystem::ReplaceFileW;
use windows_sys::Win32::UI::Controls::Dialogs::*;

/// Returns `None` if the user cancelled. Saving asks before overwriting.
pub fn pick_file(owner: isize, save: bool) -> Option<PathBuf> {
    let mut file = vec![0u16; 32 * 1024];
    let filter: Vec<u16> = "Text files\0*.txt;*.md;*.log;*.ini;*.toml;*.json\0All files\0*.*\0\0"
        .encode_utf16()
        .collect();
    let extension = crate::wide("txt");
    // SAFETY: zero is valid for every field; the used ones are set below.
    let mut ofn: OPENFILENAMEW = unsafe { zeroed() };
    ofn.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = owner as HWND;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = file.as_mut_ptr();
    ofn.nMaxFile = file.len() as u32;
    ofn.lpstrDefExt = extension.as_ptr();
    ofn.Flags = OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST;
    ofn.Flags |= if save {
        OFN_OVERWRITEPROMPT
    } else {
        OFN_FILEMUSTEXIST
    };
    // SAFETY: every pointer in `ofn` outlives the modal call.
    let ok = unsafe {
        if save {
            GetSaveFileNameW(&mut ofn)
        } else {
            GetOpenFileNameW(&mut ofn)
        }
    };
    (ok != 0).then(|| PathBuf::from(crate::narrow(&file)))
}

/// Writes `data` so that a failure leaves the old file intact, keeping its
/// attributes and permissions.
pub fn replace_file(path: &Path, data: &[u8]) -> io::Result<()> {
    if !path.exists() {
        return aethryon_core::write_atomic(path, data).map_err(io::Error::other);
    }
    let mut temp = path.as_os_str().to_owned();
    temp.push(format!(".{}.new", std::process::id()));
    let temp = PathBuf::from(temp);
    let mut f = std::fs::File::create_new(&temp)?;
    io::Write::write_all(&mut f, data)?;
    f.sync_all()?;
    drop(f);
    let wide = |p: &Path| crate::wide(&p.to_string_lossy());
    // SAFETY: NUL-terminated paths; optional arguments are null.
    let ok = unsafe {
        ReplaceFileW(
            wide(path).as_ptr(),
            wide(&temp).as_ptr(),
            null(),
            0,
            null(),
            null(),
        )
    };
    if ok == 0 {
        let error = io::Error::last_os_error();
        let _ = std::fs::remove_file(&temp);
        return Err(error);
    }
    Ok(())
}
