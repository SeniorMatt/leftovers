//! `aur`: build/clone caches of every installed AUR helper. Regenerable, deleted permanently.

use std::path::PathBuf;

use anyhow::Result;

use super::{Action, Cleaner, Detection};
use crate::context::Ctx;
use crate::fsutil::tree_info;
use crate::item::{Class, Item, Report};

pub struct Aur;

/// Known helpers: (name, binary, cache directories relative to `$XDG_CACHE_HOME` or absolute).
const HELPERS: &[(&str, &str, &[&str])] = &[
    ("paru", "paru", &["paru/clone"]),
    ("yay", "yay", &["yay"]),
    ("pikaur", "pikaur", &["pikaur/build", "pikaur/pkg"]),
    ("trizen", "trizen", &["trizen"]),
    ("aura", "aura", &["aura", "/var/cache/aura"]),
    ("pacaur", "pacaur", &["pacaur"]),
];

fn dirs_of(cx: &Ctx, dirs: &[&str]) -> Vec<PathBuf> {
    dirs.iter()
        .map(|d| {
            if d.starts_with('/') {
                PathBuf::from(d)
            } else {
                cx.cache_home.join(d)
            }
        })
        .filter(|p| p.is_dir())
        .collect()
}

impl Cleaner for Aur {
    fn id(&self) -> &'static str {
        "aur"
    }

    fn description(&self) -> &'static str {
        "AUR helper build caches (paru, yay, pikaur, trizen, aura, pacaur)"
    }

    fn claims(&self, cx: &Ctx) -> Vec<PathBuf> {
        HELPERS
            .iter()
            .flat_map(|(_, _, dirs)| dirs_of(cx, dirs))
            .collect()
    }

    fn detect(&self, cx: &Ctx) -> Detection {
        let found: Vec<&str> = HELPERS
            .iter()
            .filter(|(_, bin, dirs)| cx.has(bin) || !dirs_of(cx, dirs).is_empty())
            .map(|(n, ..)| *n)
            .collect();
        if found.is_empty() {
            Detection::Missing("no AUR helper binary or cache found".into())
        } else {
            Detection::Found(found.join(", "))
        }
    }

    fn scan(&self, cx: &Ctx) -> Result<Report> {
        let mut report = Report::default();
        for (name, _, dirs) in HELPERS {
            for dir in dirs_of(cx, dirs) {
                let info = tree_info(&dir);
                let inside_home = dir.starts_with(&cx.home);
                let (action, reason) = if inside_home {
                    (Action::Delete, format!("{name} build cache"))
                } else {
                    (
                        Action::ReportOnly,
                        format!("{name} cache outside $HOME (clean manually)"),
                    )
                };
                let mut item = Item::path(dir, info.size, Class::Likely, reason, action);
                item.age_days = info.age_days();
                report.items.push(item);
            }
        }
        Ok(report)
    }
}
