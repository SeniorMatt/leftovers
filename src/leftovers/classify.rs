//! Classification of a name against the combined provider token set.
//!
//! * exact match of normalized names: [`Class::InUse`]
//! * partial match (one side is a prefix or suffix of the other, shorter side at least
//!   [`MIN_PARTIAL`] characters): [`Class::Unsure`]
//! * no match at all: [`Class::Likely`].
//!
//! Age is deliberately NOT used: copying or restoring a home folder resets every mtime, and apps
//! touch files they no longer need, so recency says little about whether software is installed.

use super::normalize::{normalize, stems};
use crate::item::Class;
use crate::providers::TokenSet;

/// Minimum length of the shorter side of a partial match.
pub const MIN_PARTIAL: usize = 4;

/// Freedesktop-spec locations and login-session files that exist whatever software is installed.
/// This is deliberately small: it is NOT a list of apps. Compared lowercase, leading dot removed.
/// Everything software-specific (gtk-3.0, dconf, pipewire, ssh, ...) is decided by the providers,
/// so it counts as in use only where that software is installed.
const SYSTEM_ENTRIES: &[&str] = &[
    "user-dirs.dirs",
    "user-dirs.locale",
    "mimeapps.list",
    "autostart",
    "fonts",
    "trash",
    "recently-used.xbel",
    "applications",
    "icons",
    "themes",
    "environment.d",
    "mime",
    "sounds",
    "menus",
    "desktop-directories",
    "thumbnails",
    // Generic shell / X session files in $HOME that belong to no single application.
    "profile",
    "xprofile",
    "xsession",
    "xsessionrc",
    "dmrc",
    "face",
    "face.icon",
    "local",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchKind {
    Exact,
    Partial,
}

/// One token that matched an entry.
#[derive(Clone, Debug)]
pub struct Match {
    pub token: String,
    pub providers: Vec<&'static str>,
    pub kind: MatchKind,
}

impl Match {
    /// "token (provider, provider)".
    pub fn describe(&self) -> String {
        format!("{} ({})", self.token, self.providers.join(", "))
    }
}

/// Final verdict with the evidence behind it.
#[derive(Clone, Debug)]
pub struct Classification {
    pub class: Class,
    pub reason: String,
}

/// Whether `a` and `b` (normalized, different) partially match.
pub fn is_partial(a: &str, b: &str) -> bool {
    if a == b {
        return false;
    }
    let (short, long) = if a.chars().count() <= b.chars().count() {
        (a, b)
    } else {
        (b, a)
    };
    short.chars().count() >= MIN_PARTIAL && (long.starts_with(short) || long.ends_with(short))
}

/// All exact and partial matches of an already-normalized name (exact first, then the
/// longest partial matches first).
pub fn find_matches(norm: &str, tokens: &TokenSet) -> Vec<Match> {
    let mut out = Vec::new();
    if let Some(p) = tokens.exact(norm) {
        out.push(Match {
            token: norm.to_string(),
            providers: p.iter().copied().collect(),
            kind: MatchKind::Exact,
        });
    }
    let mut partial: Vec<Match> = tokens
        .iter()
        .filter(|(t, _)| is_partial(norm, t))
        .map(|(t, p)| Match {
            token: t.clone(),
            providers: p.iter().copied().collect(),
            kind: MatchKind::Partial,
        })
        .collect();
    partial.sort_by_key(|m| std::cmp::Reverse(m.token.chars().count().min(norm.chars().count())));
    out.extend(partial);
    out
}

/// Folders that hold one subfolder per vendor/game (`unity3d/<Company>/<Game>`): never judged
/// as a whole, since some of the games inside may still be installed.
const CONTAINERS: &[&str] = &["unity3d"];

/// Entries whose name differs from the software that owns them: in use only when one of the
/// listed (normalized) tokens is installed; otherwise they are classified like any other entry.
/// Names are compared lowercase without the leading dot; a trailing `*` on a name or an owner
/// token matches by prefix (`ksycoca*` = `ksycoca6_en-GB_...`, `jre*` = any JRE package).
const OWNED_BY: &[(&str, &[&str])] = &[
    // KDE frameworks and Plasma: files named after a component, not after an app.
    ("ksycoca*", &["kservice", "kservice5"]),
    ("org.kde.unitconversion", &["kunitconversion"]),
    ("libkunitconversion", &["kunitconversion"]),
    (
        "kglobalshortcutsrc",
        &["kglobalacceld", "kglobalaccel", "plasmaworkspace"],
    ),
    (
        "kglobalshortcutsstaterc",
        &["kglobalacceld", "kglobalaccel", "plasmaworkspace"],
    ),
    ("user-places.xbel*", &["kio", "kio5"]),
    ("emaildefaults", &["kio", "kio5"]),
    ("trashrc", &["kio", "kio5"]),
    ("ktrashrc", &["kio", "kio5"]),
    ("filetypesrc", &["kdeclitools", "kio"]),
    ("powermanagementprofilesrc", &["powerdevil"]),
    ("ktimezonedrc", &["plasmaworkspace", "kded"]),
    ("kickerstaterc", &["plasmadesktop"]),
    ("plasmasessionrestorestaterc", &["plasmaworkspace"]),
    ("kdedefaults", &["plasmaworkspace"]),
    ("session", &["plasmaworkspace"]),
    ("baloofileinformationrc", &["baloo", "baloowidgets"]),
    ("icc", &["colord", "kwin"]),
    ("gtkrc-2.0", &["gtk2", "kdegtkconfig"]),
    // Qt itself.
    ("qtproject.conf", &["qt6base", "qt5base"]),
    ("trolltech.conf", &["qt5base", "qt6base"]),
    ("qtshadercache*", &["qt6base", "qt5base"]),
    // Libraries and services.
    ("event-sound-cache.tdb*", &["libcanberra"]),
    ("gvfs-metadata", &["gvfs"]),
    ("obexd", &["bluezobex", "bluez"]),
    ("jna", &["jre*", "jdk*", "java*"]),
    // zsh and its plugins (Powerlevel10k is often installed with git, not pacman).
    (
        "p10k*",
        &["zshthemepowerlevel10k", "zshthemepowerlevel10kgit", "zsh"],
    ),
    ("zcompdump*", &["zsh"]),
    // Proton / umu (GE-Proton, umu-launcher, launchers that use it).
    (
        "protonfixes",
        &[
            "umulauncher",
            "steam",
            "lutris",
            "heroicgameslauncher*",
            "faugus*",
        ],
    ),
    (
        "umu",
        &[
            "umulauncher",
            "steam",
            "lutris",
            "heroicgameslauncher*",
            "faugus*",
        ],
    ),
    ("pulse", &["libpulse", "pulseaudio", "pipewirepulse"]),
    ("pki", &["nss"]),
    ("keyrings", &["gnomekeyring"]),
    ("gtk-2.0", &["gtk2"]),
    ("gtk-3.0", &["gtk3"]),
    ("gtk-4.0", &["gtk4"]),
    ("inputrc", &["readline"]),
    ("xresources", &["xrdb", "xorgxrdb"]),
    ("xdefaults", &["xrdb", "xorgxrdb"]),
    ("xauthority", &["xauth", "xorgxauth"]),
];

/// The installed token that owns `name` through [`OWNED_BY`], with its providers.
fn owner(name: &str, tokens: &TokenSet) -> Option<String> {
    let lower = name.to_lowercase();
    let n = lower.strip_prefix('.').unwrap_or(&lower);
    let (_, owners) = OWNED_BY.iter().find(|(e, _)| match e.strip_suffix('*') {
        Some(prefix) => n.starts_with(prefix),
        None => *e == n,
    })?;
    let describe = |t: &str, p: &std::collections::BTreeSet<&'static str>| {
        let p: Vec<&str> = p.iter().copied().collect();
        format!("{t} ({})", p.join(", "))
    };
    owners.iter().find_map(|t| match t.strip_suffix('*') {
        Some(prefix) => tokens
            .iter()
            .find(|(k, _)| k.starts_with(prefix))
            .map(|(k, p)| describe(k, p)),
        None => tokens.exact(t).map(|p| describe(t, p)),
    })
}

