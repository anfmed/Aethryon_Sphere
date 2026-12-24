//! A console program behind a Windows pseudo console.
use std::fs::File;
use std::io::{Read, Write};
use std::mem::{size_of, zeroed};
use std::os::windows::io::FromRawHandle;
use std::ptr::{null, null_mut};
use std::sync::mpsc::{Receiver, channel};

use aethryon_core::{Error, Result};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::Console::*;
use windows_sys::Win32::System::Pipes::CreatePipe;
use windows_sys::Win32::System::Threading::*;

pub struct Pty {
    console: HPCON,
    process: HANDLE,
    input: File,
    /// Output chunks; disconnects when the console closes.
    pub output: Receiver<Vec<u8>>,
}

fn pipe() -> Result<(HANDLE, HANDLE)> {
    let (mut read, mut write) = (null_mut(), null_mut());
    // SAFETY: two live output handles.
    if unsafe { CreatePipe(&mut read, &mut write, null(), 0) } == 0 {
        return Err(Error::System("cannot create a pipe".into()));
    }
    Ok((read, write))
}

impl Pty {
    pub fn spawn(command: &str, columns: i16, rows: i16) -> Result<Self> {
        let (console_in, our_write) = pipe()?;
        let (our_read, console_out) = pipe()?;
        // SAFETY: each handle is owned by exactly one `File` or closed below.
        let (input, mut reader) = unsafe {
            (
                File::from_raw_handle(our_write.cast()),
                File::from_raw_handle(our_read.cast()),
            )
        };
        let mut console: HPCON = 0;
        let size = COORD {
            X: columns,
            Y: rows,
        };
        // SAFETY: valid pipe ends and output handle.
        let code = unsafe { CreatePseudoConsole(size, console_in, console_out, 0, &mut console) };
        // SAFETY: the pseudo console duplicated what it needs.
        unsafe {
            CloseHandle(console_in);
            CloseHandle(console_out);
        }
        if code < 0 {
            return Err(Error::System(
                "this Windows version has no pseudo console".into(),
            ));
        }
        let failed = |what: &str| {
            // SAFETY: created above and not used afterwards.
            unsafe { ClosePseudoConsole(console) };
            Error::System(what.into())
        };
        let mut bytes = 0;
        // SAFETY: size query.
        unsafe { InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut bytes) };
        let mut list = vec![0u64; bytes.div_ceil(8)];
        let attributes: LPPROC_THREAD_ATTRIBUTE_LIST = list.as_mut_ptr().cast();
        // SAFETY: the list buffer has the size Windows asked for.
        let ready = unsafe {
            InitializeProcThreadAttributeList(attributes, 1, 0, &mut bytes) != 0
                && UpdateProcThreadAttribute(
                    attributes,
                    0,
                    PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize,
                    console as *const _,
                    size_of::<HPCON>(),
                    null_mut(),
                    null(),
                ) != 0
        };
        if !ready {
            return Err(failed("cannot prepare the console"));
        }
        // SAFETY: zeroed startup and process structures with sizes set.
        let (mut startup, mut process): (STARTUPINFOEXW, PROCESS_INFORMATION) =
            unsafe { (zeroed(), zeroed()) };
        startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        // Stops the child inheriting our own standard handles.
        startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        startup.lpAttributeList = attributes;
        let mut line = crate::wide(command);
        // SAFETY: `line` is writable and terminated; structures outlive the call.
        let ok = unsafe {
            CreateProcessW(
                null(),
                line.as_mut_ptr(),
                null(),
                null(),
                0,
                EXTENDED_STARTUPINFO_PRESENT,
                null(),
                null(),
                &startup.StartupInfo,
                &mut process,
            )
        };
        // SAFETY: initialised above.
        unsafe { DeleteProcThreadAttributeList(attributes) };
        if ok == 0 {
            return Err(failed("cannot start the shell"));
        }
        // SAFETY: the thread handle is not needed.
        unsafe { CloseHandle(process.hThread) };
        let (send, output) = channel();
        std::thread::spawn(move || {
            let mut buffer = [0u8; 4096];
            while let Ok(n) = reader.read(&mut buffer) {
                if n == 0 || send.send(buffer[..n].to_vec()).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            console,
            process: process.hProcess,
            input,
            output,
        })
    }

    pub fn write(&mut self, data: &[u8]) -> std::io::Result<()> {
        self.input.write_all(data)
    }

    pub fn resize(&self, columns: i16, rows: i16) {
        // SAFETY: live pseudo console.
        unsafe {
            ResizePseudoConsole(
                self.console,
                COORD {
                    X: columns,
                    Y: rows,
                },
            )
        };
    }

    pub fn finished(&self) -> bool {
        // SAFETY: live process handle.
        unsafe { WaitForSingleObject(self.process, 0) == 0 }
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        // SAFETY: owned handles, released once. Closing the console ends its programs.
        unsafe {
            ClosePseudoConsole(self.console);
            CloseHandle(self.process);
        }
    }
}
