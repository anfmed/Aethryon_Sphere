//! Change journal: the original value is saved to disk before anything is modified.
//! Callers must hold a single-instance lock; the journal is not safe for two writers.
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use crate::{Error, Result, write_atomic};

/// A system value that can be read and written. `None` means "not present".
pub trait Setting {
    fn id(&self) -> String;
    fn read(&self) -> Result<Option<String>>;
    fn write(&mut self, value: Option<&str>) -> Result<()>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Pending,
    Applied,
    Reverted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub target: String,
    pub original: Option<String>,
    pub new: Option<String>,
    pub state: State,
}

pub struct Journal {
    path: PathBuf,
    entries: Vec<Entry>,
}

const HEADER: &str = "aethryon-journal 1";

fn encode(v: Option<&str>) -> String {
    match v {
        None => "-".into(),
        Some(s) => std::iter::once("+".to_string())
            .chain(s.bytes().map(|b| format!("{b:02x}")))
            .collect(),
    }
}

fn decode(s: &str) -> Option<Option<String>> {
    if s == "-" {
        return Some(None);
    }
    let hex = s.strip_prefix('+')?.as_bytes();
    if hex.len() % 2 != 0 {
        return None;
    }
    let bytes = hex
        .chunks(2)
        .map(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok())
        .collect::<Option<Vec<u8>>>()?;
    String::from_utf8(bytes).ok().map(Some)
}

fn parse_line(line: &str) -> Option<Entry> {
    let mut f = line.split(' ');
    let state = match f.next()? {
        "pending" => State::Pending,
        "applied" => State::Applied,
        "reverted" => State::Reverted,
        _ => return None,
    };
    let entry = Entry {
        state,
        target: decode(f.next()?)??,
        original: decode(f.next()?)?,
        new: decode(f.next()?)?,
    };
    f.next().is_none().then_some(entry)
}

impl Journal {
    pub fn open(path: PathBuf) -> Result<Self> {
        let text = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == ErrorKind::NotFound => {
                return Ok(Self {
                    path,
                    entries: Vec::new(),
                });
            }
            Err(e) => return Err(e.into()),
        };
        let bad = || Error::Corrupt(format!("journal {}", path.display()));
        let mut lines = text.lines();
        if lines.next() != Some(HEADER) {
            return Err(bad());
        }
        let entries = lines
            .map(parse_line)
            .collect::<Option<_>>()
            .ok_or_else(bad)?;
        Ok(Self { path, entries })
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    fn save(&self) -> Result<()> {
        let mut text = format!("{HEADER}\n");
        for e in &self.entries {
            let state = match e.state {
                State::Pending => "pending",
                State::Applied => "applied",
                State::Reverted => "reverted",
            };
            text.push_str(&format!(
                "{state} {} {} {}\n",
                encode(Some(&e.target)),
                encode(e.original.as_deref()),
                encode(e.new.as_deref())
            ));
        }
        write_atomic(&self.path, text.as_bytes())
    }

    /// Records, writes and verifies. Returns the index used by [`Journal::revert`].
    pub fn apply(&mut self, setting: &mut dyn Setting, new: Option<&str>) -> Result<usize> {
        let target = setting.id();
        if self
            .entries
            .iter()
            .any(|e| e.target == target && e.state == State::Pending)
        {
            return Err(Error::Conflict(format!("{target} needs recovery first")));
        }
        let original = setting.read()?;
        self.entries.push(Entry {
            target,
            original: original.clone(),
            new: new.map(str::to_string),
            state: State::Pending,
        });
        let index = self.entries.len() - 1;
        if let Err(e) = self.save() {
            self.entries.pop();
            return Err(e);
        }
        let written = setting.write(new).and_then(|()| {
            if setting.read()?.as_deref() == new {
                Ok(())
            } else {
                Err(Error::System("value did not stick".into()))
            }
        });
        if let Err(cause) = written {
            // Only close the entry if the original is really back; else it stays pending.
            let _ = setting.write(original.as_deref());
            if setting.read().is_ok_and(|v| v == original) {
                self.entries[index].state = State::Reverted;
                self.save()?;
            }
            return Err(cause);
        }
        self.entries[index].state = State::Applied;
        self.save()?;
        Ok(index)
    }

