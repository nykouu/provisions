//! Finds the pictures that layout files name, and draws them as the game would.

use hud_assets::{read_vtf, read_vtf_frames, Clip, Cover, Model, Picture, Pose};
use hud_kv::Document;
use hud_layout::merge::Files;
use hud_layout::units::decimal;

use crate::Hud;

impl Hud {
    /// The picture a layout file calls by this name, and how it moves if it
    /// does. Moving ones are made smaller if there's too much of them.
    pub fn clip(&self, name: &str) -> Option<Clip> {
        /// Enough for 5 seconds at 256 by 256.
        const MOST: usize = 10 << 20;
        let moving = || {
            let material = Material::load(self, &tidy("vgui", name)?)?;
            let rate = material
                .rate()
                .filter(|_| !material.is_on("$distancealpha"))?;
            let texture = tidy("", &material.value("$basetexture")?)?;
            let bytes = self.read(&format!("materials/{texture}.vtf"))?;
            let frames = read_vtf_frames(&bytes, MOST).ok()?;
            (frames.len() > 1).then_some(Clip { frames, rate })
        };
        if !name.contains(':') {
            if let Some(clip) = moving() {
                return Some(clip);
            }
        }
        self.picture(name).map(Clip::from)
    }

    /// The picture a layout file calls by this name. For a moving one, that's
    /// how it starts.
    pub fn picture(&self, name: &str) -> Option<Picture> {
        if let Some(icon) = name.strip_prefix("icon:") {
            return self.icon(icon);
        }
        if let Some(model) = name.strip_prefix(MODEL) {
            return self.model(model);
        }
        let material = Material::load(self, &tidy("vgui", name)?)?;
        let picture = self.texture(&material, "$basetexture")?;
        Some(match material.mask(self) {
            Some(mask) => mask.cut(&picture),
            None => picture,
        })
    }

    /// Part of a larger picture that has a name of its own.
    fn icon(&self, name: &str) -> Option<Picture> {
        let doc = Document::parse(self.read("scripts/mod_textures.txt")?);
        let icon = doc
            .nodes()
            .find(|&id| doc.is_block(id) && doc.key(id).eq_ignore_ascii_case(name))?;
        let value = |key: &str| Some(doc.value(doc.child(icon, key)?)?.into_owned());
        let number = |key: &str| value(key).and_then(|n| n.trim().parse::<usize>().ok());
        let material = Material::load(self, &tidy("", &value("file")?)?)?;
        let whole = self.texture(&material, "$basetexture")?;
        let (x, y) = (number("x")?, number("y")?);
        let (width, height) = (number("width")?, number("height")?);
        // Large pictures can have been read at a smaller size.
        let fits = x.checked_add(width)? <= whole.width && y.checked_add(height)? <= whole.height;
        if !fits {
            return None;
        }
        let rows = whole.pixels.chunks_exact(whole.width).skip(y).take(height);
        Some(Picture {
            width,
            height,
            pixels: rows.flat_map(|row| &row[x..x + width]).copied().collect(),
        })
    }

    /// A 3D model, drawn as [`model_name`] says.
    fn model(&self, name: &str) -> Option<Picture> {
        let mut parts = name.split('|');
        let path = parts.next()?;
        // After the numbers, which part to draw from each group, if any.
        let mut picks: Vec<(&str, usize)> = Vec::new();
        let mut numbers: Vec<f32> = Vec::new();
        for part in parts {
            match part.strip_prefix("body:") {
                Some(list) => picks.extend(list.split(',').filter_map(|pick| {
                    let (group, choice) = pick.split_once('=')?;
                    Some((group, choice.parse().ok()?))
                })),
                None => numbers.push(part.parse().ok()?),
            }
        }
        let &[view, tilt, turn, roll, far, left, high, skin, width, height] = &numbers[..] else {
            return None;
        };
        let file = |end: &str| self.read(&format!("{path}.{end}"));
        let model = Model::read(&file("mdl")?, &file("vvd")?, &file("dx90.vtx")?)?;
        let covers: Vec<Option<Cover>> = model
            .materials()
            .iter()
            .map(|names| {
                let material = names
                    .iter()
                    .find_map(|name| Material::load(self, &tidy("", name)?))?;
                // Glows are only there for a moment.
                if material.is_on("$additive") {
                    return None;
                }
                let mut picture = self.texture(&material, "$basetexture")?;
                // Some are grey, and coloured in by the material.
                if let Some(tint) = material.value("$color2").as_deref().and_then(tint_of) {
                    let by_alpha = material.is_on("$blendtintbybasealpha");
                    for pixel in &mut picture.pixels {
                        let amount = if by_alpha {
                            f32::from(pixel[3]) / 255.0
                        } else {
                            1.0
                        };
                        for (part, tint) in pixel.iter_mut().zip(tint) {
                            let tinted = f32::from(*part) * tint;
                            let mixed = f32::from(*part) + (tinted - f32::from(*part)) * amount;
                            *part = mixed.clamp(0.0, 255.0) as u8;
                        }
                    }
                }
                Some(Cover {
                    picture,
                    clear: material.is_on("$translucent") || material.is_on("$alphatest"),
                    // The game only has a dim light from all sides in menus.
                    // Lit from inside, so as bright as its picture.
                    light: if material.kind().contains("unlit") || material.is_on("$selfillum") {
                        1.0
                    } else {
                        0.66
                    },
                })
            })
            .collect();
        if covers.iter().all(Option::is_none) {
            return None;
        }
        let pose = Pose {
            origin: [far, left, high],
            angles: [tilt, turn, roll],
            view,
            skin: skin as usize,
            body: model.body(&picks),
        };
        let side = |length: f32| length.clamp(1.0, 1280.0) as usize;
        Some(model.draw(&covers, &pose, side(width), side(height)))
    }

