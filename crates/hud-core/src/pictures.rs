//! Finds the pictures that layout files name, and draws them as the game would.

use hud_assets::{read_vtf, Picture};
use hud_kv::Document;
use hud_layout::merge::Files;
use hud_layout::units::decimal;

use crate::Hud;

impl Hud {
    /// The picture a layout file calls by this name.
    pub fn picture(&self, name: &str) -> Option<Picture> {
        if let Some(icon) = name.strip_prefix("icon:") {
            return self.icon(icon);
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

    fn texture(&self, material: &Material, key: &str) -> Option<Picture> {
        let name = tidy("", &material.value(key)?)?;
        read_vtf(&self.read(&format!("materials/{name}.vtf"))?).ok()
    }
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
