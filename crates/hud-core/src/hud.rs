use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

use hud_layout::merge::Files;
use serde::Serialize;

use crate::edits::Edits;
use crate::scheme::Scheme;
use crate::steam::looks_like_a_hud;
use crate::Game;

/// Whose copy of a file is being used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Owner {
    /// The HUD has its own copy.
    Hud,
    /// The HUD leaves it to the game.
    Game,
}

/// A font file that a HUD or the game supplies.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Font {
    /// The name the layout files use.
    pub name: String,
    /// The file it comes from.
    pub file: String,
    /// How far a line reaches above and below the letters' baseline, for a
    /// font size of 1. The game fits these two into a font's `tall`.
    pub line: Option<[f32; 2]>,
}

/// A HUD, on top of the game's own files.
pub struct Hud {
    game: Game,
    pub(crate) folder: Option<PathBuf>,
    pub(crate) name: String,
    /// Where each of the HUD's files really is, by its lower-case path.
    pub(crate) files: HashMap<String, PathBuf>,
    /// Edits that may not be saved yet.
    pub(crate) edits: Edits,
    /// Whether there's a copy from before the first save.
    pub(crate) backed_up: bool,
    scheme: OnceLock<Scheme>,
    words: OnceLock<HashMap<String, String>>,
}

/// Enough for any HUD, and stops a mistaken pick like a home folder early.
const MOST_FILES: usize = 20_000;
const DEEPEST: usize = 24;

impl Hud {
    /// The HUD that comes with TF2.
    pub fn default_for(game: Game) -> Self {
        Self::new(game, None, "Default HUD".to_owned(), HashMap::new())
    }

    /// Opens a HUD's folder. A folder with just the HUD inside works too.
    pub fn open(game: Game, folder: &Path) -> Result<Self, HudError> {
        let folder = find_root(folder).ok_or_else(|| HudError::NotAHud(folder.to_path_buf()))?;
        let mut files = HashMap::new();
        gather(&folder, "", 0, &mut files)?;
        let name = folder.file_name().map_or_else(
            || "HUD".to_owned(),
            |name| name.to_string_lossy().into_owned(),
        );
        Ok(Self::new(game, Some(folder), name, files))
    }

    fn new(
        game: Game,
        folder: Option<PathBuf>,
        name: String,
        files: HashMap<String, PathBuf>,
    ) -> Self {
        Self {
            game,
            folder,
            name,
            files,
            edits: Edits::default(),
            backed_up: false,
            scheme: OnceLock::new(),
            words: OnceLock::new(),
        }
    }

    /// What to call it.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The HUD's folder. `None` for the default one.
    pub fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    /// Whether it's still exactly the HUD that comes with TF2.
    pub(crate) fn is_default(&self) -> bool {
        self.files.is_empty() && self.edits.paths().next().is_none()
    }

    /// The game it's for.
    pub fn game(&self) -> &Game {
        &self.game
    }

    /// Whose copy of a file is used, if there is one.
    pub fn owner(&self, path: &str) -> Option<Owner> {
        let mine = match self.edits.current(path) {
            Some(bytes) => bytes.is_some(),
            None => self.locate(path).is_some(),
        };
        if mine {
            Some(Owner::Hud)
        } else {
            self.game.read(path).map(|_| Owner::Game)
        }
    }

