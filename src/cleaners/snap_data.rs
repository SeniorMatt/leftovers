//! `snap-data`: `~/snap/<name>` folders of snaps that are no longer installed.
//! Same idea as `flatpak-data`. Without snapd every folder there is left over.

use std::collections::HashSet;
use std::fs;

use anyhow::Result;

use super::{Action, Cleaner, Detection, Mode};
use crate::context::Ctx;
use crate::fsutil::{kept_by, tree_info};
use crate::item::{Class, Item, Report};
use crate::providers::snap::installed_snaps;

pub struct SnapData;

impl Cleaner for SnapData {
    fn id(&self) -> &'static str {
        "snap-data"
    }

    fn description(&self) -> &'static str {
        "~/snap data of snaps that are no longer installed"
    }

    fn mode(&self) -> Mode {
        Mode::Select
    }

    fn detect(&self, cx: &Ctx) -> Detection {
        if cx.home.join("snap").is_dir() {
            Detection::Found("~/snap exists".into())
        } else {
            Detection::Missing("~/snap does not exist".into())
        }
    }

    fn scan(&self, cx: &Ctx) -> Result<Report> {
        let mut report = Report::default();
        let (installed, reason): (HashSet<String>, &str) = if cx.has("snap") {
            (
                installed_snaps(cx)?.into_iter().collect(),
                "snap not installed",
            )
        } else {
            (HashSet::new(), "snapd is not installed")
        };
        for e in fs::read_dir(cx.home.join("snap"))?.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if installed.contains(&name) || !e.path().is_dir() {
                continue;
            }
            let path = e.path();
            let info = tree_info(&path);
            let kept = kept_by(cx, &path).is_some();
            let action = if kept {
                Action::ReportOnly
            } else {
                Action::Trash
            };
            let mut item = Item::path(path, info.size, Class::Likely, reason, action);
            item.age_days = info.age_days();
            item.kept = kept;
            report.items.push(item);
        }
        Ok(report)
    }
}
