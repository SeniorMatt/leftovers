//! Provider: installed Flatpak applications (user and system), with their last id component.

use anyhow::Result;

use super::desktop::add_id;
use super::{Detection, Provider, TokenSet};
use crate::context::Ctx;

pub struct Flatpak;

const ID: &str = "flatpak";

/// Application ids installed in the user and system installations.
pub fn installed_apps(cx: &Ctx) -> Result<Vec<String>> {
    let mut ids = Vec::new();
    for scope in ["--user", "--system"] {
        let out = cx.run_ok(&["flatpak", "list", "--app", scope, "--columns=application"])?;
        ids.extend(
            out.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && *l != "Application ID")
                .map(String::from),
        );
    }
    Ok(ids)
}

impl Provider for Flatpak {
    fn id(&self) -> &'static str {
        ID
    }

    fn detect(&self, cx: &Ctx) -> Detection {
        match cx.which("flatpak") {
            Some(p) => Detection::Found(format!("flatpak at {}", p.display())),
            None => Detection::Missing("flatpak not found in PATH".into()),
        }
    }

    fn tokens(&self, cx: &Ctx) -> Result<TokenSet> {
        let mut set = TokenSet::default();
        for id in installed_apps(cx)? {
            add_id(&mut set, &id, ID);
        }
        Ok(set)
    }
}
