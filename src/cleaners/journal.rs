//! `journal`: systemd journal disk usage, vacuumed to the configured size
//! (`sudo journalctl --vacuum-size=<size>`).

use anyhow::Result;

use super::{Cleaner, Detection};
use crate::context::Ctx;
use crate::fsutil::parse_human_size;
use crate::item::{Batch, Item, Report};

pub struct Journal;

/// Parse "Archived and active journals take up 1.2G in the file system." into bytes.
pub fn parse_disk_usage(text: &str) -> Option<u64> {
    let rest = text.split("take up ").nth(1)?;
    parse_human_size(rest.split_whitespace().next()?)
}

impl Cleaner for Journal {
    fn id(&self) -> &'static str {
        "journal"
    }

    fn description(&self) -> &'static str {
        "systemd journal logs, vacuumed to the configured size"
    }

    fn detect(&self, cx: &Ctx) -> Detection {
        if cx.has("journalctl") {
            Detection::Found("journalctl available".into())
        } else {
            Detection::Missing("journalctl not found in PATH".into())
        }
    }

    fn scan(&self, cx: &Ctx) -> Result<Report> {
        let mut report = Report::default();
        let out = cx.run_ok(&["journalctl", "--disk-usage"])?;
        let Some(usage) = parse_disk_usage(&out) else {
            report
                .notes
                .push(format!("could not parse: {}", out.trim()));
            return Ok(report);
        };
        let target = &cx.config.journal_size;
        let limit = parse_human_size(target).unwrap_or(u64::MAX);
        let reason = if usage > limit {
            format!("vacuum to {target}")
        } else {
            format!("under the {target} limit, nothing to do")
        };
        report.items.push(Item::info("journal", usage, reason));
        if usage > limit {
            report.batches.push(Batch {
                argv: vec![
                    "sudo".into(),
                    "journalctl".into(),
                    format!("--vacuum-size={target}"),
                ],
                size: usage - limit,
            });
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_disk_usage() {
        let t = "Archived and active journals take up 1.2G in the file system.\n";
        assert_eq!(
            super::parse_disk_usage(t),
            Some((1.2 * 1024f64.powi(3)) as u64)
        );
        assert_eq!(
            super::parse_disk_usage("Archived and active journals take up 0B in the file system."),
            Some(0)
        );
        assert_eq!(super::parse_disk_usage("nonsense"), None);
    }
}
