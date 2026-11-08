//! `snap`: disabled snap revisions, removed with `sudo snap remove <name> --revision=<rev>`.

use anyhow::Result;

use super::{Action, Cleaner, Detection};
use crate::context::Ctx;
use crate::item::{Class, Item, Report};

pub struct Snap;

/// Parse `snap list --all`: `(name, revision)` for rows noted "disabled".
pub fn parse_disabled(text: &str) -> Vec<(String, String)> {
    text.lines()
        .skip(1)
        .filter_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            (f.len() >= 4 && f.last().is_some_and(|n| n.contains("disabled")))
                .then(|| (f[0].to_string(), f[2].to_string()))
        })
        .collect()
}

impl Cleaner for Snap {
    fn id(&self) -> &'static str {
        "snap"
    }

    fn description(&self) -> &'static str {
        "disabled (old) snap revisions"
    }

    fn detect(&self, cx: &Ctx) -> Detection {
        if cx.has("snap") {
            Detection::Found("snap available".into())
        } else {
            Detection::Missing("snap not found in PATH".into())
        }
    }

    fn scan(&self, cx: &Ctx) -> Result<Report> {
        let mut report = Report::default();
        let out = cx.run_ok(&["snap", "list", "--all"])?;
        for (name, rev) in parse_disabled(&out) {
            let file = format!("/var/lib/snapd/snaps/{name}_{rev}.snap");
            let size = std::fs::symlink_metadata(&file).map_or(0, |m| m.len());
            let argv = vec![
                "sudo".into(),
                "snap".into(),
                "remove".into(),
                name.clone(),
                format!("--revision={rev}"),
            ];
            let mut item = Item::info(
                format!("{name} (revision {rev})"),
                size,
                "disabled revision",
            );
            item.class = Class::Likely;
            item.action = Action::Command(argv);
            report.items.push(item);
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_disabled() {
        let t = "Name Version Rev Tracking Publisher Notes\ncore20 1 100 latest/stable canonical** base,disabled\ncore20 2 200 latest/stable canonical** base\nvlc 3 7 latest/stable videolan disabled\n";
        assert_eq!(
            super::parse_disabled(t),
            [
                ("core20".to_string(), "100".to_string()),
                ("vlc".to_string(), "7".to_string())
            ]
        );
    }
}
