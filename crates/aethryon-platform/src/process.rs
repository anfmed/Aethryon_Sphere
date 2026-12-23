use std::mem::{size_of, zeroed};

use aethryon_core::{Error, Result};
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    TerminateProcess,
};

#[derive(Debug, Clone)]
pub struct Process {
    pub pid: u32,
    pub name: String,
    /// `None` when Windows denies access.
    pub working_set: Option<u64>,
    /// Kernel plus user time in 100 ns units.
    pub cpu_time: Option<u64>,
}

struct Owned(HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: owned handle, closed once.
        unsafe { CloseHandle(self.0) };
    }
}

fn open_process(access: u32, pid: u32) -> Option<Owned> {
    // SAFETY: no pointers; a null result is checked.
    let h = unsafe { OpenProcess(access, 0, pid) };
    (!h.is_null()).then(|| Owned(h))
}

fn details(pid: u32) -> (Option<u64>, Option<u64>) {
    let Some(h) = open_process(PROCESS_QUERY_LIMITED_INFORMATION, pid) else {
        return (None, None);
    };
    // SAFETY: zeroed output structures with their true sizes, and a live handle.
    unsafe {
        let mut mem: PROCESS_MEMORY_COUNTERS = zeroed();
        let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        let memory =
            (GetProcessMemoryInfo(h.0, &mut mem, size) != 0).then_some(mem.WorkingSetSize as u64);
        let mut t: [FILETIME; 4] = zeroed();
        let [created, exited, kernel, user] = &mut t;
        let value = |f: &FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
        let cpu = (GetProcessTimes(h.0, created, exited, kernel, user) != 0)
            .then(|| value(kernel) + value(user));
        (memory, cpu)
    }
}

pub fn processes() -> Result<Vec<Process>> {
    // SAFETY: no pointers.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return Err(Error::System("process snapshot failed".into()));
    }
    let snapshot = Owned(snapshot);
    // SAFETY: zeroed entry with its size set, as the API requires.
    let mut entry: PROCESSENTRY32W = unsafe { zeroed() };
    entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
    let mut out = Vec::new();
    // SAFETY: live snapshot handle and entry.
    let mut more = unsafe { Process32FirstW(snapshot.0, &mut entry) };
    while more != 0 {
        let pid = entry.th32ProcessID;
        let (working_set, cpu_time) = details(pid);
        out.push(Process {
            pid,
            name: crate::narrow(&entry.szExeFile),
            working_set,
            cpu_time,
        });
        // SAFETY: as above.
        more = unsafe { Process32NextW(snapshot.0, &mut entry) };
    }
    Ok(out)
}

/// Ends a process. The caller is responsible for confirming with the user.
pub fn end_process(pid: u32) -> Result<()> {
    if pid <= 4 || pid == std::process::id() {
        return Err(Error::Conflict("this process may not be ended".into()));
    }
    let h = open_process(PROCESS_TERMINATE, pid)
        .ok_or_else(|| Error::System("access denied or process gone".into()))?;
    // SAFETY: live handle with terminate access.
    if unsafe { TerminateProcess(h.0, 1) } == 0 {
        return Err(Error::System("could not end the process".into()));
    }
    Ok(())
}
