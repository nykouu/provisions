//! Brings people's own pictures and fonts into a HUD.

use std::fmt;
use std::io::Cursor;

use fontdb::{Database, Style, ID};
use hud_assets::{write_vtf, Clip, Picture};
use hud_layout::merge::Files;
use image::codecs::{gif::GifDecoder, png::PngDecoder, webp::WebPDecoder};
use image::imageops::FilterType;
use image::{AnimationDecoder, ImageDecoder, ImageFormat, RgbaImage};
use ttf_parser::{name_id, Face, Permissions};

use crate::Hud;

/// Servers that check files still allow pictures here, so that's where other
/// people's HUDs keep theirs too.
const PICTURES: &str = "replay/thumbnails";

/// The largest side of a picture, which is plenty for part of a screen.
const LONGEST: u32 = 1024;

/// The largest side of one that fills the screen.
const LONGEST_BACKDROP: u32 = 2048;

/// The largest side of a moving picture, which takes a lot more room.
const LONGEST_MOVING: u32 = 512;

/// The most pixels in all the frames of a moving picture. Each takes a byte.
const MOST_PIXELS: usize = 32 << 20;

/// The most frames that a moving picture can have.
const MOST_FRAMES: usize = 300;

/// Reads a picture: PNG, JPEG, WebP or GIF. Some of those can move.
pub fn read_picture(bytes: &[u8]) -> Result<Clip, AssetError> {
    let format = image::guess_format(bytes).map_err(|_| AssetError::NotAPicture)?;
    if let Some(clip) = read_moving(bytes, format)? {
        return Ok(clip);
    }
    let mut reader = image::ImageReader::with_format(Cursor::new(bytes), format);
    reader.limits(limits());
    let picture = reader.decode().map_err(|_| AssetError::NotAPicture)?;
    Ok(from_image(&picture.to_rgba8()).into())
}

fn limits() -> image::Limits {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16_384);
    limits.max_image_height = Some(16_384);
    limits.max_alloc = Some(512 * 1024 * 1024);
    limits
}

/// The frames in a file that has some, or `None` if it's a still picture.
fn frames(bytes: &[u8], format: ImageFormat) -> image::ImageResult<Option<image::Frames<'_>>> {
    let file = Cursor::new(bytes);
    Ok(match format {
        ImageFormat::Gif => {
            let mut decoder = GifDecoder::new(file)?;
            decoder.set_limits(limits())?;
            Some(decoder.into_frames())
        }
        ImageFormat::Png => {
            let decoder = PngDecoder::with_limits(file, limits())?;
            if decoder.is_apng()? {
                Some(decoder.apng()?.into_frames())
            } else {
                None
            }
        }
        ImageFormat::WebP => {
            let mut decoder = WebPDecoder::new(file)?;
            decoder.set_limits(limits())?;
            decoder.has_animation().then(|| decoder.into_frames())
        }
        _ => None,
    })
}

/// Reads a moving picture. The game shows every frame for as long, so the
/// frames are picked again at even steps.
fn read_moving(bytes: &[u8], format: ImageFormat) -> Result<Option<Clip>, AssetError> {
    let open = || frames(bytes, format).map_err(|_| AssetError::NotAPicture);
    // How long each one lasts, in milliseconds.
    let Some(first_look) = open()? else {
        return Ok(None);
    };
    let mut lengths = Vec::new();
    let mut size = (0, 0);
    for frame in first_look {
        // Many files end a little early, and still have something to show.
        let Ok(frame) = frame else { break };
        let (top, bottom) = frame.delay().numer_denom_ms();
        let length = f64::from(top) / f64::from(bottom.max(1));
        size = frame.buffer().dimensions();
        // Every browser treats these as if they forgot to say.
        lengths.push(if length <= 10.0 { 100.0 } else { length });
        if lengths.len() > 20 * MOST_FRAMES {
            return Err(AssetError::TooLong);
        }
    }
    if lengths.len() < 2 {
        return Ok(None);
    }
    let (rate, picks) = even(&lengths);

    let pixels = size.0 as usize * size.1 as usize * picks.len();
    let room = (MOST_PIXELS as f64 / pixels as f64).sqrt();
    let small = f64::from(LONGEST_MOVING) / f64::from(size.0.max(size.1));
    let shrink = room.min(small).min(1.0);
    let side = |length: u32| ((f64::from(length) * shrink) as u32).max(1);
    let mut kept = Vec::with_capacity(picks.len());
    let mut picks = picks.into_iter().peekable();
    for (i, frame) in open()?.into_iter().flatten().enumerate() {
        let Ok(frame) = frame else { break };
        let mut shown = None;
        while picks.next_if_eq(&i).is_some() {
            let picture = shown.get_or_insert_with(|| {
                let (width, height) = (side(size.0), side(size.1));
                from_image(&resize(frame.buffer(), width, height, FilterType::Triangle))
            });
            kept.push(picture.clone());
        }
    }
    if kept.is_empty() {
        return Err(AssetError::NotAPicture);
    }
    Ok(Some(Clip { frames: kept, rate }))
}

