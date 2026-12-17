//! Brings people's own pictures and fonts into a HUD.

use std::fmt;

use fontdb::{Database, Style, ID};
use hud_assets::{write_vtf, Picture};
use hud_layout::merge::Files;
use image::imageops::FilterType;
use image::RgbaImage;
use ttf_parser::{name_id, Face, Permissions};

use crate::Hud;

/// Servers that check files still allow pictures here, so that's where other
/// people's HUDs keep theirs too.
const PICTURES: &str = "replay/thumbnails";

/// The largest side of a picture, which is plenty for part of a screen.
const LONGEST: u32 = 1024;

/// Reads a PNG, JPEG or WebP file.
pub fn read_picture(bytes: &[u8]) -> Result<Picture, AssetError> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| AssetError::NotAPicture)?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16_384);
    limits.max_image_height = Some(16_384);
    limits.max_alloc = Some(512 * 1024 * 1024);
    reader.limits(limits);
    let picture = reader.decode().map_err(|_| AssetError::NotAPicture)?;
    Ok(from_image(&picture.to_rgba8()))
}

fn from_image(image: &RgbaImage) -> Picture {
    Picture {
        width: image.width() as usize,
        height: image.height() as usize,
        pixels: image.pixels().map(|pixel| pixel.0).collect(),
    }
}

fn to_image(picture: &Picture) -> Option<RgbaImage> {
    let bytes = picture.pixels.as_flattened().to_vec();
    RgbaImage::from_raw(picture.width as u32, picture.height as u32, bytes)
}

/// Fits a picture for the game, which wants sides that are powers of two and
/// stretches them to fill their place. Empty space around it keeps its shape
/// in a place that's `shape` times as wide as it's tall.
fn fit(picture: &Picture, shape: f64) -> Option<Picture> {
    let image = to_image(picture)?;
    let (width, height) = (f64::from(image.width()), f64::from(image.height()));
    let (full_width, full_height) = if width / height > shape {
        (width, width / shape)
    } else {
        (height * shape, height)
    };
    let side = |length: f64| (length.ceil().clamp(1.0, LONGEST.into()) as u32).next_power_of_two();
    let (to_width, to_height) = (side(full_width), side(full_height));
    let part = |part: f64, full: f64, to: u32| {
        let length = (part / full * f64::from(to)).round().max(1.0) as u32;
        (length, (to - length.min(to)) / 2)
    };
    let (inner_width, left) = part(width, full_width, to_width);
    let (inner_height, top) = part(height, full_height, to_height);
    let shrinks = inner_width < image.width() || inner_height < image.height();
    let filter = if shrinks {
        FilterType::Lanczos3
    } else {
        FilterType::CatmullRom
    };
    let resized = resize(&image, inner_width, inner_height, filter);
    let mut result = RgbaImage::new(to_width, to_height);
    image::imageops::replace(&mut result, &resized, left.into(), top.into());
    Some(from_image(&result))
}

/// Resizes without letting the colour of clear pixels leak into the edges.
fn resize(image: &RgbaImage, width: u32, height: u32, filter: FilterType) -> RgbaImage {
    if image.dimensions() == (width, height) {
        return image.clone();
    }
    let solid = image::ImageBuffer::from_fn(image.width(), image.height(), |x, y| {
        let [r, g, b, a] = image.get_pixel(x, y).0.map(|c| f32::from(c) / 255.0);
        image::Rgba([r * a, g * a, b * a, a])
    });
    let solid: image::Rgba32FImage = image::imageops::resize(&solid, width, height, filter);
    RgbaImage::from_fn(width, height, |x, y| {
        let [r, g, b, a] = solid.get_pixel(x, y).0;
        let whole = |c: f32| (c * 255.0).round().clamp(0.0, 255.0) as u8;
        if a <= 0.0 {
            return image::Rgba([0; 4]);
        }
        image::Rgba([whole(r / a), whole(g / a), whole(b / a), whole(a)])
    })
}

