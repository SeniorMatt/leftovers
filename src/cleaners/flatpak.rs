//! `flatpak`: unused runtimes and extensions (`flatpak uninstall --unused`).

use anyhow::Result;

use super::{Cleaner, Detection};
use crate::context::Ctx;
use crate::item::{Batch, Item, Report};

pub struct Flatpak;

/// Parse the numbered list printed by `flatpak uninstall --unused --assumeno`
/// (lines like ` 1.  org.freedesktop.Platform.GL.default  23.08  r`).
pub fn parse_unused(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let n = it.next()?;
            (n.strip_suffix('.')?.chars().all(|c| c.is_ascii_digit()))
                .then(|| it.next().map(String::from))?
        })
        .collect()
}

impl Cleaner for Flatpak {
    fn id(&self) -> &'static str {
        "flatpak"
    }

    fn description(&self) -> &'static str {
        "unused Flatpak runtimes and extensions"
    }

    fn detect(&self, cx: &Ctx) -> Detection {
        if cx.has("flatpak") {
            Detection::Found("flatpak available".into())
        } else {
            Detection::Missing("flatpak not found in PATH".into())
        }
    }

    fn scan(&self, cx: &Ctx) -> Result<Report> {
        let mut report = Report::default();
        for scope in ["user", "system"] {
            let flag = format!("--{scope}");
            // --assumeno makes flatpak print what it would remove, then decline (non-zero exit).
            let out = cx.run(&["flatpak", "uninstall", &flag, "--unused", "--assumeno"])?;
            let ids = parse_unused(&out.stdout);
            if ids.is_empty() {
                continue;
            }
            for id in ids {
                report
                    .items
                    .push(Item::info(id, 0, format!("unused ({scope})")));
            }
            report.batches.push(Batch {
                argv: ["flatpak", "uninstall", &flag, "--unused", "-y"]
                    .map(String::from)
                    .to_vec(),
                size: 0,
            });
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_unused_list() {
        let t = "Info: x\n\n        ID                          Branch Op\n 1.     org.freedesktop.Platform.GL 23.08  r\n 2.     org.gnome.Platform          45     r\n";
        assert_eq!(
            super::parse_unused(t),
            ["org.freedesktop.Platform.GL", "org.gnome.Platform"]
        );
    }
}
