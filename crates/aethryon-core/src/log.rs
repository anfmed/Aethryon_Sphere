//! Small local-only file logger with size rotation. Nothing is ever sent anywhere.
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Info,
    Warn,
    Error,
}

pub struct Logger {
    path: PathBuf,
    max_bytes: u64,
}

impl Logger {
    pub fn new(path: PathBuf, max_bytes: u64) -> Self {
        Self { path, max_bytes }
    }

    /// Appends one line. One previous file (`.old`) is kept.
    pub fn log(&self, level: Level, message: &str) -> Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        if fs::metadata(&self.path).is_ok_and(|m| m.len() >= self.max_bytes) {
            fs::rename(&self.path, self.path.with_extension("old"))?;
        }
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let line = format!("{secs} {level:?} {}\n", message.escape_debug());
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        file.write_all(line.as_bytes())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsio::test_dir;

    #[test]
    fn rotates_and_escapes() {
        let path = test_dir("log").join("a.log");
        let logger = Logger::new(path.clone(), 1);
        logger.log(Level::Info, "first").unwrap();
        logger.log(Level::Warn, "two\nlines").unwrap();
        let now = fs::read_to_string(&path).unwrap();
        assert_eq!(now.lines().count(), 1);
        assert!(now.contains(r"two\nlines"));
        assert!(
            fs::read_to_string(path.with_extension("old"))
                .unwrap()
                .contains("first")
        );
    }
}
