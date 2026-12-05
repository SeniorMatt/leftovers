use clap::{ArgAction, Parser, Subcommand};

/// Finds what removed apps left behind and cleans it up
#[derive(Parser, Debug)]
#[command(name = "leftovers", version, args_conflicts_with_subcommands = true)]
pub struct Cli {
    /// Show more: things in use and the reason for each entry
    #[arg(short, long, global = true, action = ArgAction::Count)]
    pub verbose: u8,

    /// Only look at these (e.g. `leftovers steam flatpak-data`)
    pub only: Vec<String>,

    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Pick what to remove, then remove it
    Clean {
        /// Only clean these
        only: Vec<String>,
        /// Show what would happen, change nothing
        #[arg(short = 'n', long)]
        dry_run: bool,
        /// Remove the ticked entries without asking
        #[arg(short, long)]
        yes: bool,
    },
}
