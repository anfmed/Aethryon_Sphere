//! String values under HKEY_CURRENT_USER, usable with the change journal.
//! Other value types are refused so that restoring can never alter a type.
use std::ptr::null_mut;

use aethryon_core::journal::Setting;
use aethryon_core::{Error, Result};
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_NOEXPAND, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW,
    RegSetKeyValueW,
};

/// Creating a value may create its key; restoring removes the value but not the key.
pub struct UserRegistryString {
    key: String,
    name: String,
}

impl UserRegistryString {
    pub fn new(key: &str, name: &str) -> Result<Self> {
        if key.is_empty() || key.contains('\0') || name.contains('\0') {
            return Err(Error::System("invalid registry path".into()));
        }
        Ok(Self {
            key: key.into(),
            name: name.into(),
        })
    }
}

fn failed(what: &str, code: u32) -> Error {
    Error::System(format!("{what} failed with code {code}"))
}

impl Setting for UserRegistryString {
    fn id(&self) -> String {
        format!("HKCU\\{}\\{}", self.key, self.name)
    }

    fn read(&self) -> Result<Option<String>> {
        let (key, name) = (crate::wide(&self.key), crate::wide(&self.name));
        let mut buf = vec![0u16; 16 * 1024];
        let mut bytes = (buf.len() * 2) as u32;
        // SAFETY: strings are NUL-terminated and `bytes` is the true size of `buf`.
        let code = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                // Without NOEXPAND an expandable value would pass as a plain string.
                RRF_RT_REG_SZ | RRF_NOEXPAND,
                null_mut(),
                buf.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        match code {
            ERROR_FILE_NOT_FOUND => Ok(None),
            ERROR_SUCCESS => {
                buf.truncate((bytes as usize / 2).saturating_sub(1));
                String::from_utf16(&buf)
                    .map(Some)
                    .map_err(|_| Error::Corrupt(self.id()))
            }
            other => Err(failed("RegGetValueW", other)),
        }
    }

    fn write(&mut self, value: Option<&str>) -> Result<()> {
        let (key, name) = (crate::wide(&self.key), crate::wide(&self.name));
        let code = match value {
            Some(v) => {
                let data = crate::wide(v);
                // SAFETY: all pointers refer to live buffers and the length is in bytes.
                unsafe {
                    RegSetKeyValueW(
                        HKEY_CURRENT_USER,
                        key.as_ptr(),
                        name.as_ptr(),
                        REG_SZ,
                        data.as_ptr().cast(),
                        (data.len() * 2) as u32,
                    )
                }
            }
            // SAFETY: strings are NUL-terminated.
            None => unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) },
        };
        match code {
            ERROR_SUCCESS => Ok(()),
            ERROR_FILE_NOT_FOUND if value.is_none() => Ok(()),
            other => Err(failed("registry write", other)),
        }
    }
}