    /// Whether every file is there for a model that [`model_name`] named.
    pub(crate) fn has_model(&self, name: &str) -> bool {
        let path = name.trim_start_matches(MODEL);
        let path = path.split('|').next().unwrap_or_default();
        ["mdl", "vvd", "dx90.vtx"]
            .iter()
            .all(|end| self.owner(&format!("{path}.{end}")).is_some())
    }

    fn texture(&self, material: &Material, key: &str) -> Option<Picture> {
        let name = tidy("", &material.value(key)?)?;
        read_vtf(&self.read(&format!("materials/{name}.vtf"))?).ok()
    }
}

/// How one of the HUD's own pictures looks, from what its material says.
pub(crate) struct Looks {
    /// The picture before anything was done to it.
    pub(crate) source: String,
    /// How many times as wide as tall it was before.
    pub(crate) ratio: f64,
    /// Clockwise.
    pub(crate) degrees: f64,
    /// Colour, and how wide as a share of the width of the original.
    pub(crate) outline: Option<([u8; 4], f64)>,
    pub(crate) glow: Option<([u8; 4], f64)>,
    /// How much of the width and height is the picture, without the room
    /// that the effects take.
    pub(crate) inner: [f64; 2],
}

pub(crate) fn looks(hud: &Hud, name: &str) -> Option<Looks> {
    let material = Material::load(hud, &tidy("vgui", name)?)?;
    let numbers = |key: &str| -> Vec<f64> {
        let value = material.value(key).unwrap_or_default();
        value
            .split_whitespace()
            .filter_map(|n| n.parse().ok())
            .collect()
    };
    let effect = |key: &str| match numbers(key)[..] {
        [r, g, b, a, size] if a > 0.0 && size > 0.0 => {
            Some(([r, g, b, a].map(|c| c.clamp(0.0, 255.0) as u8), size))
        }
        _ => None,
    };
    let inner = match numbers("%inner")[..] {
        [x, y] if x > 0.0 && y > 0.0 => [x, y],
        _ => [1.0, 1.0],
    };
    Some(Looks {
        source: material.value("%source")?,
        ratio: material
            .value("%shape")?
            .parse()
            .ok()
            .filter(|r: &f64| *r > 0.0)?,
        degrees: material
            .value("%rotation")
            .and_then(|d| d.parse().ok())
            .unwrap_or(0.0),
        outline: effect("%outline"),
        glow: effect("%glow"),
        inner,
    })
}

/// What the names of 3D models start with.
const MODEL: &str = "model:";

