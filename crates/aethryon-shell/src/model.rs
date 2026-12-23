//! Restart policy and application search.
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Allows a few restarts, then gives up so a crash loop cannot take over the desktop.
pub struct RestartPolicy {
    crashes: Vec<Instant>,
    limit: usize,
    window: Duration,
}

impl RestartPolicy {
    pub fn new(limit: usize, window: Duration) -> Self {
        Self {
            crashes: Vec::new(),
            limit,
            window,
        }
    }

    /// Records a crash; true if another start is allowed.
    pub fn allow(&mut self, now: Instant) -> bool {
        self.crashes
            .retain(|&t| now.duration_since(t) < self.window);
        self.crashes.push(now);
        self.crashes.len() < self.limit
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shortcut {
    pub name: String,
    pub path: PathBuf,
}

/// Start Menu shortcuts below the given folders.
pub fn index(roots: &[PathBuf]) -> Vec<Shortcut> {
    let mut out = Vec::new();
    let mut pending: Vec<PathBuf> = roots.to_vec();
    while let Some(dir) = pending.pop() {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = e.path();
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                pending.push(path);
            } else if let Some(name) = shortcut_name(&path) {
                out.push(Shortcut { name, path });
            }
        }
    }
    out.sort_by_key(|s| s.name.to_lowercase());
    out.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
    out
}

fn shortcut_name(path: &Path) -> Option<String> {
    let ext = path.extension()?.to_str()?;
    (ext.eq_ignore_ascii_case("lnk") || ext.eq_ignore_ascii_case("url"))
        .then(|| path.file_stem().map(|s| s.to_string_lossy().into_owned()))?
}

/// Prefix matches, then word starts, then any substring.
pub fn rank<'a>(apps: &'a [Shortcut], query: &str) -> Vec<&'a Shortcut> {
    let q = query.trim().to_lowercase();
    let mut hits: Vec<(u8, &Shortcut)> = apps
        .iter()
        .filter_map(|a| {
            let name = a.name.to_lowercase();
            let score = if name.starts_with(&q) {
                0
            } else if name.split_whitespace().any(|w| w.starts_with(&q)) {
                1
            } else if name.contains(&q) {
                2
            } else {
                return None;
            };
            Some((score, a))
        })
        .collect();
    hits.sort_by_key(|h| h.0);
    hits.into_iter().map(|h| h.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn third_crash_in_a_minute_stops() {
        let start = Instant::now();
        let mut p = RestartPolicy::new(3, Duration::from_secs(60));
        assert!(p.allow(start) && p.allow(start));
        assert!(!p.allow(start));
        assert!(p.allow(start + Duration::from_secs(120)));
    }

    #[test]
    fn ranking() {
        let apps: Vec<Shortcut> = ["Notepad", "Sticky Notes", "Keynote", "Paint"]
            .map(|n| Shortcut {
                name: n.into(),
                path: PathBuf::new(),
            })
            .into();
        let names: Vec<&str> = rank(&apps, "note")
            .iter()
            .map(|a| a.name.as_str())
            .collect();
        assert_eq!(names, ["Notepad", "Sticky Notes", "Keynote"]);
    }
}
