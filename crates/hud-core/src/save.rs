//! Writes a HUD to disk without losing anything.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::steam;
use crate::{Game, Hud};

/// How many backups of each HUD to keep.
const MOST_BACKUPS: usize = 20;

/// Why a HUD wasn't saved.
#[derive(Debug)]
pub enum SaveError {
    /// It's a new HUD, so it needs a name first.
    NeedsName,
    /// A name that can't be used, and why.
    BadName(&'static str),
    /// Something else changed these files since they were opened.
    ChangedOutside(Vec<String>),
    /// A file or folder couldn't be written.
    Disk(PathBuf, io::Error),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NeedsName => f.write_str("Name your HUD first."),
            Self::BadName(why) => f.write_str(why),
            Self::ChangedOutside(files) => write!(
                f,
                "Something else changed {} since you opened this HUD.",
                files.join(", ")
            ),
            Self::Disk(path, error) => write!(f, "{} can't be written: {error}", path.display()),
        }
    }
}

impl std::error::Error for SaveError {}

/// Keeps copies of HUDs from before they were changed.
#[derive(Clone, Debug)]
pub struct Backups {
    folder: PathBuf,
}

impl Backups {
    /// Keeps them in this folder, which doesn't have to exist yet. It can't be
    /// inside the game, which would load them.
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// Copies a HUD's files. `when` names the copy, such as a date and time.
    fn add(&self, hud: &Hud, when: &str) -> Result<PathBuf, SaveError> {
        let group = self.folder.join(plain(hud.name()));
        let folder = unused(&group.join(plain(when)));
        let root = hud.folder().unwrap_or(Path::new(""));
        for (path, file) in &hud.files {
            // Keep upper and lower case as they were.
            let to = folder.join(file.strip_prefix(root).unwrap_or(Path::new(path)));
            make_folder_for(&to)?;
            fs::copy(file, &to).map_err(|e| SaveError::Disk(to.clone(), e))?;
        }
        tidy(&group);
        Ok(folder)
    }
}

/// Removes the oldest backups once there are a lot of them.
fn tidy(group: &Path) {
    let Ok(entries) = fs::read_dir(group) else {
        return;
    };
    let mut folders: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    // Their names are dates, so this is oldest first.
    folders.sort();
    let extra = folders.len().saturating_sub(MOST_BACKUPS);
    for folder in &folders[..extra] {
        // It only takes up a little room if this fails.
        let _ = fs::remove_dir_all(folder);
    }
}

/// What saving did.
#[derive(Debug)]
pub struct Saved {
    /// Where the copy from before went, if this was the first save.
    pub backup: Option<PathBuf>,
    /// The files that were written, by their path in the HUD.
    pub files: Vec<String>,
}

