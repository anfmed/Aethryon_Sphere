//! File operations that never overwrite and never follow links while walking.
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub dir: bool,
    pub size: u64,
}

/// Folders first, then by name. Links are listed but not treated as folders to walk.
pub fn list(dir: &Path) -> io::Result<Vec<Entry>> {
    let mut out: Vec<Entry> = fs::read_dir(dir)?
        .filter_map(|e| {
            let e = e.ok()?;
            let meta = e.metadata().ok()?;
            Some(Entry {
                path: e.path(),
                name: e.file_name().to_string_lossy().into_owned(),
                dir: meta.is_dir(),
                size: if meta.is_dir() { 0 } else { meta.len() },
            })
        })
        .collect();
    out.sort_by_key(|e| (!e.dir, e.name.to_lowercase()));
    Ok(out)
}

/// Rejects names Windows cannot store or would treat as a device or path.
pub fn valid_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.ends_with(|c: char| c.is_ascii_digit()));
    !name.is_empty()
        && name.len() <= 255
        && !device
        && !name.ends_with(['.', ' '])
        && !name.contains(|c: char| c.is_control() || "<>:\"/\\|?*".contains(c))
}

fn refuse(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

pub fn new_folder(parent: &Path, name: &str) -> io::Result<PathBuf> {
    if !valid_name(name) {
        return Err(refuse("invalid name"));
    }
    let path = parent.join(name);
    fs::create_dir(&path)?;
    Ok(path)
}

pub fn rename(path: &Path, name: &str) -> io::Result<()> {
    if !valid_name(name) {
        return Err(refuse("invalid name"));
    }
    let to = path.with_file_name(name);
    let case_only = path
        .file_name()
        .is_some_and(|n| n.to_string_lossy().to_lowercase() == name.to_lowercase());
    if !case_only && to.symlink_metadata().is_ok() {
        return Err(refuse("that name already exists"));
    }
    fs::rename(path, to)
}

/// Copies into `into`. Existing targets and copying a folder into itself are refused.
pub fn copy_into(source: &Path, into: &Path) -> io::Result<PathBuf> {
    let name = source
        .file_name()
        .ok_or_else(|| refuse("nothing to copy"))?;
    if into.canonicalize()?.starts_with(source.canonicalize()?) {
        return Err(refuse("cannot copy a folder into itself"));
    }
    let target = into.join(name);
    if target.symlink_metadata().is_ok() {
        return Err(refuse("target already exists"));
    }
    copy_tree(source, &target)?;
    Ok(target)
}

fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    let kind = fs::symlink_metadata(from)?.file_type();
    if kind.is_symlink() {
        return Err(refuse("links are not copied"));
    }
    if kind.is_dir() {
        fs::create_dir(to)?;
        for e in fs::read_dir(from)? {
            let e = e?;
            copy_tree(&e.path(), &to.join(e.file_name()))?;
        }
    } else {
        let mut input = File::open(from)?;
        let mut output = File::create_new(to)?;
        io::copy(&mut input, &mut output)?;
    }
    Ok(())
}

/// Visits files and folders, at most `limit` of them. Unreadable folders are skipped.
pub fn walk(root: &Path, limit: usize, mut visit: impl FnMut(&Entry)) {
    let mut pending = vec![root.to_path_buf()];
    let mut seen = 0;
    while let Some(dir) = pending.pop() {
        for entry in list(&dir).unwrap_or_default() {
            seen += 1;
            if seen > limit {
                return;
            }
            visit(&entry);
            // `DirEntry::metadata` does not follow links, so links never have `dir` set.
            if entry.dir {
                pending.push(entry.path);
            }
        }
    }
}

pub fn search(root: &Path, query: &str, limit: usize) -> Vec<Entry> {
    let query = query.to_lowercase();
    let mut out = Vec::new();
    walk(root, limit, |e| {
        if e.name.to_lowercase().contains(&query) && out.len() < 500 {
            out.push(e.clone());
        }
    });
    out
}

/// The immediate children of `root` with their total sizes, largest first.
pub fn sizes(root: &Path, limit: usize) -> Vec<Entry> {
    let mut out = list(root).unwrap_or_default();
    for e in out.iter_mut().filter(|e| e.dir) {
        let mut total = 0;
        walk(&e.path, limit, |f| total += f.size);
        e.size = total;
    }
    out.sort_by_key(|e| std::cmp::Reverse(e.size));
    out
}

fn same_content(a: &Path, b: &Path) -> io::Result<bool> {
    let (mut a, mut b) = (File::open(a)?, File::open(b)?);
    let (mut x, mut y) = (vec![0; 64 * 1024], vec![0; 64 * 1024]);
    loop {
        let n = a.read(&mut x)?;
        if n == 0 {
            return Ok(b.read(&mut y)? == 0);
        }
        if b.read_exact(&mut y[..n]).is_err() || x[..n] != y[..n] {
            return Ok(false);
        }
    }
}

/// Files whose bytes equal an earlier file below `root`. Read-only.
pub fn duplicates(root: &Path, limit: usize) -> Vec<Entry> {
    let mut by_size: HashMap<u64, Vec<Entry>> = HashMap::new();
    walk(root, limit, |e| {
        if !e.dir && e.size > 0 {
            by_size.entry(e.size).or_default().push(e.clone());
        }
    });
    let mut out = Vec::new();
    for group in by_size.into_values().filter(|g| g.len() > 1) {
        let mut originals: Vec<Entry> = Vec::new();
        for e in group {
            if originals
                .iter()
                .any(|o| same_content(&o.path, &e.path).unwrap_or(false))
            {
                out.push(e);
            } else {
                originals.push(e);
            }
        }
    }
    out.sort_by_key(|e| std::cmp::Reverse(e.size));
    out
}

pub fn human(bytes: u64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < units.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", units[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("aethryon-files-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn names() {
        for bad in ["", "a/b", "..", "con", "Com1.txt", "x.", "x ", "a:b"] {
            assert!(!valid_name(bad), "{bad:?}");
        }
        assert!(valid_name("বাংলা.txt") && valid_name("console.log"));
    }

    #[test]
    fn copy_and_rename_never_overwrite() {
        let d = temp("copy");
        let src = new_folder(&d, "src").unwrap();
        fs::write(src.join("a"), "1").unwrap();
        let dst = new_folder(&d, "dst").unwrap();
        copy_into(&src, &dst).unwrap();
        assert_eq!(fs::read(dst.join("src/a")).unwrap(), b"1");
        assert!(copy_into(&src, &dst).is_err());
        assert!(copy_into(&src, &src).is_err());
        assert!(rename(&src, "dst").is_err());
    }

    #[test]
    fn search_sizes_duplicates() {
        let d = temp("find");
        let sub = new_folder(&d, "sub").unwrap();
        fs::write(d.join("one.txt"), "same").unwrap();
        fs::write(sub.join("two.txt"), "same").unwrap();
        fs::write(sub.join("three.bin"), "diff").unwrap();
        assert_eq!(search(&d, "TWO", 100).len(), 1);
        assert_eq!(sizes(&d, 100)[0].size, 8);
        assert_eq!(duplicates(&d, 100).len(), 1);
    }
}
