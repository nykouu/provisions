use std::collections::{BTreeSet, HashMap};

use hud_kv::{Document, EditError};
use hud_layout::merge::{self, Entry, Files, Options};
use hud_layout::units::{self, Scale};

use crate::hud::is_tidy;
use crate::{typeface, Font, Hud};

/// The file that names a HUD's colours and fonts.
pub(crate) const FILE: &str = "resource/clientscheme.res";

/// Red, green, blue and opacity.
pub(crate) type Colour = [u8; 4];

/// The names a HUD gives to its colours and fonts.
#[derive(Default)]
pub(crate) struct Scheme {
    colours: HashMap<String, String>,
    fonts: HashMap<String, Vec<Glyphs>>,
    borders: HashMap<String, Border>,
    pub(crate) font_files: Vec<Font>,
}

/// One way to draw a font, for some screen heights or for all.
struct Glyphs {
    family: String,
    tall: i32,
    weight: i32,
    heights: Option<(i32, i32)>,
    effects: Effects,
}

/// What the game does to the letters of a font.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Effects {
    /// A black line a pixel wide around each letter.
    pub outline: bool,
    /// A black copy a pixel down and to the right.
    pub shadow: bool,
    /// How many pixels the letters are blurred by.
    pub blur: i32,
    /// Whether they add light to what's behind, instead of covering it.
    pub additive: bool,
}

/// What goes around and behind a panel.
pub(crate) struct Border {
    /// Whether a plain colour behind it has round corners.
    pub(crate) round: bool,
    /// A picture whose corners don't stretch.
    pub(crate) picture: Option<String>,
    /// The colour the picture is tinted, if it is.
    pub(crate) tint: Option<String>,
    /// Width and height of a corner in the picture, then on screen in units.
    pub(crate) corners: [i32; 4],
    /// Lines a pixel thick, from the outside in: left, right, top, bottom.
    pub(crate) lines: [Vec<String>; 4],
}

/// A font at a particular screen size.
pub(crate) struct Sized<'a> {
    pub(crate) family: &'a str,
    /// Height of a line in pixels.
    pub(crate) pixels: i32,
    pub(crate) weight: i32,
    pub(crate) effects: Effects,
}

impl Scheme {
    pub(crate) fn load(hud: &Hud) -> Self {
        let options = Options::default();
        let Ok(file) = merge::load(hud, FILE, &options) else {
            return Self::default();
        };
        let section = |name: &str| {
            file.entries
                .iter()
                .filter(|e| e.key.eq_ignore_ascii_case(name))
                .flat_map(Entry::entries)
                .collect::<Vec<_>>()
        };
        let mut scheme = Self::default();
        for entry in section("Colors").into_iter().chain(section("BaseSettings")) {
            if let merge::Body::Value(value) = &entry.body {
                scheme
                    .colours
                    .entry(entry.key.to_ascii_lowercase())
                    .or_insert_with(|| value.clone());
            }
        }
        for font in section("Fonts") {
            let glyphs = font.entries().iter().filter_map(Glyphs::read).collect();
            scheme
                .fonts
                .entry(font.key.to_ascii_lowercase())
                .or_insert(glyphs);
        }
        for border in section("Borders") {
            let number = |key| border.value(key).map_or(0, units::whole);
            let found = Border {
                round: number("backgroundtype") == 2,
                picture: border.value("image").map(str::to_owned),
                tint: border.value("color").map(str::to_owned),
                lines: ["Left", "Right", "Top", "Bottom"].map(|side| {
                    let lines = border.get(side).map_or(&[][..], Entry::entries);
                    let colour = |line: &Entry| line.value("color").map(str::to_owned);
                    lines.iter().filter_map(colour).collect()
                }),
                corners: [
                    number("src_corner_width"),
                    number("src_corner_height"),
                    number("draw_corner_width"),
                    number("draw_corner_height"),
                ],
            };
            scheme
                .borders
                .entry(border.key.to_ascii_lowercase())
                .or_insert(found);
        }
        for entry in section("CustomFontFiles") {
            let Some((file, name)) = entry.value("font").zip(entry.value("name")) else {
                continue;
            };
            let file = file.replace('\\', "/").to_ascii_lowercase();
            if let Some(bytes) = hud.read(&file).filter(|_| is_tidy(&file)) {
                let name = name.to_owned();
                let line = typeface::line(&bytes);
                scheme.font_files.push(Font { name, file, line });
            }
        }
        scheme
    }

