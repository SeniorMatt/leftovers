//! Command-line definition (clap derive).

use std::path::PathBuf;

use clap::{ArgAction, Args, Parser, Subcommand, ValueEnum};

#[derive(Parser, Debug)]
#[command(
    name = "leftovers",
    version,
    about = "All-in-one cleanup utility for Arch Linux and Arch-based distros",
    long_about = "Finds what is installed at runtime and cleans what is not needed: orphans, package \
                  and build caches, unused Flatpak/Snap data, logs, thumbnails, stale Steam data and \
                  config/data leftovers of uninstalled software. Never installs or updates anything.",
    arg_required_else_help = true
)]
pub struct Cli {
    /// Print only essential output (tables in scan, errors)
    #[arg(short, long, global = true)]
    pub quiet: bool,

    /// More detail; repeat for more (-vv). Also shows in-use entries and logs commands
    #[arg(short, long, global = true, action = ArgAction::Count)]
    pub verbose: u8,

    /// When to use colors
    #[arg(long, global = true, value_enum, default_value_t = ColorChoice::Auto, value_name = "WHEN")]
    pub color: ColorChoice,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum ColorChoice {
    Auto,
    Always,
    Never,
}

/// Options shared by scan and clean.
#[derive(Args, Debug, Clone)]
pub struct CommonArgs {
    /// Also scan dotfiles directly in $HOME (report-only unless --clean-home)
    #[arg(long)]
    pub home: bool,

    /// Entries modified within DAYS days are never "likely" (default: config, 90)
    #[arg(long, value_name = "DAYS")]
    pub age: Option<u64>,

    /// Journal size to vacuum to, e.g. 500M (default: config, 500M)
    #[arg(long, value_name = "SIZE")]
    pub journal_size: Option<String>,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Report what could be cleaned; changes nothing
    Scan {
        /// Cleaners to run (default: all detected); see `leftovers list`
        cleaners: Vec<String>,
        #[command(flatten)]
        common: CommonArgs,
    },
    /// Interactively clean
    Clean {
        /// Cleaners to run (default: all detected); see `leftovers list`
        cleaners: Vec<String>,
        #[command(flatten)]
        common: CommonArgs,
        /// Show what would be done and change nothing
        #[arg(short = 'n', long)]
        dry_run: bool,
        /// Accept the defaults without prompting (never includes unsure items)
        #[arg(short, long)]
        yes: bool,
        /// Offer unsure items too (unchecked)
        #[arg(long)]
        include_unsure: bool,
        /// Allow acting on $HOME dotfiles (implies --home)
        #[arg(long)]
        clean_home: bool,
    },
    /// List all cleaners and providers and whether each was detected
    List,
    /// Explain why a path is classified the way it is
    Explain {
        path: PathBuf,
        /// Age threshold in days (default: config, 90)
        #[arg(long, value_name = "DAYS")]
        age: Option<u64>,
    },
    /// Add a path to the keep list (never touched by leftovers)
    Ignore { path: PathBuf },
}
