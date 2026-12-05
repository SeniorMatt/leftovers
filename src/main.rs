//! leftovers: finds what removed apps left behind
//! providers report what is installed, cleaners what can go;
//! a new one is a module file plus one registry line

mod cleaners;
mod cli;
mod commands;
mod config;
mod context;
mod desktop_entry;
mod fsutil;
mod item;
mod leftovers;
mod providers;
mod steam;
mod ui;

use std::io::IsTerminal;
use std::process::ExitCode;

use anyhow::{bail, Result};
use clap::Parser;

use cli::{Cli, Command};
use config::Config;
use context::Ctx;
use item::CleanOpts;

fn main() -> ExitCode {
    // die quietly on a closed pipe (`leftovers | head`)
    // SAFETY: resetting a signal disposition to default before any threads exist.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    let cli = Cli::parse();
    match run(cli) {
        Ok(false) => ExitCode::SUCCESS,
        Ok(true) => ExitCode::from(1),
        Err(e) => {
            eprintln!("leftovers: {e:#}");
            ExitCode::from(1)
        }
    }
}

fn use_color() -> bool {
    std::io::stdout().is_terminal()
        && std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty())
        && std::env::var("TERM").map_or(true, |t| t != "dumb")
}

/// true if any step failed (exit 1)
fn run(cli: Cli) -> Result<bool> {
    // refuse root: it would bypass the $HOME containment and trash semantics.
    // the env override is only so tests can run read-only or dry-run commands in a root-only container
    let harmless = !matches!(cli.command, Some(Command::Clean { dry_run: false, .. }));
    let root_allowed = harmless && std::env::var_os("LEFTOVERS_TEST_ALLOW_ROOT").is_some();
    // SAFETY: geteuid has no preconditions and cannot fail.
    if unsafe { libc::geteuid() } == 0 && !root_allowed {
        bail!("don't run me as root, I clean your own home and ask for sudo when needed");
    }

    let mut cx = Ctx::from_env(Config::default())?;
    cx.config = Config::load(&cx.config_path(), &cx.home)?;
    cx.verbose = cli.verbose;
    cx.color = use_color();
    cx.scan_home = true;

    match cli.command {
        None => Ok(commands::scan(&cx, &cli.only)),
        Some(Command::Clean { only, dry_run, yes }) => {
            cx.dry_run = dry_run;
            commands::clean(&cx, &only, &CleanOpts { dry_run, yes })
        }
    }
}