    /// A colour by name or by its numbers.
    pub(crate) fn colour(&self, text: &str) -> Option<Colour> {
        let mut text = text;
        // Names can point to other names.
        for _ in 0..8 {
            if let Some(colour) = numbers(text) {
                return Some(colour);
            }
            text = self.colours.get(&text.trim().to_ascii_lowercase())?;
        }
        None
    }

    pub(crate) fn border(&self, name: &str) -> Option<&Border> {
        self.borders.get(&name.trim().to_ascii_lowercase())
    }

    pub(crate) fn font(&self, name: &str, screen_height: i32) -> Option<Sized<'_>> {
        let ways = self.fonts.get(&name.to_ascii_lowercase())?;
        let fits = |g: &&Glyphs| {
            g.heights
                .is_none_or(|(low, high)| (low..=high).contains(&screen_height))
        };
        let glyphs = ways.iter().find(fits)?;
        // Fonts meant for certain screens are already in pixels.
        let pixels = match glyphs.heights {
            Some(_) => glyphs.tall,
            None => Scale::new(screen_height).to_pixels(glyphs.tall),
        };
        Some(Sized {
            family: &glyphs.family,
            pixels,
            weight: glyphs.weight,
            effects: glyphs.effects,
        })
    }
}

impl Glyphs {
    fn read(entry: &Entry) -> Option<Self> {
        let heights = entry.value("yres").map(|text| {
            let mut parts = text.split_whitespace().map(units::whole);
            let low = parts.next().unwrap_or(0);
            (low, parts.next().unwrap_or(i32::MAX))
        });
        Some(Self {
            family: entry.value("name")?.to_owned(),
            tall: units::whole(entry.value("tall")?),
            weight: entry.value("weight").map_or(400, units::whole),
            heights,
            effects: Effects {
                outline: entry.value("outline").is_some_and(|v| units::whole(v) != 0),
                shadow: entry
                    .value("dropshadow")
                    .is_some_and(|v| units::whole(v) != 0),
                blur: entry.value("blur").map_or(0, units::whole).max(0),
                additive: entry
                    .value("additive")
                    .is_some_and(|v| units::whole(v) != 0),
            },
        })
    }
}

/// Ends the names of fonts that were added by changing a size.
const MARK: &str = "_Provisions";

/// Removes fonts that were added here if nothing uses them any more.
pub(crate) fn forget_unused(hud: &mut Hud, names: &BTreeSet<&str>) -> Result<(), EditError> {
    let mut unused: Vec<String> = names
        .iter()
        .filter(|name| name.contains(MARK))
        .map(|name| name.to_ascii_lowercase())
        .collect();
    if unused.is_empty() {
        return Ok(());
    }
    // Any of the HUD's files could use one, not only those on this screen.
    for path in hud.own_layouts() {
        if path != FILE {
            let text = hud.text(&path).unwrap_or_default().to_ascii_lowercase();
            unused.retain(|name| !mentions(&text, name));
        }
    }
    let mut doc = Document::parse(hud.read(FILE).unwrap_or_default());
    for name in &unused {
        let fonts = doc.roots().next().and_then(|root| doc.child(root, "Fonts"));
        if let Some(id) = fonts.and_then(|fonts| doc.child(fonts, name)) {
            doc.remove(id)?;
        }
    }
    if !unused.is_empty() {
        hud.put(FILE, Some(doc.to_bytes()));
    }
    Ok(())
}