    /// Where one of the HUD's own files is on disk.
    pub fn locate(&self, path: &str) -> Option<Cow<'_, Path>> {
        if path.starts_with("..") {
            return self.outside(path).map(Cow::Owned);
        }
        self.files.get(path).map(|p| Cow::Borrowed(p.as_path()))
    }

    /// Some HUDs keep options in the game's `cfg` folder. Anything further
    /// away is none of a HUD's business.
    fn outside(&self, path: &str) -> Option<PathBuf> {
        let tf = fs::canonicalize(self.game.folder()).ok()?;
        let file = fs::canonicalize(self.folder.as_ref()?.join(path)).ok()?;
        (file.starts_with(tf) && file.is_file()).then_some(file)
    }

    /// Every text file that can be edited here, in order: the HUD's own, and
    /// the ones that the game has for a HUD to replace.
    pub fn text_files(&self) -> Vec<(String, Owner)> {
        let mut list: Vec<String> = self.files.keys().cloned().collect();
        list.extend(self.edits.paths().map(str::to_owned));
        list.extend(self.game.layouts());
        list.retain(|path| can_edit(path));
        list.sort_unstable();
        list.dedup();
        list.into_iter()
            .filter_map(|path| {
                let owner = self.owner(&path)?;
                Some((path, owner))
            })
            .collect()
    }

    /// The HUD's own layout files, whether or not they're saved yet.
    pub(crate) fn own_layouts(&self) -> Vec<String> {
        let mut list: Vec<String> = self.files.keys().cloned().collect();
        list.extend(self.edits.paths().map(str::to_owned));
        list.retain(|path| path.ends_with(".res"));
        list.sort_unstable();
        list.dedup();
        list
    }

    /// Reads a file as text, for showing to someone.
    pub fn text(&self, path: &str) -> Option<String> {
        Some(Encoding::of(&self.read(path)?).1)
    }

    /// The fonts this HUD can use that don't come with a computer.
    pub fn fonts(&self) -> &[Font] {
        &self.scheme().font_files
    }

    /// The bytes of a font from [`Hud::fonts`].
    pub fn font(&self, name: &str) -> Option<Vec<u8>> {
        let font = self.fonts().iter().find(|font| font.name == name)?;
        self.read(&font.file)
    }

    /// Reads a file from disk, whatever has been edited since.
    pub(crate) fn read_saved(&self, path: &str) -> Option<Vec<u8>> {
        fs::read(self.locate(path)?).ok()
    }

    /// Puts new contents in place, and forgets what was worked out from the
    /// old ones.
    pub(crate) fn put(&mut self, path: &str, bytes: Option<Vec<u8>>) {
        let saved = || fs::read(self.files.get(path)?).ok();
        self.edits.put(path, bytes, saved);
        self.forget_scheme();
    }

    /// Colours and fonts are cheap to work out again, and any file can feed
    /// into them.
    pub(crate) fn forget_scheme(&mut self) {
        self.scheme = OnceLock::new();
    }

    pub(crate) fn scheme(&self) -> &Scheme {
        self.scheme.get_or_init(|| Scheme::load(self))
    }

    /// The English words for a token like `#TF_Ubercharge`.
    pub(crate) fn words(&self, token: &str) -> Option<&str> {
        let words = self.words.get_or_init(|| {
            let mut words = HashMap::new();
            for path in ["resource/tf_english.txt", "resource/chat_english.txt"] {
                read_words(self, path, &mut words);
            }
            words
        });
        let token = token.trim_start_matches('#').to_ascii_lowercase();
        words.get(&token).map(String::as_str)
    }
}

impl Files for Hud {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let mine = match self.edits.current(path) {
            Some(bytes) => bytes.map(<[u8]>::to_vec),
            None => self.read_saved(path),
        };
        mine.or_else(|| self.game.read(path))
    }
}

fn read_words(hud: &Hud, path: &str, into: &mut HashMap<String, String>) {
    let Some(text) = hud.text(path) else { return };
    let mut strings = Strings(&text);
    while strings
        .next()
        .is_some_and(|word| !word.eq_ignore_ascii_case("Tokens"))
    {}
    while let Some((token, words)) = strings.next().zip(strings.next()) {
        into.entry(token.to_ascii_lowercase()).or_insert(words);
    }
}

/// The quoted strings in a file of words. These files use `\\"` and stray
/// braces in ways that layout files can't, so they're read differently.
struct Strings<'a>(&'a str);

impl Iterator for Strings<'_> {
    type Item = String;

    fn next(&mut self) -> Option<String> {
        loop {
            let at = self.0.find(['"', '/'])?;
            self.0 = &self.0[at..];
            if let Some(rest) = self.0.strip_prefix('"') {
                self.0 = rest;
                break;
            }
            // A comment runs to the end of its line.
            self.0 = if self.0.starts_with("//") {
                self.0.find('\n').map_or("", |end| &self.0[end..])
            } else {
                &self.0[1..]
            };
        }
        let mut word = String::new();
        let mut chars = self.0.chars();
        loop {
            match chars.next()? {
                '"' => break,
                '\\' => match chars.next()? {
                    'n' => word.push('\n'),
                    't' => word.push('\t'),
                    other => word.push(other),
                },
                c => word.push(c),
            }
        }
        self.0 = chars.as_str();
        Some(word)
    }
}

/// The folder itself, or the one HUD just inside it, which is how most
/// downloads unpack.
fn find_root(folder: &Path) -> Option<PathBuf> {
    if looks_like_a_hud(folder) {
        return Some(folder.to_path_buf());
    }
    let mut inside = fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir() && looks_like_a_hud(path));
    let only = inside.next()?;
    inside.next().is_none().then_some(only)
}

