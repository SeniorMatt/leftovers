//! Core data types shared by every cleaner: [`Item`], [`Report`], [`Outcome`].

use std::path::PathBuf;

/// How sure leftovers is that an item is no longer needed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// Exact match with an installed thing; never offered.
    InUse,
    /// Partial match or recently modified; offered only on request.
    Unsure,
    /// No match and old enough; offered pre-checked.
    Likely,
    /// Informational row (report-only cleaners).
    NotApplicable,
}

impl Class {
    /// Short label shown in tables.
    pub fn label(self) -> &'static str {
        match self {
            Class::InUse => "in-use",
            Class::Unsure => "unsure",
            Class::Likely => "likely",
            Class::NotApplicable => "info",
        }
    }
}

/// What executing an item means. Decided by the cleaner, run by `ui`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Move `Item::path` to the freedesktop trash.
    Trash,
    /// Permanently delete `Item::path` (regenerable data only).
    Delete,
    /// Run an external command (argv, first element is the program).
    Command(Vec<String>),
    /// Never changed by leftovers.
    ReportOnly,
}

/// One row in a report.
#[derive(Clone, Debug)]
pub struct Item {
    /// Display name: a path or a package name.
    pub target: String,
    /// Filesystem path, when the item is one.
    pub path: Option<PathBuf>,
    /// Size in bytes (0 when unknown).
    pub size: u64,
    /// Days since last modification, when known.
    pub age_days: Option<u64>,
    pub class: Class,
    pub reason: String,
    pub action: Action,
    /// On the user's keep list: shown, never acted on.
    pub kept: bool,
    /// Only acted on when picked by hand in the interactive list: never pre-checked and never
    /// taken by `-y` (used for `$HOME` dotfiles, where a wrong guess hurts most).
    pub manual_only: bool,
}

impl Item {
    /// A filesystem item with the given action.
    pub fn path(
        path: PathBuf,
        size: u64,
        class: Class,
        reason: impl Into<String>,
        action: Action,
    ) -> Self {
        Item {
            target: path.display().to_string(),
            path: Some(path),
            size,
            age_days: None,
            class,
            reason: reason.into(),
            action,
            kept: false,
            manual_only: false,
        }
    }

    /// An informational row that is never acted on.
    pub fn info(target: impl Into<String>, size: u64, reason: impl Into<String>) -> Self {
        Item {
            target: target.into(),
            path: None,
            size,
            age_days: None,
            class: Class::NotApplicable,
            reason: reason.into(),
            action: Action::ReportOnly,
            kept: false,
            manual_only: false,
        }
    }

    /// Whether `ui` may execute this item at all.
    pub fn actionable(&self) -> bool {
        !self.kept && self.class != Class::InUse && self.action != Action::ReportOnly
    }
}

/// One command that handles many things at once (e.g. a single `pacman -Rns a b c`).
#[derive(Clone, Debug)]
pub struct Batch {
    pub argv: Vec<String>,
    /// Estimated bytes freed when it succeeds.
    pub size: u64,
}

/// Result of a cleaner's `scan`.
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub items: Vec<Item>,
    pub batches: Vec<Batch>,
    /// Free-form remarks printed below the table.
    pub notes: Vec<String>,
}

/// Options for `Cleaner::clean`.
#[derive(Clone, Copy, Debug, Default)]
pub struct CleanOpts {
    pub dry_run: bool,
    pub yes: bool,
    pub include_unsure: bool,
}

/// What a `clean` call did (or would do in dry-run).
#[derive(Clone, Copy, Debug, Default)]
pub struct Outcome {
    pub freed: u64,
    pub done: usize,
    pub failed: usize,
}
