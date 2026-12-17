//! Combines a layout file with everything it builds on, the way the game does
//! before it creates any panels.

use std::fmt;

use hud_kv::{DirectiveKind, Document, NodeId};

/// Somewhere to read layout files from: a HUD folder, the game's archives, or
/// one on top of the other.
pub trait Files {
    /// Reads a file by its path inside the HUD, such as
    /// `resource/ui/hudplayerhealth.res`. Paths are lower case. A path that
    /// leaves the HUD's folder starts with `..`, so check before opening it.
    fn read(&self, path: &str) -> Option<Vec<u8>>;
}

impl<F: Fn(&str) -> Option<Vec<u8>>> Files for F {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self(path)
    }
}

/// Which version of the game is being shown. Decides conditions like `[$OSX]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Platform {
    /// Windows.
    #[default]
    Windows,
    /// Linux.
    Linux,
    /// macOS.
    Mac,
}

impl Platform {
    /// The one this computer runs.
    pub fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::Mac
        } else {
            Self::Linux
        }
    }

    /// Whether something with this condition is used.
    ///
    /// The game only looks for a known name somewhere in the text, so
    /// combinations such as `[$WIN32||$X360]` don't mean what they say: the
    /// first name in the list below decides.
    pub fn accepts(self, condition: &str) -> bool {
        let text = condition.trim_start_matches('[').to_ascii_uppercase();
        let names = [
            ("$DECK", false),
            ("$X360", false),
            // Really means "any computer".
            ("$WIN32", true),
            ("$WINDOWS", self == Self::Windows),
            ("$OSX", self == Self::Mac),
            ("$LINUX", self == Self::Linux),
            ("$POSIX", self != Self::Windows),
        ];
        names
            .iter()
            .find(|(name, _)| text.contains(name))
            .is_some_and(|&(_, yes)| yes != text.starts_with('!'))
    }
}

/// How the file is being shown.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Which version of the game.
    pub platform: Platform,
    /// Compact mode (`cl_hud_minmode 1`), which prefers `_minmode` values.
    pub compact: bool,
    /// Extra conditions the game turns on for some screens, such as
    /// `if_wider` or `if_halloween`.
    pub conditions: Vec<String>,
}

/// Where a block or value was written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Origin {
    /// Position in [`Layout::files`].
    pub file: usize,
    /// The block or setting in that file.
    pub node: NodeId,
    /// The line it's on, counting from 1.
    pub line: usize,
}

/// One block or value after merging.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// The name. In compact mode, `xpos_minmode` has become `xpos`.
    pub key: String,
    /// The value or contents.
    pub body: Body,
    /// Where to make a change to this.
    pub origin: Origin,
}

/// What an [`Entry`] holds.
#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    /// A single value.
    Value(String),
    /// A block of entries.
    Block(Vec<Entry>),
}

impl Entry {
    /// The entries inside, or nothing for a value.
    pub fn entries(&self) -> &[Entry] {
        match &self.body {
            Body::Block(entries) => entries,
            Body::Value(_) => &[],
        }
    }

    /// The first entry with this name. Ignores upper and lower case.
    pub fn get(&self, key: &str) -> Option<&Entry> {
        find(self.entries(), key)
    }

    /// The value with this name.
    pub fn value(&self, key: &str) -> Option<&str> {
        match &self.get(key)?.body {
            Body::Value(value) => Some(value),
            Body::Block(_) => None,
        }
    }
}

/// A layout file with everything it builds on.
#[derive(Clone, Debug)]
pub struct Layout {
    /// Every file that was read, starting with the one asked for.
    pub files: Vec<String>,
    /// Files that were named by `#base` but couldn't be found. The game skips
    /// them, and many HUDs rely on that to switch options on and off.
    pub missing: Vec<String>,
    /// The contents of the outermost block.
    pub entries: Vec<Entry>,
}

/// Why a file couldn't be loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotFound(pub String);

impl fmt::Display for NotFound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "couldn't find {}", self.0)
    }
}

impl std::error::Error for NotFound {}

/// Reads a file and everything it builds on.
pub fn load(files: &dyn Files, path: &str, options: &Options) -> Result<Layout, NotFound> {
    let mut layout = Layout {
        files: Vec::new(),
        missing: Vec::new(),
        entries: Vec::new(),
    };
    let path = join("", path);
    layout.entries =
        read(files, &path, options, &mut layout, &mut Vec::new()).ok_or(NotFound(path))?;
    if options.compact {
        apply_compact(&mut layout.entries);
    }
    if !options.conditions.is_empty() {
        apply_conditions(&mut layout.entries, &options.conditions);
    }
    Ok(layout)
}

