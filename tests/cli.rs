//! Integration tests: run the binary against a fake HOME with XDG_* set and an empty PATH
//! (so no external inventory tools interfere).

use std::fs::{self, File};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, SystemTime};

fn set_age(path: &Path, days: u64) {
    let t = SystemTime::now() - Duration::from_secs(days * 86_400);
    let f = File::open(path).unwrap();
    f.set_modified(t).unwrap();
}

fn leftovers(home: &Path, args: &[&str]) -> (String, bool) {
    let empty = home.join("emptybin");
    fs::create_dir_all(&empty).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_leftovers"))
        .args(args)
        .env_clear()
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("XDG_DATA_HOME", home.join(".local/share"))
        .env("XDG_STATE_HOME", home.join(".local/state"))
        .env("XDG_CACHE_HOME", home.join(".cache"))
        .env("PATH", &empty)
        .env("LEFTOVERS_TEST_ALLOW_ROOT", "1")
        .output()
        .unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        out.status.success(),
    )
}

fn fixture() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let h = d.path();
    let cfg = h.join(".config");
    fs::create_dir_all(h.join(".local/share/applications")).unwrap();
    fs::create_dir_all(&cfg).unwrap();
    fs::write(
        h.join(".local/share/applications/live.desktop"),
        "[Desktop Entry]\nName=Live\nExec=/usr/bin/zzqxlauncher %U\nIcon=zzqxicon\n",
    )
    .unwrap();
    fs::create_dir_all(cfg.join("zzqxlauncher")).unwrap(); // exact (Exec)
    fs::create_dir_all(cfg.join("zzqxicon.conf")).unwrap(); // exact (Icon, suffix stripped)
    fs::create_dir_all(cfg.join("zzqxlauncherextra")).unwrap(); // partial
    fs::create_dir_all(cfg.join("oldgone")).unwrap(); // old, no match
    fs::write(cfg.join("oldgone/data"), "x").unwrap();
    fs::write(cfg.join("goneapprc"), "x").unwrap(); // old single file
    fs::create_dir_all(cfg.join("freshgone")).unwrap(); // recent, no match: still likely (age is not used)
    for n in ["oldgone/data", "oldgone", "goneapprc"] {
        set_age(&cfg.join(n), 400);
    }
    for n in ["zzqxlauncher", "zzqxicon.conf", "zzqxlauncherextra"] {
        set_age(&cfg.join(n), 400);
    }
    d
}

fn line<'a>(out: &'a str, needle: &str) -> &'a str {
    out.lines()
        .find(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("no line with {needle} in:\n{out}"))
}

#[test]
fn scan_classifies_entries() {
    let d = fixture();
    let (out, ok) = leftovers(d.path(), &["scan", "leftovers"]);
    assert!(ok, "{out}");
    assert!(line(&out, "oldgone").contains("likely") && line(&out, "oldgone").contains("no match"));
    assert!(line(&out, "goneapprc").contains("likely"));
    assert!(
        line(&out, "freshgone").contains("likely") && line(&out, "freshgone").contains("no match")
    );
    assert!(
        line(&out, "zzqxlauncherextra").contains("unsure")
            && line(&out, "zzqxlauncherextra").contains("partial")
    );
    // In-use entries are hidden without -v.
    assert!(!out.lines().any(|l| l.contains("zzqxicon")), "{out}");
    let (out, _) = leftovers(d.path(), &["-v", "scan", "leftovers"]);
    assert!(line(&out, "zzqxicon").contains("in-use"));
}

