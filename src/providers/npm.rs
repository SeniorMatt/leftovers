//! Provider: globally installed npm packages (`npm ls -g --depth=0 --parseable`).

use anyhow::Result;

use super::{Detection, Provider, TokenSet};
use crate::context::Ctx;

pub struct Npm;

const ID: &str = "npm";

impl Provider for Npm {
    fn id(&self) -> &'static str {
        ID
    }

    fn detect(&self, cx: &Ctx) -> Detection {
        match cx.which("npm") {
            Some(p) => Detection::Found(format!("npm at {}", p.display())),
            None => Detection::Missing("npm not found in PATH".into()),
        }
    }

    fn tokens(&self, cx: &Ctx) -> Result<TokenSet> {
        let mut set = TokenSet::default();
        // npm exits non-zero on e.g. extraneous packages but still lists, so the status is ignored
        let out = cx.run(&["npm", "ls", "-g", "--depth=0", "--parseable"])?;
        // the first line is the global prefix, not a package
        for line in out.stdout.lines().skip(1) {
            if let Some(name) = line.trim().rsplit('/').next() {
                set.add(name, ID);
            }
        }
        Ok(set)
    }
}
