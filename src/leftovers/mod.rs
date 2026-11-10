//! Leftover detection: top-level entries in the XDG directories (and optionally `$HOME`
//! dotfiles) that no installed software accounts for. Used by the `leftovers` cleaner and
//! by `leftovers explain`.
//!
//! Age choice: an entry's age is the days since the NEWEST mtime among the entry itself and all
//! of its descendants (symlinks not followed). A directory whose contents were touched recently
//! is therefore never "old", even when the directory inode itself has not changed.

pub mod classify;
pub mod normalize;

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::context::Ctx;
use crate::fsutil;
use crate::item::{Action, Item};
use crate::providers::TokenSet;
use classify::classify;

/// Build the report item for one top-level entry.
pub fn item_for(cx: &Ctx, tokens: &TokenSet, path: &Path, in_home_root: bool) -> Item {
    let info = fsutil::tree_info(path);
    let age = info.age_days();
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let c = classify(&name, age, tokens, cx.config.age_days);
    let kept = fsutil::kept_by(cx, path).is_some();
    let action = if kept || (in_home_root && !cx.clean_home) {
        Action::ReportOnly
    } else {
        Action::Trash
    };
    let mut item = Item::path(path.to_path_buf(), info.size, c.class, c.reason, action);
    item.age_days = age;
    item.kept = kept;
    item.manual_only = in_home_root;
    item
}

/// Scan every base directory (and `$HOME` dotfiles when enabled).
pub fn scan(cx: &Ctx, tokens: &TokenSet) -> Vec<Item> {
    let mut items = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let bases = [
        &cx.config_home,
        &cx.data_home,
        &cx.state_home,
        &cx.cache_home,
    ];
    for base in bases {
        if !seen.insert(base.clone()) {
            continue;
        }
        let Ok(rd) = fs::read_dir(base) else { continue };
        for e in rd.flatten() {
            items.push(item_for(cx, tokens, &e.path(), false));
        }
    }
    if cx.scan_home {
        let skip: Vec<PathBuf> = cx
            .protected_dirs()
            .into_iter()
            .chain([cx.home.join(".var")])
            .collect();
        if let Ok(rd) = fs::read_dir(&cx.home) {
            for e in rd.flatten() {
                let p = e.path();
                let dot = e.file_name().to_string_lossy().starts_with('.');
                if dot && !skip.contains(&p) {
                    items.push(item_for(cx, tokens, &p, true));
                }
            }
        }
    }
    items
}