/// A name that [`Hud::picture`] takes for a model in a place of some size, if
/// the panel there says enough about it.
pub(crate) fn model_name(panel: &hud_layout::Panel) -> Option<String> {
    let value = |key: &str| {
        let found = panel
            .model
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key));
        found.map(|(_, value)| value.as_str())
    };
    let path = tidy("", value("modelname")?)?;
    let path = path.strip_suffix(".mdl")?;
    let number = |key: &str, usual: f32| value(key).map_or(usual, decimal);
    let mut view = panel.setting("fov").map_or(54.0, decimal);
    let (width, height) = (panel.rect.width, panel.rect.height);
    // A model drawn as a picture measures its view across its own width,
    // not across a 4:3 screen as the drawing below does. Measured against a
    // casual badge in the game.
    let image = panel
        .control
        .as_deref()
        .is_some_and(|c| c.eq_ignore_ascii_case("CModelImagePanel"));
    if image && width > 0 {
        let up = (view.to_radians() / 2.0).tan() * height as f32 / width as f32;
        view = 2.0 * (up / 0.75).atan().to_degrees();
    }
    if width <= 0 || height <= 0 || path.contains('|') {
        return None;
    }
    // Large ones are drawn smaller, and stretched.
    let shrink = (1280.0 / width.max(height) as f32).min(1.0);
    let numbers = [
        view,
        number("angles_x", 0.0),
        number("angles_y", 0.0),
        number("angles_z", 0.0),
        number("origin_x", 110.0),
        number("origin_y", 5.0),
        number("origin_z", 5.0),
        number("skin", 0.0).max(0.0),
        (width as f32 * shrink).round(),
        (height as f32 * shrink).round(),
    ];
    let numbers = numbers.map(|n| format!("|{n}")).concat();
    // Which part of each group to draw, as the game's code picks them.
    let picks: Vec<String> = panel
        .model
        .iter()
        .filter_map(|(key, value)| Some(format!("{}={value}", key.strip_prefix("body:")?)))
        .collect();
    let picks = if picks.is_empty() {
        String::new()
    } else {
        format!("|body:{}", picks.join(","))
    };
    Some(format!("{MODEL}{path}{numbers}{picks}"))
}

/// A material's tint, as a fraction of full for red, green and blue. Written
/// as `{255 128 0}` out of 255, or `[1 .5 0]` as fractions.
fn tint_of(value: &str) -> Option<[f32; 3]> {
    let value = value.trim();
    let (inner, most) = if let Some(inner) = value.strip_prefix('{') {
        (inner.trim_end_matches('}'), 255.0)
    } else {
        (value.trim_start_matches('[').trim_end_matches(']'), 1.0)
    };
    let numbers: Vec<f32> = inner
        .split_whitespace()
        .map(|n| n.parse().ok())
        .collect::<Option<_>>()?;
    let &[r, g, b] = &numbers[..] else {
        return None;
    };
    Some([r / most, g / most, b / most])
}

/// Works out a name that may climb out of its folder, like `../hud/cross`.
fn tidy(folder: &str, name: &str) -> Option<String> {
    let name = name.trim().replace('\\', "/").to_ascii_lowercase();
    let mut parts: Vec<&str> = folder.split('/').filter(|p| !p.is_empty()).collect();
    for part in name.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/")).filter(|name| !name.is_empty())
}

/// A `.vmt` file, which says how to draw a picture.
struct Material(Document);

impl Material {
    fn load(hud: &Hud, name: &str) -> Option<Self> {
        let bytes = hud.read(&format!("materials/{name}.vmt"))?;
        Some(Self(Document::parse(bytes)))
    }

    fn value(&self, key: &str) -> Option<String> {
        let root = self.0.roots().next()?;
        Some(self.0.value(self.0.child(root, key)?)?.into_owned())
    }

    /// What kind of material it is, in small letters.
    fn kind(&self) -> String {
        let root = self.0.roots().next();
        root.map_or(String::new(), |root| self.0.key(root).to_ascii_lowercase())
    }

    /// How many frames it shows each second, if it moves.
    fn rate(&self) -> Option<f32> {
        let root = self.0.roots().next()?;
        let proxies = self.0.child(root, "Proxies")?;
        let moves = self.0.child(proxies, "AnimatedTexture")?;
        let rate = self.0.child(moves, "animatedTextureFrameRate");
        let rate = rate.and_then(|rate| self.0.value(rate));
        Some(rate.map_or(15.0, |rate| decimal(&rate))).filter(|&rate| rate > 0.0)
    }

    fn number(&self, key: &str, default: f32) -> f32 {
        self.value(key).map_or(default, |text| decimal(&text))
    }

    fn is_on(&self, key: &str) -> bool {
        self.number(key, 0.0) != 0.0
    }

    fn mask(&self, hud: &Hud) -> Option<Mask> {
        if !self.is_on("$distancealpha") {
            return None;
        }
        let shape = if self.is_on("$distancealphafromdetail") {
            hud.texture(self, "$detail")?
        } else {
            hud.texture(self, "$basetexture")?
        };
        let colour = self.value("$outlinecolor").unwrap_or_default();
        let mut parts = colour
            .trim_matches(|c: char| "[]{} ".contains(c))
            .split_whitespace()
            .map(decimal);
        let mut next = || parts.next().unwrap_or(1.0);
        Some(Mask {
            shape,
            soft: if self.is_on("$softedges") {
                let start = self.number("$edgesoftnessstart", 0.6);
                let end = self.number("$edgesoftnessend", 0.5);
                (end, start)
            } else {
                (0.5, 0.5)
            },
            outline: self.is_on("$outline").then(|| Outline {
                colour: [next(), next(), next()],
                fade_in: (
                    self.number("$outlinestart0", 0.0),
                    self.number("$outlinestart1", 0.0),
                ),
                fade_out: (
                    self.number("$outlineend0", 0.0),
                    self.number("$outlineend1", 0.0),
                ),
            }),
        })
    }
}