fn gather(
    folder: &Path,
    prefix: &str,
    depth: usize,
    into: &mut HashMap<String, PathBuf>,
) -> Result<(), HudError> {
    let unreadable = |error| HudError::Unreadable(folder.to_path_buf(), error);
    let mut entries: Vec<_> = fs::read_dir(folder)
        .and_then(Iterator::collect)
        .map_err(unreadable)?;
    // So that the same file wins every time when names differ only by case.
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if name.starts_with(".git") {
            continue;
        }
        let path = entry.path();
        let key = format!("{prefix}{name}");
        // Follows links, because some players link their HUD's files.
        let Ok(kind) = fs::metadata(&path) else {
            continue;
        };
        if kind.is_dir() {
            if depth < DEEPEST {
                gather(&path, &format!("{key}/"), depth + 1, into)?;
            }
        } else {
            into.entry(key).or_insert(path);
            if into.len() > MOST_FILES {
                return Err(HudError::TooBig);
            }
        }
    }
    Ok(())
}

/// Why a HUD couldn't be opened.
#[derive(Debug)]
pub enum HudError {
    /// The folder has none of a HUD's files.
    NotAHud(PathBuf),
    /// The folder has far more in it than a HUD would.
    TooBig,
    /// A folder couldn't be read.
    Unreadable(PathBuf, std::io::Error),
}

impl fmt::Display for HudError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAHud(folder) => write!(
                f,
                "There's no HUD in {}. Choose the folder that has “resource” and “scripts” in it.",
                folder.display()
            ),
            Self::TooBig => f.write_str(
                "That folder has too many files to be a HUD. Choose the HUD's own folder.",
            ),
            Self::Unreadable(folder, error) => {
                write!(f, "{} can't be read: {error}", folder.display())
            }
        }
    }
}

impl std::error::Error for HudError {}

/// Whether a file is text that belongs in a HUD.
pub(crate) fn can_edit(path: &str) -> bool {
    let folder = ["resource/", "scripts/", "materials/"]
        .iter()
        .any(|folder| path.starts_with(folder));
    let kind = [".res", ".txt", ".vmt"]
        .iter()
        .any(|end| path.ends_with(end));
    folder && kind && is_tidy(path) && !path.contains('\\')
}

/// How a text file stores its letters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Encoding {
    Utf8,
    Utf16,
    /// One byte each, as older programs on Windows did.
    Latin,
}

impl Encoding {
    /// Works out a file's encoding, and reads it.
    pub(crate) fn of(bytes: &[u8]) -> (Self, String) {
        if let [0xFF, 0xFE, rest @ ..] = bytes {
            let units = rest
                .as_chunks()
                .0
                .iter()
                .map(|&pair| u16::from_le_bytes(pair));
            let text = char::decode_utf16(units)
                .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
                .collect();
            return (Self::Utf16, text);
        }
        match std::str::from_utf8(bytes) {
            Ok(text) => (Self::Utf8, text.to_owned()),
            Err(_) => (Self::Latin, bytes.iter().map(|&b| char::from(b)).collect()),
        }
    }

    /// Writes text the same way. Moves to UTF-8 if it can't hold a letter.
    pub(crate) fn write(self, text: &str) -> Vec<u8> {
        match self {
            Self::Utf8 => text.into(),
            Self::Utf16 => [0xFF, 0xFE]
                .into_iter()
                .chain(text.encode_utf16().flat_map(u16::to_le_bytes))
                .collect(),
            Self::Latin => text
                .chars()
                .map(|c| u8::try_from(c).ok())
                .collect::<Option<_>>()
                .unwrap_or_else(|| text.into()),
        }
    }
}

/// Whether a path stays inside the folder it's joined to.
pub(crate) fn is_tidy(path: &str) -> bool {
    Path::new(path)
        .components()
        .all(|part| matches!(part, Component::Normal(_)))
}

#[cfg(test)]
mod tests {
    use super::{Encoding, Strings};

    #[test]
    fn text_is_written_the_way_it_was() {
        for bytes in [&b"caf\xC3\xA9"[..], b"caf\xE9", b"\xFF\xFEc\0\xE9\0"] {
            let (encoding, text) = Encoding::of(bytes);
            assert!(text.ends_with('é'), "{text}");
            assert_eq!(encoding.write(&text), bytes);
        }
        assert_eq!(Encoding::Latin.write("→"), "→".as_bytes());
    }

    #[test]
    fn words_can_hold_quotes_and_braces() {
        let text = r#""Tokens" { "A" "say \"hi\" {" [$WIN32] // "no"
            "B"	"two\nlines" }"#;
        let words: Vec<String> = Strings(text).collect();
        assert_eq!(words, ["Tokens", "A", "say \"hi\" {", "B", "two\nlines"]);
    }
}
