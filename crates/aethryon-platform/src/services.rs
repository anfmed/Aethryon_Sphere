//! Read-only service list.
use std::ptr::{null, null_mut};

use aethryon_core::{Error, Result};
use windows_sys::Win32::System::Services::*;

#[derive(Debug, Clone)]
pub struct Service {
    pub name: String,
    pub display: String,
    pub running: bool,
}

pub fn services() -> Result<Vec<Service>> {
    // SAFETY: null machine and database select the local defaults.
    let manager = unsafe { OpenSCManagerW(null(), null(), SC_MANAGER_ENUMERATE_SERVICE) };
    if manager.is_null() {
        return Err(Error::System("cannot open the service manager".into()));
    }
    let mut out = Vec::new();
    // u64 storage keeps the returned structures aligned.
    let mut buffer = vec![0u64; 32 * 1024];
    let mut resume = 0u32;
    loop {
        let (mut needed, mut count) = (0u32, 0u32);
        // SAFETY: the buffer is writable for the stated number of bytes.
        let ok = unsafe {
            EnumServicesStatusExW(
                manager,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_STATE_ALL,
                buffer.as_mut_ptr().cast(),
                (buffer.len() * 8) as u32,
                &mut needed,
                &mut count,
                &mut resume,
                null_mut::<u16>(),
            )
        };
        // SAFETY: on success or "more data", `count` entries were written to the buffer.
        let entries = unsafe {
            std::slice::from_raw_parts(
                buffer.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>(),
                count as usize,
            )
        };
        for e in entries {
            out.push(Service {
                // SAFETY: the API returns NUL-terminated strings inside the buffer.
                name: unsafe { crate::from_ptr(e.lpServiceName) },
                // SAFETY: as above.
                display: unsafe { crate::from_ptr(e.lpDisplayName) },
                running: e.ServiceStatusProcess.dwCurrentState == SERVICE_RUNNING,
            });
        }
        if ok != 0 || count == 0 {
            break;
        }
    }
    // SAFETY: handle opened above.
    unsafe { CloseServiceHandle(manager) };
    Ok(out)
}
