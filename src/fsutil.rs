//! Filesystem helpers and the safety rules every destructive action must pass.
//!
//! * Symlinks are never followed: sizes use `symlink_metadata`, walks do not descend into links,
//!   and a symlink is trashed/deleted itself (never its target).
//! * Only canonical paths strictly below `$HOME` may be removed, never `$HOME` or an XDG base
//!   directory itself.
//! * Anything on (or containing, or below) the keep list is refused.

use std::fmt;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result};

use crate::context::Ctx;

/// Walk limit so a pathological tree cannot hang a scan.
const MAX_ENTRIES: usize = 500_000;

/// Size and newest modification time of a path and its descendants.
#[derive(Clone, Copy, Debug, Default)]
pub struct TreeInfo {
    /// Disk usage in bytes (allocated blocks).
    pub size: u64,
    /// Newest mtime among the entry and all descendants.
    pub newest: Option<SystemTime>,
}

impl TreeInfo {
    /// Age in whole days of the newest modification (None if unknown).
    pub fn age_days(&self) -> Option<u64> {
        let t = self.newest?;
        let d = SystemTime::now()
            .duration_since(t)
            .unwrap_or(Duration::ZERO);
        Some(d.as_secs() / 86_400)
    }
}

/// Walk `path` without following symlinks, summing disk usage and tracking the newest mtime.
/// Unreadable parts are skipped silently; the walk stops after [`MAX_ENTRIES`] entries.
pub fn tree_info(path: &Path) -> TreeInfo {
    let mut info = TreeInfo::default();
    let mut stack = vec![path.to_path_buf()];
    let mut seen = 0usize;
    while let Some(p) = stack.pop() {
        let Ok(md) = fs::symlink_metadata(&p) else {
            continue;
        };
        seen += 1;
        info.size += md.blocks() * 512;
        if let Ok(m) = md.modified() {
            if info.newest.is_none_or(|n| m > n) {
                info.newest = Some(m);
            }
        }
        if md.file_type().is_dir() {
            if let Ok(rd) = fs::read_dir(&p) {
                stack.extend(rd.flatten().map(|e| e.path()));
            }
        }
        if seen >= MAX_ENTRIES {
            break;
        }
    }
    info
}

/// Parse sizes such as `1.5 MiB`, `500M`, `12B`, `1.2GB`.
/// `KiB/K/M/G/T` are binary, `kB/MB/GB/TB` are decimal.
pub fn parse_human_size(s: &str) -> Option<u64> {
    let s = s.trim();
    let end = s
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(s.len());
    let num: f64 = s[..end].parse().ok()?;
    let mult: f64 = match s[end..].trim() {
        "" | "B" => 1.0,
        "K" | "KiB" | "k" => 1024.0,
        "M" | "MiB" => 1024.0 * 1024.0,
        "G" | "GiB" => 1024f64.powi(3),
        "T" | "TiB" => 1024f64.powi(4),
        "kB" | "KB" => 1e3,
        "MB" => 1e6,
        "GB" => 1e9,
        "TB" => 1e12,
        _ => return None,
    };
    Some((num * mult) as u64)
}

/// Format bytes for humans (binary units).
pub fn human(bytes: u64) -> String {
    humansize::format_size(bytes, humansize::BINARY)
}

/// Why a path may not be removed.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    NotAbsolute,
    Unresolvable(String),
    OutsideHome,
    Protected,
    Kept(PathBuf),
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::NotAbsolute => write!(f, "path is not absolute"),
            Refusal::Unresolvable(e) => write!(f, "cannot resolve path: {e}"),
            Refusal::OutsideHome => write!(f, "not strictly inside $HOME"),
            Refusal::Protected => write!(f, "$HOME or an XDG base directory"),
            Refusal::Kept(k) => write!(f, "on the keep list ({})", k.display()),
        }
    }
}

/// Expand a leading `~/` and make keep-list entries comparable with canonical paths.
fn keep_entries(cx: &Ctx) -> Vec<PathBuf> {
    cx.config
        .keep
        .iter()
        .map(|k| {
            let k = match k.strip_prefix("~") {
                Ok(rest) => cx.home.join(rest),
                Err(_) => k.clone(),
            };
            k.canonicalize().unwrap_or(k)
        })
        .collect()
}

/// Canonical location of `path` with the final component left unresolved (so a symlink stays
/// the symlink and is never replaced by its target).
pub fn canonical_entry(path: &Path) -> Result<PathBuf, Refusal> {
    if !path.is_absolute() {
        return Err(Refusal::NotAbsolute);
    }
    let name = path
        .file_name()
        .ok_or_else(|| Refusal::Unresolvable("no file name".into()))?;
    let parent = path
        .parent()
        .ok_or_else(|| Refusal::Unresolvable("no parent".into()))?;
    let parent = parent
        .canonicalize()
        .map_err(|e| Refusal::Unresolvable(e.to_string()))?;
    Ok(parent.join(name))
}

