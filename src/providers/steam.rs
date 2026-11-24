//! Provider: games and tools installed through Steam (native or Flatpak, every library).
//!
//! Each `appmanifest_<id>.acf` gives the game's `name` ("Stardew Valley") and `installdir`;
//! games often keep settings and saves in `~/.config/<Name>` or `~/.local/share/<Name>`
//! (`StardewValley`), which these tokens match after normalization.

use std::fs;

use anyhow::Result;

use super::{Detection, Provider, TokenSet};
use crate::context::Ctx;
use crate::steam::{self, vdf};

pub struct Steam;

const ID: &str = "steam";

/// `name` and `installdir` of one app manifest.
pub fn manifest_names(text: &str) -> Vec<String> {
    let Ok(root) = vdf::parse(text) else {
        return Vec::new();
    };
    let Some(app) = root.get("AppState") else {
        return Vec::new();
    };
    ["name", "installdir"]
        .iter()
        .filter_map(|k| app.get(k).and_then(|v| v.as_str()))
        .map(str::to_string)
        .collect()
}

impl Provider for Steam {
    fn id(&self) -> &'static str {
        ID
    }

    fn detect(&self, cx: &Ctx) -> Detection {
        let roots = steam::roots(cx);
        if roots.is_empty() {
            Detection::Missing("no Steam installation found".into())
        } else {
            let shown: Vec<String> = roots.iter().map(|r| r.display().to_string()).collect();
            Detection::Found(shown.join(", "))
        }
    }

    fn tokens(&self, cx: &Ctx) -> Result<TokenSet> {
        let mut set = TokenSet::default();
        let mut warnings = Vec::new();
        let (libs, _) = steam::libraries(cx, &steam::roots(cx), &mut warnings);
        for lib in libs {
            let Ok(rd) = fs::read_dir(lib.join("steamapps")) else {
                continue;
            };
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                    continue;
                }
                if let Ok(text) = fs::read_to_string(e.path()) {
                    for n in manifest_names(&text) {
                        set.add(&n, ID);
                    }
                }
            }
        }
        Ok(set)
    }
}

#[cfg(test)]
mod tests {
    use super::manifest_names;

    #[test]
    fn reads_name_and_installdir() {
        let acf = r#""AppState"
{
	"appid"		"413150"
	"name"		"Stardew Valley"
	"installdir"		"Stardew Valley"
}"#;
        assert_eq!(manifest_names(acf), ["Stardew Valley", "Stardew Valley"]);
        assert!(manifest_names("garbage {").is_empty());
    }
}
