//! Provider: AppImages, from `~/Applications` and from `.desktop` entries whose `Exec`
//! points to an `*.AppImage` file.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;

use super::{desktop, Detection, Provider, TokenSet};
use crate::context::Ctx;

pub struct AppImage;

const ID: &str = "appimage";

fn is_appimage(name: &str) -> bool {
    name.to_lowercase().ends_with(".appimage")
}

/// Add the file stem and its leading word ("Foo-1.2-x86_64" gives "foo-1.2-x86_64" and "foo").
fn add_name(set: &mut TokenSet, file_name: &str) {
    let stem = file_name
        .get(..file_name.len() - ".appimage".len())
        .unwrap_or(file_name);
    set.add(stem, ID);
    if let Some(first) = stem.split(['-', '_', ' ']).next() {
        set.add(first, ID);
    }
}

fn applications_dir(cx: &Ctx) -> PathBuf {
    cx.home.join("Applications")
}

impl Provider for AppImage {
    fn id(&self) -> &'static str {
        ID
    }

    fn detect(&self, cx: &Ctx) -> Detection {
        if applications_dir(cx).is_dir() {
            return Detection::Found("~/Applications exists".into());
        }
        let n = desktop::entries(cx)
            .iter()
            .filter(|(_, e)| {
                e.exec
                    .as_deref()
                    .is_some_and(|x| x.to_lowercase().contains(".appimage"))
            })
            .count();
        if n > 0 {
            Detection::Found(format!("{n} desktop entries launching AppImages"))
        } else {
            Detection::Missing("no ~/Applications and no AppImage desktop entries".into())
        }
    }

    fn tokens(&self, cx: &Ctx) -> Result<TokenSet> {
        let mut set = TokenSet::default();
        if let Ok(rd) = fs::read_dir(applications_dir(cx)) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if is_appimage(&name) {
                    add_name(&mut set, &name);
                }
            }
        }
        for (_, e) in desktop::entries(cx) {
            let Some(exec) = e.exec else { continue };
            if let Some(tok) = exec
                .split_whitespace()
                .find(|t| is_appimage(t.trim_matches('"')))
            {
                let file = Path::new(tok.trim_matches('"'))
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned());
                if let Some(f) = file {
                    add_name(&mut set, &f);
                }
            }
        }
        Ok(set)
    }
}