/// Shortest installed token an entry name may START with to count as that app's file
/// (`katevirc` -> `kate`, `lesshst` -> `less`). 3-letter tokens only with a short remainder
/// (`viminfo` -> `vim`), so `gitkraken` is not taken for `git`'s.
const MIN_PREFIX: usize = 4;

/// The longest installed token that `norm` starts with, per [`MIN_PREFIX`].
fn prefix_owner(norm: &str, tokens: &TokenSet) -> Option<String> {
    tokens
        .iter()
        .filter(|(t, _)| {
            let n = t.chars().count();
            t.as_str() != norm
                && norm.starts_with(t.as_str())
                // Versions are the stems' job (`anki2`); `zen1` is the copy check's.
                && !norm[t.len()..].chars().all(|c| c.is_ascii_digit())
                && (n >= MIN_PREFIX || (n == 3 && norm.chars().count() - n <= 4))
        })
        .max_by_key(|(t, _)| t.chars().count())
        .map(|(t, p)| {
            let p: Vec<&str> = p.iter().copied().collect();
            format!("{t} ({}), name starts with it", p.join(", "))
        })
}

/// Whether `name` is generic system infrastructure or its own data.
pub fn is_system_entry(name: &str) -> bool {
    let lower = name.to_lowercase();
    let n = lower.strip_prefix('.').unwrap_or(&lower);
    n == "leftovers" || SYSTEM_ENTRIES.contains(&n)
}