/// A small picture whose opacity says how far each point is from an edge. The
/// game uses it to cut shapes that stay sharp at any size.
struct Mask {
    shape: Picture,
    /// Clear below the first number, solid above the second.
    soft: (f32, f32),
    outline: Option<Outline>,
}

struct Outline {
    colour: [f32; 3],
    fade_in: (f32, f32),
    fade_out: (f32, f32),
}

impl Mask {
    fn cut(&self, picture: &Picture) -> Picture {
        // Big enough to look sharp on a large screen.
        const LONGEST: usize = 512;
        let longest = self.shape.width.max(self.shape.height);
        let scale = (LONGEST / longest).max(1);
        let (width, height) = (self.shape.width * scale, self.shape.height * scale);
        let mut pixels = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let u = (x as f32 + 0.5) / width as f32;
                let v = (y as f32 + 0.5) / height as f32;
                let depth = sample(&self.shape, u, v)[3] / 255.0;
                let mut colour = sample(picture, u, v);
                if let Some(outline) = &self.outline {
                    let amount = smoothstep(outline.fade_in, depth)
                        * (1.0 - smoothstep(outline.fade_out, depth));
                    for (channel, edge) in colour.iter_mut().zip(outline.colour) {
                        *channel += (edge * 255.0 - *channel) * amount;
                    }
                }
                colour[3] *= smoothstep(self.soft, depth);
                pixels.push(colour.map(|c| c.round().clamp(0.0, 255.0) as u8));
            }
        }
        Picture {
            width,
            height,
            pixels,
        }
    }
}

/// 0 below the first number, 1 above the second, and a smooth curve between.
fn smoothstep((low, high): (f32, f32), at: f32) -> f32 {
    if high <= low {
        return if at >= low { 1.0 } else { 0.0 };
    }
    let t = ((at - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The colour at a point from 0 to 1, blended from the nearest four pixels.
fn sample(picture: &Picture, u: f32, v: f32) -> [f32; 4] {
    let axis = |at: f32, size: usize| {
        let at = (at * size as f32 - 0.5).clamp(0.0, size as f32 - 1.0);
        let low = at as usize;
        (low, (low + 1).min(size - 1), at - low as f32)
    };
    let (left, right, across) = axis(u, picture.width);
    let (top, bottom, down) = axis(v, picture.height);
    let pixel = |x: usize, y: usize| picture.pixels[y * picture.width + x].map(f32::from);
    let blend = |a: [f32; 4], b: [f32; 4], t: f32| -> [f32; 4] {
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
    };
    blend(
        blend(pixel(left, top), pixel(right, top), across),
        blend(pixel(left, bottom), pixel(right, bottom), across),
        down,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_climb_but_stay_inside() {
        assert_eq!(tidy("vgui", "..\\HUD\\Cross").as_deref(), Some("hud/cross"));
        assert_eq!(tidy("vgui", "info").as_deref(), Some("vgui/info"));
        assert_eq!(tidy("vgui", "../../../secret"), None);
        assert_eq!(tidy("vgui", "  "), Some("vgui".to_owned()));
    }

    #[test]
    fn masks_cut_and_outline() {
        // Clear on the left, solid on the right.
        let shape = Picture {
            width: 2,
            height: 1,
            pixels: vec![[0, 0, 0, 0], [0, 0, 0, 255]],
        };
        let blue = Picture {
            width: 1,
            height: 1,
            pixels: vec![[0, 0, 255, 255]],
        };
        let mask = Mask {
            shape,
            soft: (0.3, 0.45),
            outline: Some(Outline {
                colour: [1.0, 1.0, 1.0],
                fade_in: (0.3, 0.49),
                fade_out: (0.49, 0.73),
            }),
        };
        let cut = mask.cut(&blue);
        let row = &cut.pixels[..cut.width];
        assert_eq!(row[0][3], 0);
        assert_eq!(row[cut.width - 1], [0, 0, 255, 255]);
        // Somewhere between the two is the outline.
        assert!(row.iter().any(|p| p[0] > 240 && p[3] > 240));
    }
}
