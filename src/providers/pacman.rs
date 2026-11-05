//! Provider: pacman packages, binaries in `/usr/bin`, and directory names under
//! `/usr/share`, `/usr/lib` and `/opt`.

use std::fs;
use std::path::Path;

use anyhow::Result;

use super::{Detection, Provider, TokenSet};
use crate::context::Ctx;

pub struct Pacman;

const ID: &str = "pacman";

/// Add the names of entries in `dir` (only directories when `dirs_only`).
fn add_dir_names(set: &mut TokenSet, dir: &Path, dirs_only: bool) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        if dirs_only && !e.path().is_dir() {
            continue;
        }
        set.add(&e.file_name().to_string_lossy(), ID);
    }
}

impl Provider for Pacman {
    fn id(&self) -> &'static str {
        ID
    }

    fn detect(&self, cx: &Ctx) -> Detection {
        match cx.which("pacman") {
            Some(p) => Detection::Found(format!("pacman at {}", p.display())),
            None => Detection::Missing("pacman not found in PATH".into()),
        }
    }

    fn tokens(&self, cx: &Ctx) -> Result<TokenSet> {
        let mut set = TokenSet::default();
        for name in cx.run_ok(&["pacman", "-Qq"])?.lines() {
            set.add(name, ID);
        }
        add_dir_names(&mut set, Path::new("/usr/bin"), false);
        add_dir_names(&mut set, Path::new("/usr/local/bin"), false);
        add_dir_names(&mut set, Path::new("/usr/share"), true);
        add_dir_names(&mut set, Path::new("/usr/lib"), true);
        add_dir_names(&mut set, Path::new("/opt"), true);
        Ok(set)
    }
}
