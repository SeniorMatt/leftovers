//! `leftovers`: config/data/state/cache entries no installed software accounts for
//! matching rules are in `crate::leftovers`

use anyhow::Result;

use super::{Cleaner, Detection, Mode};
use crate::context::Ctx;
use crate::item::Report;
use crate::{leftovers, providers};

pub struct Leftovers;

impl Cleaner for Leftovers {
    fn id(&self) -> &'static str {
        "leftovers"
    }

    fn description(&self) -> &'static str {
        "config/data/state/cache entries of software that is no longer installed"
    }

    fn mode(&self) -> Mode {
        Mode::Select
    }

    fn detect(&self, cx: &Ctx) -> Detection {
        let n = [
            &cx.config_home,
            &cx.data_home,
            &cx.state_home,
            &cx.cache_home,
        ]
        .iter()
        .filter(|d| d.is_dir())
        .count();
        if n == 0 {
            Detection::Missing("no XDG directories exist".into())
        } else {
            Detection::Found(format!("{n} XDG directories"))
        }
    }

    fn scan(&self, cx: &Ctx) -> Result<Report> {
        let tokens = providers::build_tokens(cx);
        let mut report = Report {
            items: leftovers::scan(cx, &tokens),
            ..Report::default()
        };
        if cx.scan_home {
            report.notes.push(
                "$HOME dotfiles are never pre-selected: tick them by hand in `leftovers clean`"
                    .into(),
            );
        }
        Ok(report)
    }
}
