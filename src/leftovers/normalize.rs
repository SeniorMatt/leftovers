//! Name normalization shared by entries and provider tokens.
//!
//! Rules: lowercase; drop one leading dot; drop one trailing `.conf`/`.ini`/`.json`/`.toml`/
//! `.list` suffix, or an `rc` suffix when at least two characters remain; then remove every
//! non-alphanumeric character.

const SUFFIXES: [&str; 5] = [".conf", ".ini", ".json", ".toml", ".list"];

/// Normalize a file, directory or token name for comparison.
pub fn normalize(name: &str) -> String {
    let lower = name.to_lowercase();
    let mut s = lower.strip_prefix('.').unwrap_or(&lower);
    let mut stripped = false;
    for suf in SUFFIXES {
        if let Some(rest) = s.strip_suffix(suf) {
            if !rest.is_empty() {
                s = rest;
                stripped = true;
            }
            break;
        }
    }
    if !stripped {
        if let Some(rest) = s.strip_suffix("rc") {
            if rest.chars().filter(|c| c.is_alphanumeric()).count() >= 2 {
                s = rest;
            }
        }
    }
    s.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Suffixes apps append to a name for state, stats or settings files (`dolphinstaterc`,
/// `kactivitymanagerd-statsrc`, `kwinrc`). Longest first.
const STATE_SUFFIXES: [&str; 6] = ["staterc", "statsrc", "history", "config", "state", "rc"];

/// Cache/backup extensions that are noise in a name (`plasma_theme_x.kcache`, `foo.xbel.bak`).
const NOISE_EXTENSIONS: [&str; 6] = [".kcache", ".cache", ".bak", ".old", ".xbel", ".tdb"];

fn strip_state_suffix(s: &str) -> &str {
    for suf in STATE_SUFFIXES {
        if let Some(rest) = s.strip_suffix(suf) {
            if rest.chars().count() >= 2 {
                return rest;
            }
        }
    }
    s
}

/// Extra normalized forms of a name that an app's name token may match EXACTLY, beyond
/// [`normalize`]. Each comes with a short label for the reason column:
///
/// * `state suffix`: the whole name with a state/settings suffix removed
///   (`TelegramDesktopstaterc` -> `telegramdesktop`);
/// * `first part`: the part before the first `-`, `_` or `.`, suffixes removed, at least 3 chars
///   (`kate-externaltoolspluginrc` -> `kate`, `kwinrc.bak-kiri` -> `kwin`,
///   `plasma_theme_default.kcache` -> `plasma`);
/// * `reverse-DNS id`: the last component of a reverse-DNS name
///   (`UserFeedback.org.kde.dolphin` -> `dolphin`).
pub fn stems(name: &str) -> Vec<(String, &'static str)> {
    let lower = name.to_lowercase();
    let mut s: &str = lower.strip_prefix('.').unwrap_or(&lower);
    loop {
        let before = s;
        for ext in NOISE_EXTENSIONS.iter().chain(SUFFIXES.iter()) {
            if let Some(rest) = s.strip_suffix(ext) {
                if !rest.is_empty() {
                    s = rest;
                }
            }
        }
        if s == before {
            break;
        }
    }
    let alnum = |t: &str| -> String { t.chars().filter(|c| c.is_alphanumeric()).collect() };
    let mut out: Vec<(String, &'static str)> = Vec::new();
    let mut push = |v: String, label: &'static str| {
        if v.chars().count() >= 2 && !out.iter().any(|(o, _)| *o == v) {
            out.push((v, label));
        }
    };

    let whole = alnum(strip_state_suffix(s));
    let unversioned = whole
        .trim_end_matches(|c: char| c.is_ascii_digit())
        .to_string();
    // A lone trailing 1 is how copies are named (`zen1`); see classify's copy check.
    let copy_like = &whole[unversioned.len()..] == "1";
    push(whole, "state suffix");
    if unversioned.chars().count() >= 3 && !copy_like {
        push(unversioned, "version number");
    }

    let parts: Vec<&str> = s
        .split(['-', '_', '.', ' '])
        .filter(|p| !p.is_empty())
        .collect();
    if parts.len() > 1 {
        let first = alnum(strip_state_suffix(parts[0]));
        if first.chars().count() >= 3 {
            push(first, "first part");
        }
    }
    let dots: Vec<&str> = s.split('.').filter(|p| !p.is_empty()).collect();
    let rdns = dots.len() >= 3
        || dots
            .iter()
            .any(|p| matches!(*p, "org" | "com" | "io" | "net" | "de" | "dev" | "app"));
    if dots.len() >= 2 && rdns {
        if let Some(last) = dots.last() {
            push(alnum(strip_state_suffix(last)), "reverse-DNS id");
        }
    }
    let full = normalize(name);
    out.retain(|(v, _)| *v != full);
    out
}

#[cfg(test)]
mod tests {
    use super::{normalize, stems};

    fn has(name: &str, want: &str) -> bool {
        stems(name).iter().any(|(s, _)| s == want)
    }

    #[test]
    fn stem_cases() {
        assert!(has("dolphinstaterc", "dolphin"));
        assert!(has("TelegramDesktopstaterc", "telegramdesktop"));
        assert!(has("kate-externaltoolspluginrc", "kate"));
        assert!(has("kwinrc.bak-kiri", "kwin"));
        assert!(has("kwinrc.before-niri-convert", "kwin"));
        assert!(has("plasma_theme_darkly.kcache", "plasma"));
        assert!(has("plasma-org.kde.plasma.desktop-appletsrc", "plasma"));
        assert!(has("UserFeedback.org.kde.dolphin", "dolphin"));
        assert!(has("kactivitymanagerd-statsrc", "kactivitymanagerd"));
        assert!(has("xdg-desktop-portal-kdestaterc", "xdgdesktopportalkde"));
        assert!(has(".zsh_history", "zsh"));
        assert!(has(".gitconfig", "git"));
        // Two-letter first parts are not used.
        assert!(!has("qt-libadwaita", "qt"));
    }

    #[test]
    fn cases() {
        assert_eq!(normalize("foorc"), "foo");
        assert_eq!(normalize("Foo.conf"), "foo");
        assert_eq!(normalize(".foo-bar.json"), "foobar");
        assert_eq!(normalize("org.gnome.Foo"), "orggnomefoo");
        assert_eq!(normalize(".vimrc"), "vim");
        assert_eq!(normalize("rc"), "rc");
        assert_eq!(normalize("a.list"), "a");
        assert_eq!(normalize(".conf"), "conf");
    }
}
