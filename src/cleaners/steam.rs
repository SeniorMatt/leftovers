//! `steam`: shader caches and Proton prefixes (`compatdata`) of games that are not installed
//! in any Steam library (native or Flatpak Steam, any number of library folders).

use std::fs;

use anyhow::Result;

use super::{Action, Cleaner, Detection, Mode};
use crate::context::Ctx;
use crate::fsutil::{kept_by, tree_info};
use crate::item::{Class, Item, Report};
use crate::steam;

pub struct Steam;

impl Cleaner for Steam {
    fn id(&self) -> &'static str {
        "steam"
    }

    fn description(&self) -> &'static str {
        "shader caches and Proton prefixes of games no longer installed"
    }

    fn mode(&self) -> Mode {
        Mode::Select
    }

    fn detect(&self, cx: &Ctx) -> Detection {
        let r = steam::roots(cx);
        if r.is_empty() {
            Detection::Missing("no Steam installation found".into())
        } else {
            Detection::Found(format!("{} Steam root(s)", r.len()))
        }
    }

    fn scan(&self, cx: &Ctx) -> Result<Report> {
        let mut report = Report::default();
        let roots = steam::roots(cx);
        let (libs, complete) = steam::libraries(cx, &roots, &mut report.notes);
        let installed = steam::installed_ids(&libs);
        let home = cx.home.canonicalize().unwrap_or_else(|_| cx.home.clone());
        for lib in &libs {
            for sub in ["shadercache", "compatdata"] {
                let Ok(rd) = fs::read_dir(lib.join("steamapps").join(sub)) else {
                    continue;
                };
                for e in rd.flatten() {
                    let id = e.file_name().to_string_lossy().into_owned();
                    if id == "0"
                        || id.is_empty()
                        || !id.chars().all(|c| c.is_ascii_digit())
                        || installed.contains(&id)
                    {
                        continue;
                    }
                    let path = e.path();
                    if !path.is_dir() {
                        continue;
                    }
                    let info = tree_info(&path);
                    let kept = kept_by(cx, &path).is_some();
                    let inside = path.starts_with(&home);
                    let (class, why) = if complete {
                        (
                            Class::Likely,
                            format!("{sub}: app {id} not installed in any library"),
                        )
                    } else {
                        (
                            Class::Unsure,
                            format!(
                                "{sub}: app {id} not found, but some libraries are unavailable"
                            ),
                        )
                    };
                    let (action, reason) = if kept || inside {
                        (
                            if kept {
                                Action::ReportOnly
                            } else {
                                Action::Trash
                            },
                            why,
                        )
                    } else {
                        (
                            Action::ReportOnly,
                            format!("{why} (outside $HOME, report only)"),
                        )
                    };
                    let mut item = Item::path(path, info.size, class, reason, action);
                    item.age_days = info.age_days();
                    item.kept = kept;
                    report.items.push(item);
                }
            }
        }
        Ok(report)
    }
}
