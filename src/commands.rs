//! the subcommands

use std::path::Path;

use anyhow::{bail, Context, Result};

use crate::cleaners::{self, Cleaner};
use crate::config::{absolutize, Config};
use crate::context::Ctx;
use crate::fsutil::{self, human};
use crate::item::{CleanOpts, Outcome};
use crate::leftovers::classify::{find_matches, MatchKind};
use crate::leftovers::normalize::normalize;
use crate::providers;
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
    if !cx.quiet {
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
    let c = crate::leftovers::classify_path(&abs, &tokens, &crate::leftovers::claimed(cx));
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
            "{d} days (shown only, not used)"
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
