//! Zip creation and extraction. Existing files are never touched, entries cannot
//! escape the target folder, and a failed or cancelled run removes its own output.
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;

use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::jobs::{Progress, cancelled};

/// Upper bound on extracted data, against decompression bombs.
const MAX_EXTRACTED: u64 = 8 << 30;
const MAX_ENTRIES: usize = 100_000;

fn pump(from: &mut impl Read, to: &mut impl Write, p: &Progress, left: &mut u64) -> io::Result<()> {
    let mut buffer = vec![0; 64 * 1024];
    loop {
        if p.cancelled() {
            return Err(cancelled());
        }
        let n = from.read(&mut buffer)?;
        if n == 0 {
            return Ok(());
        }
        *left = left
            .checked_sub(n as u64)
            .ok_or_else(|| io::Error::other("too much data"))?;
        to.write_all(&buffer[..n])?;
        p.done.fetch_add(n as u64, Relaxed);
    }
}

fn collect(path: &Path, name: String, out: &mut Vec<(PathBuf, String, u64)>) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        return Err(io::Error::other("links cannot be archived"));
    }
    if meta.is_dir() {
        out.push((path.into(), format!("{name}/"), 0));
        for e in fs::read_dir(path)? {
            let e = e?;
            collect(
                &e.path(),
                format!("{name}/{}", e.file_name().to_string_lossy()),
                out,
            )?;
        }
    } else {
        out.push((path.into(), name, meta.len()));
    }
    Ok(())
}

pub fn create(sources: &[PathBuf], target: &Path, p: &Progress) -> io::Result<usize> {
    let mut items = Vec::new();
    for source in sources {
        let name = source
            .file_name()
            .ok_or_else(|| io::Error::other("nothing to archive"))?;
        collect(source, name.to_string_lossy().into_owned(), &mut items)?;
    }
    p.total.store(items.iter().map(|i| i.2).sum(), Relaxed);
    let output = File::create_new(target)?;
    let result = (|| {
        let mut zip = ZipWriter::new(output);
        let options = SimpleFileOptions::default().large_file(true);
        for (path, name, _) in &items {
            if name.ends_with('/') {
                zip.add_directory(name.as_str(), options)?;
            } else {
                zip.start_file(name.as_str(), options)?;
                let mut left = u64::MAX;
                pump(&mut File::open(path)?, &mut zip, p, &mut left)?;
            }
        }
        zip.finish()?;
        Ok(items.len())
    })();
    if result.is_err() {
        let _ = fs::remove_file(target);
    }
    result
}

/// Extracts into `target`, which must not exist yet.
pub fn extract(archive: &Path, target: &Path, p: &Progress) -> io::Result<usize> {
    let mut zip = ZipArchive::new(File::open(archive)?)?;
    if zip.len() > MAX_ENTRIES {
        return Err(io::Error::other("too many entries"));
    }
    let total: u64 = (0..zip.len())
        .map(|i| zip.by_index_raw(i).map_or(0, |e| e.size()))
        .sum();
    p.total.store(total, Relaxed);
    fs::create_dir(target)?;
    let result = (|| {
        let mut left = MAX_EXTRACTED;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i)?;
            let inside = entry
                .enclosed_name()
                .ok_or_else(|| io::Error::other("unsafe path in archive"))?;
            // Also refuse names Windows would treat as a device or a stream.
            let safe = inside
                .components()
                .all(|c| c.as_os_str().to_str().is_some_and(crate::ops::valid_name));
            if !safe || entry.is_symlink() {
                return Err(io::Error::other("unsafe entry in archive"));
            }
            let path = target.join(inside);
            if entry.is_dir() {
                fs::create_dir_all(&path)?;
            } else {
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent)?;
                }
                pump(&mut entry, &mut File::create_new(&path)?, p, &mut left)?;
            }
        }
        Ok(zip.len())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(target);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("aethryon-zip-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("in/sub")).unwrap();
        fs::write(d.join("in/sub/বাংলা.txt"), "hello").unwrap();
        d
    }

    #[test]
    fn round_trip_and_no_overwrite() {
        let d = temp("round");
        let zip = d.join("a.zip");
        create(&[d.join("in")], &zip, &Progress::default()).unwrap();
        assert!(create(&[d.join("in")], &zip, &Progress::default()).is_err());
        extract(&zip, &d.join("out"), &Progress::default()).unwrap();
        assert_eq!(fs::read(d.join("out/in/sub/বাংলা.txt")).unwrap(), b"hello");
        assert!(extract(&zip, &d.join("out"), &Progress::default()).is_err());
        assert!(d.join("out/in").exists());
    }

    #[test]
    fn escaping_entries_and_cancel_leave_nothing() {
        let d = temp("evil");
        let zip = d.join("evil.zip");
        let mut w = ZipWriter::new(File::create(&zip).unwrap());
        w.start_file("../escaped", SimpleFileOptions::default())
            .unwrap();
        w.write_all(b"x").unwrap();
        w.finish().unwrap();
        assert!(extract(&zip, &d.join("out"), &Progress::default()).is_err());
        assert!(!d.join("out").exists() && !d.join("escaped").exists());
        let p = Progress::default();
        p.cancel();
        assert!(create(&[d.join("in")], &d.join("b.zip"), &p).is_err());
        assert!(!d.join("b.zip").exists());
    }
}