fn read(
    files: &dyn Files,
    path: &str,
    options: &Options,
    layout: &mut Layout,
    open: &mut Vec<String>,
) -> Option<Vec<Entry>> {
    let doc = Document::parse(files.read(path)?);
    let file = layout.files.len();
    layout.files.push(path.to_owned());
    open.push(path.to_owned());

    // Later outermost blocks are read by the game but never used for layouts.
    let root = doc.roots().find(|&root| accepted(&doc, root, options));
    let mut entries = root.map_or(Vec::new(), |root| contents(&doc, root, file, options));

    for directive in doc.directives() {
        if directive.kind != DirectiveKind::Base {
            continue;
        }
        let base = join(folder(path), &directive.path);
        // The game would hang on a file that includes itself.
        if open.contains(&base) {
            continue;
        }
        match read(files, &base, options, layout, open) {
            Some(theirs) => fill_in(&mut entries, theirs),
            None => layout.missing.push(base),
        }
    }
    open.pop();
    Some(entries)
}

fn accepted(doc: &Document, id: NodeId, options: &Options) -> bool {
    doc.condition(id)
        .is_none_or(|condition| options.platform.accepts(&condition))
}

fn contents(doc: &Document, block: NodeId, file: usize, options: &Options) -> Vec<Entry> {
    doc.children(block)
        .filter(|&id| accepted(doc, id, options))
        .filter_map(|id| {
            let body = if doc.is_block(id) {
                Body::Block(contents(doc, id, file, options))
            } else {
                Body::Value(doc.value(id)?.into_owned())
            };
            Some(Entry {
                key: doc.key(id).into_owned(),
                body,
                origin: Origin {
                    file,
                    node: id,
                    line: doc.line(id),
                },
            })
        })
        .collect()
}

/// Adds whatever the base has that we don't. Ours always wins.
fn fill_in(ours: &mut Vec<Entry>, base: Vec<Entry>) {
    for theirs in base {
        match ours
            .iter_mut()
            .find(|e| e.key.eq_ignore_ascii_case(&theirs.key))
        {
            None => ours.push(theirs),
            Some(entry) => {
                if let (Body::Block(ours), Body::Block(theirs)) = (&mut entry.body, theirs.body) {
                    fill_in(ours, theirs);
                }
            }
        }
    }
}

/// Replaces `xpos` with `xpos_minmode` and so on, at every level.
fn apply_compact(entries: &mut Vec<Entry>) {
    const SUFFIX: &str = "_minmode";
    let mut i = 0;
    while i < entries.len() {
        if let Body::Block(inner) = &mut entries[i].body {
            apply_compact(inner);
        }
        let key = &entries[i].key;
        // The name must end at the first "_minmode" in it.
        if let Some(at) = key.to_ascii_lowercase().find(SUFFIX) {
            if at + SUFFIX.len() == key.len() {
                let plain = key[..at].to_owned();
                let old = entries
                    .iter()
                    .position(|e| e.key.eq_ignore_ascii_case(&plain));
                entries[i].key = plain;
                if let Some(old) = old {
                    entries.remove(old);
                    if old < i {
                        i -= 1;
                    }
                }
            }
        }
        i += 1;
    }
}

/// Copies the contents of blocks like `if_wider` over the block they sit in.
fn apply_conditions(entries: &mut [Entry], conditions: &[String]) {
    for entry in entries {
        let Body::Block(inner) = &mut entry.body else {
            continue;
        };
        apply_conditions(inner, conditions);
        for condition in conditions {
            let Some(block) = find(inner, condition) else {
                continue;
            };
            for change in block.entries().to_vec() {
                match inner
                    .iter_mut()
                    .find(|e| e.key.eq_ignore_ascii_case(&change.key))
                {
                    Some(existing) => {
                        if matches!(change.body, Body::Value(_)) {
                            existing.body = change.body;
                            existing.origin = change.origin;
                        }
                    }
                    None => inner.push(change),
                }
            }
        }
    }
}

pub(crate) fn find<'a>(entries: &'a [Entry], key: &str) -> Option<&'a Entry> {
    entries.iter().find(|e| e.key.eq_ignore_ascii_case(key))
}

fn folder(path: &str) -> &str {
    path.rfind('/').map_or("", |at| &path[..at])
}

/// Joins paths, working out `..` and tidying slashes and case.
fn join(folder: &str, path: &str) -> String {
    let mut parts: Vec<&str> = folder.split('/').filter(|p| !p.is_empty()).collect();
    let path = path.replace('\\', "/").to_ascii_lowercase();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => match parts.last() {
                // Some HUDs keep their options outside their own folder.
                None | Some(&"..") => parts.push(".."),
                Some(_) => {
                    parts.pop();
                }
            },
            _ => parts.push(part),
        }
    }
    parts.join("/")
}
