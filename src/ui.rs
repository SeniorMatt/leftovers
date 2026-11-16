//! Shared presentation and execution: report tables, interactive prompts, and running the
//! actions (trash / delete / command) that cleaners decide on.

use std::io::IsTerminal;
use std::path::Path;

use anyhow::{bail, Result};
use dialoguer::{Confirm, MultiSelect};
use owo_colors::OwoColorize;

use crate::cleaners::Mode;
use crate::context::Ctx;
use crate::fsutil::{self, human};
use crate::item::{Action, Class, CleanOpts, Item, Outcome, Report};

/// Semantic colours.
#[derive(Clone, Copy)]
pub enum Tone {
    Good,
    Warn,
    Info,
    Dim,
    Bold,
}

/// Colourise `s` when colour is enabled (apply padding BEFORE calling this).
pub fn paint(cx: &Ctx, tone: Tone, s: &str) -> String {
    if !cx.color {
        return s.to_string();
    }
    match tone {
        Tone::Good => s.green().to_string(),
        Tone::Warn => s.yellow().to_string(),
        Tone::Info => s.cyan().to_string(),
        Tone::Dim => s.dimmed().to_string(),
        Tone::Bold => s.bold().to_string(),
    }
}

/// Replace a leading `$HOME` with `~` for display.
pub fn shorten(cx: &Ctx, p: &Path) -> String {
    match p.strip_prefix(&cx.home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".into(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => p.display().to_string(),
    }
}

fn display_target(cx: &Ctx, item: &Item) -> String {
    item.path
        .as_deref()
        .map_or_else(|| item.target.clone(), |p| shorten(cx, p))
}

fn class_label(item: &Item) -> &'static str {
    if item.kept {
        "kept"
    } else {
        item.class.label()
    }
}

fn size_cell(size: u64) -> String {
    if size == 0 {
        "-".into()
    } else {
        human(size)
    }
}

/// Print one cleaner's table: size, age, class, target, reason; largest first. In-use rows
/// are hidden unless verbose.
pub fn print_report(cx: &Ctx, id: &str, description: &str, report: &Report) {
    let mut items: Vec<&Item> = report
        .items
        .iter()
        .filter(|i| cx.verbose > 0 || i.class != Class::InUse || i.kept)
        .collect();
    items.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.target.cmp(&b.target)));
    if cx.quiet && items.is_empty() && report.batches.is_empty() {
        return;
    }
    println!(
        "{}",
        paint(cx, Tone::Bold, &format!("== {id}: {description}"))
    );
    if items.is_empty() && report.batches.is_empty() {
        println!("  nothing found");
    }
    let targets: Vec<String> = items.iter().map(|i| display_target(cx, i)).collect();
    let width = targets
        .iter()
        .map(|t| t.chars().count())
        .max()
        .unwrap_or(0)
        .min(70);
    for (item, target) in items.iter().zip(&targets) {
        let age = item.age_days.map_or("-".to_string(), |d| format!("{d}d"));
        let tone = match (item.kept, item.class) {
            (true, _) => Tone::Info,
            (_, Class::Likely) => Tone::Good,
            (_, Class::Unsure) => Tone::Warn,
            _ => Tone::Dim,
        };
        println!(
            "  {:>10} {:>6}  {}  {:<width$}  {}",
            if item.path.is_some() {
                human(item.size)
            } else {
                size_cell(item.size)
            },
            age,
            paint(cx, tone, &format!("{:<6}", class_label(item))),
            target,
            paint(cx, Tone::Dim, &item.reason),
        );
    }
    for b in &report.batches {
        println!(
            "  {}",
            paint(cx, Tone::Info, &format!("action: {}", b.argv.join(" ")))
        );
    }
    if !cx.quiet {
        for n in &report.notes {
            println!("  note: {n}");
        }
    }
    let total: u64 = items.iter().map(|i| i.size).sum();
    if items.len() > 1 && total > 0 {
        println!("  {} items, {}", items.len(), human(total));
    }
}

