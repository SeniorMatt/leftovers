//! `containers`: REPORT ONLY. docker / podman disk usage and the prune command.

use anyhow::Result;

use super::{Cleaner, Detection, Mode};
use crate::context::Ctx;
use crate::fsutil::parse_human_size;
use crate::item::{Item, Report};

pub struct Containers;

const TOOLS: [&str; 2] = ["docker", "podman"];
const FORMAT: &str = "{{.Type}}|{{.Size}}|{{.Reclaimable}}";

/// Run `<tool> system df`; Err(reason) when the tool or its daemon is unavailable.
fn df(cx: &Ctx, tool: &str) -> Result<String, String> {
    if !cx.has(tool) {
        return Err(format!("{tool} not found in PATH"));
    }
    match cx.run(&[tool, "system", "df", "--format", FORMAT]) {
        Ok(o) if o.success => Ok(o.stdout),
        Ok(o) => Err(format!(
            "{tool} not reachable: {}",
            o.stderr.lines().next().unwrap_or("failed").trim()
        )),
        Err(e) => Err(format!("{tool}: {e:#}")),
    }
}

/// Parse `Type|Size|Reclaimable` rows into (type, total, reclaimable) bytes.
pub fn parse_df(text: &str) -> Vec<(String, u64, u64)> {
    text.lines()
        .filter_map(|l| {
            let mut f = l.split('|');
            let ty = f.next()?.trim().to_string();
            let size = parse_human_size(f.next()?.trim())?;
            let rec = f
                .next()?
                .split_whitespace()
                .next()
                .and_then(parse_human_size)
                .unwrap_or(0);
            Some((ty, size, rec))
        })
        .collect()
}

impl Cleaner for Containers {
    fn id(&self) -> &'static str {
        "containers"
    }

    fn description(&self) -> &'static str {
        "docker/podman disk usage (report only)"
    }

    fn mode(&self) -> Mode {
        Mode::Report
    }

    fn detect(&self, cx: &Ctx) -> Detection {
        let results: Vec<_> = TOOLS.iter().map(|t| (t, df(cx, t))).collect();
        let ok: Vec<&str> = results
            .iter()
            .filter(|(_, r)| r.is_ok())
            .map(|(t, _)| **t)
            .collect();
        if ok.is_empty() {
            let why: Vec<String> = results.into_iter().filter_map(|(_, r)| r.err()).collect();
            Detection::Missing(why.join("; "))
        } else {
            Detection::Found(ok.join(", "))
        }
    }

    fn scan(&self, cx: &Ctx) -> Result<Report> {
        let mut report = Report::default();
        for tool in TOOLS {
            let Ok(out) = df(cx, tool) else { continue };
            for (ty, size, rec) in parse_df(&out) {
                report.items.push(Item::info(
                    format!("{tool}: {ty}"),
                    rec,
                    format!(
                        "reclaimable of {}; prune with: {tool} system prune",
                        crate::fsutil::human(size)
                    ),
                ));
            }
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_df() {
        let t = "Images|1.2GB|600MB (50%)\nBuild Cache|0B|0B\n";
        assert_eq!(
            super::parse_df(t),
            [
                ("Images".into(), 1_200_000_000, 600_000_000),
                ("Build Cache".into(), 0, 0)
            ]
        );
    }
}
