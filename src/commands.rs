//! Implementation of the subcommands.

use std::path::Path;

use anyhow::{bail, Context, Result};

use crate::cleaners::{self, Cleaner};
use crate::config::{absolutize, Config};
use crate::context::Ctx;
use crate::fsutil::{self, human};
use crate::item::{CleanOpts, Outcome};
use crate::leftovers::classify::{classify, find_matches, MatchKind};
use crate::leftovers::normalize::normalize;
use crate::providers;
use crate::ui::{self, paint, Tone};

/// Resolve cleaner ids (empty = all). Unknown ids are a usage error (exit 2).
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

/// `leftovers scan`. Returns true if any cleaner failed.
pub fn scan(cx: &Ctx, ids: &[String]) -> bool {
    let (list, explicit) = select(ids);
    let mut failed = false;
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
            Ok(r) => ui::print_report(cx, c.id(), c.description(), &r),
            Err(e) => {
                failed = true;
                eprintln!("leftovers: {}: {e:#}", c.id());
            }
        }
    }
    failed
}

/// `leftovers clean`. Returns true if anything failed.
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
        ui::print_report(cx, c.id(), c.description(), &report);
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
    if !cx.quiet {
        let verb = if opts.dry_run { "would free" } else { "freed" };
        println!("{}", paint(cx, Tone::Bold, "== summary"));
        if summary.is_empty() {
            println!("  nothing done");
        }
        let mut total = 0;
        for (id, o) in &summary {
            total += o.freed;
            let extra = if o.failed > 0 {
                format!(" ({} failed)", o.failed)
            } else {
                String::new()
            };
            println!("  {id:<14} {verb} {}{extra}", human(o.freed));
        }
        if summary.len() > 1 {
            println!("  {:<14} {verb} {}", "total", human(total));
        }
    }
    Ok(failed)
}

/// `leftovers list`.
pub fn list(cx: &Ctx) {
    let row = |kind: &str, id: &str, det: providers::Detection, desc: &str| {
        let (mark, tone) = if det.is_found() {
            ("yes", Tone::Good)
        } else {
            ("no ", Tone::Dim)
        };
        println!(
            "{kind:<9} {id:<13} {}  {}",
            paint(cx, tone, mark),
            if desc.is_empty() {
                det.message().to_string()
            } else {
                format!("{desc} [{}]", det.message())
            }
        );
    };
    for c in cleaners::all() {
        row("cleaner", c.id(), c.detect(cx), c.description());
    }
    for p in providers::all() {
        row("provider", p.id(), p.detect(cx), "");
    }
}

/// `leftovers explain`.
pub fn explain(cx: &Ctx, path: &Path) -> Result<()> {
    let abs = absolutize(path)?;
    let name = abs
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .context("path has no file name")?;
    let tokens = providers::build_tokens(cx);
    let info = fsutil::tree_info(&abs);
    let age = info.age_days();
    let norm = normalize(&name);
    let c = classify(&name, age, &tokens, cx.config.age_days);
    let location = [
        ("XDG_CONFIG_HOME", &cx.config_home),
        ("XDG_DATA_HOME", &cx.data_home),
        ("XDG_STATE_HOME", &cx.state_home),
        ("XDG_CACHE_HOME", &cx.cache_home),
        ("HOME", &cx.home),
    ]
    .iter()
    .find(|(_, d)| abs.parent() == Some(d.as_path()))
    .map_or(
        "not a top-level entry of a scanned directory".to_string(),
        |(n, _)| format!("top-level entry of ${n}"),
    );
    println!("path:        {}", abs.display());
    println!("location:    {location}");
    println!(
        "exists:      {}",
        if std::fs::symlink_metadata(&abs).is_ok() {
            "yes"
        } else {
            "no"
        }
    );
    println!("size:        {}", human(info.size));
    println!(
        "age:         {}",
        age.map_or("unknown".to_string(), |d| format!(
            "{d} days (threshold {})",
            cx.config.age_days
        ))
    );
    println!(
        "normalized:  {}",
        if norm.is_empty() { "(empty)" } else { &norm }
    );
    match fsutil::kept_by(cx, &abs) {
        Some(k) => println!("keep list:   yes ({})", k.display()),
        None => println!("keep list:   no"),
    }
    let matches = find_matches(&norm, &tokens);
    if matches.is_empty() {
        println!("matches:     none");
    } else {
        println!("matches:");
        for m in matches.iter().take(15) {
            let kind = if m.kind == MatchKind::Exact {
                "exact  "
            } else {
                "partial"
            };
            println!("  {kind} {}", m.describe());
        }
        if matches.len() > 15 {
            println!("  ... {} more", matches.len() - 15);
        }
    }
    println!("class:       {}", c.class.label());
    println!("reason:      {}", c.reason);
    Ok(())
}

/// `leftovers ignore`.
pub fn ignore(cx: &Ctx, path: &Path) -> Result<()> {
    let abs = absolutize(path)?;
    let file = cx.config_path();
    let mut cfg = Config::load(&file)?;
    if cfg.add_keep(abs.clone()) {
        cfg.save(&file)?;
        println!("added to keep list: {}", abs.display());
    } else {
        println!("already in keep list: {}", abs.display());
    }
    Ok(())
}
