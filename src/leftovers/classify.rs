//! Classification of a name against the combined provider token set.
//!
//! * exact match of normalized names: [`Class::InUse`]
//! * partial match (one side is a prefix or suffix of the other, shorter side at least
//!   [`MIN_PARTIAL`] characters) or modified within the age threshold: [`Class::Unsure`]
//! * otherwise [`Class::Likely`].

use super::normalize::{normalize, stems};
use crate::item::Class;
use crate::providers::TokenSet;

/// Minimum length of the shorter side of a partial match.
pub const MIN_PARTIAL: usize = 4;

/// Generic freedesktop/system infrastructure that belongs to no single application.
/// This is deliberately small: it is NOT a list of apps. Compared lowercase, leading dot removed.
const SYSTEM_ENTRIES: &[&str] = &[
    "user-dirs.dirs",
    "user-dirs.locale",
    "mimeapps.list",
    "autostart",
    "fontconfig",
    "fonts",
    "trash",
    "recently-used.xbel",
    "applications",
    "icons",
    "themes",
    "systemd",
    "environment.d",
    "keyrings",
    "gtk-2.0",
    "gtk-3.0",
    "gtk-4.0",
    "dconf",
    "pulse",
    "pipewire",
    "wireplumber",
    "mime",
    "sounds",
    "menus",
    "desktop-directories",
    "thumbnails",
    "xdg-desktop-portal",
    "ssh",
    "gnupg",
    "pki",
    // Generic shell / X session files in $HOME that belong to no single application.
    "profile",
    "inputrc",
    "xprofile",
    "xsession",
    "xsessionrc",
    "xresources",
    "xdefaults",
    "xauthority",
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

/// Whether `name` is generic system infrastructure or its own data.
pub fn is_system_entry(name: &str) -> bool {
    let lower = name.to_lowercase();
    let n = lower.strip_prefix('.').unwrap_or(&lower);
    n == "leftovers" || SYSTEM_ENTRIES.contains(&n)
}

/// Classify `name` (a file or directory name) given its age in days.
pub fn classify(
    name: &str,
    age_days: Option<u64>,
    tokens: &TokenSet,
    threshold: u64,
) -> Classification {
    if is_system_entry(name) {
        return Classification {
            class: Class::InUse,
            reason: "freedesktop/system".into(),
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
    match age_days {
        Some(d) if d <= threshold => Classification {
            class: Class::Unsure,
            reason: format!("recent ({d} days)"),
        },
        None => Classification {
            class: Class::Unsure,
            reason: "age unknown".into(),
        },
        Some(_) => Classification {
            class: Class::Likely,
            reason: "no match".into(),
        },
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
        let c = classify("Foo.conf", Some(1000), &tokens(), 90);
        assert_eq!(c.class, Class::InUse);
        assert!(c.reason.contains("pacman") && c.reason.contains("desktop"));
    }

    #[test]
    fn partial_needs_four_chars() {
        // "firefoxdeveloper" starts with token "firefox" (7 chars): unsure.
        let c = classify("firefoxdeveloper", Some(1000), &tokens(), 90);
        assert_eq!(c.class, Class::Unsure);
        assert!(c.reason.starts_with("partial: firefox"));
        // token "abc" is shorter than 4: no partial match.
        assert_eq!(
            classify("abcdef", Some(1000), &tokens(), 90).class,
            Class::Likely
        );
        // entry shorter than the token but >= 4 chars and a prefix of it.
        assert_eq!(
            classify("fire", Some(1000), &tokens(), 90).class,
            Class::Unsure
        );
        assert_eq!(
            classify("fir", Some(1000), &tokens(), 90).class,
            Class::Likely
        );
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
            let c = classify(n, Some(1000), &t, 90);
            assert_eq!(c.class, Class::InUse, "{n}: {}", c.reason);
        }
        // A plain substring is still only a partial match.
        assert_eq!(classify("katexyz", Some(1000), &t, 90).class, Class::Unsure);
    }

    #[test]
    fn recent_and_old() {
        let c = classify("zzzz", Some(10), &tokens(), 90);
        assert_eq!(
            (c.class, c.reason.as_str()),
            (Class::Unsure, "recent (10 days)")
        );
        let c = classify("zzzz", Some(200), &tokens(), 90);
        assert_eq!((c.class, c.reason.as_str()), (Class::Likely, "no match"));
    }

    #[test]
    fn system_entries() {
        assert_eq!(
            classify("mimeapps.list", Some(900), &tokens(), 90).class,
            Class::InUse
        );
        assert_eq!(
            classify(".ssh", Some(900), &tokens(), 90).class,
            Class::InUse
        );
        assert_eq!(
            classify("leftovers", Some(900), &tokens(), 90).class,
            Class::InUse
        );
    }
}
