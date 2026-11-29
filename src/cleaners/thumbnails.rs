//! `thumbnails`: the freedesktop thumbnail cache. Regenerable, deleted permanently.

use anyhow::Result;

use super::{Action, Cleaner, Detection};
use crate::context::Ctx;
use crate::fsutil::tree_info;
use crate::item::{Class, Item, Report};

pub struct Thumbnails;

impl Cleaner for Thumbnails {
    fn id(&self) -> &'static str {
        "thumbnails"
    }

    fn description(&self) -> &'static str {
        "thumbnail cache (~/.cache/thumbnails)"
    }

    fn detect(&self, cx: &Ctx) -> Detection {
        let p = cx.cache_home.join("thumbnails");
        if p.is_dir() {
            Detection::Found(format!("{} exists", p.display()))
        } else {
            Detection::Missing("no thumbnail cache".into())
        }
    }

    fn claims(&self, cx: &Ctx) -> Vec<std::path::PathBuf> {
        vec![
            cx.cache_home.join("thumbnails"),
            cx.home.join(".thumbnails"),
        ]
    }

    fn scan(&self, cx: &Ctx) -> Result<Report> {
        let mut report = Report::default();
        for p in [
            cx.cache_home.join("thumbnails"),
            cx.home.join(".thumbnails"),
        ] {
            if p.is_dir() {
                let info = tree_info(&p);
                let mut item = Item::path(
                    p,
                    info.size,
                    Class::Likely,
                    "regenerable cache",
                    Action::Delete,
                );
                item.age_days = info.age_days();
                report.items.push(item);
            }
        }
        Ok(report)
    }
}
