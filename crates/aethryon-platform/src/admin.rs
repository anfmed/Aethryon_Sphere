//! Read-only views of events, registry, devices and volumes, and service control.
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

use aethryon_core::{Error, Result};
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_SUCCESS, GetLastError};
use windows_sys::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetLogicalDrives, GetVolumeInformationW,
};
use windows_sys::Win32::System::EventLog::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Services::*;

/// Newest events of a channel such as `System`, as XML.
pub fn recent_events(channel: &str, limit: usize) -> Result<Vec<String>> {
    let path = crate::wide(channel);
    let query = crate::wide("*");
    // SAFETY: NUL-terminated strings; handles are closed below.
    let results = unsafe {
        EvtQuery(
            0,
            path.as_ptr(),
            query.as_ptr(),
            EvtQueryChannelPath | EvtQueryReverseDirection,
        )
    };
    if results == 0 {
        return Err(Error::System(format!("cannot read the {channel} log")));
    }
    let mut out = Vec::new();
    let mut buffer = vec![0u16; 32 * 1024];
    while out.len() < limit {
        let mut event = 0;
        let mut returned = 0;
        // SAFETY: room for exactly one handle.
        if unsafe { EvtNext(results, 1, &mut event, 1000, 0, &mut returned) } == 0 || returned == 0
        {
            break;
        }
        let (mut used, mut properties) = (0, 0);
        // SAFETY: the stated byte size matches the buffer.
        let ok = unsafe {
            EvtRender(
                0,
                event,
                EvtRenderEventXml,
                (buffer.len() * 2) as u32,
                buffer.as_mut_ptr().cast(),
                &mut used,
                &mut properties,
            )
        };
        if ok != 0 {
            out.push(crate::narrow(&buffer));
        }
        // SAFETY: handle returned by EvtNext.
        unsafe { EvtClose(event) };
    }
    // SAFETY: handle returned by EvtQuery.
    unsafe { EvtClose(results) };
    Ok(out)
}

fn hive(name: &str) -> Option<HKEY> {
    match name {
        "HKCU" => Some(HKEY_CURRENT_USER),
        "HKLM" => Some(HKEY_LOCAL_MACHINE),
        _ => None,
    }
}

