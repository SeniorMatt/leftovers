//! Minimal parser for freedesktop `.desktop` files: only what leftover detection needs.

/// Selected keys of the `[Desktop Entry]` group.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct DesktopEntry {
    pub exec: Option<String>,
    pub icon: Option<String>,
    pub wm_class: Option<String>,
    pub try_exec: Option<String>,
    /// `Hidden=true`: the entry deliberately masks another one (e.g. a disabled autostart).
    pub hidden: bool,
}

/// Parse the `[Desktop Entry]` group; other groups and localized keys are ignored.
pub fn parse(text: &str) -> DesktopEntry {
    let mut e = DesktopEntry::default();
    let mut in_main = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_main = line == "[Desktop Entry]";
            continue;
        }
        if !in_main || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let v = v.trim();
        if v.is_empty() {
            continue;
        }
        match k.trim() {
            "Exec" => e.exec = Some(v.to_string()),
            "Icon" => e.icon = Some(v.to_string()),
            "StartupWMClass" => e.wm_class = Some(v.to_string()),
            "TryExec" => e.try_exec = Some(v.to_string()),
            "Hidden" => e.hidden = v.eq_ignore_ascii_case("true"),
            _ => {}
        }
    }
    e
}

/// Split an `Exec` value on whitespace, honouring simple double and single quotes.
pub fn split_exec(exec: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    for c in exec.chars() {
        match c {
            '"' | '\'' if quote.is_none() => quote = Some(c),
            c if quote == Some(c) => quote = None,
            c if c.is_whitespace() && quote.is_none() => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn base(s: &str) -> String {
    s.rsplit('/').next().unwrap_or(s).to_string()
}

/// The program name an `Exec` line launches: the basename of the command, skipping `env`
/// and `VAR=value` prefixes. For `flatpak run` the `--command=` value is used; for `snap run`
/// the snap name. Shell wrappers yield `None`.
pub fn exec_command(exec: &str) -> Option<String> {
    let parts = split_exec(exec);
    let mut it = parts.iter().peekable();
    while let Some(p) = it.peek() {
        if base(p) == "env"
            || p.contains('=') && !p.starts_with('/')
            || p.starts_with('-') && base(p) != "env"
        {
            it.next();
        } else {
            break;
        }
    }
    let prog = it.next()?;
    let name = base(prog);
    match name.as_str() {
        "flatpak" => it.find_map(|a| a.strip_prefix("--command=").map(base)),
        "snap" => {
            let rest: Vec<_> = it.collect();
            rest.iter()
                .position(|a| *a == "run")
                .and_then(|i| rest.get(i + 1))
                .map(|a| base(a))
        }
        "sh" | "bash" | "zsh" | "dash" | "fish" | "sudo" | "pkexec" | "xdg-open" => None,
        _ if name.starts_with('%') => None,
        _ => Some(name),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn split_exec_quotes() {
        assert_eq!(
            super::split_exec(
                "flatpak run --command=bottles-cli 'com.usebottles.bottles' run -p \"My App\""
            ),
            [
                "flatpak",
                "run",
                "--command=bottles-cli",
                "com.usebottles.bottles",
                "run",
                "-p",
                "My App"
            ]
        );
    }

    use super::*;

    #[test]
    fn parses_main_group_only() {
        let t = "[Desktop Entry]\nName=Foo\nName[de]=Fuu\nExec=/usr/bin/foo --x %U\nIcon=foo-icon\nStartupWMClass=FooApp\n\n[Desktop Action new]\nExec=other\n";
        let e = parse(t);
        assert_eq!(e.exec.as_deref(), Some("/usr/bin/foo --x %U"));
        assert_eq!(e.icon.as_deref(), Some("foo-icon"));
        assert_eq!(e.wm_class.as_deref(), Some("FooApp"));
    }

    #[test]
    fn exec_names() {
        assert_eq!(exec_command("/usr/bin/foo --x %U").as_deref(), Some("foo"));
        assert_eq!(exec_command("env FOO=1 bar %f").as_deref(), Some("bar"));
        assert_eq!(
            exec_command("\"/opt/My App/run\" %u").as_deref(),
            Some("run")
        );
        assert_eq!(
            exec_command("/usr/bin/flatpak run --branch=stable --command=baz org.x.Baz @@u %U @@")
                .as_deref(),
            Some("baz")
        );
        assert_eq!(exec_command("snap run vlc").as_deref(), Some("vlc"));
        assert_eq!(exec_command("sh -c 'x'"), None);
    }
}