/// Picks frames that last for some milliseconds each, so that showing them
/// evenly looks the same. Returns how many to show each second, and which.
fn even(lengths: &[f64]) -> (f32, Vec<usize>) {
    let shortest = lengths.iter().copied().fold(f64::MAX, f64::min);
    let whole: f64 = lengths.iter().sum();
    let alike = lengths
        .iter()
        .all(|length| (length - shortest).abs() < 0.01);
    if alike && lengths.len() <= MOST_FRAMES {
        return ((1000.0 / shortest) as f32, (0..lengths.len()).collect());
    }
    let rate = (1000.0 / shortest).min(30.0);
    let count = ((whole / 1000.0 * rate).round() as usize).clamp(2, MOST_FRAMES);
    let step = whole / count as f64;
    let mut picks = Vec::with_capacity(count);
    let (mut at, mut end) = (0, lengths[0]);
    for i in 0..count {
        let middle = (i as f64 + 0.5) * step;
        while end < middle && at + 1 < lengths.len() {
            at += 1;
            end += lengths[at];
        }
        picks.push(at);
    }
    ((1000.0 / step) as f32, picks)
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

/// How a picture fits its place.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shape {
    /// How many times as wide as it's tall.
    pub(crate) ratio: f64,
    /// Whether to cut off what doesn't fit, instead of leaving space around.
    pub(crate) fill: bool,
}

