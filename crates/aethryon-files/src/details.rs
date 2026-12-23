//! Preview and properties of one item.
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use aethryon_core::text_file;

use crate::ops;

#[derive(Debug, PartialEq, Eq)]
pub enum Preview {
    Lines(Vec<String>),
    Image(PathBuf),
    None(&'static str),
}

const TEXT_LIMIT: u64 = 256 * 1024;
const IMAGE_LIMIT: u64 = 40 << 20;

pub fn preview(path: &Path) -> Preview {
    let Ok(meta) = fs::metadata(path) else {
        return Preview::None("Cannot read this item");
    };
    if meta.is_dir() {
        return Preview::None("Folders have no preview");
    }
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if ["png", "jpg", "jpeg", "bmp", "gif", "tif", "tiff", "ico"].contains(&ext.as_str()) {
        return if meta.len() <= IMAGE_LIMIT {
            Preview::Image(path.into())
        } else {
            Preview::None("Image is too large to preview")
        };
    }
    if meta.len() > TEXT_LIMIT {
        return Preview::None("File is too large to preview");
    }
    let mut bytes = Vec::new();
    if File::open(path)
        .and_then(|f| f.take(TEXT_LIMIT).read_to_end(&mut bytes))
        .is_err()
    {
        return Preview::None("Cannot read this item");
    }
    match text_file::decode(&bytes) {
        Ok((text, _)) => Preview::Lines(text.lines().take(200).map(str::to_string).collect()),
        Err(_) => Preview::None("No preview for this kind of file"),
    }
}

/// `YYYY-MM-DD HH:MM UTC`.
pub fn utc(time: SystemTime) -> String {
    let secs = time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, rest) = ((secs / 86_400) as i64, secs % 86_400);
    // Howard Hinnant's civil-from-days algorithm.
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02} UTC",
        rest / 3600,
        rest % 3600 / 60
    )
}

pub fn properties(path: &Path) -> Vec<String> {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return vec!["Cannot read this item".into()];
    };
    let mut out = vec![format!("Path: {}", path.display())];
    let kind = if meta.file_type().is_symlink() {
        "Link"
    } else if meta.is_dir() {
        "Folder"
    } else {
        "File"
    };
    out.push(format!("Type: {kind}"));
    let size = if meta.is_dir() {
        let (mut bytes, mut files, mut seen) = (0, 0, 0);
        ops::walk(path, 100_000, |e| {
            seen += 1;
            if !e.dir {
                bytes += e.size;
                files += 1;
            }
        });
        let more = if seen >= 100_000 { " (at least)" } else { "" };
        format!("{} in {files} files{more}", ops::human(bytes))
    } else {
        format!("{} ({} bytes)", ops::human(meta.len()), meta.len())
    };
    out.push(format!("Size: {size}"));
    if let Ok(t) = meta.modified() {
        out.push(format!("Modified: {}", utc(t)));
    }
    if let Ok(t) = meta.created() {
        out.push(format!("Created: {}", utc(t)));
    }
    out.push(format!(
        "Read-only: {}",
        if meta.permissions().readonly() {
            "yes"
        } else {
            "no"
        }
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn dates() {
        assert_eq!(utc(UNIX_EPOCH), "1970-01-01 00:00 UTC");
        let leap = UNIX_EPOCH + Duration::from_secs(1_709_210_096);
        assert_eq!(utc(leap), "2024-02-29 12:34 UTC");
    }

    #[test]
    fn text_is_previewed_and_binary_is_not() {
        let d = std::env::temp_dir().join(format!("aethryon-pv-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("a.txt"), "one\ntwo").unwrap();
        fs::write(d.join("b.bin"), [0u8, 1, 2]).unwrap();
        assert_eq!(
            preview(&d.join("a.txt")),
            Preview::Lines(vec!["one".into(), "two".into()])
        );
        assert!(matches!(preview(&d.join("b.bin")), Preview::None(_)));
        assert!(matches!(preview(&d.join("x.png")), Preview::None(_)));
        assert!(properties(&d).iter().any(|l| l.starts_with("Size: ")));
    }
}
