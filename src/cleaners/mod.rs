//! Cleaners: each detects, scans and cleans one kind of clutter.
//!
//! To add a cleaner: create `src/cleaners/<name>.rs` implementing [`Cleaner`], declare the
//! module below and add one line to [`all`]. Scanning produces a [`Report`] of [`Item`]s whose
//! [`Action`]s are executed by the shared code in `ui`.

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

/// How the default `clean` asks the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Multi-select list; Likely items pre-checked.
    Select,
    /// One yes/no question for everything this cleaner would do.
    Confirm,
    /// Never changes anything.
    Report,
}

pub trait Cleaner {
    fn id(&self) -> &'static str;
    fn description(&self) -> &'static str;
    fn detect(&self, cx: &Ctx) -> Detection;
    /// Look at the system and describe what could be cleaned. Never changes anything.
    fn scan(&self, cx: &Ctx) -> Result<Report>;
    /// Paths this cleaner is responsible for, so `leftovers` never offers them (or a folder
    /// containing them) a second time. Cheap: no external commands.
    fn claims(&self, _cx: &Ctx) -> Vec<std::path::PathBuf> {
        Vec::new()
    }
    /// Prompting style used by the default [`Cleaner::clean`].
    fn mode(&self) -> Mode {
        Mode::Confirm
    }
    /// Act on a report from [`Cleaner::scan`]; the default asks according to [`Cleaner::mode`]
    /// and runs the items' actions.
    fn clean(&self, cx: &Ctx, report: &Report, opts: &CleanOpts) -> Result<Outcome> {
        crate::ui::execute(cx, self.id(), self.mode(), report, opts)
    }
}

/// Every cleaner in execution order. Adding support = one file + one line here.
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
