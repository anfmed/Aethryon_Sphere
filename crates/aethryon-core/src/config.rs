//! `key=value` settings. A damaged file is kept aside and defaults are used.
use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use crate::{Error, Result, write_atomic};

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Config(BTreeMap<String, String>);

/// How [`Config::load`] obtained its result.
#[derive(Debug, PartialEq, Eq)]
pub enum Loaded {
    File,
    Missing,
    Recovered,
}

impl Config {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }

    pub fn set(&mut self, key: &str, value: &str) -> Result<()> {
        let bad_key = key.is_empty() || key.trim() != key || key.starts_with('#');
        if bad_key || key.contains(['=', '\n', '\r']) || value.contains(['\n', '\r']) {
            return Err(Error::Corrupt(format!("invalid setting {key:?}")));
        }
        self.0.insert(key.into(), value.into());
        Ok(())
    }

    fn parse(text: &str) -> Result<Self> {
        let mut config = Self::default();
        for line in text
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            let (key, value) = line
                .split_once('=')
                .ok_or_else(|| Error::Corrupt(format!("bad line {line:?}")))?;
            config.set(key, value)?;
        }
        Ok(config)
    }

    pub fn load(path: &Path) -> Result<(Self, Loaded)> {
        let bytes = match fs::read(path) {
            Ok(b) => b,
            Err(e) if e.kind() == ErrorKind::NotFound => {
                return Ok((Self::default(), Loaded::Missing));
            }
            Err(e) => return Err(e.into()),
        };
        match std::str::from_utf8(&bytes).ok().map(Self::parse) {
            Some(Ok(config)) => Ok((config, Loaded::File)),
            _ => {
                fs::rename(path, path.with_extension("corrupt"))?;
                Ok((Self::default(), Loaded::Recovered))
            }
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let text: String = self.0.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
        write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsio::test_dir;

    #[test]
    fn round_trip_and_missing() {
        let path = test_dir("cfg").join("a.conf");
        assert_eq!(Config::load(&path).unwrap().1, Loaded::Missing);
        let mut c = Config::default();
        c.set("theme", "dark=blue").unwrap();
        c.save(&path).unwrap();
        assert_eq!(Config::load(&path).unwrap(), (c, Loaded::File));
    }

    #[test]
    fn corrupt_file_is_kept_aside() {
        let path = test_dir("cfg-bad").join("a.conf");
        fs::write(&path, [0xff, 0x00]).unwrap();
        assert_eq!(Config::load(&path).unwrap().1, Loaded::Recovered);
        assert!(path.with_extension("corrupt").exists());
    }

    #[test]
    fn rejects_injection() {
        let mut c = Config::default();
        assert!(c.set("a=b", "x").is_err());
        assert!(c.set("a", "x\nb=y").is_err());
    }
}
