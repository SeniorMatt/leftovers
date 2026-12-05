//! the subcommands

use anyhow::{bail, Result};

use crate::cleaners::{self, Cleaner};
use crate::context::Ctx;
use crate::fsutil::human;
use crate::item::{CleanOpts, Outcome};
use crate::ui::{self, paint, Tone};

/// unknown ids are a usage error (exit 2)
pub fn select(ids: &[String]) -> (Vec<Box<dyn Cleaner>>, bool) {
    let all = cleaners::all();
    if ids.is_empty() {
        return (all, false);
    }
    let valid: Vec<&str> = all.iter().map(|c| c.id()).collect();
    let unknown: Vec<&String> = ids
        .iter()
        .filter(|i| !valid.contains(&i.as_str()))
        .collect();
    if !unknown.is_empty() {
        let msg = format!(
            "unknown cleaner{} {}\n  valid cleaners: {}",
            if unknown.len() > 1 { "s" } else { "" },
            unknown
                .iter()
                .map(|u| format!("'{u}'"))
                .collect::<Vec<_>>()
                .join(", "),
            valid.join(", ")
        );
        clap::Error::raw(clap::error::ErrorKind::InvalidValue, msg).exit();
    }
    let mut picked: Vec<Box<dyn Cleaner>> = Vec::new();
    for c in all {
        if ids.iter().any(|i| i == c.id()) {
            picked.push(c);
        }
    }
    (picked, true)
}

/// true if any cleaner failed
pub fn scan(cx: &Ctx, ids: &[String]) -> bool {
    let (list, explicit) = select(ids);
    let mut failed = false;
    let mut shown = Vec::new();
    for c in list {
        let det = c.detect(cx);
        if !det.is_found() {
            if explicit {
                eprintln!("leftovers: {}: not available: {}", c.id(), det.message());
            } else {
                cx.log(1, format!("skipping {}: {}", c.id(), det.message()));
            }
            continue;
        }
        match c.scan(cx) {
            Ok(r) => shown.push((c.id(), ui::print_report(cx, c.id(), c.mode(), &r))),
            Err(e) => {
                failed = true;
                eprintln!("leftovers: {}: {e:#}", c.id());
            }
        }
    }
    ui::print_footer(cx, &shown);
    failed
}

/// true if anything failed
pub fn clean(cx: &Ctx, ids: &[String], opts: &CleanOpts) -> Result<bool> {
    if !opts.yes && !opts.dry_run && !ui::stdin_is_tty() {
        bail!("stdin is not a terminal: use -y to accept defaults or -n to preview");
    }
    let (list, explicit) = select(ids);
    let mut failed = false;
    let mut summary: Vec<(&'static str, Outcome)> = Vec::new();
    for c in list {
        let det = c.detect(cx);
        if !det.is_found() {
            if explicit {
                eprintln!("leftovers: {}: not available: {}", c.id(), det.message());
            } else {
                cx.log(1, format!("skipping {}: {}", c.id(), det.message()));
            }
            continue;
        }
        let report = match c.scan(cx) {
            Ok(r) => r,
            Err(e) => {
                failed = true;
                eprintln!("leftovers: {}: {e:#}", c.id());
                continue;
            }
        };
        ui::print_report(cx, c.id(), c.mode(), &report);
        match c.clean(cx, &report, opts) {
            Ok(o) => {
                failed |= o.failed > 0;
                if o.done + o.failed > 0 {
                    summary.push((c.id(), o));
                }
            }
            Err(e) => {
                failed = true;
                eprintln!("leftovers: {}: {e:#}", c.id());
            }
        }
    }
    {
        let verb = if opts.dry_run { "would free" } else { "freed" };
        let total: u64 = summary.iter().map(|(_, o)| o.freed).sum();
        let failed_n: usize = summary.iter().map(|(_, o)| o.failed).sum();
        if summary.is_empty() {
            println!("nothing done");
        } else {
            let parts: Vec<String> = summary
                .iter()
                .map(|(id, o)| format!("{id} {}", human(o.freed)))
                .collect();
            let mut line = format!("{verb} {}", human(total));
            if summary.len() > 1 {
                line.push_str(&format!(" ({})", parts.join(", ")));
            }
            if failed_n > 0 {
                line.push_str(&format!(", {failed_n} failed"));
            }
            println!("{}", paint(cx, Tone::Bold, &line));
        }
    }
    Ok(failed)
}
