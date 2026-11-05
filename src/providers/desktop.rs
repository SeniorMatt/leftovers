//! Provider: `.desktop` files from system, user, Flatpak and Snap application directories.
//! Tokens: file id, last part of a reverse-DNS id, `Exec` program, `Icon`, `StartupWMClass`.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;

use super::{Detection, Provider, TokenSet};
use crate::context::Ctx;
use crate::desktop_entry::{exec_command, parse, DesktopEntry};

pub struct Desktop;

const ID: &str = "desktop";

/// Directories that may hold `.desktop` files (existing or not).
pub fn application_dirs(cx: &Ctx) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = vec![
        "/usr/share/applications".into(),
        "/usr/local/share/applications".into(),
        cx.data_home.join("applications"),
        cx.data_home.join("flatpak/exports/share/applications"),
        "/var/lib/flatpak/exports/share/applications".into(),
        "/var/lib/snapd/desktop/applications".into(),
    ];
    if let Some(xdg) = std::env::var_os("XDG_DATA_DIRS") {
        dirs.extend(
            std::env::split_paths(&xdg)
                .filter(|p| p.is_absolute())
                .map(|p| p.join("applications")),
        );
    }
    let mut seen = std::collections::HashSet::new();
    dirs.retain(|d| seen.insert(d.clone()));
    dirs
}

/// Every parsed `.desktop` file (id = file stem) in the application directories.
pub fn entries(cx: &Ctx) -> Vec<(String, DesktopEntry)> {
    let mut out = Vec::new();
    for dir in application_dirs(cx) {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "desktop") {
                continue;
            }
            let Ok(text) = fs::read_to_string(&p) else {
                continue;
            };
            let id = p
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            out.push((id, parse(&text)));
        }
    }
    out
}

/// Add `id` and, for reverse-DNS ids, the last component.
pub fn add_id(set: &mut TokenSet, id: &str, provider: &'static str) {
    set.add(id, provider);
    if let Some((_, last)) = id.rsplit_once('.') {
        set.add(last, provider);
    }
}

fn stem_of(icon: &str) -> String {
    Path::new(icon)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

impl Provider for Desktop {
    fn id(&self) -> &'static str {
        ID
    }

    fn detect(&self, cx: &Ctx) -> Detection {
        let n = application_dirs(cx).iter().filter(|d| d.is_dir()).count();
        if n == 0 {
            Detection::Missing("no application directories found".into())
        } else {
            Detection::Found(format!("{n} application directories"))
        }
    }

    fn tokens(&self, cx: &Ctx) -> Result<TokenSet> {
        let mut set = TokenSet::default();
        for (id, e) in entries(cx) {
            add_id(&mut set, &id, ID);
            if let Some(cmd) = e.exec.as_deref().and_then(exec_command) {
                set.add(&cmd, ID);
            }
            if let Some(icon) = &e.icon {
                set.add(
                    &if icon.starts_with('/') {
                        stem_of(icon)
                    } else {
                        icon.clone()
                    },
                    ID,
                );
            }
            if let Some(c) = &e.wm_class {
                set.add(c, ID);
            }
        }
        Ok(set)
    }
}
