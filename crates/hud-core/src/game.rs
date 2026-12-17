use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use hud_assets::{Vpk, VpkError};

use crate::hud::is_tidy;

/// The player's copy of TF2. Only ever read from.
pub struct Game {
    folder: PathBuf,
    /// The archives with layouts and pictures in them.
    archives: Vec<Vpk>,
}

impl Game {
    /// Opens the game from its `tf` folder, or the `Team Fortress 2` folder
    /// around it.
    pub fn open(folder: &Path) -> Result<Self, GameError> {
        let folder = [folder.join("tf"), folder.to_path_buf()]
            .into_iter()
            .find(|folder| is_game(folder))
            .ok_or_else(|| GameError::NotFound(folder.to_path_buf()))?;
        let mut archives = Vec::new();
        for name in [INDEX, PICTURES] {
            let index = folder.join(name);
            if index.is_file() {
                archives.push(Vpk::open(&index).map_err(GameError::Damaged)?);
            }
        }
        Ok(Self { folder, archives })
    }

    /// The game's `tf` folder.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Reads one of the game's own files. The path must be lower case.
    pub fn read(&self, path: &str) -> Option<Vec<u8>> {
        if !is_tidy(path) {
            return None;
        }
        let packed = self.archives.iter().find_map(|vpk| vpk.read(path).ok());
        packed.or_else(|| fs::read(self.folder.join(path)).ok())
    }

    /// The layout files that a HUD can replace.
    pub(crate) fn layouts(&self) -> Vec<String> {
        let names = self.archives.iter().flat_map(Vpk::paths);
        names
            .filter(|name| {
                let layout = name.starts_with("resource/") || name.starts_with("scripts/hud");
                layout && (name.ends_with(".res") || name.starts_with("scripts/hud"))
            })
            .map(str::to_owned)
            .collect()
    }

    /// Whether the player has TF2's minimal HUD turned on, which makes it use
    /// a HUD's compact layout. The game writes its settings down when it
    /// closes, so this already counts what other config files do.
    pub fn uses_compact(&self) -> bool {
        let settings = fs::read(self.folder.join("cfg/config.cfg")).unwrap_or_default();
        String::from_utf8_lossy(&settings)
            .lines()
            .filter_map(|line| {
                let mut words = line.split_whitespace().map(|word| word.trim_matches('"'));
                let name = words.next()?;
                name.eq_ignore_ascii_case("cl_hud_minmode")
                    .then(|| words.next()?.parse::<f32>().ok())?
            })
            .next_back()
            .is_some_and(|value| value != 0.0)
    }
}

const INDEX: &str = "tf2_misc_dir.vpk";
const PICTURES: &str = "tf2_textures_dir.vpk";

/// Whether this looks like the game's `tf` folder.
pub(crate) fn is_game(folder: &Path) -> bool {
    folder.join(INDEX).is_file() || folder.join("gameinfo.txt").is_file()
}

/// Why the game couldn't be opened.
#[derive(Debug)]
pub enum GameError {
    /// TF2 isn't in this folder.
    NotFound(PathBuf),
    /// The game's files can't be read.
    Damaged(VpkError),
}

impl fmt::Display for GameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(folder) => write!(
                f,
                "TF2 isn't in {}. Choose the folder called “Team Fortress 2”.",
                folder.display()
            ),
            Self::Damaged(error) => write!(
                f,
                "TF2's files can't be read ({error}). Checking them in Steam may help."
            ),
        }
    }
}

impl std::error::Error for GameError {}
