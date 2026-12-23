//! Copy, move and recycle with progress and cancel. Nothing is ever overwritten,
//! and a move removes its source only after the whole copy succeeded.
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

#[derive(Debug, Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub total: AtomicU64,
    cancel: AtomicBool,
}

impl Progress {
    pub fn cancel(&self) {
        self.cancel.store(true, Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Relaxed)
    }

    pub fn fraction(&self) -> f32 {
        let total = self.total.load(Relaxed).max(1);
        (self.done.load(Relaxed) as f64 / total as f64).min(1.0) as f32
    }
}

/// Copies one file to a path that must not exist, adding to `done` and obeying cancel.
/// A failed or cancelled copy must leave no target behind.
pub type CopyFile = fn(&Path, &Path, &Progress) -> io::Result<()>;

pub fn cancelled() -> io::Error {
    io::Error::other("cancelled")
}

fn refuse(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn size_of(path: &Path) -> io::Result<u64> {
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        return Err(refuse("links are not copied or moved"));
    }
    if !meta.is_dir() {
        return Ok(meta.len());
    }
    fs::read_dir(path)?.try_fold(0, |sum, e| Ok(sum + size_of(&e?.path())?))
}

fn copy_tree(from: &Path, to: &Path, file: CopyFile, p: &Progress) -> io::Result<()> {
    if p.cancelled() {
        return Err(cancelled());
    }
    if !from.is_dir() {
        return file(from, to, p);
    }
    fs::create_dir(to)?;
    let result = fs::read_dir(from).and_then(|entries| {
        for e in entries {
            let e = e?;
            copy_tree(&e.path(), &to.join(e.file_name()), file, p)?;
        }
        Ok(())
    });
    if result.is_err() {
        // Only reached for a folder this call created.
        let _ = fs::remove_dir_all(to);
    }
    result
}

/// Copies or moves every source into `into`. All targets are checked before anything
/// changes. Items finished before a cancel or error stay finished.
pub fn transfer(
    sources: &[PathBuf],
    into: &Path,
    moving: bool,
    file: CopyFile,
    progress: &Progress,
) -> io::Result<usize> {
    let destination = into.canonicalize()?;
    let mut plan: Vec<(&PathBuf, PathBuf, u64)> = Vec::new();
    for source in sources {
        let name = source
            .file_name()
            .ok_or_else(|| refuse("nothing to transfer"))?;
        let size = size_of(source)?;
        if destination.starts_with(source.canonicalize()?) {
            return Err(refuse("cannot put a folder into itself"));
        }
        let target = into.join(name);
        if target.symlink_metadata().is_ok() || plan.iter().any(|p| p.1 == target) {
            return Err(refuse("target already exists"));
        }
        plan.push((source, target, size));
    }
    progress
        .total
        .store(plan.iter().map(|p| p.2).sum(), Relaxed);
    let mut before = 0;
    for (source, target, size) in &plan {
        if progress.cancelled() {
            return Err(cancelled());
        }
        let renamed = moving
            && match fs::rename(source, target) {
                Ok(()) => true,
                Err(e) if e.kind() == io::ErrorKind::CrossesDevices => false,
                Err(e) => return Err(e),
            };
        if !renamed {
            copy_tree(source, target, file, progress)?;
            if moving {
                if source.is_dir() {
                    fs::remove_dir_all(source)?;
                } else {
                    fs::remove_file(source)?;
                }
            }
        }
        before += size;
        progress.done.store(before, Relaxed);
    }
    Ok(plan.len())
}

#[cfg(test)]
pub(crate) fn test_copy(from: &Path, to: &Path, p: &Progress) -> io::Result<()> {
    let data = fs::read(from)?;
    io::Write::write_all(&mut fs::File::create_new(to)?, &data)?;
    p.done.fetch_add(data.len() as u64, Relaxed);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("aethryon-jobs-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("src")).unwrap();
        fs::create_dir_all(d.join("dst")).unwrap();
        fs::write(d.join("src/a"), "12345").unwrap();
        d
    }

    #[test]
    fn move_and_copy() {
        let d = temp("move");
        let p = Progress::default();
        transfer(&[d.join("src/a")], &d.join("dst"), false, test_copy, &p).unwrap();
        assert!(d.join("src/a").exists() && d.join("dst/a").exists());
        assert_eq!(p.fraction(), 1.0);
        assert!(transfer(&[d.join("src/a")], &d.join("dst"), true, test_copy, &p).is_err());
        assert!(d.join("src/a").exists());
        fs::remove_file(d.join("dst/a")).unwrap();
        transfer(
            &[d.join("src")],
            &d.join("dst"),
            true,
            test_copy,
            &Progress::default(),
        )
        .unwrap();
        assert!(!d.join("src").exists() && d.join("dst/src/a").exists());
    }

    #[test]
    fn cancel_and_failure_leave_the_source_and_no_partial_folder() {
        let d = temp("cancel");
        let p = Progress::default();
        p.cancel();
        assert!(transfer(&[d.join("src")], &d.join("dst"), false, test_copy, &p).is_err());
        let fail: CopyFile = |_, _, _| Err(io::Error::other("disk full"));
        assert!(
            transfer(
                &[d.join("src")],
                &d.join("dst"),
                false,
                fail,
                &Progress::default()
            )
            .is_err()
        );
        assert!(d.join("src/a").exists() && !d.join("dst/src").exists());
    }
}
