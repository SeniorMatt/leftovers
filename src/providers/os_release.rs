//! Provider: the running distribution itself (`ID` in `/etc/os-release`).
//!
//! Distributions keep their own tools' files under their name (`~/.config/CachyOS`,
//! `~/.cache/manjaro`), whatever package each tool came from.

use std::fs;

use anyhow::Result;

use super::{Detection, Provider, TokenSet};
use crate::context::Ctx;

pub struct OsRelease;

const ID: &str = "os-release";

fn distro_id() -> Option<String> {
    let text = fs::read_to_string("/etc/os-release")
        .or_else(|_| fs::read_to_string("/usr/lib/os-release"))
        .ok()?;
    parse_id(&text)
}

/// The `ID=` value of an os-release file, quotes removed.
pub fn parse_id(text: &str) -> Option<String> {
    text.lines()
        .find_map(|l| l.strip_prefix("ID="))
        .map(|v| v.trim().trim_matches(['"', '\'']).to_string())
        .filter(|v| !v.is_empty())
}

impl Provider for OsRelease {
    fn id(&self) -> &'static str {
        ID
    }

    fn detect(&self, _cx: &Ctx) -> Detection {
        match distro_id() {
            Some(id) => Detection::Found(id),
            None => Detection::Missing("no ID in /etc/os-release".into()),
        }
    }

    fn tokens(&self, _cx: &Ctx) -> Result<TokenSet> {
        let mut set = TokenSet::default();
        if let Some(id) = distro_id() {
            set.add(&id, ID);
        }
        Ok(set)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_id() {
        let t = "NAME=\"CachyOS Linux\"\nID=cachyos\nID_LIKE=arch\n";
        assert_eq!(super::parse_id(t).as_deref(), Some("cachyos"));
        assert_eq!(super::parse_id("ID=\"arch\"").as_deref(), Some("arch"));
    }
}