/// Subkey names, and values as (name, type, text).
pub type Listing = (Vec<String>, Vec<(String, &'static str, String)>);

/// Lists a key given as `HKCU` or `HKLM` plus an optional path. Never writes.
pub fn registry_list(path: &str) -> Result<Listing> {
    let (root, rest) = path.split_once('\\').unwrap_or((path, ""));
    let root = hive(root).ok_or_else(|| Error::System("unknown registry root".into()))?;
    let sub = crate::wide(rest);
    let mut key: HKEY = null_mut();
    // SAFETY: valid string and output pointer; read access only.
    let code = unsafe { RegOpenKeyExW(root, sub.as_ptr(), 0, KEY_READ, &mut key) };
    if code != ERROR_SUCCESS {
        return Err(Error::System(format!("cannot open the key (code {code})")));
    }
    let mut keys = Vec::new();
    let mut values = Vec::new();
    let mut name = vec![0u16; 16 * 1024];
    for index in 0..5000 {
        let mut length = name.len() as u32;
        // SAFETY: `length` is the capacity of `name` in characters.
        let code = unsafe {
            RegEnumKeyExW(
                key,
                index,
                name.as_mut_ptr(),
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
        keys.push(String::from_utf16_lossy(&name[..length as usize]));
    }
    let mut data = vec![0u8; 8 * 1024];
    for index in 0..5000 {
        let mut length = name.len() as u32;
        let mut bytes = data.len() as u32;
        let mut kind = 0;
        // SAFETY: capacities of both buffers are passed truthfully.
        let code = unsafe {
            RegEnumValueW(
                key,
                index,
                name.as_mut_ptr(),
                &mut length,
                null(),
                &mut kind,
                data.as_mut_ptr(),
                &mut bytes,
            )
        };
        if code != ERROR_SUCCESS && code != windows_sys::Win32::Foundation::ERROR_MORE_DATA {
            break;
        }
        let value_name = String::from_utf16_lossy(&name[..length as usize]);
        let shown = &data[..(bytes as usize).min(data.len())];
        let (type_name, text) = if code != ERROR_SUCCESS {
            ("large", "(too large to show)".into())
        } else {
            describe(kind, shown)
        };
        values.push((value_name, type_name, text));
    }
    // SAFETY: handle opened above.
    unsafe { RegCloseKey(key) };
    Ok((keys, values))
}

fn describe(kind: u32, data: &[u8]) -> (&'static str, String) {
    let text = || {
        let wide: Vec<u16> = data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        String::from_utf16_lossy(&wide)
            .trim_end_matches('\0')
            .replace('\0', "; ")
    };
    match kind {
        REG_SZ => ("REG_SZ", text()),
        REG_EXPAND_SZ => ("REG_EXPAND_SZ", text()),
        REG_MULTI_SZ => ("REG_MULTI_SZ", text()),
        REG_DWORD if data.len() == 4 => {
            let v = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
            ("REG_DWORD", format!("{v} (0x{v:x})"))
        }
        _ => (
            "binary",
            data.iter().take(32).map(|b| format!("{b:02x} ")).collect(),
        ),
    }
}

#[derive(Debug, Clone)]
pub struct Device {
    pub name: String,
    pub class: String,
}

/// Devices that are currently present.
pub fn devices() -> Result<Vec<Device>> {
    // SAFETY: null class and enumerator select every present device.
    let set = unsafe {
        SetupDiGetClassDevsW(null(), null(), null_mut(), DIGCF_ALLCLASSES | DIGCF_PRESENT)
    };
    if set == -1isize as HDEVINFO {
        return Err(Error::System("cannot list devices".into()));
    }
    let mut out = Vec::new();
    for index in 0.. {
        // SAFETY: zeroed structure with its size set.
        let mut info: SP_DEVINFO_DATA = unsafe { zeroed() };
        info.cbSize = size_of::<SP_DEVINFO_DATA>() as u32;
        // SAFETY: live set and structure.
        if unsafe { SetupDiEnumDeviceInfo(set, index, &mut info) } == 0 {
            break;
        }
        let property = |which: u32| {
            let mut buffer = [0u16; 512];
            // SAFETY: the byte size matches the buffer.
            let ok = unsafe {
                SetupDiGetDeviceRegistryPropertyW(
                    set,
                    &info,
                    which,
                    null_mut(),
                    buffer.as_mut_ptr().cast(),
                    (buffer.len() * 2) as u32,
                    null_mut(),
                )
            };
            if ok != 0 {
                crate::narrow(&buffer)
            } else {
                String::new()
            }
        };
        let mut name = property(SPDRP_FRIENDLYNAME);
        if name.is_empty() {
            name = property(SPDRP_DEVICEDESC);
        }
        if !name.is_empty() {
            out.push(Device {
                name,
                class: property(SPDRP_CLASS),
            });
        }
    }
    // SAFETY: set created above.
    unsafe { SetupDiDestroyDeviceInfoList(set) };
    Ok(out)
}

#[derive(Debug, Clone)]
pub struct Volume {
    pub root: String,
    pub label: String,
    pub format: String,
    pub total: u64,
    pub free: u64,
}

pub fn volumes() -> Vec<Volume> {
    // SAFETY: no arguments.
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .filter_map(|i| {
            let root = format!("{}:\\", char::from(b'A' + i));
            let wide = crate::wide(&root);
            let (mut free, mut total) = (0u64, 0u64);
            // SAFETY: NUL-terminated root and live outputs.
            if unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, &mut total, null_mut()) } == 0
            {
                return None; // Empty card readers and the like.
            }
            let (mut label, mut format) = ([0u16; 261], [0u16; 261]);
            // SAFETY: both buffers are passed with their lengths.
            unsafe {
                GetVolumeInformationW(
                    wide.as_ptr(),
                    label.as_mut_ptr(),
                    label.len() as u32,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    format.as_mut_ptr(),
                    format.len() as u32,
                )
            };
            Some(Volume {
                root,
                label: crate::narrow(&label),
                format: crate::narrow(&format),
                total,
                free,
            })
        })
        .collect()
}

/// Starts or stops a service. Most services need an elevated caller.
pub fn set_service_running(name: &str, run: bool) -> Result<()> {
    let failed = || {
        // SAFETY: reads the thread's last error.
        let code = unsafe { GetLastError() };
        if code == ERROR_ACCESS_DENIED {
            Error::System("access denied: this needs administrator rights".into())
        } else {
            Error::System(format!("the service did not respond (code {code})"))
        }
    };
    let wide = crate::wide(name);
    // SAFETY: local manager with connect rights only.
    let manager = unsafe { OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT) };
    if manager.is_null() {
        return Err(failed());
    }
    let access = if run { SERVICE_START } else { SERVICE_STOP };
    // SAFETY: live manager and NUL-terminated name.
    let service = unsafe { OpenServiceW(manager, wide.as_ptr(), access) };
    let result = if service.is_null() {
        Err(failed())
    } else {
        // SAFETY: handle has the matching access right; outputs are live.
        let ok = unsafe {
            if run {
                StartServiceW(service, 0, null())
            } else {
                let mut status: SERVICE_STATUS = zeroed();
                ControlService(service, SERVICE_CONTROL_STOP, &mut status)
            }
        };
        let result = if ok == 0 { Err(failed()) } else { Ok(()) };
        // SAFETY: opened above.
        unsafe { CloseServiceHandle(service) };
        result
    };
    // SAFETY: opened above.
    unsafe { CloseServiceHandle(manager) };
    result
}
