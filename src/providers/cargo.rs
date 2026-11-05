//! Provider: crates installed with `cargo install` (crate names and their binaries).

use anyhow::Result;

use super::{Detection, Provider, TokenSet};
use crate::context::Ctx;

pub struct Cargo;

const ID: &str = "cargo";

/// Parse `cargo install --list`: crate lines start in column 0, binaries are indented.
pub fn parse_install_list(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| {
            if l.starts_with(char::is_whitespace) {
                Some(l.trim().to_string())
            } else {
                l.split_whitespace().next().map(String::from)
            }
        })
        .filter(|s| !s.is_empty())
        .collect()
}

impl Provider for Cargo {
    fn id(&self) -> &'static str {
        ID
    }

    fn detect(&self, cx: &Ctx) -> Detection {
        match cx.which("cargo") {
            Some(p) => Detection::Found(format!("cargo at {}", p.display())),
            None => Detection::Missing("cargo not found in PATH".into()),
        }
    }

    fn tokens(&self, cx: &Ctx) -> Result<TokenSet> {
        let mut set = TokenSet::default();
        for n in parse_install_list(&cx.run_ok(&["cargo", "install", "--list"])?) {
            set.add(&n, ID);
        }
        Ok(set)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_install_list() {
        let t = "ripgrep v14.0.0:\n    rg\nfoo v0.1.0 (/home/x/foo):\n    foo\n    foo-helper\n";
        assert_eq!(
            super::parse_install_list(t),
            ["ripgrep", "rg", "foo", "foo", "foo-helper"]
        );
    }
}
