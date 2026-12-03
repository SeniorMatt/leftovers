//! data types shared by every cleaner

use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// Exact match with an installed thing; never offered.
    InUse,
    /// partial match; offered only on request
    Unsure,
    /// no match; offered pre-checked
    Likely,
    /// Informational row (report-only cleaners).
    NotApplicable,
}

impl Class {
    pub fn label(self) -> &'static str {
        match self {
            Class::InUse => "in-use",
            Class::Unsure => "unsure",
            Class::Likely => "likely",
            Class::NotApplicable => "info",
        }
    }
}

/// decided by the cleaner, run by `ui`
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Trash,
    /// Permanently delete `Item::path` (regenerable data only).
    Delete,
    /// Run an external command (argv, first element is the program).
    Command(Vec<String>),
    /// Never changed by leftovers.
    ReportOnly,
}

#[derive(Clone, Debug)]
pub struct Item {
    /// a path or a package name
    pub target: String,
    pub path: Option<PathBuf>,
    /// Size in bytes (0 when unknown).
    pub size: u64,
    pub age_days: Option<u64>,
    pub class: Class,
    pub reason: String,
    pub action: Action,
    /// on the keep list: shown, never acted on
    pub kept: bool,
    /// only acted on when picked by hand: never pre-checked, never taken by `-y`
    /// used for `$HOME` dotfiles, where a wrong guess hurts most
    pub manual_only: bool,
}

impl Item {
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

    pub fn actionable(&self) -> bool {
        !self.kept && self.class != Class::InUse && self.action != Action::ReportOnly
    }
}

/// one command for many things (e.g. a single `pacman -Rns a b c`)
#[derive(Clone, Debug)]
pub struct Batch {
    pub argv: Vec<String>,
    pub size: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub items: Vec<Item>,
    pub batches: Vec<Batch>,
    /// remarks printed below the table
    pub notes: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CleanOpts {
    pub dry_run: bool,
    pub yes: bool,
    pub include_unsure: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Outcome {
    pub freed: u64,
    pub done: usize,
    pub failed: usize,
}