/// Whether a file has this whole name in it. `Big_Provisions3` isn't in
/// `Big_Provisions30` or `Big_Provisions3_roboto`.
fn mentions(text: &str, name: &str) -> bool {
    text.match_indices(name).any(|(at, _)| {
        let after = text[at + name.len()..].chars().next();
        !after.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// The names of fonts like these but some units tall, adding the ones that
/// aren't there yet.
pub(crate) fn fonts_in_sizes(
    hud: &mut Hud,
    wanted: &[(&str, i32)],
) -> Result<Vec<String>, EditError> {
    let likes: Vec<Like> = wanted
        .iter()
        .map(|&(name, units)| {
            // So that changing the size twice doesn't make the name longer.
            let (base, family) = split(name);
            Like {
                name,
                wanted: format!("{base}{MARK}{units}{family}"),
                units: Some(units),
                pixels: None,
                family: None,
                effects: None,
            }
        })
        .collect();
    add_like(hud, &likes)
}

/// Screen heights that people play at. A font can have a size of its own for
/// each, so these are the ones that come out exact.
const HEIGHTS: [i32; 14] = [
    600, 720, 768, 800, 864, 900, 960, 1024, 1050, 1080, 1200, 1440, 1600, 2160,
];

/// The name of a font like this one but exactly some pixels tall on a screen,
/// adding it if it isn't there yet.
pub(crate) fn font_in_pixels(
    hud: &mut Hud,
    name: &str,
    pixels: i32,
    screen_height: i32,
) -> Result<String, EditError> {
    let units = (f64::from(pixels) * 480.0 / f64::from(screen_height)).round() as i32;
    let units = units.max(1);
    if Scale::new(screen_height).to_pixels(units) == pixels {
        // A whole number of units, which is right on every screen.
        return Ok(fonts_in_sizes(hud, &[(name, units)])?.remove(0));
    }
    let (base, family) = split(name);
    let like = Like {
        name,
        wanted: format!("{base}{MARK}{pixels}px{screen_height}{family}"),
        units: Some(units),
        pixels: Some((pixels, screen_height)),
        family: None,
        effects: None,
    };
    Ok(add_like(hud, &[like])?.remove(0))
}

/// Splits the name of a font that was added here into the name it started
/// with and what's after its size.
fn split(name: &str) -> (&str, &str) {
    match name.split_once(MARK) {
        Some((base, rest)) => (base, &rest[size_length(rest)..]),
        None => (name, ""),
    }
}

/// How much of some text is a size: `12`, or `37px1080` for an exact one.
fn size_length(text: &str) -> usize {
    let digits =
        |text: &str| text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let units = digits(text);
    match text[units..].strip_prefix("px") {
        Some(rest) if digits(rest) > 0 => units + 2 + digits(rest),
        _ => units,
    }
}

/// What the names of fonts with effects of their own end with.
const EFFECTS: &str = "_fx";

/// The name of a font like this one but with some effects, adding it if it
/// isn't there yet. `blur` is in pixels.
pub(crate) fn font_with(hud: &mut Hud, name: &str, effects: Effects) -> Result<String, EditError> {
    let stem = name.split_once(EFFECTS).map_or(name, |(stem, _)| stem);
    let height = 1080;
    let plain = hud.scheme().font(stem, height).map(|f| f.effects);
    if plain == Some(effects) {
        return Ok(stem.to_owned());
    }
    let flag = |on: bool| i32::from(on).to_string();
    let wanted = format!(
        "{stem}{EFFECTS}o{}s{}b{}a{}",
        flag(effects.outline),
        flag(effects.shadow),
        effects.blur,
        flag(effects.additive)
    );
    let like = Like {
        name: stem,
        wanted,
        units: None,
        pixels: None,
        family: None,
        effects: Some(effects),
    };
    Ok(add_like(hud, &[like])?.remove(0))
}

/// The name of a font like this one but in another typeface, adding it if it
/// isn't there yet.
pub(crate) fn font_in_family(hud: &mut Hud, name: &str, family: &str) -> Result<String, EditError> {
    let (base, _) = split(name);
    let size = name[base.len()..].trim_start_matches(MARK);
    let size = &size[..size_length(size)];
    let plain: String = family
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase();
    let wanted = format!("{base}{MARK}{size}_{plain}");
    add_one(hud, name, wanted, family)
}

/// Gives a font another typeface everywhere it's used.
pub(crate) fn change_family(hud: &mut Hud, name: &str, family: &str) -> Result<(), EditError> {
    let copy = add_one(hud, name, format!("{name}{MARK}Moving"), family)?;
    // The copy has everything in one place, so it can take over the name.
    let mut doc = Document::parse(hud.read(FILE).unwrap_or_default());
    let fonts = doc.roots().next().and_then(|root| doc.child(root, "Fonts"));
    let Some(fonts) = fonts else { return Ok(()) };
    let Some(made) = doc.child(fonts, &copy) else {
        return Ok(());
    };
    let ways: Vec<Vec<(String, String)>> = doc
        .children(made)
        .map(|way| {
            let values = doc.children(way);
            values
                .filter_map(|v| Some((doc.key(v).into_owned(), doc.value(v)?.into_owned())))
                .collect()
        })
        .collect();
    doc.remove(made)?;
    let mut doc = Document::parse(doc.to_bytes());
    let root = doc.first_root_or_add("Scheme")?;
    let mut fonts = doc.child(root, "Fonts").ok_or(EditError::NotABlock)?;
    while let Some(old) = doc.child(fonts, name) {
        doc.remove(old)?;
        doc = Document::parse(doc.to_bytes());
        let root = doc.first_root_or_add("Scheme")?;
        fonts = doc.child(root, "Fonts").ok_or(EditError::NotABlock)?;
    }
    let font = doc.add_block(fonts, name)?;
    for (i, way) in ways.iter().enumerate() {
        let block = doc.add_block(font, &(i + 1).to_string())?;
        for (key, value) in way {
            doc.add_value(block, key, value)?;
        }
    }
    hud.put(FILE, Some(doc.to_bytes()));
    Ok(())
}

/// Tells the game which file a typeface is in, unless it knows.
pub(crate) fn add_family(hud: &mut Hud, family: &str, path: &str) -> Result<(), EditError> {
    let known = |font: &Font| font.name == family && font.file == path;
    if hud.scheme().font_files.iter().any(known) {
        return Ok(());
    }
    let taken = merge::load(hud, FILE, &Options::default())
        .map(|file| {
            file.entries
                .iter()
                .filter(|e| e.key.eq_ignore_ascii_case("CustomFontFiles"))
                .flat_map(Entry::entries)
                .map(|e| units::whole(&e.key))
                .max()
                .unwrap_or(0)
        })
        .unwrap_or(0);
    let mut doc = Document::parse(hud.read(FILE).unwrap_or_default());
    let root = doc.first_root_or_add("Scheme")?;
    let files = match doc.child(root, "CustomFontFiles") {
        Some(files) => files,
        None => doc.add_block(root, "CustomFontFiles")?,
    };
    let entry = doc.add_block(files, &(taken + 1).to_string())?;
    doc.add_value(entry, "font", path)?;
    doc.add_value(entry, "name", family)?;
    hud.put(FILE, Some(doc.to_bytes()));
    Ok(())
}

/// A font to add that's a copy of another, with another size or typeface.
struct Like<'a> {
    name: &'a str,
    wanted: String,
    units: Option<i32>,
    /// How many pixels tall on a screen of some height, to be exact there.
    pixels: Option<(i32, i32)>,
    family: Option<&'a str>,
    /// Effects to have instead of the ones the font has.
    effects: Option<Effects>,
}

fn add_one(hud: &mut Hud, name: &str, wanted: String, family: &str) -> Result<String, EditError> {
    let like = Like {
        name,
        wanted,
        units: None,
        pixels: None,
        family: Some(family),
        effects: None,
    };
    Ok(add_like(hud, &[like])?.remove(0))
}

/// Adds fonts in one go, because the file they're in is long. Returns the name
/// to use for each, which is the old one if there's nothing to copy.
fn add_like(hud: &mut Hud, likes: &[Like]) -> Result<Vec<String>, EditError> {
    let file = merge::load(hud, FILE, &Options::default()).ok();
    let fonts: Vec<&Entry> = file
        .iter()
        .flat_map(|file| &file.entries)
        .filter(|e| e.key.eq_ignore_ascii_case("Fonts"))
        .flat_map(Entry::entries)
        .collect();
    let find = |name: &str| fonts.iter().find(|e| e.key.eq_ignore_ascii_case(name));
    let mut doc = Document::parse(hud.read(FILE).unwrap_or_default());
    let root = doc.first_root_or_add("Scheme")?;
    let block = match doc.child(root, "Fonts") {
        Some(fonts) => fonts,
        None => doc.add_block(root, "Fonts")?,
    };
    let mut added: BTreeSet<String> = BTreeSet::new();
    let mut names = Vec::new();
    for like in likes {
        let lower = like.wanted.to_ascii_lowercase();
        if added.contains(&lower) || find(&like.wanted).is_some() {
            names.push(like.wanted.clone());
        } else if let Some(font) = find(like.name) {
            doc.add_blocks(block, &like.wanted, &like.ways(font))?;
            added.insert(lower);
            names.push(like.wanted.clone());
        } else {
            names.push(like.name.to_owned());
        }
    }
    if !added.is_empty() {
        hud.put(FILE, Some(doc.to_bytes()));
    }
    Ok(names)
}

impl Like<'_> {
    /// What to write for each way of drawing the font.
    fn ways(&self, font: &Entry) -> Vec<(String, Vec<(String, String)>)> {
        // A font can list several ways to draw it: some for certain screen
        // heights, and some for letters that the first one doesn't have. Only
        // the ones for every height can be scaled, so keep those, or failing
        // that the first one for any height.
        let ways = || font.entries().iter().filter(|w| !w.entries().is_empty());
        let mut kept: Vec<&Entry> = ways()
            .filter(|w| self.units.is_none() || w.value("yres").is_none())
            .collect();
        if kept.is_empty() {
            // The one for the screen being edited, since that's what the
            // person was looking at.
            let height = self.pixels.map_or(1080, |(_, height)| height);
            let covers = |way: &&Entry| {
                let range: Vec<i32> = way
                    .value("yres")
                    .unwrap_or_default()
                    .split_whitespace()
                    .filter_map(|n| n.parse().ok())
                    .collect();
                matches!(range[..], [low, high] if low <= height && height <= high)
            };
            kept.extend(ways().find(covers).or_else(|| ways().next_back()));
        }
        // The game uses the first one that fits, so exact sizes go first.
        let mut ways = Vec::new();
        if let Some(((pixels, height), way)) = self.pixels.zip(kept.first()) {
            let mut heights = HEIGHTS.to_vec();
            if !heights.contains(&height) {
                heights.insert(0, height);
            }
            for screen in heights {
                let tall = f64::from(pixels) * f64::from(screen) / f64::from(height);
                let mut values = self.values(way);
                for (key, value) in &mut values {
                    if key.eq_ignore_ascii_case("tall") {
                        *value = (tall.round() as i32).max(1).to_string();
                    }
                }
                values.push(("yres".to_owned(), format!("{screen} {screen}")));
                ways.push(values);
            }
        }
        ways.extend(kept.into_iter().map(|way| self.values(way)));
        let numbered = ways.into_iter().enumerate();
        numbered
            .map(|(i, way)| ((i + 1).to_string(), way))
            .collect()
    }

    fn values(&self, way: &Entry) -> Vec<(String, String)> {
        let mut values: Vec<(String, String)> = Vec::new();
        for entry in way.entries() {
            let merge::Body::Value(value) = &entry.body else {
                continue;
            };
            let key = entry.key.to_ascii_lowercase();
            let sized = key == "yres" || key.starts_with("tall_");
            let twice = values.iter().any(|(k, _)| k.eq_ignore_ascii_case(&key));
            if twice || (self.units.is_some() && sized) {
                continue;
            }
            // Some ways are only for other alphabets, which a typeface may
            // not have.
            let family = self.family.filter(|_| way.value("range").is_none());
            let value = match (key.as_str(), self.units, family) {
                ("tall", Some(units), _) => units.to_string(),
                ("name", _, Some(family)) => family.to_owned(),
                _ => value.clone(),
            };
            if self.effects.is_some()
                && ["outline", "dropshadow", "blur", "additive"].contains(&key.as_str())
            {
                continue;
            }
            values.push((entry.key.clone(), value));
        }
        if let Some(effects) = self.effects {
            let on = |on: bool| i32::from(on).to_string();
            values.extend([
                ("outline".to_owned(), on(effects.outline)),
                ("dropshadow".to_owned(), on(effects.shadow)),
                ("blur".to_owned(), effects.blur.to_string()),
                ("additive".to_owned(), on(effects.additive)),
            ]);
        }
        values
    }
}

fn numbers(text: &str) -> Option<Colour> {
    let mut parts = text.split_whitespace();
    let mut next = || {
        parts
            .next()?
            .parse::<i32>()
            .ok()
            .map(|n| n.clamp(0, 255) as u8)
    };
    let (r, g, b) = (next()?, next()?, next()?);
    Some([r, g, b, next().unwrap_or(255)])
}