/// The keep-list entry covering `path`, if any (the path itself, a parent of it, or a child of it).
pub fn kept_by(cx: &Ctx, path: &Path) -> Option<PathBuf> {
    let cand = canonical_entry(path).unwrap_or_else(|_| path.to_path_buf());
    keep_entries(cx)
        .into_iter()
        .find(|k| cand.starts_with(k) || k.starts_with(&cand))
}

/// Check `path` against all safety rules; returns the canonical entry path to act on.
pub fn removable_path(cx: &Ctx, path: &Path) -> Result<PathBuf, Refusal> {
    let cand = canonical_entry(path)?;
    fs::symlink_metadata(&cand).map_err(|e| Refusal::Unresolvable(e.to_string()))?;
    let home = cx
        .home
        .canonicalize()
        .map_err(|e| Refusal::Unresolvable(e.to_string()))?;
    if cand == home {
        return Err(Refusal::Protected);
    }
    if !cand.starts_with(&home) {
        return Err(Refusal::OutsideHome);
    }
    for p in cx.protected_dirs() {
        if p.canonicalize().is_ok_and(|c| c == cand) || p == cand {
            return Err(Refusal::Protected);
        }
    }
    if let Some(k) = kept_by(cx, &cand) {
        return Err(Refusal::Kept(k));
    }
    Ok(cand)
}

/// Move to the freedesktop trash (a symlink is trashed itself).
pub fn trash_path(path: &Path) -> Result<()> {
    trash::delete(path).with_context(|| format!("trashing {}", path.display()))
}

/// Permanently delete a file, symlink or directory tree (never following links).
pub fn delete_path(path: &Path) -> Result<()> {
    let md = fs::symlink_metadata(path).with_context(|| format!("stat {}", path.display()))?;
    if md.file_type().is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
    .with_context(|| format!("deleting {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn setup() -> (tempfile::TempDir, Ctx) {
        let d = tempfile::tempdir().unwrap();
        let home = d.path().canonicalize().unwrap();
        fs::create_dir_all(home.join(".config/app")).unwrap();
        fs::create_dir_all(home.join(".cache")).unwrap();
        (d, Ctx::with_home(home))
    }

    #[test]
    fn parses_sizes() {
        assert_eq!(parse_human_size("1.5 MiB"), Some(1_572_864));
        assert_eq!(parse_human_size("500M"), Some(524_288_000));
        assert_eq!(parse_human_size("12B"), Some(12));
        assert_eq!(parse_human_size("1.2GB"), Some(1_200_000_000));
        assert_eq!(parse_human_size("x"), None);
    }

    #[test]
    fn allows_entries_inside_home() {
        let (_d, cx) = setup();
        let p = cx.home.join(".config/app");
        assert_eq!(removable_path(&cx, &p).unwrap(), p);
    }

    #[test]
    fn refuses_home_xdg_and_outside() {
        let (_d, cx) = setup();
        assert_eq!(
            removable_path(&cx, &cx.home.clone()),
            Err(Refusal::Protected)
        );
        assert_eq!(
            removable_path(&cx, &cx.home.join(".config")),
            Err(Refusal::Protected)
        );
        assert_eq!(
            removable_path(&cx, &cx.home.join(".cache")),
            Err(Refusal::Protected)
        );
        assert_eq!(
            removable_path(&cx, Path::new("/usr")),
            Err(Refusal::OutsideHome)
        );
        assert!(removable_path(&cx, Path::new("relative")).is_err());
    }

    #[test]
    fn symlink_is_not_followed() {
        let (_d, cx) = setup();
        let link = cx.home.join(".config/link");
        symlink("/usr", &link).unwrap();
        // The link itself is acceptable; its target is never considered.
        assert_eq!(removable_path(&cx, &link).unwrap(), link);
        assert!(tree_info(&link).size < 1_000_000);
        delete_path(&link).unwrap();
        assert!(Path::new("/usr").exists());
    }

    #[test]
    fn keep_list_covers_path_children_and_parents() {
        let (_d, mut cx) = setup();
        fs::create_dir_all(cx.home.join(".config/app/sub")).unwrap();
        cx.config.keep.push(cx.home.join(".config/app/sub"));
        assert!(matches!(
            removable_path(&cx, &cx.home.join(".config/app")),
            Err(Refusal::Kept(_))
        ));
        assert!(matches!(
            removable_path(&cx, &cx.home.join(".config/app/sub")),
            Err(Refusal::Kept(_))
        ));
        assert!(kept_by(&cx, &cx.home.join(".cache")).is_none());
    }
}
