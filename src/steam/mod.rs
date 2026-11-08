//! Steam discovery: roots, library folders and installed app ids.

pub mod vdf;

use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

use crate::context::Ctx;

/// Existing Steam roots (native and Flatpak), deduplicated by canonical path.
pub fn roots(cx: &Ctx) -> Vec<PathBuf> {
    let candidates = [
        cx.home.join(".steam/steam"),
        cx.data_home.join("Steam"),
        cx.home
            .join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
    ];
    let mut seen = HashSet::new();
    candidates
        .into_iter()
        .filter(|p| p.join("steamapps").is_dir())
        .filter_map(|p| p.canonicalize().ok())
        .filter(|p| seen.insert(p.clone()))
        .collect()
}

/// All library folders (roots plus those listed in `libraryfolders.vdf`) and whether every
/// listed library was reachable. Warnings are appended to `warnings`.
pub fn libraries(cx: &Ctx, roots: &[PathBuf], warnings: &mut Vec<String>) -> (Vec<PathBuf>, bool) {
    let mut libs: Vec<PathBuf> = Vec::new();
    let mut complete = true;
    let add = |p: PathBuf, libs: &mut Vec<PathBuf>| {
        let c = p.canonicalize().unwrap_or(p);
        if !libs.contains(&c) {
            libs.push(c);
        }
    };
    for root in roots {
        add(root.clone(), &mut libs);
        let text = ["steamapps/libraryfolders.vdf", "config/libraryfolders.vdf"]
            .iter()
            .find_map(|rel| fs::read_to_string(root.join(rel)).ok());
        match text.map(|t| vdf::library_paths(&t)) {
            Some(Ok(paths)) => {
                for p in paths {
                    if p.join("steamapps").is_dir() {
                        add(p, &mut libs);
                    } else {
                        complete = false;
                        warnings.push(format!(
                            "Steam library {} is not available (unmounted?)",
                            p.display()
                        ));
                    }
                }
            }
            Some(Err(e)) => {
                complete = false;
                warnings.push(format!(
                    "cannot parse libraryfolders.vdf in {}: {e}",
                    root.display()
                ));
            }
            None => cx.log(1, format!("no libraryfolders.vdf under {}", root.display())),
        }
    }
    (libs, complete)
}

/// App ids that have an `appmanifest_<id>.acf` in any library.
pub fn installed_ids(libs: &[PathBuf]) -> HashSet<String> {
    let mut ids = HashSet::new();
    for lib in libs {
        let Ok(rd) = fs::read_dir(lib.join("steamapps")) else {
            continue;
        };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if let Some(id) = name
                .strip_prefix("appmanifest_")
                .and_then(|r| r.strip_suffix(".acf"))
            {
                ids.insert(id.to_string());
            }
        }
    }
    ids
}
