//! User configuration: `$XDG_CONFIG_HOME/leftovers/config.toml`.
//!
//! ```toml
//! age_days = 90
//! journal_size = "500M"
//! keep = ["/home/me/.config/precious"]
//! ```
//! A missing file means defaults. The file is rewritten (without comments) only by `leftovers ignore`.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

/// Parsed configuration.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Config {
    /// Entries modified within this many days are "unsure" at best.
    pub age_days: u64,
    /// Target size for `journalctl --vacuum-size`.
    pub journal_size: String,
    /// Paths (and everything below them) leftovers must never touch.
    pub keep: Vec<PathBuf>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            age_days: 90,
            journal_size: "500M".into(),
            keep: Vec::new(),
        }
    }
}

impl Config {
    /// Load from `path`; a missing file yields defaults.
    pub fn load(path: &Path) -> Result<Config> {
        let text = match fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Config::default()),
            Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
        };
        let cfg: Config =
            toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
        validate_journal_size(&cfg.journal_size)?;
        Ok(cfg)
    }

    /// Write the configuration to `path`, creating parent directories.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        }
        let text = toml::to_string_pretty(self).context("serializing config")?;
        fs::write(path, text).with_context(|| format!("writing {}", path.display()))
    }

    /// Add `path` to the keep list. Returns false if it was already there.
    pub fn add_keep(&mut self, path: PathBuf) -> bool {
        if self.keep.contains(&path) {
            return false;
        }
        self.keep.push(path);
        true
    }
}

/// Accept only `<digits>[K|M|G|T]` so the value is safe as a `--vacuum-size=` argument.
pub fn validate_journal_size(s: &str) -> Result<()> {
    let digits = s.trim_end_matches(['K', 'M', 'G', 'T']);
    if digits.is_empty()
        || !digits.chars().all(|c| c.is_ascii_digit())
        || s.len() - digits.len() > 1
    {
        bail!("invalid journal size {s:?} (expected e.g. 500M or 2G)");
    }
    Ok(())
}

/// Make `path` absolute, canonical when it exists, lexically absolute otherwise.
pub fn absolutize(path: &Path) -> Result<PathBuf> {
    if let Ok(c) = path.canonicalize() {
        return Ok(c);
    }
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .context("getting current directory")?
            .join(path)
    };
    // Resolve `.` and `..` lexically.
    let mut out = PathBuf::new();
    for comp in abs.components() {
        match comp {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            c => out.push(c.as_os_str()),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_when_missing() {
        let d = tempfile::tempdir().unwrap();
        let c = Config::load(&d.path().join("nope.toml")).unwrap();
        assert_eq!(c, Config::default());
    }

    #[test]
    fn partial_file_and_roundtrip() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("v/config.toml");
        let mut c = Config::default();
        assert!(c.add_keep("/x/y".into()));
        assert!(!c.add_keep("/x/y".into()));
        c.save(&p).unwrap();
        assert_eq!(Config::load(&p).unwrap(), c);
        fs::write(&p, "age_days = 7\n").unwrap();
        let c = Config::load(&p).unwrap();
        assert_eq!(c.age_days, 7);
        assert_eq!(c.journal_size, "500M");
    }

    #[test]
    fn journal_size_validation() {
        assert!(validate_journal_size("500M").is_ok());
        assert!(validate_journal_size("2G").is_ok());
        assert!(validate_journal_size("--rm").is_err());
        assert!(validate_journal_size("M").is_err());
        assert!(validate_journal_size("5MM").is_err());
    }
}
