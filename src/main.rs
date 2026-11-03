//! leftovers: an all-in-one cleanup utility for Arch Linux and Arch-based distros.
//!
//! Detects at runtime what is installed (inventory providers) and what can be cleaned
//! (cleaners); adding support for something new is one module file plus one registry line.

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

use cli::{Cli, ColorChoice, Command};
use config::{validate_journal_size, Config};
use context::Ctx;
use item::CleanOpts;

fn main() -> ExitCode {
    // Behave like a normal Unix filter: die quietly on a closed pipe (`leftovers scan | head`).
    // SAFETY: resetting a signal disposition to default before any threads exist.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    let cli = Cli::parse();
    match run(cli) {
        Ok(false) => ExitCode::SUCCESS,
        Ok(true) => ExitCode::from(1),
        Err(e) => {
            eprintln!("leftovers: error: {e:#}");
            ExitCode::from(1)
        }
    }
}

fn use_color(choice: ColorChoice) -> bool {
    match choice {
        ColorChoice::Always => true,
        ColorChoice::Never => false,
        ColorChoice::Auto => {
            std::io::stdout().is_terminal()
                && std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty())
                && std::env::var("TERM").map_or(true, |t| t != "dumb")
        }
    }
}

/// Returns whether any step failed (exit status 1).
fn run(cli: Cli) -> Result<bool> {
    // Refuse root: it would bypass the $HOME containment and trash semantics. The environment
    // override exists only so tests can run read-only or dry-run commands inside a root-only container.
    let harmless = matches!(
        cli.command,
        Command::Scan { .. }
            | Command::List
            | Command::Explain { .. }
            | Command::Ignore { .. }
            | Command::Clean { dry_run: true, .. }
    );
    let root_allowed = harmless && std::env::var_os("LEFTOVERS_TEST_ALLOW_ROOT").is_some();
    // SAFETY: geteuid has no preconditions and cannot fail.
    if unsafe { libc::geteuid() } == 0 && !root_allowed {
        bail!("refusing to run as root: leftovers cleans your own $HOME and uses sudo only for specific commands");
    }

    let mut cx = Ctx::from_env(Config::default())?;
    cx.config = Config::load(&cx.config_path())?;
    cx.verbose = cli.verbose;
    cx.quiet = cli.quiet;
    cx.color = use_color(cli.color);

    match cli.command {
        Command::Scan { cleaners, common } => {
            apply_common(&mut cx, &common)?;
            Ok(commands::scan(&cx, &cleaners))
        }
        Command::Clean {
            cleaners,
            common,
            dry_run,
            yes,
            include_unsure,
            clean_home,
        } => {
            apply_common(&mut cx, &common)?;
            cx.dry_run = dry_run;
            cx.clean_home = clean_home;
            cx.scan_home |= clean_home;
            let opts = CleanOpts {
                dry_run,
                yes,
                include_unsure,
            };
            commands::clean(&cx, &cleaners, &opts)
        }
        Command::List => {
            commands::list(&cx);
            Ok(false)
        }
        Command::Explain { path, age } => {
            if let Some(a) = age {
                cx.config.age_days = a;
            }
            commands::explain(&cx, &path)?;
            Ok(false)
        }
        Command::Ignore { path } => {
            commands::ignore(&cx, &path)?;
            Ok(false)
        }
    }
}

fn apply_common(cx: &mut Ctx, c: &cli::CommonArgs) -> Result<()> {
    cx.scan_home = c.home;
    if let Some(a) = c.age {
        cx.config.age_days = a;
    }
    if let Some(s) = &c.journal_size {
        validate_journal_size(s)?;
        cx.config.journal_size = s.clone();
    }
    Ok(())
}
