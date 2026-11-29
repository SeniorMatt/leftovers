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
use crate::item::Class;
use crate::item::{Action, Item};
use crate::providers::TokenSet;
use classify::{classify, Classification};

/// Paths other cleaners are responsible for, with the cleaner's id.
pub fn claimed(cx: &Ctx) -> Vec<(PathBuf, &'static str)> {
    crate::cleaners::all()
        .iter()
        .filter(|c| c.id() != "leftovers")
        .flat_map(|c| {
            let id = c.id();
            c.claims(cx).into_iter().map(move |p| (p, id))
        })
        .collect()
}

/// Classify one entry: first the path-level rules (handled by another cleaner, a git
/// repository = the user's own files), then the name rules of [`classify`].
pub fn classify_path(
    path: &Path,
    tokens: &TokenSet,
    claimed: &[(PathBuf, &'static str)],
) -> Classification {
    if let Some((_, id)) = claimed.iter().find(|(c, _)| c.starts_with(path)) {
        return Classification {
            class: Class::InUse,
            reason: format!("handled by the {id} cleaner"),
        };
    }
    if fs::symlink_metadata(path.join(".git")).is_ok() {
        return Classification {
            class: Class::InUse,
            reason: "git repository (your own files)".into(),
        };
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    classify(&name, tokens)
}

/// Build the report item for one top-level entry.
pub fn item_for(
    cx: &Ctx,
    tokens: &TokenSet,
    claimed: &[(PathBuf, &'static str)],
    path: &Path,
    in_home_root: bool,
) -> Item {
    let info = fsutil::tree_info(path);
    let age = info.age_days();
    let c = classify_path(path, tokens, claimed);
    let kept = fsutil::kept_by(cx, path).is_some();
    let action = if kept {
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
    let claimed = claimed(cx);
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
            items.push(item_for(cx, tokens, &claimed, &e.path(), false));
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
                    items.push(item_for(cx, tokens, &claimed, &p, true));
                }
            }
        }
    }
    items
}