/// Whether stdin is interactive.
pub fn stdin_is_tty() -> bool {
    std::io::stdin().is_terminal()
}

/// Default executor behind `Cleaner::clean`: pick what to act on (prompting unless `-y`/`-n`),
/// then run it. Failures of single items are reported and counted, not fatal.
pub fn execute(
    cx: &Ctx,
    id: &str,
    mode: Mode,
    report: &Report,
    opts: &CleanOpts,
) -> Result<Outcome> {
    let mut out = Outcome::default();
    if mode == Mode::Report {
        return Ok(out);
    }
    let non_interactive = opts.yes || opts.dry_run;
    if !non_interactive && !stdin_is_tty() {
        bail!("stdin is not a terminal: use -y to accept defaults or -n to preview");
    }

    let candidates: Vec<&Item> = report
        .items
        .iter()
        .filter(|i| i.actionable())
        .filter(|i| i.class != Class::Unsure || (mode == Mode::Select && opts.include_unsure))
        .collect();
    let batches = &report.batches;
    if candidates.is_empty() && batches.is_empty() {
        return Ok(out);
    }

    let chosen: Vec<&Item> = match mode {
        Mode::Select => {
            let mut sorted = candidates;
            sorted.sort_by_key(|a| std::cmp::Reverse(a.size));
            if non_interactive {
                sorted
                    .into_iter()
                    .filter(|i| i.class == Class::Likely && !i.manual_only)
                    .collect()
            } else {
                let labels: Vec<(String, bool)> = sorted
                    .iter()
                    .map(|i| {
                        (
                            format!(
                                "{:>10}  {}  ({})",
                                size_cell(i.size),
                                display_target(cx, i),
                                i.reason
                            ),
                            i.class == Class::Likely && !i.manual_only,
                        )
                    })
                    .collect();
                let picked = MultiSelect::new()
                    .with_prompt(format!(
                        "{id}: select items to move to trash (space toggles, enter confirms)"
                    ))
                    .items_checked(labels)
                    .interact_opt()?
                    .unwrap_or_default();
                picked.into_iter().map(|n| sorted[n]).collect()
            }
        }
        _ => {
            if !non_interactive
                && !Confirm::new()
                    .with_prompt(format!("{id}: proceed?"))
                    .default(false)
                    .interact()?
            {
                return Ok(out);
            }
            candidates
        }
    };
    let run_batches = mode != Mode::Select;
    if chosen.is_empty() && !(run_batches && !batches.is_empty()) {
        return Ok(out);
    }

    for item in chosen {
        match run_item(cx, item, opts) {
            Ok(()) => {
                out.done += 1;
                out.freed += item.size;
            }
            Err(e) => {
                out.failed += 1;
                eprintln!("leftovers: {}: {e:#}", display_target(cx, item));
            }
        }
    }
    if run_batches {
        for b in batches {
            match cx.run_mutating(&b.argv) {
                Ok(()) => {
                    out.done += 1;
                    out.freed += b.size;
                }
                Err(e) => {
                    out.failed += 1;
                    eprintln!("leftovers: {e:#}");
                }
            }
        }
    }
    Ok(out)
}

fn run_item(cx: &Ctx, item: &Item, opts: &CleanOpts) -> Result<()> {
    match (&item.action, &item.path) {
        (Action::Trash | Action::Delete, Some(path)) => {
            let canon = match fsutil::removable_path(cx, path) {
                Ok(c) => c,
                Err(r) => bail!("refusing to touch {}: {r}", path.display()),
            };
            let verb = if item.action == Action::Trash {
                "trash"
            } else {
                "delete"
            };
            if opts.dry_run {
                println!("would {verb}: {}", canon.display());
                return Ok(());
            }
            cx.log(1, format!("{verb} {}", canon.display()));
            if item.action == Action::Trash {
                fsutil::trash_path(&canon)
            } else {
                fsutil::delete_path(&canon)
            }
        }
        (Action::Command(argv), _) => cx.run_mutating(argv),
        _ => bail!("item has no executable action"),
    }
}