/// Letters, digits and underscores only, so it's safe in any file.
fn plain(name: &str, usual: &str) -> String {
    let mut plain = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            plain.push(c.to_ascii_lowercase());
        } else if !plain.ends_with('_') && !plain.is_empty() {
            plain.push('_');
        }
    }
    let plain: String = plain.trim_end_matches('_').chars().take(40).collect();
    if plain.is_empty() {
        usual.to_owned()
    } else {
        plain
    }
}

impl Hud {
    /// Adds a picture to the HUD for a place of some shape. Returns the name
    /// that layout files use for it.
    pub(crate) fn add_picture(
        &mut self,
        picture: &Picture,
        name: &str,
        shape: f64,
    ) -> Result<String, AssetError> {
        let shape = if shape.is_finite() { shape } else { 1.0 };
        let fitted = fit(picture, shape.clamp(0.02, 50.0)).ok_or(AssetError::NotAPicture)?;
        let file = write_vtf(&fitted).ok_or(AssetError::NotAPicture)?;
        let name = match name.rsplit_once('.') {
            Some((before, end)) if end.len() <= 4 && !before.is_empty() => before,
            _ => name,
        };
        let plain = plain(name, "picture");
        for number in 1.. {
            let name = if number == 1 {
                format!("{PICTURES}/{plain}")
            } else {
                format!("{PICTURES}/{plain}_{number}")
            };
            let path = format!("materials/vgui/{name}.vtf");
            match self.read(&path) {
                // The same picture again.
                Some(there) if there == file => return Ok(name),
                Some(_) => {}
                None => {
                    let material = format!(
                        "\"UnlitGeneric\"\n{{\n\t\"$baseTexture\"\t\"vgui/{name}\"\n\t\"$translucent\"\t\"1\"\n\t\"$vertexcolor\"\t\"1\"\n\t\"$no_fullbright\"\t\"1\"\n\t\"$ignorez\"\t\"1\"\n}}\n"
                    );
                    self.put(&path, Some(file));
                    let path = format!("materials/vgui/{name}.vmt");
                    self.put(&path, Some(material.into_bytes()));
                    return Ok(name);
                }
            }
        }
        unreachable!("there's always another number")
    }

    /// Copies a font into the HUD, unless it has one with the same name.
    /// Returns the file's path.
    pub(crate) fn add_font_file(&mut self, font: &FontFile) -> String {
        let end = if font.bytes.starts_with(b"OTTO") {
            "otf"
        } else {
            "ttf"
        };
        let path = format!("resource/fonts/{}.{end}", plain(&font.family, "font"));
        if self.read(&path).as_ref() != Some(&font.bytes) {
            self.put(&path, Some(font.bytes.clone()));
        }
        path
    }
}

/// A font that a HUD can use.
#[derive(Clone, Debug)]
pub struct FontFile {
    /// What programs call it.
    pub family: String,
    /// The whole file.
    pub bytes: Vec<u8>,
}

impl FontFile {
    /// Checks a font file and finds out its name.
    pub fn read(bytes: Vec<u8>) -> Result<Self, AssetError> {
        let face = Face::parse(&bytes, 0).map_err(|_| AssetError::NotAFont)?;
        let family = family(&face).ok_or(AssetError::NotAFont)?;
        Ok(Self { family, bytes })
    }
}

/// A font on this computer.
#[derive(Clone, Debug, serde::Serialize)]
pub struct InstalledFont {
    /// What programs call it.
    pub family: String,
    /// Whether the file itself says that it mustn't be shared.
    pub restricted: bool,
    #[serde(skip)]
    id: ID,
}

/// The fonts on this computer.
pub struct Installed {
    files: Database,
    list: Vec<InstalledFont>,
}