impl Hud {
    /// Gives a new HUD a folder of its own in the game.
    pub fn create(&mut self, name: &str) -> Result<(), SaveError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(SaveError::BadName("Type a name for your HUD."));
        }
        if name.len() > 60 {
            return Err(SaveError::BadName("That name is too long."));
        }
        if !name
            .chars()
            .all(|c| c.is_alphanumeric() || " -_".contains(c))
        {
            return Err(SaveError::BadName(
                "Use only letters, numbers, spaces, - and _ in the name.",
            ));
        }
        let custom = self.game().folder().join("custom");
        // TF2 looks for lower-case names on Linux.
        let folder = custom.join(name.to_lowercase());
        let taken = fs::read_dir(&custom).is_ok_and(|mut entries| {
            entries.any(|e| {
                e.is_ok_and(|e| {
                    e.file_name().to_string_lossy().to_lowercase() == name.to_lowercase()
                })
            })
        });
        if taken {
            return Err(SaveError::BadName("You already have a HUD with that name."));
        }
        // TF2 ignores HUDs that don't say which version they're for.
        let info = format!("\"{name}\"\r\n{{\r\n\t\"ui_version\"\t\"3\"\r\n}}\r\n");
        let file = folder.join("info.vdf");
        write(&file, info.as_bytes())?;
        self.files.insert("info.vdf".to_owned(), file);
        self.name = name.to_owned();
        self.folder = Some(folder);
        self.backed_up = true;
        Ok(())
    }

    /// Writes every change to disk. The first time, the HUD is copied to the
    /// backups before anything is touched.
    ///
    /// If something else has changed the same files, nothing is written unless
    /// `anyway` is set.
    pub fn save(
        &mut self,
        backups: &Backups,
        when: &str,
        anyway: bool,
    ) -> Result<Saved, SaveError> {
        let Some(folder) = self.folder.clone() else {
            return Err(SaveError::NeedsName);
        };
        let mut waiting = Vec::new();
        let mut changed_outside = Vec::new();
        for (path, saved, now) in self.edits.unsaved() {
            if self.read_saved(path) != *saved {
                changed_outside.push(path.to_owned());
            }
            waiting.push((path.to_owned(), now.clone()));
        }
        if waiting.is_empty() {
            return Ok(Saved {
                backup: None,
                files: Vec::new(),
            });
        }
        if !changed_outside.is_empty() && !anyway {
            return Err(SaveError::ChangedOutside(changed_outside));
        }
        let backup = if self.backed_up {
            None
        } else {
            let backup = backups.add(self, when)?;
            self.backed_up = true;
            Some(backup)
        };

        // Everything goes beside its real place first, so running out of room
        // can't leave a file half written.
        let mut ready = Vec::new();
        for (path, now) in &waiting {
            let target = self.place_for(&folder, path);
            let result = match now {
                Some(bytes) => write_beside(&target, bytes).map(Some),
                None => Ok(None),
            };
            match result {
                Ok(beside) => ready.push((path, target, beside)),
                Err(error) => {
                    for (_, _, beside) in ready {
                        beside.map(fs::remove_file);
                    }
                    return Err(error);
                }
            }
        }
        for (path, target, beside) in ready {
            let disk = |error| SaveError::Disk(target.clone(), error);
            match beside {
                Some(beside) => {
                    fs::rename(&beside, &target).map_err(disk)?;
                    self.files.insert(path.clone(), target);
                }
                // Undoing the change that first added a file takes it away.
                None => {
                    match fs::remove_file(&target) {
                        Err(error) if error.kind() != io::ErrorKind::NotFound => {
                            return Err(disk(error))
                        }
                        _ => {}
                    }
                    self.files.remove(path);
                }
            }
            self.edits.saved(path);
        }
        Ok(Saved {
            backup,
            files: waiting.into_iter().map(|(path, _)| path).collect(),
        })
    }

    /// Where a file is or should go. A new one joins its neighbours, whose
    /// folder may have capital letters in its name.
    fn place_for(&self, folder: &Path, path: &str) -> PathBuf {
        if let Some(file) = self.files.get(path) {
            // Writing to a link should change what it points to.
            return fs::canonicalize(file).unwrap_or_else(|_| file.clone());
        }
        let mut inside = path;
        while let Some((parent, _)) = inside.rsplit_once('/') {
            let prefix = format!("{parent}/");
            let neighbour = self.files.iter().find(|(key, _)| key.starts_with(&prefix));
            if let Some((key, file)) = neighbour {
                let up = key[prefix.len()..].split('/').count();
                if let Some(real) = file.ancestors().nth(up) {
                    return real.join(&path[prefix.len()..]);
                }
            }
            inside = parent;
        }
        folder.join(path)
    }

    /// Whether the game would load this HUD from where it is.
    pub fn is_installed(&self) -> bool {
        let custom = self.game().folder().join("custom");
        let here = self.folder().and_then(Path::parent);
        here.is_some_and(|parent| same(parent, &custom))
    }

    /// Puts a saved HUD where the game loads it from. One that was turned off
    /// is moved back, and one from anywhere else is copied. Anything there with
    /// the same name is backed up and replaced.
    pub fn install(&mut self, backups: &Backups, when: &str) -> Result<PathBuf, SaveError> {
        let custom = self.game().folder().join("custom");
        let off = self.game().folder().join(OFF);
        if let Some(old) = self.folder.clone() {
            if old.parent().is_some_and(|parent| same(parent, &off)) {
                let new = move_hud(&old, &off, &custom)?;
                for file in self.files.values_mut() {
                    if let Ok(inside) = file.strip_prefix(&old) {
                        *file = new.join(inside);
                    }
                }
                self.folder = Some(new.clone());
                return Ok(new);
            }
        }
        let name = self.name().to_lowercase();
        let target = custom.join(&name);
        if target.exists() {
            let kept = unused(&backups.folder.join(plain(&name)).join(plain(when)));
            copy_folder(&target, &kept)?;
            fs::remove_dir_all(&target).map_err(|e| SaveError::Disk(target.clone(), e))?;
        }
        for (path, file) in &self.files {
            let to = target.join(path);
            make_folder_for(&to)?;
            fs::copy(file, &to).map_err(|e| SaveError::Disk(to.clone(), e))?;
        }
        Ok(target)
    }
}

