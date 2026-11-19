//! Provider: system-wide defaults in `$XDG_CONFIG_DIRS` (default `/etc/xdg`).
//!
//! When the system ships a default called `kdeglobals` or `foo.conf` in `/etc/xdg`, a user copy
//! of the same name in `~/.config` is that software's settings, whatever package it came from.

use std::fs;
use std::path::PathBuf;

use anyhow::Result;

use super::{Detection, Provider, TokenSet};
use crate::context::Ctx;

pub struct XdgSystem;

const ID: &str = "xdg-system";

fn config_dirs() -> Vec<PathBuf> {
    let dirs = std::env::var("XDG_CONFIG_DIRS")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/etc/xdg".into());
    dirs.split(':')
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .filter(|d| d.is_dir())
        .collect()
}

impl Provider for XdgSystem {
    fn id(&self) -> &'static str {
        ID
    }

    fn detect(&self, _cx: &Ctx) -> Detection {
        let dirs = config_dirs();
        if dirs.is_empty() {
            Detection::Missing("no $XDG_CONFIG_DIRS directory exists".into())
        } else {
            let shown: Vec<String> = dirs.iter().map(|d| d.display().to_string()).collect();
            Detection::Found(shown.join(", "))
        }
    }

    fn tokens(&self, _cx: &Ctx) -> Result<TokenSet> {
        let mut set = TokenSet::default();
        for dir in config_dirs() {
            let Ok(rd) = fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                set.add(&e.file_name().to_string_lossy(), ID);
            }
        }
        Ok(set)
    }
}
