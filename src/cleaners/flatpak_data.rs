//! `flatpak-data`: `~/.var/app/<id>` folders of Flatpak apps that are no longer installed.

use std::collections::HashSet;
use std::fs;

use anyhow::Result;

use super::{Action, Cleaner, Detection, Mode};
use crate::context::Ctx;
use crate::fsutil::{kept_by, tree_info};
use crate::item::{Class, Item, Report};
use crate::providers::flatpak::installed_apps;

pub struct FlatpakData;

impl Cleaner for FlatpakData {
    fn id(&self) -> &'static str {
        "flatpak-data"
    }

    fn description(&self) -> &'static str {
        "~/.var/app data of Flatpak apps that are no longer installed"
    }

    fn mode(&self) -> Mode {
        Mode::Select
    }

    fn detect(&self, cx: &Ctx) -> Detection {
        if cx.home.join(".var/app").is_dir() {
            Detection::Found("~/.var/app exists".into())
        } else {
            Detection::Missing("~/.var/app does not exist".into())
        }
    }

    fn scan(&self, cx: &Ctx) -> Result<Report> {
        let mut report = Report::default();
        let installed: HashSet<String> = if cx.has("flatpak") {
            installed_apps(cx)?.into_iter().collect()
        } else {
            HashSet::new()
        };
        for e in fs::read_dir(cx.home.join(".var/app"))?.flatten() {
            let id = e.file_name().to_string_lossy().into_owned();
            if installed.contains(&id) {
                continue;
            }
            let path = e.path();
            let info = tree_info(&path);
            let kept = kept_by(cx, &path).is_some();
            let mut item = Item::path(
                path,
                info.size,
                Class::Likely,
                "app not installed",
                if kept {
                    Action::ReportOnly
                } else {
                    Action::Trash
                },
            );
            item.age_days = info.age_days();
            item.kept = kept;
            report.items.push(item);
        }
        Ok(report)
    }
}
