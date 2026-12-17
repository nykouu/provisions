//! Finds TF2 in the player's Steam libraries.

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use hud_kv::Document;

use crate::game::is_game;

/// The game's `tf` folder, if Steam has it installed.
pub fn find_game() -> Option<PathBuf> {
    find_game_in(&steam_folders())
}

fn find_game_in(steam: &[PathBuf]) -> Option<PathBuf> {
    steam
        .iter()
        .flat_map(|folder| libraries(folder))
        .map(|library| library.join("steamapps/common/Team Fortress 2/tf"))
        .find(|folder| is_game(folder))
}

/// Everywhere Steam might be installed.
fn steam_folders() -> Vec<PathBuf> {
    let mut folders = Vec::new();
    if cfg!(windows) {
        for name in ["ProgramFiles(x86)", "ProgramFiles"] {
            if let Some(programs) = env::var_os(name) {
                folders.push(PathBuf::from(programs).join("Steam"));
            }
        }
        // Steam is often put on another drive.
        for drive in 'C'..='Z' {
            folders.push(PathBuf::from(format!("{drive}:\\Steam")));
            folders.push(PathBuf::from(format!("{drive}:\\SteamLibrary")));
        }
    } else if let Some(home) = env::var_os("HOME") {
        let home = PathBuf::from(home);
        let places: &[&str] = if cfg!(target_os = "macos") {
            &["Library/Application Support/Steam"]
        } else {
            &[
                ".local/share/Steam",
                ".steam/steam",
                ".steam/debian-installation",
                // Flatpak and Snap keep their own copies.
                ".var/app/com.valvesoftware.Steam/.local/share/Steam",
                "snap/steam/common/.local/share/Steam",
            ]
        };
        folders.extend(places.iter().map(|place| home.join(place)));
    }
    folders
}

/// The Steam folder itself and every other library it knows about.
fn libraries(steam: &Path) -> Vec<PathBuf> {
    let mut found = vec![steam.to_path_buf()];
    let Ok(bytes) = fs::read(steam.join("steamapps/libraryfolders.vdf")) else {
        return found;
    };
    let list = Document::parse(bytes);
    let Some(root) = list.roots().next() else {
        return found;
    };
    for library in list.children(root) {
        let path = list.child(library, "path").and_then(|id| list.value(id));
        if let Some(path) = path {
            found.push(PathBuf::from(path.replace("\\\\", "\\")));
        }
    }
    found
}

/// HUDs the player has installed, by folder.
pub fn installed_huds(tf: &Path) -> Vec<PathBuf> {
    huds_in(&tf.join("custom"))
}

pub(crate) fn huds_in(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut huds: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir() && looks_like_a_hud(path))
        .collect();
    huds.sort();
    // Linux players can have the same folder twice, in different cases.
    let mut seen = BTreeSet::new();
    huds.retain(|path| {
        let real = fs::canonicalize(path).unwrap_or_else(|_| path.clone());
        seen.insert(real)
    });
    huds
}

/// Whether a folder has the files of a HUD in it.
pub(crate) fn looks_like_a_hud(folder: &Path) -> bool {
    let Ok(entries) = fs::read_dir(folder) else {
        return false;
    };
    let has = |folder: &Path, name: &str| {
        fs::read_dir(folder).is_ok_and(|mut entries| {
            entries.any(|e| e.is_ok_and(|e| e.file_name().eq_ignore_ascii_case(name)))
        })
    };
    entries.flatten().any(|entry| {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        match name.as_str() {
            "resource" => has(&entry.path(), "ui") || has(&entry.path(), "clientscheme.res"),
            "scripts" => has(&entry.path(), "hudlayout.res"),
            _ => false,
        }
    })
}
