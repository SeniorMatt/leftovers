//! Runtime context: resolved directories, configuration, output settings, a cached `which`,
//! and the single command runner every external command goes through.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{anyhow, Context, Result};

use crate::config::Config;

/// Captured result of a read-only command.
#[derive(Debug)]
pub struct CmdOutput {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

/// Everything a provider or cleaner needs to know about the environment.
pub struct Ctx {
    pub home: PathBuf,
    pub config_home: PathBuf,
    pub data_home: PathBuf,
    pub state_home: PathBuf,
    pub cache_home: PathBuf,
    pub config: Config,
    pub verbose: u8,
    pub quiet: bool,
    pub color: bool,
    /// Mutating commands are printed instead of executed.
    pub dry_run: bool,
    /// Also scan dotfiles directly in `$HOME`.
    pub scan_home: bool,
    /// Allow acting on `$HOME` dotfiles (otherwise report-only).
    pub clean_home: bool,
    which_cache: RefCell<HashMap<String, Option<PathBuf>>>,
}

/// Value of an XDG variable if set to an absolute path, else `home/<default>`.
fn xdg(var: &str, home: &Path, default: &str) -> PathBuf {
    match std::env::var_os(var) {
        Some(v) if Path::new(&v).is_absolute() => PathBuf::from(v),
        _ => home.join(default),
    }
}

impl Ctx {
    /// Build from the process environment (`$HOME`, `$XDG_*`).
    pub fn from_env(config: Config) -> Result<Ctx> {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .ok_or_else(|| anyhow!("$HOME is not set to an absolute path"))?;
        let mut cx = Ctx::with_home(home.clone());
        cx.config_home = xdg("XDG_CONFIG_HOME", &home, ".config");
        cx.data_home = xdg("XDG_DATA_HOME", &home, ".local/share");
        cx.state_home = xdg("XDG_STATE_HOME", &home, ".local/state");
        cx.cache_home = xdg("XDG_CACHE_HOME", &home, ".cache");
        cx.config = config;
        Ok(cx)
    }

    /// Context with standard XDG defaults below `home` (ignores the environment).
    pub fn with_home(home: PathBuf) -> Ctx {
        Ctx {
            config_home: home.join(".config"),
            data_home: home.join(".local/share"),
            state_home: home.join(".local/state"),
            cache_home: home.join(".cache"),
            home,
            config: Config::default(),
            verbose: 0,
            quiet: false,
            color: false,
            dry_run: false,
            scan_home: false,
            clean_home: false,
            which_cache: RefCell::new(HashMap::new()),
        }
    }

    /// Where the user's config file lives.
    pub fn config_path(&self) -> PathBuf {
        self.config_home.join("leftovers").join("config.toml")
    }

    /// The four XDG base directories plus their usual parents; never removable themselves.
    pub fn protected_dirs(&self) -> Vec<PathBuf> {
        let mut v = vec![
            self.config_home.clone(),
            self.data_home.clone(),
            self.state_home.clone(),
            self.cache_home.clone(),
            self.home.join(".config"),
            self.home.join(".local"),
            self.home.join(".local/share"),
            self.home.join(".local/state"),
            self.home.join(".cache"),
        ];
        v.sort();
        v.dedup();
        v
    }

    /// Find `name` on `$PATH` (cached).
    pub fn which(&self, name: &str) -> Option<PathBuf> {
        if let Some(hit) = self.which_cache.borrow().get(name) {
            return hit.clone();
        }
        let found = std::env::var_os("PATH").and_then(|paths| {
            std::env::split_paths(&paths)
                .map(|d| d.join(name))
                .find(|p| is_executable(p))
        });
        self.which_cache
            .borrow_mut()
            .insert(name.to_string(), found.clone());
        found
    }

    /// Whether `name` is on `$PATH`.
    pub fn has(&self, name: &str) -> bool {
        self.which(name).is_some()
    }

    /// Log a message to stderr when verbosity is at least `level`.
    pub fn log(&self, level: u8, msg: impl AsRef<str>) {
        if self.verbose >= level {
            eprintln!("{}", msg.as_ref());
        }
    }

    /// Run a read-only command and capture its output (locale forced to C).
    /// Errors only when the program cannot be started; check `success` for the exit status.
    pub fn run(&self, argv: &[&str]) -> Result<CmdOutput> {
        let (prog, args) = argv.split_first().ok_or_else(|| anyhow!("empty command"))?;
        self.log(1, format!("+ {}", argv.join(" ")));
        let out = Command::new(prog)
            .args(args)
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .output()
            .with_context(|| format!("running `{}`", argv.join(" ")))?;
        Ok(CmdOutput {
            success: out.status.success(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }

    /// Like [`Ctx::run`] but a non-zero exit is an error carrying stderr.
    pub fn run_ok(&self, argv: &[&str]) -> Result<String> {
        let out = self.run(argv)?;
        if out.success {
            Ok(out.stdout)
        } else {
            Err(anyhow!(
                "`{}` failed: {}",
                argv.join(" "),
                out.stderr.trim()
            ))
        }
    }

    /// Run a state-changing command with inherited stdio (so `sudo` can prompt).
    /// In dry-run mode the command is printed and not executed.
    pub fn run_mutating(&self, argv: &[String]) -> Result<()> {
        let (prog, args) = argv.split_first().ok_or_else(|| anyhow!("empty command"))?;
        if self.dry_run {
            println!("would run: {}", argv.join(" "));
            return Ok(());
        }
        self.log(1, format!("+ {}", argv.join(" ")));
        let status = Command::new(prog)
            .args(args)
            .status()
            .with_context(|| format!("running `{}`", argv.join(" ")))?;
        if status.success() {
            Ok(())
        } else {
            Err(anyhow!("`{}` exited with {}", argv.join(" "), status))
        }
    }
}

fn is_executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}
