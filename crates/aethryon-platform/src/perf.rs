//! Performance counters through PDH, using locale-independent counter names.
use std::mem::{size_of, zeroed};
use std::ptr::null;

use aethryon_core::{Error, Result};
use windows_sys::Win32::System::Performance::*;
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

/// Physical memory in use and in total, in bytes.
pub fn memory_use() -> Option<(u64, u64)> {
    // SAFETY: zeroed structure with its length set.
    let mut m: MEMORYSTATUSEX = unsafe { zeroed() };
    m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: `m` is live.
    (unsafe { GlobalMemoryStatusEx(&mut m) } != 0)
        .then(|| (m.ullTotalPhys - m.ullAvailPhys, m.ullTotalPhys))
}

/// A set of wildcard counters sampled together.
pub struct Counters {
    query: PDH_HQUERY,
    /// `None` where this system does not offer the counter.
    counters: Vec<Option<PDH_HCOUNTER>>,
}

impl Counters {
    pub fn new(paths: &[&str]) -> Result<Self> {
        // SAFETY: zero is a valid initial handle value.
        let mut query: PDH_HQUERY = unsafe { zeroed() };
        // SAFETY: null data source means live data; `query` receives the handle.
        if unsafe { PdhOpenQueryW(null(), 0, &mut query) } != 0 {
            return Err(Error::System("cannot open performance counters".into()));
        }
        let counters = paths
            .iter()
            .map(|path| {
                let wide = crate::wide(path);
                // SAFETY: zeroed handle storage.
                let mut counter: PDH_HCOUNTER = unsafe { zeroed() };
                // SAFETY: live query, NUL-terminated path and output handle.
                let code = unsafe { PdhAddEnglishCounterW(query, wide.as_ptr(), 0, &mut counter) };
                (code == 0).then_some(counter)
            })
            .collect();
        Ok(Self { query, counters })
    }

    /// Takes a sample. Rates are empty until the second one.
    pub fn sample(&mut self) -> Vec<Option<Vec<(String, f64)>>> {
        // SAFETY: live query.
        unsafe { PdhCollectQueryData(self.query) };
        self.counters.iter().map(|c| c.and_then(read)).collect()
    }
}

fn read(counter: PDH_HCOUNTER) -> Option<Vec<(String, f64)>> {
    let (mut bytes, mut count) = (0u32, 0u32);
    // SAFETY: a size query with a null buffer.
    let code = unsafe {
        PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut bytes,
            &mut count,
            std::ptr::null_mut(),
        )
    };
    if code != PDH_MORE_DATA {
        return None;
    }
    // u64 storage keeps the items aligned.
    let mut buffer = vec![0u64; (bytes as usize).div_ceil(8)];
    // SAFETY: the buffer holds at least `bytes` bytes.
    let code = unsafe {
        PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut bytes,
            &mut count,
            buffer.as_mut_ptr().cast(),
        )
    };
    if code != 0 {
        return None;
    }
    // SAFETY: on success `count` items were written at the start of the buffer.
    let items = unsafe {
        std::slice::from_raw_parts(
            buffer.as_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>(),
            count as usize,
        )
    };
    Some(
        items
            .iter()
            .filter(|i| i.FmtValue.CStatus == 0 || i.FmtValue.CStatus == 1)
            // SAFETY: names point into the buffer; the union holds a double as requested.
            .map(|i| unsafe { (crate::from_ptr(i.szName), i.FmtValue.Anonymous.doubleValue) })
            .collect(),
    )
}

impl Drop for Counters {
    fn drop(&mut self) {
        // SAFETY: closing the query also releases its counters.
        unsafe { PdhCloseQuery(self.query) };
    }
}