#[test]
fn explain_and_ignore() {
    let d = fixture();
    let p = d.path().join(".config/zzqxlauncherextra");
    let (out, ok) = leftovers(d.path(), &["explain", p.to_str().unwrap()]);
    assert!(ok);
    assert!(line(&out, "class:").contains("unsure"));
    assert!(line(&out, "normalized:").contains("zzqxlauncherextra"));
    assert!(out.contains("partial zzqxlauncher (desktop)"), "{out}");

    let old = d.path().join(".config/oldgone");
    let (out, _) = leftovers(d.path(), &["explain", old.to_str().unwrap()]);
    assert!(line(&out, "class:").contains("likely"));

    let (out, ok) = leftovers(d.path(), &["ignore", old.to_str().unwrap()]);
    assert!(ok && out.contains("added"), "{out}");
    let (out, _) = leftovers(d.path(), &["ignore", old.to_str().unwrap()]);
    assert!(out.contains("already"), "{out}");
    let (out, _) = leftovers(d.path(), &["scan", "leftovers"]);
    assert!(line(&out, "oldgone").contains("kept"), "{out}");
}

#[test]
fn unknown_cleaner_is_usage_error() {
    let d = fixture();
    let empty = d.path().join("emptybin");
    fs::create_dir_all(&empty).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_leftovers"))
        .args(["scan", "nonsense"])
        .env("HOME", d.path())
        .env("LEFTOVERS_TEST_ALLOW_ROOT", "1")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("leftovers"));
}

#[test]
fn clean_dry_run_changes_nothing() {
    let d = fixture();
    let (out, ok) = leftovers(d.path(), &["clean", "-n", "-y", "leftovers"]);
    assert!(ok, "{out}");
    assert!(
        out.lines()
            .any(|l| l.contains("would trash") && l.contains("oldgone")),
        "{out}"
    );
    assert!(
        !out.lines()
            .any(|l| l.contains("would trash") && l.contains("zzqxlauncherextra")),
        "{out}"
    );
    assert!(d.path().join(".config/oldgone").exists());
}

#[test]
fn home_dotfiles_are_never_auto_selected() {
    let d = fixture();
    let h = d.path();
    fs::write(h.join(".zzqxoldtoolrc"), "x").unwrap();
    set_age(&h.join(".zzqxoldtoolrc"), 400);
    // Shown as likely in the report...
    let (out, ok) = leftovers(h, &["scan", "leftovers"]);
    assert!(ok && out.contains(".zzqxoldtoolrc"), "{out}");
    // ...but -y never takes it; XDG leftovers still go.
    let (out, ok) = leftovers(h, &["clean", "-n", "-y", "leftovers"]);
    assert!(ok, "{out}");
    assert!(
        !out.lines()
            .any(|l| l.starts_with("would") && l.contains(".zzqxoldtoolrc")),
        "{out}"
    );
    assert!(
        out.lines()
            .any(|l| l.starts_with("would") && l.contains("oldgone")),
        "{out}"
    );
}

#[test]
fn name_parts_count_as_in_use() {
    let d = fixture();
    let p = d.path().join(".config/zzqxlauncher-pluginsrc");
    fs::write(&p, "x").unwrap();
    set_age(&p, 400);
    let (out, ok) = leftovers(d.path(), &["explain", p.to_str().unwrap()]);
    assert!(ok, "{out}");
    assert!(line(&out, "class:").contains("in-use"), "{out}");
    assert!(line(&out, "reason:").contains("first part"), "{out}");
}

#[test]
fn claimed_paths_and_git_repos_are_not_leftovers() {
    let d = fixture();
    let h = d.path();
    // ~/.nuget/packages is a devcache entry: ~/.nuget must not be offered by leftovers.
    fs::create_dir_all(h.join(".nuget/packages")).unwrap();
    // A git repository is the user's own data.
    fs::create_dir_all(h.join(".dotfiles/.git")).unwrap();
    for n in [".nuget/packages", ".nuget", ".dotfiles/.git", ".dotfiles"] {
        set_age(&h.join(n), 400);
    }
    let (out, ok) = leftovers(h, &["-v", "scan", "leftovers"]);
    assert!(ok, "{out}");
    assert!(
        line(&out, ".nuget").contains("in-use") && line(&out, ".nuget").contains("devcache"),
        "{out}"
    );
    assert!(
        line(&out, ".dotfiles").contains("in-use") && line(&out, ".dotfiles").contains("git"),
        "{out}"
    );
}