    /// Restores one change. Refuses if someone else has changed the value since.
    pub fn revert(&mut self, index: usize, setting: &mut dyn Setting) -> Result<()> {
        let entry = self
            .entries
            .get(index)
            .ok_or_else(|| Error::Conflict("no such entry".into()))?
            .clone();
        if entry.target != setting.id() {
            return Err(Error::Conflict("entry belongs to another setting".into()));
        }
        if entry.state == State::Reverted {
            return Ok(());
        }
        let current = setting.read()?;
        if current != entry.original {
            if current != entry.new {
                return Err(Error::Conflict(format!(
                    "{} was changed elsewhere",
                    entry.target
                )));
            }
            setting.write(entry.original.as_deref())?;
            if setting.read()? != entry.original {
                return Err(Error::System("restore did not stick".into()));
            }
        }
        self.entries[index].state = State::Reverted;
        self.save()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsio::test_dir;

    #[derive(Default)]
    struct Fake {
        value: Option<String>,
        /// Number of writes that change the value and then report failure.
        fail: u32,
    }

    impl Setting for Fake {
        fn id(&self) -> String {
            "fake value".into()
        }
        fn read(&self) -> Result<Option<String>> {
            Ok(self.value.clone())
        }
        fn write(&mut self, v: Option<&str>) -> Result<()> {
            self.value = v.map(str::to_string);
            if self.fail > 0 {
                self.fail -= 1;
                return Err(Error::System("injected".into()));
            }
            Ok(())
        }
    }

    #[test]
    fn apply_reload_revert() {
        let path = test_dir("j1").join("journal");
        let mut s = Fake {
            value: Some("old\n value".into()),
            fail: 0,
        };
        let i = Journal::open(path.clone())
            .unwrap()
            .apply(&mut s, None)
            .unwrap();
        let mut j = Journal::open(path).unwrap();
        j.revert(i, &mut s).unwrap();
        assert_eq!(s.value.as_deref(), Some("old\n value"));
        assert_eq!(j.entries()[i].state, State::Reverted);
    }

    #[test]
    fn failed_write_is_rolled_back() {
        let mut j = Journal::open(test_dir("j2").join("journal")).unwrap();
        let mut s = Fake {
            value: Some("a".into()),
            fail: 1,
        };
        assert!(j.apply(&mut s, Some("b")).is_err());
        assert_eq!(s.value.as_deref(), Some("a"));
        assert_eq!(j.entries()[0].state, State::Reverted);
    }

    #[test]
    fn outside_change_is_not_overwritten() {
        let mut j = Journal::open(test_dir("j3").join("journal")).unwrap();
        let mut s = Fake::default();
        let i = j.apply(&mut s, Some("ours")).unwrap();
        s.value = Some("theirs".into());
        assert!(matches!(j.revert(i, &mut s), Err(Error::Conflict(_))));
        assert_eq!(s.value.as_deref(), Some("theirs"));
    }

    #[test]
    fn interrupted_change_recovers() {
        let path = test_dir("j4").join("journal");
        fs::write(
            &path,
            format!(
                "{HEADER}\npending {} {} {}\n",
                encode(Some("fake value")),
                encode(Some("a")),
                encode(Some("b"))
            ),
        )
        .unwrap();
        let mut j = Journal::open(path).unwrap();
        let mut s = Fake {
            value: Some("b".into()),
            fail: 0,
        };
        assert!(j.apply(&mut s, Some("c")).is_err());
        j.revert(0, &mut s).unwrap();
        assert_eq!(s.value.as_deref(), Some("a"));
    }

    #[test]
    fn damaged_journal_is_refused() {
        let path = test_dir("j5").join("journal");
        fs::write(&path, format!("{HEADER}\napplied +zz - -\n")).unwrap();
        assert!(matches!(Journal::open(path), Err(Error::Corrupt(_))));
    }
}
