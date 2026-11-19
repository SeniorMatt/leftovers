//! Provider: config file names declared by installed KConfig-based (KDE) software.
//!
//! KDE apps and Plasma modules install `config.kcfg/*.kcfg` schemas under the XDG data dirs;
//! each names the file it stores settings in (`<kcfgfile name="kxkbrc"/>`). Those names are what
//! appear in `~/.config` (`kxkbrc`, `kdeglobals`, `powermanagementprofilesrc`, ...), even though no
//! package or binary carries them. Absent on systems without KDE software, then simply skipped.

use std::fs;
use std::path::PathBuf;

use anyhow::Result;

use super::{Detection, Provider, TokenSet};
use crate::context::Ctx;

pub struct KConfig;

const ID: &str = "kconfig";

fn kcfg_dirs() -> Vec<PathBuf> {
    let dirs = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    dirs.split(':')
        .filter(|d| !d.is_empty())
        .map(|d| PathBuf::from(d).join("config.kcfg"))
        .filter(|d| d.is_dir())
        .collect()
}

/// Every `name="..."` value of `<kcfgfile ...>` elements in a .kcfg document.
pub fn kcfgfile_names(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find("<kcfgfile") {
        rest = &rest[i + "<kcfgfile".len()..];
        let tag_end = rest.find('>').unwrap_or(rest.len());
        let tag = &rest[..tag_end];
        if let Some(j) = tag.find("name=") {
            let v = &tag[j + "name=".len()..];
            if let Some(q) = v.chars().next().filter(|c| *c == '"' || *c == '\'') {
                if let Some(end) = v[1..].find(q) {
                    out.push(v[1..1 + end].to_string());
                }
            }
        }
    }
    out
}

impl Provider for KConfig {
    fn id(&self) -> &'static str {
        ID
    }

    fn detect(&self, _cx: &Ctx) -> Detection {
        let dirs = kcfg_dirs();
        if dirs.is_empty() {
            Detection::Missing("no config.kcfg directory in the XDG data dirs".into())
        } else {
            let shown: Vec<String> = dirs.iter().map(|d| d.display().to_string()).collect();
            Detection::Found(shown.join(", "))
        }
    }

    fn tokens(&self, _cx: &Ctx) -> Result<TokenSet> {
        let mut set = TokenSet::default();
        for dir in kcfg_dirs() {
            let Ok(rd) = fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().is_none_or(|x| x != "kcfg") {
                    continue;
                }
                if let Ok(xml) = fs::read_to_string(&p) {
                    for name in kcfgfile_names(&xml) {
                        set.add(&name, ID);
                    }
                }
            }
        }
        Ok(set)
    }
}

#[cfg(test)]
mod tests {
    use super::kcfgfile_names;

    #[test]
    fn parses_kcfgfile() {
        let xml = r#"<kcfg><kcfgfile name="kxkbrc"/><group/></kcfg>
            <kcfgfile arg="true"/><kcfgfile name='powermanagementprofilesrc'>"#;
        assert_eq!(kcfgfile_names(xml), ["kxkbrc", "powermanagementprofilesrc"]);
    }
}