impl Installed {
    /// Looks through the computer's fonts, which can take a moment.
    pub fn find() -> Self {
        let mut files = Database::new();
        files.load_system_fonts();
        let mut found: Vec<(InstalledFont, (bool, u16))> = Vec::new();
        for info in files.faces() {
            // The game can't look inside a collection.
            if info.index != 0 {
                continue;
            }
            let read = |bytes: &[u8], index| {
                if bytes.starts_with(b"ttcf") {
                    return None;
                }
                let face = Face::parse(bytes, index).ok()?;
                let closed = face.permissions() == Some(Permissions::Restricted);
                Some((family(&face)?, closed))
            };
            let Some((family, restricted)) = files.with_face_data(info.id, read).flatten() else {
                continue;
            };
            // Prefer the plain one of each family.
            let odd = (info.style != Style::Normal, info.weight.0.abs_diff(400));
            let font = InstalledFont {
                family,
                restricted,
                id: info.id,
            };
            match found.iter_mut().find(|(f, _)| f.family == font.family) {
                Some(there) if there.1 > odd => *there = (font, odd),
                Some(_) => {}
                None => found.push((font, odd)),
            }
        }
        let mut list: Vec<_> = found.into_iter().map(|(font, _)| font).collect();
        list.sort_by_cached_key(|font| font.family.to_lowercase());
        Self { files, list }
    }

    /// Their names, in order.
    pub fn list(&self) -> &[InstalledFont] {
        &self.list
    }

    /// One of them, whole.
    pub fn file(&self, family: &str) -> Option<FontFile> {
        let font = self
            .list
            .iter()
            .find(|font| font.family.eq_ignore_ascii_case(family))?;
        let bytes = self
            .files
            .with_face_data(font.id, |bytes, _| bytes.to_vec());
        Some(FontFile {
            family: font.family.clone(),
            bytes: bytes?,
        })
    }
}

/// The name that Windows uses, because that's how the game finds a font.
fn family(face: &Face) -> Option<String> {
    let names = || {
        face.names()
            .into_iter()
            .filter(|name| name.name_id == name_id::FAMILY && name.is_unicode())
    };
    let english = names().find(|name| name.language_id == 0x409);
    let name = english.or_else(|| names().next())?.to_string()?;
    let name = name.trim();
    // Windows can't look for a longer one.
    let usable = !name.is_empty() && name.encode_utf16().count() < 32 && !name.contains('"');
    usable.then(|| name.to_owned())
}

/// Why a picture or font can't be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssetError {
    /// The file isn't a picture that can be read.
    NotAPicture,
    /// The file isn't a font that the game can use.
    NotAFont,
}

impl fmt::Display for AssetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotAPicture => "That isn't a picture the app can read. Use a PNG, JPEG or WebP.",
            Self::NotAFont => "That isn't a font TF2 can use. Use a TTF or OTF.",
        })
    }
}

impl std::error::Error for AssetError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_keep_their_shape() {
        let red = Picture {
            width: 30,
            height: 30,
            pixels: vec![[255, 0, 0, 255]; 900],
        };
        // Twice as wide as tall, so a quarter is empty at each side.
        let wide = fit(&red, 2.0).unwrap();
        assert_eq!((wide.width, wide.height), (64, 32));
        let row = &wide.pixels[16 * 64..17 * 64];
        assert_eq!(row[15], [0; 4]);
        assert_eq!(row[16], [255, 0, 0, 255]);
        assert_eq!(row[47], [255, 0, 0, 255]);
        assert_eq!(row[48], [0; 4]);
    }

    #[test]
    fn names_are_made_plain() {
        assert_eq!(plain("My Health (final).v2", "x"), "my_health_final_v2");
        assert_eq!(plain("../../é", "x"), "x");
    }

    #[test]
    fn other_files_are_refused() {
        assert_eq!(read_picture(b"hello"), Err(AssetError::NotAPicture));
        assert!(FontFile::read(b"hello".to_vec()).is_err());
    }
}
