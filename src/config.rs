//! the keep list: `~/.config/leftovers/keep`, one path per line, `#` for comments

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// target for `journalctl --vacuum-size`
    pub journal_size: String,
    /// never touched, nor anything below them
    pub keep: Vec<PathBuf>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            journal_size: "500M".into(),
            keep: Vec::new(),
        }
    }
}

impl Config {
    pub fn load(path: &Path, home: &Path) -> Result<Config> {
        let text = match fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Config::default()),
            Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
        };
        let keep = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(|l| match l.strip_prefix("~/") {
                Some(rest) => home.join(rest),
                None => PathBuf::from(l),
            })
            .collect();
        Ok(Config {
            keep,
            ..Config::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_file() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("keep");
        assert_eq!(Config::load(&p, d.path()).unwrap(), Config::default());
        fs::write(&p, "# mine\n~/.config/precious\n\n/opt/x\n").unwrap();
        let c = Config::load(&p, Path::new("/home/me")).unwrap();
        assert_eq!(
            c.keep,
            [
                PathBuf::from("/home/me/.config/precious"),
                PathBuf::from("/opt/x")
            ]
        );
    }
}
