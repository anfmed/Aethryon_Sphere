//! Pinned folders and recently opened files, kept in the user's data folder.
use std::path::{Path, PathBuf};

const RECENT: usize = 30;

#[derive(Default)]
pub struct Saved {
    file: Option<PathBuf>,
    pub pinned: Vec<PathBuf>,
    pub recent: Vec<PathBuf>,
}

impl Saved {
    /// Lines are `pin|path` or `recent|path`; `|` cannot occur in a Windows path.
    pub fn load(file: PathBuf) -> Self {
        let mut saved = Self {
            file: Some(file.clone()),
            ..Self::default()
        };
        for line in std::fs::read_to_string(file).unwrap_or_default().lines() {
            match line.split_once('|') {
                Some(("pin", p)) => saved.pinned.push(p.into()),
                Some(("recent", p)) => saved.recent.push(p.into()),
                _ => {}
            }
        }
        saved
    }

    fn save(&self) {
        let Some(file) = &self.file else { return };
        let line = |kind: &str, p: &PathBuf| format!("{kind}|{}\n", p.display());
        let text: String = self
            .pinned
            .iter()
            .map(|p| line("pin", p))
            .chain(self.recent.iter().map(|p| line("recent", p)))
            .collect();
        // Losing this convenience list is not worth interrupting the user.
        let _ = aethryon_core::write_atomic(file, text.as_bytes());
    }

    /// Pins or unpins; returns true if it is now pinned.
    pub fn toggle_pin(&mut self, dir: &Path) -> bool {
        let before = self.pinned.len();
        self.pinned.retain(|p| p != dir);
        let added = self.pinned.len() == before;
        if added {
            self.pinned.push(dir.into());
        }
        self.save();
        added
    }

    pub fn opened(&mut self, file: &Path) {
        self.recent.retain(|p| p != file);
        self.recent.insert(0, file.into());
        self.recent.truncate(RECENT);
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pins_and_recent_survive_reload() {
        let file = std::env::temp_dir().join(format!("aethryon-places-{}", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let mut s = Saved::load(file.clone());
        assert!(s.toggle_pin(Path::new("/a")));
        s.opened(Path::new("/b"));
        s.opened(Path::new("/c"));
        s.opened(Path::new("/b"));
        let again = Saved::load(file);
        assert_eq!(again.pinned, [PathBuf::from("/a")]);
        assert_eq!(again.recent, [PathBuf::from("/b"), PathBuf::from("/c")]);
        assert!(!s.toggle_pin(Path::new("/a")));
    }
}
