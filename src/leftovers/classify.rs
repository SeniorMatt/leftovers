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

/// Entries whose name differs from the software that owns them: in use only when one of the
/// listed (normalized) tokens is installed; otherwise they are classified like any other entry.
const OWNED_BY: &[(&str, &[&str])] = &[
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
    let (_, owners) = OWNED_BY.iter().find(|(e, _)| *e == n)?;
    owners.iter().find_map(|t| {
        tokens.exact(t).map(|p| {
            let p: Vec<&str> = p.iter().copied().collect();
            format!("{t} ({})", p.join(", "))
        })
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
        // "firefoxdeveloper" starts with token "firefox" (7 chars): unsure.
        let c = classify("firefoxdeveloper", &tokens());
        assert_eq!(c.class, Class::Unsure);
        assert!(c.reason.starts_with("partial: firefox"));
        // token "abc" is shorter than 4: no partial match.
        assert_eq!(classify("abcdef", &tokens()).class, Class::Likely);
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
        // A plain substring is still only a partial match.
        assert_eq!(classify("katexyz", &t).class, Class::Unsure);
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
}
