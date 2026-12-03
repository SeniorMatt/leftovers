//! inventory providers: each reports what is installed as name tokens
//! to add one: a file in `src/providers/` implementing [`Provider`], a `mod` line below, one line in [`all`]

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;

use crate::context::Ctx;
use crate::leftovers::normalize::normalize;

pub mod appimage;
pub mod cargo;
pub mod desktop;
pub mod flatpak;
pub mod kconfig;
pub mod npm;
pub mod os_release;
pub mod pacman;
pub mod pipx;
pub mod snap;
pub mod steam;
pub mod xdg_system;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Detection {
    /// available; the text says what was found
    Found(String),
    /// unavailable; the text says why
    Missing(String),
}

impl Detection {
    pub fn is_found(&self) -> bool {
        matches!(self, Detection::Found(_))
    }

    pub fn message(&self) -> &str {
        match self {
            Detection::Found(s) | Detection::Missing(s) => s,
        }
    }
}

/// normalized tokens, each remembering its providers
#[derive(Default, Debug)]
pub struct TokenSet {
    map: BTreeMap<String, BTreeSet<&'static str>>,
}

impl TokenSet {
    /// normalize `raw` for `provider`; single-character tokens are dropped
    pub fn add(&mut self, raw: &str, provider: &'static str) {
        let n = normalize(raw);
        if n.chars().count() >= 2 {
            self.map.entry(n).or_default().insert(provider);
        }
    }

    pub fn exact(&self, norm: &str) -> Option<&BTreeSet<&'static str>> {
        self.map.get(norm)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&String, &BTreeSet<&'static str>)> {
        self.map.iter()
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }
}

pub trait Provider {
    fn id(&self) -> &'static str;
    fn detect(&self, cx: &Ctx) -> Detection;
    fn tokens(&self, cx: &Ctx) -> Result<TokenSet>;
}

pub fn all() -> Vec<Box<dyn Provider>> {
    vec![
        Box::new(pacman::Pacman),
        Box::new(desktop::Desktop),
        Box::new(flatpak::Flatpak),
        Box::new(snap::Snap),
        Box::new(appimage::AppImage),
        Box::new(cargo::Cargo),
        Box::new(pipx::Pipx),
        Box::new(npm::Npm),
        Box::new(steam::Steam),
        Box::new(kconfig::KConfig),
        Box::new(xdg_system::XdgSystem),
        Box::new(os_release::OsRelease),
    ]
}

/// failures are logged, never fatal
pub fn build_tokens(cx: &Ctx) -> TokenSet {
    let mut set = TokenSet::default();
    for p in all() {
        if !p.detect(cx).is_found() {
            continue;
        }
        match p.tokens(cx) {
            Ok(t) => {
                for (k, provs) in t.map {
                    set.map.entry(k).or_default().extend(provs);
                }
            }
            Err(e) => cx.log(0, format!("leftovers: warning: provider {}: {e:#}", p.id())),
        }
    }
    cx.log(1, format!("{} inventory tokens", set.len()));
    set
}
