//! report tables, prompts, and running the actions cleaners decide on

use std::io::IsTerminal;
use std::path::Path;

use anyhow::{bail, Result};
use dialoguer::{Confirm, MultiSelect};
use owo_colors::OwoColorize;

use crate::cleaners::Mode;
use crate::context::Ctx;
use crate::fsutil::{self, human};
use crate::item::{Action, Class, CleanOpts, Item, Outcome, Report};

#[derive(Clone, Copy)]
pub enum Tone {
    Good,
    Warn,
    Dim,
    Bold,
}

/// colour only when enabled (pad BEFORE calling this)
pub fn paint(cx: &Ctx, tone: Tone, s: &str) -> String {
    if !cx.color {
        return s.to_string();
    }
    match tone {
        Tone::Good => s.green().to_string(),
        Tone::Warn => s.yellow().to_string(),
        Tone::Dim => s.dimmed().to_string(),
        Tone::Bold => s.bold().to_string(),
    }
}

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

fn size_cell(size: u64) -> String {
    if size == 0 {
        "-".into()
    } else {
        human(size)
    }
}

/// what a cleaner's section came to, for the footer of `scan`
pub enum Shown {
    /// nothing to do
    Nothing,
    /// report-only cleaner: (name, size) of what it measured
    Info(Vec<(String, u64)>),
    /// listed: bytes that can go, and how many entries need a look first
    Listed { free: u64, check: usize },
}

/// one cleaner's section: like du, size first, biggest first. hints only where you need to act
pub fn print_report(cx: &Ctx, id: &str, mode: Mode, report: &Report) -> Shown {
    let mut items: Vec<&Item> = report
        .items
        .iter()
        .filter(|i| cx.verbose > 0 || i.class != Class::InUse || i.kept)
        .collect();
    items.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.target.cmp(&b.target)));
    let todo = items.iter().any(|i| i.actionable()) || !report.batches.is_empty();
    if !todo && cx.verbose == 0 {
        return if mode == Mode::Report {
            Shown::Info(items.iter().map(|i| (i.target.clone(), i.size)).collect())
        } else {
            Shown::Nothing
        };
    }
    let check = |i: &Item| i.actionable() && (i.class == Class::Unsure || i.manual_only);
    let free: u64 = items
        .iter()
        .filter(|i| i.actionable() && !check(i))
        .map(|i| i.size)
        .sum::<u64>()
        + report.batches.iter().map(|b| b.size).sum::<u64>();
    let n_check = items.iter().filter(|i| check(i)).count();

    let head = if free > 0 { human(free) } else { String::new() };
    println!(
        "{}  {}",
        paint(cx, Tone::Bold, id),
        paint(cx, Tone::Dim, &head)
    );
    for item in &items {
        let target = display_target(cx, item);
        let hint = if item.kept {
            Some("kept".to_string())
        } else if item.class == Class::InUse {
            Some(format!("in use: {}", item.reason))
        } else if item.class == Class::Unsure {
            Some(format!("check: {}", item.reason))
        } else if item.manual_only {
            Some("tick by hand".to_string())
        } else if !item.actionable() || cx.verbose > 0 {
            Some(item.reason.clone())
        } else {
            None
        };
        let target = match (item.kept, item.class) {
            (false, Class::Unsure) => paint(cx, Tone::Warn, &target),
            (_, Class::InUse) | (true, _) => paint(cx, Tone::Dim, &target),
            _ => target,
        };
        let size = if item.size == 0 && item.path.is_none() {
            "-".to_string()
        } else {
            human(item.size)
        };
        match hint {
            Some(h) => println!(
                "  {size:>10}  {target}  {}",
                paint(cx, Tone::Dim, &format!("({h})"))
            ),
            None => println!("  {size:>10}  {target}"),
        }
    }
    for b in &report.batches {
        let cmd = b.argv.join(" ");
        let line = if cx.verbose > 0 {
            format!("runs: {cmd}")
        } else if b.argv.first().is_some_and(|a| a == "sudo") {
            "needs sudo".to_string()
        } else {
            format!("runs: {cmd}")
        };
        println!(
            "  {:>10}  {}",
            "",
            paint(cx, Tone::Dim, &format!("({line})"))
        );
    }
    if cx.verbose > 0 {
        for n in &report.notes {
            println!("  {:>10}  {}", "", paint(cx, Tone::Dim, n));
        }
    }
    println!();
    Shown::Listed {
        free,
        check: n_check,
    }
}

/// the end of `scan`: what was empty, what is only measured, and the total
pub fn print_footer(cx: &Ctx, shown: &[(&str, Shown)]) {
    let empty: Vec<&str> = shown
        .iter()
        .filter(|(_, s)| matches!(s, Shown::Nothing))
        .map(|(id, _)| *id)
        .collect();
    let info: Vec<String> = shown
        .iter()
        .filter_map(|(_, s)| match s {
            Shown::Info(v) => Some(v),
            _ => None,
        })
        .flatten()
        .filter(|(_, size)| *size > 0)
        .map(|(name, size)| format!("{name} {}", human(*size)))
        .collect();
    let (free, check) = shown.iter().fold((0, 0), |(f, c), (_, s)| match s {
        Shown::Listed { free, check } => (f + free, c + check),
        _ => (f, c),
    });
    if !cx.quiet {
        if !empty.is_empty() {
            println!(
                "{}",
                paint(cx, Tone::Dim, &format!("nothing in: {}", empty.join(", ")))
            );
        }
        if !info.is_empty() {
            println!(
                "{}",
                paint(cx, Tone::Dim, &format!("not touched: {}", info.join(", ")))
            );
        }
        if !empty.is_empty() || !info.is_empty() {
            println!();
        }
    }
    if free == 0 && check == 0 {
        println!("all clean");
        return;
    }
    let mut line = format!("{} can be freed", human(free));
    if check > 0 {
        line.push_str(&format!(", {check} to check by hand"));
    }
    println!("{}", paint(cx, Tone::Bold, &line));
    if !cx.quiet {
        println!(
            "{}",
            paint(cx, Tone::Dim, "run `leftovers clean` to choose")
        );
    }
}

pub fn stdin_is_tty() -> bool {
    std::io::stdin().is_terminal()
}

/// default `Cleaner::clean`: pick items (prompt unless `-y`/`-n`), then run them;
/// a failing item is reported and counted, not fatal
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
