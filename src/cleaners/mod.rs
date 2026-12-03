//! cleaners: each detects, scans and cleans one kind of clutter
//! to add one: a file in `src/cleaners/` implementing [`Cleaner`], a `mod` line below, one line in [`all`]

use anyhow::Result;

use crate::context::Ctx;
pub use crate::item::{Action, CleanOpts, Outcome, Report};
pub use crate::providers::Detection;

pub mod aur;
pub mod containers;
pub mod coredumps;
pub mod devcache;
pub mod flatpak;
pub mod flatpak_data;
pub mod journal;
pub mod launchers;
pub mod leftovers;
pub mod orphans;
pub mod pkgcache;
pub mod snap;
pub mod snap_data;
pub mod steam;
pub mod thumbnails;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// multi-select list, Likely items pre-checked
    Select,
    /// one yes/no question for everything
    Confirm,
    /// Never changes anything.
    Report,
}

pub trait Cleaner {
    fn id(&self) -> &'static str;
    fn description(&self) -> &'static str;
    fn detect(&self, cx: &Ctx) -> Detection;
    fn scan(&self, cx: &Ctx) -> Result<Report>;
    /// paths this cleaner owns, so `leftovers` never offers them (or a parent) again;
    /// must be cheap, no external commands
    fn claims(&self, _cx: &Ctx) -> Vec<std::path::PathBuf> {
        Vec::new()
    }
    fn mode(&self) -> Mode {
        Mode::Confirm
    }
    fn clean(&self, cx: &Ctx, report: &Report, opts: &CleanOpts) -> Result<Outcome> {
        crate::ui::execute(cx, self.id(), self.mode(), report, opts)
    }
}

/// in execution order
pub fn all() -> Vec<Box<dyn Cleaner>> {
    vec![
        Box::new(orphans::Orphans),
        Box::new(pkgcache::PkgCache),
        Box::new(aur::Aur),
        Box::new(flatpak::Flatpak),
        Box::new(flatpak_data::FlatpakData),
        Box::new(snap::Snap),
        Box::new(snap_data::SnapData),
        Box::new(journal::Journal),
        Box::new(coredumps::Coredumps),
        Box::new(thumbnails::Thumbnails),
        Box::new(steam::Steam),
        Box::new(launchers::Launchers),
        Box::new(leftovers::Leftovers),
        Box::new(devcache::DevCache),
        Box::new(containers::Containers),
    ]
}
