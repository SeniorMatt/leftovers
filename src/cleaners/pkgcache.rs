//! `pkgcache`: the pacman package cache. With `paccache` (pacman-contrib) it keeps two versions
//! and drops uninstalled packages; otherwise it only reports the size.

use std::path::PathBuf;

use anyhow::Result;

use super::{Cleaner, Detection};
use crate::context::Ctx;
use crate::fsutil::{parse_human_size, tree_info};
use crate::item::{Batch, Item, Report};

pub struct PkgCache;

/// Parse `... (disk space saved: 1.52 GiB)` from a `paccache -d` run; 0 when no candidates.
pub fn parse_saved(text: &str) -> u64 {
    text.lines()
        .find_map(|l| l.split("disk space saved:").nth(1))
        .map(|s| s.trim().trim_end_matches(')'))
        .and_then(parse_human_size)
        .unwrap_or(0)
}

/// `CacheDir` from pacman.conf (first one), default `/var/cache/pacman/pkg`.
fn cache_dir() -> PathBuf {
    std::fs::read_to_string("/etc/pacman.conf")
        .ok()
        .and_then(|t| {
            t.lines().find_map(|l| {
                let (k, v) = l.split_once('=')?;
                (k.trim() == "CacheDir")
                    .then(|| PathBuf::from(v.split_whitespace().next().unwrap_or("")))
            })
        })
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| "/var/cache/pacman/pkg".into())
}

impl Cleaner for PkgCache {
    fn id(&self) -> &'static str {
        "pkgcache"
    }

    fn description(&self) -> &'static str {
        "pacman package cache (paccache: keep 2 versions, drop uninstalled)"
    }

    fn detect(&self, cx: &Ctx) -> Detection {
        if !cx.has("pacman") {
            return Detection::Missing("pacman not found in PATH".into());
        }
        if cx.has("paccache") {
            Detection::Found("paccache available".into())
        } else {
            Detection::Found("paccache missing (report only)".into())
        }
    }

    fn scan(&self, cx: &Ctx) -> Result<Report> {
        let mut report = Report::default();
        if cx.has("paccache") {
            for (flags, label, real) in [
                ("-k2", "old versions (keep 2)", "-rk2"),
                ("-uk0", "uninstalled packages", "-ruk0"),
            ] {
                let out = cx.run(&["paccache", "-d", flags])?;
                let size = parse_saved(&out.stdout);
                if size > 0 {
                    report.items.push(Item::info(label, size, "reclaimable"));
                    report.batches.push(Batch {
                        argv: ["sudo", "paccache", real].map(String::from).to_vec(),
                        size,
                    });
                }
            }
        } else {
            let dir = cache_dir();
            if dir.is_dir() {
                let info = tree_info(&dir);
                report.items.push(Item::info(
                    dir.display().to_string(),
                    info.size,
                    "package cache",
                ));
            }
            report.notes.push(
                "install pacman-contrib to enable cleaning (pacman -S pacman-contrib)".into(),
            );
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_paccache_dry_run() {
        let t = "==> finished dry run: 12 candidates (disk space saved: 1.52 GiB)\n";
        assert_eq!(super::parse_saved(t), (1.52 * 1024f64.powi(3)) as u64);
        assert_eq!(
            super::parse_saved("==> no candidate packages found for pruning\n"),
            0
        );
    }
}
