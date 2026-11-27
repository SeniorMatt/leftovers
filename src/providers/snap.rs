//! Provider: installed snaps (`snap list`).

use anyhow::Result;

use super::{Detection, Provider, TokenSet};
use crate::context::Ctx;

pub struct Snap;

/// Names of all installed snaps (`snap list`).
pub fn installed_snaps(cx: &Ctx) -> Result<Vec<String>> {
    let out = cx.run_ok(&["snap", "list"])?;
    Ok(out
        .lines()
        .skip(1)
        .filter_map(|l| l.split_whitespace().next())
        .map(String::from)
        .collect())
}

const ID: &str = "snap";

impl Provider for Snap {
    fn id(&self) -> &'static str {
        ID
    }

    fn detect(&self, cx: &Ctx) -> Detection {
        match cx.which("snap") {
            Some(p) => Detection::Found(format!("snap at {}", p.display())),
            None => Detection::Missing("snap not found in PATH".into()),
        }
    }

    fn tokens(&self, cx: &Ctx) -> Result<TokenSet> {
        let mut set = TokenSet::default();
        for name in installed_snaps(cx)? {
            set.add(&name, ID);
        }
        Ok(set)
    }
}