/// Classify `name` (a file or directory name) given its age in days.
pub fn classify(name: &str, tokens: &TokenSet) -> Classification {
    if is_system_entry(name) {
        return Classification {
            class: Class::InUse,
            reason: "freedesktop/system".into(),
        };
    }
    if CONTAINERS.contains(&name.to_lowercase().trim_start_matches('.')) {
        return Classification {
            class: Class::Unsure,
            reason: "one folder per game/app inside: check them by hand".into(),
        };
    }
    if let Some(o) = owner(name, tokens) {
        return Classification {
            class: Class::InUse,
            reason: o,
        };
    }
    let norm = normalize(name);
    if norm.is_empty() {
        return Classification {
            class: Class::Unsure,
            reason: "unrecognised name".into(),
        };
    }
    let matches = find_matches(&norm, tokens);
    let exact_full = matches.first().is_some_and(|m| m.kind == MatchKind::Exact);
    if !exact_full {
        for (stem, label) in stems(name) {
            if let Some(p) = tokens.exact(&stem) {
                let providers: Vec<&str> = p.iter().copied().collect();
                return Classification {
                    class: Class::InUse,
                    reason: format!("{stem} ({}), {label}", providers.join(", ")),
                };
            }
        }
    }
    if !exact_full {
        if let Some(app) = norm.strip_suffix('1').filter(|a| a.chars().count() >= 2) {
            if let Some(p) = tokens.exact(app) {
                let p: Vec<&str> = p.iter().copied().collect();
                return Classification {
                    class: Class::Unsure,
                    reason: format!(
                        "{app} ({}) is installed; this looks like a copy",
                        p.join(", ")
                    ),
                };
            }
        }
        if let Some(reason) = prefix_owner(&norm, tokens) {
            return Classification {
                class: Class::InUse,
                reason,
            };
        }
    }
    if let Some(m) = matches.first() {
        let (class, reason) = match m.kind {
            MatchKind::Exact => (Class::InUse, m.describe()),
            MatchKind::Partial => (Class::Unsure, format!("partial: {}", m.describe())),
        };
        return Classification { class, reason };
    }
    Classification {
        class: Class::Likely,
        reason: "no match".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens() -> TokenSet {
        let mut t = TokenSet::default();
        t.add("foo", "pacman");
        t.add("foo", "desktop");
        t.add("firefox", "pacman");
        t.add("abc", "pacman");
        t
    }

    #[test]
    fn exact_is_in_use() {
        let c = classify("Foo.conf", &tokens());
        assert_eq!(c.class, Class::InUse);
        assert!(c.reason.contains("pacman") && c.reason.contains("desktop"));
    }

    #[test]
    fn partial_needs_four_chars() {
        // "firefoxdeveloper" starts with the whole token "firefox": in use.
        let c = classify("firefoxdeveloper", &tokens());
        assert_eq!(c.class, Class::InUse);
        assert!(c.reason.contains("starts with"));
        // Ending with a token is still only a partial match.
        let c = classify("myfirefox", &tokens());
        assert_eq!(c.class, Class::Unsure);
        assert!(c.reason.starts_with("partial: firefox"));
        // token "abc" is 3 letters: no match when more than 4 letters follow.
        assert_eq!(classify("abcdefgh", &tokens()).class, Class::Likely);
        // entry shorter than the token but >= 4 chars and a prefix of it.
        assert_eq!(classify("fire", &tokens()).class, Class::Unsure);
        assert_eq!(classify("fir", &tokens()).class, Class::Likely);
    }

    #[test]
    fn name_parts_are_in_use() {
        let mut t = tokens();
        t.add("kate", "pacman");
        t.add("dolphin", "desktop");
        for n in [
            "kate-externaltoolspluginrc",
            "katestaterc",
            "UserFeedback.org.kde.dolphin",
        ] {
            let c = classify(n, &t);
            assert_eq!(c.class, Class::InUse, "{n}: {}", c.reason);
        }
        // Starting with an installed name counts as that app's file...
        assert_eq!(classify("katevirc", &t).class, Class::InUse);
        // ...a 3-letter one only with a short remainder.
        t.add("vim", "pacman");
        assert_eq!(classify(".viminfo", &t).class, Class::InUse);
        assert_eq!(classify("vimeodownloader", &t).class, Class::Likely);
    }

    #[test]
    fn no_match_is_likely() {
        let c = classify("zzzz", &tokens());
        assert_eq!((c.class, c.reason.as_str()), (Class::Likely, "no match"));
    }

    #[test]
    fn system_entries() {
        assert_eq!(classify("mimeapps.list", &tokens()).class, Class::InUse);
        // Software-specific entries depend on what is installed.
        assert_eq!(classify(".ssh", &tokens()).class, Class::Likely);
        let mut t = tokens();
        t.add("ssh", "pacman");
        t.add("gtk3", "pacman");
        assert_eq!(classify(".ssh", &t).class, Class::InUse);
        assert_eq!(classify("gtk-3.0", &t).class, Class::InUse);
        assert_eq!(classify("gtk-2.0", &t).class, Class::Likely);
        assert_eq!(classify("leftovers", &tokens()).class, Class::InUse);
    }

    #[test]
    fn owned_by_patterns_follow_installs() {
        let mut t = tokens();
        for n in [
            "ksycoca6_en-GB_abc=",
            ".p10k.zsh",
            "p10k-dump-x.zsh.zwc",
            "JNA",
        ] {
            assert_ne!(classify(n, &t).class, Class::InUse, "{n}");
        }
        t.add("kservice", "pacman");
        t.add("zsh", "pacman");
        t.add("jre21-openjdk", "pacman");
        for n in [
            "ksycoca6_en-GB_abc=",
            ".p10k.zsh",
            "p10k-dump-x.zsh.zwc",
            "JNA",
        ] {
            let c = classify(n, &t);
            assert_eq!(c.class, Class::InUse, "{n}: {}", c.reason);
        }
    }

    #[test]
    fn version_suffix() {
        let mut t = tokens();
        t.add("kded", "pacman");
        assert_eq!(classify("kded5rc", &t).class, Class::InUse);
        assert_eq!(classify("zen1", &t).class, Class::Likely);
        t.add("zen", "desktop");
        t.add("anki", "pacman");
        let c = classify("zen1", &t);
        assert_eq!(c.class, Class::Unsure, "{}", c.reason);
        assert!(c.reason.contains("copy"));
        assert_eq!(classify("Anki2", &t).class, Class::InUse);
        assert_eq!(classify("unity3d", &t).class, Class::Unsure);
    }
}
