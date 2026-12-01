//! `devcache`: REPORT ONLY. Sizes of developer tool caches with the command that would clean
//! each. leftovers never cleans these itself.

use std::path::PathBuf;

use anyhow::Result;

use super::{Cleaner, Detection};
use crate::context::Ctx;
use crate::fsutil::tree_info;
use crate::item::{Item, Report};

pub struct DevCache;

/// A cache location: relative to `$HOME`, or to an XDG base.
enum Base {
    Home,
    Cache,
    Data,
    Config,
}

/// (name, [(base, relative path)], how to clean)
type Entry = (&'static str, &'static [(Base, &'static str)], &'static str);

const TABLE: &[Entry] = &[
    (
        "cargo",
        &[(Base::Home, ".cargo/registry"), (Base::Home, ".cargo/git")],
        "cargo cache --autoclean   (or: rm -rf ~/.cargo/registry/cache)",
    ),
    (
        "npm",
        &[(Base::Home, ".npm/_cacache")],
        "npm cache clean --force",
    ),
    (
        "yarn",
        &[(Base::Cache, "yarn"), (Base::Home, ".yarn/cache")],
        "yarn cache clean",
    ),
    (
        "pnpm",
        &[(Base::Data, "pnpm/store"), (Base::Cache, "pnpm")],
        "pnpm store prune",
    ),
    ("pip", &[(Base::Cache, "pip")], "pip cache purge"),
    (
        "go",
        &[(Base::Home, "go/pkg/mod"), (Base::Cache, "go-build")],
        "go clean -cache -modcache",
    ),
    (
        "nuget",
        &[(Base::Home, ".nuget/packages"), (Base::Data, "NuGet")],
        "dotnet nuget locals all --clear",
    ),
    (
        "gradle",
        &[(Base::Home, ".gradle/caches")],
        "rm -rf ~/.gradle/caches   (re-downloaded on demand)",
    ),
    (
        "maven",
        &[(Base::Home, ".m2/repository")],
        "rm -rf ~/.m2/repository   (re-downloaded on demand)",
    ),
    (
        "godot",
        &[
            (Base::Cache, "godot"),
            (Base::Data, "godot/export_templates"),
        ],
        "rm -rf ~/.cache/godot ~/.local/share/godot/export_templates",
    ),
    (
        "unity",
        &[(Base::Cache, "unity3d"), (Base::Config, "unity3d/cache")],
        "rm -rf ~/.cache/unity3d ~/.config/unity3d/cache",
    ),
    (
        "bun",
        &[(Base::Home, ".bun/install/cache")],
        "bun pm cache rm",
    ),
    ("deno", &[(Base::Cache, "deno")], "deno clean"),
    (
        "ccache",
        &[(Base::Cache, "ccache"), (Base::Home, ".ccache")],
        "ccache -C",
    ),
    (
        "sccache",
        &[(Base::Cache, "sccache")],
        "sccache --stop-server; rm -rf ~/.cache/sccache",
    ),
    (
        "composer",
        &[(Base::Cache, "composer")],
        "composer clear-cache",
    ),
    (
        "rustup",
        &[(Base::Home, ".rustup/toolchains")],
        "rustup toolchain list; rustup toolchain uninstall <name>",
    ),
];

fn resolve(cx: &Ctx, base: &Base, rel: &str) -> PathBuf {
    match base {
        Base::Home => cx.home.join(rel),
        Base::Cache => cx.cache_home.join(rel),
        Base::Data => cx.data_home.join(rel),
        Base::Config => cx.config_home.join(rel),
    }
}

fn existing(cx: &Ctx, paths: &[(Base, &str)]) -> Vec<PathBuf> {
    paths
        .iter()
        .map(|(b, r)| resolve(cx, b, r))
        .filter(|p| p.exists())
        .collect()
}

impl Cleaner for DevCache {
    fn id(&self) -> &'static str {
        "devcache"
    }

    fn description(&self) -> &'static str {
        "developer tool caches (report only, never cleaned by leftovers)"
    }

    fn mode(&self) -> super::Mode {
        super::Mode::Report
    }

    fn claims(&self, cx: &Ctx) -> Vec<PathBuf> {
        TABLE
            .iter()
            .flat_map(|(_, paths, _)| existing(cx, paths))
            .collect()
    }

    fn detect(&self, cx: &Ctx) -> Detection {
        let n = TABLE
            .iter()
            .filter(|(_, paths, _)| !existing(cx, paths).is_empty())
            .count();
        if n == 0 {
            Detection::Missing("no known developer caches found".into())
        } else {
            Detection::Found(format!("{n} caches"))
        }
    }

    fn scan(&self, cx: &Ctx) -> Result<Report> {
        let mut report = Report::default();
        for (name, paths, cmd) in TABLE {
            let found = existing(cx, paths);
            if found.is_empty() {
                continue;
            }
            let size = found.iter().map(|p| tree_info(p).size).sum();
            report
                .items
                .push(Item::info(*name, size, format!("clean with: {cmd}")));
        }
        Ok(report)
    }
}