/// The folder beside `custom` for HUDs that are turned off.
const OFF: &str = "custom_off";

/// HUDs that TF2 would load as well as this one. It expects only one.
pub fn rivals(game: &Game, hud: &Path) -> Vec<PathBuf> {
    let mut huds = steam::installed_huds(game.folder());
    huds.retain(|other| !same(other, hud));
    huds
}

/// Moves a HUD out of the folder that TF2 loads from.
pub fn turn_off(game: &Game, hud: &Path) -> Result<PathBuf, SaveError> {
    move_hud(hud, &game.folder().join("custom"), &game.folder().join(OFF))
}

/// Makes the game use a saved HUD, and turns off the others. Says whether it
/// had to be copied or moved, and the names of the ones that were turned off.
pub fn use_in_game(
    hud: &mut Hud,
    backups: &Backups,
    when: &str,
) -> Result<(bool, Vec<String>), SaveError> {
    let folder = hud.folder().ok_or(SaveError::NeedsName)?.to_path_buf();
    let copy = !hud.is_installed();
    // Copying replaces one with the same name, so it isn't a rival.
    let target = if copy {
        hud.install(backups, when)?
    } else {
        folder
    };
    let mut off = Vec::new();
    for rival in rivals(hud.game(), &target) {
        turn_off(hud.game(), &rival)?;
        let name = rival.file_name().unwrap_or_default();
        off.push(name.to_string_lossy().into_owned());
    }
    Ok((copy, off))
}

/// HUDs that were turned off.
pub fn turned_off(tf: &Path) -> Vec<PathBuf> {
    steam::huds_in(&tf.join(OFF))
}

fn move_hud(hud: &Path, from: &Path, to: &Path) -> Result<PathBuf, SaveError> {
    let name = hud
        .file_name()
        .filter(|_| hud.parent().is_some_and(|p| same(p, from)));
    let name = name.ok_or(SaveError::BadName("That HUD isn't there any more."))?;
    let target = unused(&to.join(name));
    make_folder_for(&target)?;
    fs::rename(hud, &target).map_err(|e| SaveError::Disk(hud.to_path_buf(), e))?;
    Ok(target)
}

fn same(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// The path itself, or with a number after it if that's taken.
fn unused(path: &Path) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let mut free = path.to_path_buf();
    let mut number = 2;
    while free.symlink_metadata().is_ok() {
        free = path.with_file_name(format!("{name} {number}"));
        number += 1;
    }
    free
}

/// A name that's safe for a folder on any system.
fn plain(name: &str) -> String {
    let name: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " -_.".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let name = name.trim_matches(['.', ' ']).to_owned();
    if name.is_empty() {
        "HUD".to_owned()
    } else {
        name
    }
}

fn make_folder_for(file: &Path) -> Result<(), SaveError> {
    let folder = file.parent().unwrap_or(Path::new(""));
    fs::create_dir_all(folder).map_err(|e| SaveError::Disk(folder.to_path_buf(), e))
}

fn write_beside(target: &Path, bytes: &[u8]) -> Result<PathBuf, SaveError> {
    make_folder_for(target)?;
    let mut name = target.file_name().unwrap_or_default().to_owned();
    name.push(".provisions");
    let beside = target.with_file_name(name);
    let result = fs::write(&beside, bytes).and_then(|()| {
        // A rename would otherwise lose the file's own permissions.
        match fs::metadata(target) {
            Ok(old) => fs::set_permissions(&beside, old.permissions()),
            Err(_) => Ok(()),
        }
    });
    result.map_err(|error| {
        let _ = fs::remove_file(&beside);
        SaveError::Disk(target.to_path_buf(), error)
    })?;
    Ok(beside)
}

fn write(target: &Path, bytes: &[u8]) -> Result<(), SaveError> {
    let beside = write_beside(target, bytes)?;
    fs::rename(beside, target).map_err(|e| SaveError::Disk(target.to_path_buf(), e))
}

fn copy_folder(from: &Path, to: &Path) -> Result<(), SaveError> {
    let disk = |error| SaveError::Disk(from.to_path_buf(), error);
    for entry in fs::read_dir(from).map_err(disk)? {
        let entry = entry.map_err(disk)?;
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else {
            make_folder_for(&target)?;
            fs::copy(entry.path(), &target).map_err(|e| SaveError::Disk(target.clone(), e))?;
        }
    }
    Ok(())
}
