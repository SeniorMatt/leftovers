//! `launchers`: `.desktop` files in `$XDG_DATA_HOME/applications` and `$XDG_CONFIG_HOME/autostart`
//! that start something which is gone: a missing program (`Exec` or `TryExec`), an uninstalled
//! Flatpak app (`flatpak run <id>`) or an uninstalled Steam game (`steam://rungameid/<id>`).
//! Entries with `Hidden=true` deliberately mask another entry and are left alone; Steam games are
//! only judged when every Steam library is reachable.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;

use super::{Action, Cleaner, Detection, Mode};
use crate::context::Ctx;
use crate::desktop_entry::{self, split_exec};
use crate::fsutil::{kept_by, tree_info};
use crate::item::{Class, Item, Report};
use crate::providers::flatpak::installed_apps;
use crate::steam;

pub struct Launchers;

fn dirs(cx: &Ctx) -> Vec<PathBuf> {
    vec![
        cx.data_home.join("applications"),
        cx.config_home.join("autostart"),
    ]
}

/// Every `.desktop` file below `dir` (symlinks are listed, never followed into).
fn desktop_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            match e.file_type() {
                Ok(t) if t.is_dir() => stack.push(p),
                Ok(_) if p.extension().is_some_and(|x| x == "desktop") => out.push(p),
                _ => {}
            }
        }
    }
    out
}

/// What the rest of the system knows, gathered once per scan.
struct Known {
    /// Installed Flatpak app ids; `None` when they cannot be listed (then not judged).
    flatpaks: Option<HashSet<String>>,
    /// Installed Steam app ids; `None` without Steam or with an unreachable library.
    steam_ids: Option<HashSet<String>>,
}

impl Known {
    fn gather(cx: &Ctx) -> Known {
        let flatpaks = if cx.has("flatpak") {
            installed_apps(cx).ok().map(|v| v.into_iter().collect())
        } else {
            None
        };
        let roots = steam::roots(cx);
        let steam_ids = if roots.is_empty() {
            None
        } else {
            let mut warnings = Vec::new();
            let (libs, complete) = steam::libraries(cx, &roots, &mut warnings);
            complete.then(|| steam::installed_ids(&libs))
        };
        Known {
            flatpaks,
            steam_ids,
        }
    }
}

fn program_exists(cx: &Ctx, prog: &str) -> bool {
    if prog.contains('/') {
        // Follows symlinks on purpose: a link to a removed AppImage is a missing program.
        Path::new(prog).exists()
    } else {
        cx.which(prog).is_some()
    }
}

/// The Steam app id in a `steam://rungameid/<id>` or `steam://run/<id>` argument.
pub fn steam_game_id(arg: &str) -> Option<&str> {
    let rest = arg
        .split("steam://rungameid/")
        .nth(1)
        .or_else(|| arg.split("steam://run/").nth(1))?;
    let id = rest.split(|c: char| !c.is_ascii_digit()).next()?;
    (!id.is_empty()).then_some(id)
}

/// Why the entry is broken, or `None` when it still works (or cannot be judged).
fn broken(cx: &Ctx, text: &str, known: &Known) -> Option<String> {
    let entry = desktop_entry::parse(text);
    if entry.hidden {
        return None;
    }
    if let Some(t) = &entry.try_exec {
        if !program_exists(cx, t) {
            return Some(format!("TryExec not found: {t}"));
        }
    }
    let argv = split_exec(entry.exec.as_deref()?);
    let mut args = argv
        .iter()
        .skip_while(|a| {
            a.rsplit('/').next() == Some("env") || (a.contains('=') && !a.starts_with('/'))
        })
        .skip_while(|a| a.starts_with('-'));
    let prog = args.next()?;
    if !program_exists(cx, prog) {
        return Some(format!("program not found: {prog}"));
    }
    let rest: Vec<&String> = args.collect();
    if prog.rsplit('/').next() == Some("flatpak") {
        if let (Some(installed), Some(i)) = (&known.flatpaks, rest.iter().position(|a| *a == "run"))
        {
            if let Some(id) = rest[i + 1..].iter().find(|a| !a.starts_with('-')) {
                if !installed.contains(id.as_str()) {
                    return Some(format!("Flatpak app not installed: {id}"));
                }
            }
        }
    }
    if let Some(id) = rest.iter().find_map(|a| steam_game_id(a)) {
        if let Some(installed) = &known.steam_ids {
            if !installed.contains(id) {
                return Some(format!("Steam game not installed: {id}"));
            }
        }
    }
    None
}

impl Cleaner for Launchers {
    fn id(&self) -> &'static str {
        "launchers"
    }

    fn description(&self) -> &'static str {
        "menu and autostart entries whose program, Flatpak app or Steam game is gone"
    }

    fn mode(&self) -> Mode {
        Mode::Select
    }

    fn detect(&self, cx: &Ctx) -> Detection {
        let n = dirs(cx).iter().filter(|d| d.is_dir()).count();
        if n == 0 {
            Detection::Missing("no user applications or autostart directory".into())
        } else {
            Detection::Found(format!("{n} launcher directories"))
        }
    }

    fn scan(&self, cx: &Ctx) -> Result<Report> {
        let mut report = Report::default();
        let known = Known::gather(cx);
        for dir in dirs(cx) {
            for path in desktop_files(&dir) {
                let reason = match fs::read_to_string(&path) {
                    Ok(text) => broken(cx, &text, &known),
                    // Only a dangling symlink is judged; other read errors are left alone.
                    Err(_) if !path.exists() => Some("broken symlink".into()),
                    Err(_) => None,
                };
                let Some(reason) = reason else { continue };
                let info = tree_info(&path);
                let kept = kept_by(cx, &path).is_some();
                let action = if kept {
                    Action::ReportOnly
                } else {
                    Action::Trash
                };
                let mut item = Item::path(path, info.size, Class::Likely, reason, action);
                item.age_days = info.age_days();
                item.kept = kept;
                report.items.push(item);
            }
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known() -> Known {
        Known {
            flatpaks: Some(["org.present.App".to_string()].into()),
            steam_ids: Some(["413150".to_string()].into()),
        }
    }

    #[test]
    fn judges_entries() {
        let cx = Ctx::with_home(std::env::temp_dir());
        let k = known();
        let e = |exec: &str| format!("[Desktop Entry]\nExec={exec}\n");
        assert_eq!(broken(&cx, &e("/bin/sh -c true"), &k), None);
        assert!(broken(&cx, &e("/nonexistent/app.AppImage %U"), &k)
            .unwrap()
            .starts_with("program not found"));
        assert!(broken(&cx, &e("env FOO=1 zzqx-missing-prog"), &k).is_some());
        assert_eq!(
            broken(&cx, "[Desktop Entry]\nExec=/nope\nHidden=true\n", &k),
            None
        );
        assert!(broken(&cx, "[Desktop Entry]\nTryExec=/nope\nExec=/bin/sh\n", &k).is_some());
        assert_eq!(
            broken(&cx, &e("/bin/sh steam://rungameid/413150"), &k),
            None
        );
        assert_eq!(
            broken(&cx, &e("/bin/sh steam://rungameid/999"), &k).as_deref(),
            Some("Steam game not installed: 999")
        );
    }

    #[test]
    fn steam_ids() {
        assert_eq!(steam_game_id("steam://rungameid/413150"), Some("413150"));
        assert_eq!(steam_game_id("steam://run/70/en"), Some("70"));
        assert_eq!(steam_game_id("--foo"), None);
    }
}
