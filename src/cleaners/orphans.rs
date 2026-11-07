//! `orphans`: packages installed as dependencies that nothing needs any more.
//! Listed first, then removed in one `sudo pacman -Rns` batch.

use anyhow::Result;

use super::{Cleaner, Detection};
use crate::context::Ctx;
use crate::fsutil::parse_human_size;
use crate::item::{Batch, CleanOpts, Item, Outcome, Report};

pub struct Orphans;

/// Parse `pacman -Qi` output (run with `LC_ALL=C`) into `(name, installed size in bytes)`.
pub fn parse_qi(text: &str) -> Vec<(String, u64)> {
    let mut out = Vec::new();
    for block in text.split("\n\n") {
        let (mut name, mut size) = (None, 0);
        for line in block.lines() {
            let Some((k, v)) = line.split_once(':') else {
                continue;
            };
            match k.trim() {
                "Name" => name = Some(v.trim().to_string()),
                "Installed Size" => size = parse_human_size(v).unwrap_or(0),
                _ => {}
            }
        }
        if let Some(n) = name {
            out.push((n, size));
        }
    }
    out
}

impl Cleaner for Orphans {
    fn id(&self) -> &'static str {
        "orphans"
    }

    fn description(&self) -> &'static str {
        "orphaned packages (pacman -Qtdq), removed with sudo pacman -Rns"
    }

    fn detect(&self, cx: &Ctx) -> Detection {
        if cx.has("pacman") {
            Detection::Found("pacman available".into())
        } else {
            Detection::Missing("pacman not found in PATH".into())
        }
    }

    fn scan(&self, cx: &Ctx) -> Result<Report> {
        let mut report = Report::default();
        // Exit status 1 simply means "no orphans".
        let list = cx.run(&["pacman", "-Qtdq"])?;
        let names: Vec<&str> = list
            .stdout
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        if names.is_empty() {
            return Ok(report);
        }
        let mut argv = vec!["pacman", "-Qi"];
        argv.extend(&names);
        let info = parse_qi(&cx.run_ok(&argv)?);
        let mut total = 0;
        for name in &names {
            let size = info.iter().find(|(n, _)| n == name).map_or(0, |(_, s)| *s);
            total += size;
            let mut item = Item::info(*name, size, "orphan");
            item.class = crate::item::Class::Likely;
            report.items.push(item);
        }
        let mut cmd: Vec<String> = ["sudo", "pacman", "-Rns"].map(String::from).to_vec();
        cmd.extend(names.iter().map(|s| s.to_string()));
        report.batches.push(Batch {
            argv: cmd,
            size: total,
        });
        Ok(report)
    }

    /// With `-y` pacman's own prompt is suppressed too; interactively it stays as a second look.
    fn clean(&self, cx: &Ctx, report: &Report, opts: &CleanOpts) -> Result<Outcome> {
        let mut report = report.clone();
        if opts.yes {
            for b in &mut report.batches {
                b.argv.insert(3, "--noconfirm".into());
            }
        }
        crate::ui::execute(cx, self.id(), self.mode(), &report, opts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_qi() {
        let t = "Name            : foo\nVersion         : 1.0-1\nInstalled Size  : 1.50 MiB\nBuild Date      : x\n\nName            : bar\nInstalled Size  : 12.00 KiB\n";
        assert_eq!(
            parse_qi(t),
            vec![("foo".to_string(), 1_572_864), ("bar".to_string(), 12_288)]
        );
    }
}
