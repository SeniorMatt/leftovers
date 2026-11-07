//! `coredumps`: systemd coredumps in `/var/lib/systemd/coredump`, removed with sudo.

use std::path::Path;

use anyhow::Result;

use super::{Cleaner, Detection};
use crate::context::Ctx;
use crate::fsutil::tree_info;
use crate::item::{Batch, Item, Report};

pub struct Coredumps;

const DIR: &str = "/var/lib/systemd/coredump";

impl Cleaner for Coredumps {
    fn id(&self) -> &'static str {
        "coredumps"
    }

    fn description(&self) -> &'static str {
        "systemd coredumps (/var/lib/systemd/coredump)"
    }

    fn detect(&self, _cx: &Ctx) -> Detection {
        if Path::new(DIR).is_dir() {
            Detection::Found(format!("{DIR} exists"))
        } else {
            Detection::Missing(format!("{DIR} does not exist"))
        }
    }

    fn scan(&self, _cx: &Ctx) -> Result<Report> {
        let mut report = Report::default();
        let size = tree_info(Path::new(DIR)).size;
        match std::fs::read_dir(DIR).map(|mut rd| rd.next().is_some()) {
            Ok(false) => {}
            Ok(true) => {
                report.items.push(Item::info(DIR, size, "coredumps"));
                report.batches.push(Batch {
                    argv: ["sudo", "find", DIR, "-mindepth", "1", "-delete"]
                        .map(String::from)
                        .to_vec(),
                    size,
                });
            }
            Err(_) => {
                // Directory exists but is root-only: we cannot size it, still offer the removal.
                report
                    .items
                    .push(Item::info(DIR, 0, "size unknown (root-only directory)"));
                report.batches.push(Batch {
                    argv: ["sudo", "find", DIR, "-mindepth", "1", "-delete"]
                        .map(String::from)
                        .to_vec(),
                    size: 0,
                });
            }
        }
        Ok(report)
    }
}