/// Fits a picture for the game, which wants sides that are powers of two and
/// stretches them to fill their place.
fn fit(picture: &Picture, shape: Shape, longest: u32) -> Option<Picture> {
    let mut image = to_image(picture)?;
    let (width, height) = (f64::from(image.width()), f64::from(image.height()));
    let is_wide = width / height > shape.ratio;
    if shape.fill {
        let (keep_width, keep_height) = if is_wide {
            ((height * shape.ratio).round().max(1.0), height)
        } else {
            (width, (width / shape.ratio).round().max(1.0))
        };
        let (left, top) = ((width - keep_width) / 2.0, (height - keep_height) / 2.0);
        let [left, top, width, height] = [left, top, keep_width, keep_height].map(|n| n as u32);
        image = image::imageops::crop_imm(&image, left, top, width, height).to_image();
    }
    let (width, height) = (f64::from(image.width()), f64::from(image.height()));
    let (full_width, full_height) = if shape.fill {
        (width, height)
    } else if is_wide {
        (width, width / shape.ratio)
    } else {
        (height * shape.ratio, height)
    };
    let side = |length: f64| {
        let length = length.ceil().clamp(1.0, longest.into());
        if shape.fill {
            // The nearest, because these are large enough as they are.
            1 << length.log2().round() as u32
        } else {
            (length as u32).next_power_of_two()
        }
    };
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

/// Fits every frame of a picture, as large as there's room for.
fn fit_clip(clip: &Clip, shape: Shape) -> Option<Vec<Picture>> {
    let first = clip.frames.first()?;
    let mut longest = match (clip.frames.len() > 1, shape.fill) {
        (true, _) => LONGEST_MOVING,
        (false, true) => LONGEST_BACKDROP,
        (false, false) => LONGEST,
    };
    let mut fitted = fit(first, shape, longest)?;
    while clip.frames.len() > 1
        && fitted.pixels.len() * clip.frames.len() > MOST_PIXELS
        && longest > 32
    {
        longest /= 2;
        fitted = fit(first, shape, longest)?;
    }
    let mut frames = vec![fitted];
    for frame in &clip.frames[1..] {
        frames.push(fit(frame, shape, longest)?);
    }
    Some(frames)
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
        clip: &Clip,
        name: &str,
        shape: Shape,
    ) -> Result<String, AssetError> {
        let ratio = if shape.ratio.is_finite() {
            shape.ratio.clamp(0.02, 50.0)
        } else {
            1.0
        };
        let frames = fit_clip(clip, Shape { ratio, ..shape }).ok_or(AssetError::NotAPicture)?;
        let file = write_vtf(&frames).ok_or(AssetError::NotAPicture)?;
        let moves = if frames.len() > 1 {
            format!(
                "\t\"Proxies\"\n\t{{\n\t\t\"AnimatedTexture\"\n\t\t{{\n\t\t\t\"animatedTextureVar\"\t\"$basetexture\"\n\t\t\t\"animatedTextureFrameNumVar\"\t\"$frame\"\n\t\t\t\"animatedTextureFrameRate\"\t\"{}\"\n\t\t}}\n\t}}\n",
                (clip.rate * 1000.0).round() / 1000.0
            )
        } else {
            String::new()
        };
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
                        "\"UnlitGeneric\"\n{{\n\t\"$baseTexture\"\t\"vgui/{name}\"\n\t\"$translucent\"\t\"1\"\n\t\"$vertexcolor\"\t\"1\"\n\t\"$no_fullbright\"\t\"1\"\n\t\"$ignorez\"\t\"1\"\n{moves}}}\n"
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
    /// It's a moving picture with more frames than the game could hold.
    TooLong,
}

impl fmt::Display for AssetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotAPicture => {
                "That isn't a picture the app can read. Use a PNG, JPEG, WebP or GIF."
            }
            Self::TooLong => "That picture has too many frames. Use a shorter one.",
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
        let shape = |ratio, fill| Shape { ratio, fill };
        let wide = fit(&red, shape(2.0, false), LONGEST).unwrap();
        assert_eq!((wide.width, wide.height), (64, 32));
        let row = &wide.pixels[16 * 64..17 * 64];
        assert_eq!(row[15], [0; 4]);
        assert_eq!(row[16], [255, 0, 0, 255]);
        assert_eq!(row[47], [255, 0, 0, 255]);
        assert_eq!(row[48], [0; 4]);
        // A backdrop leaves nothing empty.
        let full = fit(&red, shape(2.0, true), LONGEST_BACKDROP).unwrap();
        assert_eq!((full.width, full.height), (32, 16));
        assert!(full.pixels.iter().all(|p| p[3] == 255));
    }

    #[test]
    fn uneven_frames_are_evened_out() {
        assert_eq!(even(&[40.0; 4]), (25.0, vec![0, 1, 2, 3]));
        let (rate, picks) = even(&[100.0, 300.0, 100.0]);
        assert_eq!((rate, picks), (10.0, vec![0, 1, 1, 1, 2]));
        // A long one is shown less often, not cut short.
        let (rate, picks) = even(&[40.0; 1000]);
        assert_eq!(picks.len(), MOST_FRAMES);
        assert!((rate - 7.5).abs() < 0.01);
        assert!(*picks.last().unwrap() > 990);
    }

    #[test]
    fn moving_pictures_are_read_whole() {
        use image::codecs::gif::GifEncoder;
        let mut bytes = Vec::new();
        {
            let mut gif = GifEncoder::new(&mut bytes);
            for red in [10, 200] {
                let picture = RgbaImage::from_pixel(700, 350, image::Rgba([red, 0, 0, 255]));
                let delay = image::Delay::from_numer_denom_ms(50, 1);
                let frame = image::Frame::from_parts(picture, 0, 0, delay);
                gif.encode_frame(frame).unwrap();
            }
        }
        let clip = read_picture(&bytes).unwrap();
        assert_eq!((clip.frames.len(), clip.rate), (2, 20.0));
        assert_eq!((clip.frames[0].width, clip.frames[0].height), (512, 256));
        assert!(clip.frames[1].pixels[0][0] > 150);
        let shape = Shape {
            ratio: 1.0,
            fill: false,
        };
        let fitted = fit_clip(&clip, shape).unwrap();
        assert_eq!((fitted[1].width, fitted[1].height), (512, 512));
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
