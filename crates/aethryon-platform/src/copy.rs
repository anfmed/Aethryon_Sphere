//! `CopyFileExW` keeps attributes and alternate streams, reports progress and can cancel.
use std::ffi::c_void;
use std::io;
use std::path::Path;

use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::Storage::FileSystem::{
    COPY_FILE_FAIL_IF_EXISTS, CopyFileExW, LPPROGRESS_ROUTINE_CALLBACK_REASON,
};

/// Called with newly copied bytes; return false to cancel.
type Report<'a> = &'a dyn Fn(u64) -> bool;

struct State<'a> {
    report: Report<'a>,
    reported: i64,
}

unsafe extern "system" fn progress(
    _total: i64,
    transferred: i64,
    _stream_size: i64,
    _stream_done: i64,
    _stream: u32,
    _reason: LPPROGRESS_ROUTINE_CALLBACK_REASON,
    _source: HANDLE,
    _target: HANDLE,
    data: *const c_void,
) -> u32 {
    // SAFETY: `data` is the `State` owned by `copy_file`, used only on its thread.
    let state = unsafe { &mut *data.cast_mut().cast::<State>() };
    let delta = (transferred - state.reported).max(0) as u64;
    state.reported = transferred;
    // 0 continues, 1 cancels and removes the partial target.
    u32::from(!(state.report)(delta))
}

/// Copies a file to a path that must not exist.
pub fn copy_file(from: &Path, to: &Path, report: Report) -> io::Result<()> {
    let wide = |p: &Path| crate::wide(&p.to_string_lossy());
    let (from, to) = (wide(from), wide(to));
    let mut state = State {
        report,
        reported: 0,
    };
    // SAFETY: strings are NUL-terminated and `state` outlives the synchronous call.
    let ok = unsafe {
        CopyFileExW(
            from.as_ptr(),
            to.as_ptr(),
            Some(progress),
            (&raw mut state).cast(),
            std::ptr::null_mut(),
            COPY_FILE_FAIL_IF_EXISTS,
        )
    };
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
