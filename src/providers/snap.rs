//! Provider: installed snaps (`snap list`).

use anyhow::Result;

use super::{Detection, Provider, TokenSet};
use crate::context::Ctx;

pub struct Snap;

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
        let out = cx.run_ok(&["snap", "list"])?;
        for line in out.lines().skip(1) {
            if let Some(name) = line.split_whitespace().next() {
                set.add(name, ID);
            }
        }
        Ok(set)
    }
}
