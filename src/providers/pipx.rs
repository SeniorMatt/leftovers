//! Provider: pipx-installed applications (`pipx list --short`).

use anyhow::Result;

use super::{Detection, Provider, TokenSet};
use crate::context::Ctx;

pub struct Pipx;

const ID: &str = "pipx";

impl Provider for Pipx {
    fn id(&self) -> &'static str {
        ID
    }

    fn detect(&self, cx: &Ctx) -> Detection {
        match cx.which("pipx") {
            Some(p) => Detection::Found(format!("pipx at {}", p.display())),
            None => Detection::Missing("pipx not found in PATH".into()),
        }
    }

    fn tokens(&self, cx: &Ctx) -> Result<TokenSet> {
        let mut set = TokenSet::default();
        for line in cx.run_ok(&["pipx", "list", "--short"])?.lines() {
            if let Some(name) = line.split_whitespace().next() {
                set.add(name, ID);
            }
        }
        Ok(set)
    }
}
