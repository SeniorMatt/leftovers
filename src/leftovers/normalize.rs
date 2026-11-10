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

#[cfg(test)]
mod tests {
    use super::normalize;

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
