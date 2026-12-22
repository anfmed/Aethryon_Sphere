//! Plain Unicode text only.
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::System::Ole::CF_UNICODETEXT;

pub(crate) fn set(hwnd: HWND, text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    // SAFETY: the block is sized for `wide`; ownership passes to the system only on success.
    unsafe {
        if OpenClipboard(Some(hwnd)).is_err() {
            return;
        }
        if EmptyClipboard().is_ok()
            && let Ok(block) = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2)
        {
            let p = GlobalLock(block).cast::<u16>();
            let mut owned = false;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
                let _ = GlobalUnlock(block);
                owned = SetClipboardData(CF_UNICODETEXT.0.into(), Some(HANDLE(block.0))).is_ok();
            }
            if !owned {
                let _ = GlobalFree(Some(block));
            }
        }
        let _ = CloseClipboard();
    }
}

pub(crate) fn get(hwnd: HWND) -> Option<String> {
    // SAFETY: the returned block is only read, within its reported size, while open.
    unsafe {
        OpenClipboard(Some(hwnd)).ok()?;
        let text = GetClipboardData(CF_UNICODETEXT.0.into())
            .ok()
            .and_then(|h| {
                let block = HGLOBAL(h.0);
                let p = GlobalLock(block).cast::<u16>();
                if p.is_null() {
                    return None;
                }
                let all = std::slice::from_raw_parts(p, GlobalSize(block) / 2);
                let end = all.iter().position(|&c| c == 0).unwrap_or(all.len());
                let s = String::from_utf16_lossy(&all[..end]);
                let _ = GlobalUnlock(block);
                Some(s)
            });
        let _ = CloseClipboard();
        text
    }
}
