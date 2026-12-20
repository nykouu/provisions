//! Draws a screen as a picture, for an assistant that can't see the window.

use std::collections::HashMap;
use std::io::Cursor;

use ab_glyph::{point, Font, FontVec, PxScale, ScaleFont};
use hud_core::view::{Element, Shown, Text, View};
use hud_core::{Hud, Picture};
use image::{ImageFormat, Rgba, RgbaImage};

type Colour = [u8; 4];
/// Left, top, right and bottom.
type Area = [i32; 4];

const SKY: Colour = [104, 112, 106, 255];
const MARK: Colour = [40, 36, 32, 255];

/// Draws what can be seen on a screen, as a PNG.
pub fn png(hud: &Hud, view: &View, width: u32, height: u32) -> Option<Vec<u8>> {
    let mut canvas = Canvas {
        hud,
        image: RgbaImage::from_pixel(width, height, Rgba(SKY)),
        pictures: HashMap::new(),
        fonts: HashMap::new(),
    };
    let by_id: HashMap<&str, &Element> = view.elements.iter().map(|e| (e.id.as_str(), e)).collect();
    for element in &view.elements {
        let mut clip = [0, 0, width as i32, height as i32];
        let mut seen = element.shown;
        let mut outer = element.parent.as_deref();
        while let Some(parent) = outer.and_then(|id| by_id.get(id)) {
            seen &= parent.shown;
            clip = overlap(clip, edges(parent.area));
            outer = parent.parent.as_deref();
        }
        if seen {
            canvas.element(element, clip);
        }
    }
    let mut bytes = Cursor::new(Vec::new());
    canvas.image.write_to(&mut bytes, ImageFormat::Png).ok()?;
    Some(bytes.into_inner())
}

fn edges([x, y, width, height]: [i32; 4]) -> Area {
    [x, y, x.saturating_add(width), y.saturating_add(height)]
}

fn overlap(a: Area, b: Area) -> Area {
    [
        a[0].max(b[0]),
        a[1].max(b[1]),
        a[2].min(b[2]),
        a[3].min(b[3]),
    ]
}

struct Canvas<'a> {
    hud: &'a Hud,
    image: RgbaImage,
    pictures: HashMap<String, Option<Picture>>,
    fonts: HashMap<String, Option<FontVec>>,
}

impl Canvas<'_> {
    fn element(&mut self, e: &Element, clip: Area) {
        let area = edges(e.area);
        if e.by_game {
            self.outline(area, clip);
            let words = Text {
                words: e.name.clone(),
                family: "TF2 Secondary".to_owned(),
                pixels: 18,
                weight: 400,
                colour: MARK,
                inset: 4,
                across: 0,
                down: 0,
                effects: Default::default(),
            };
            self.words(&words, area, clip);
            return;
        }
        for shown in [&e.border, &e.picture].into_iter().flatten() {
            self.picture(shown, area, clip);
        }
        if let Some(colour) = e.fill {
            self.fill(area, clip, colour);
        }
        if let Some(text) = &e.text {
            self.words(text, area, clip);
        }
    }

    fn dot(&mut self, x: i32, y: i32, [r, g, b, a]: Colour) {
        let Some(pixel) = u32::try_from(x)
            .ok()
            .zip(u32::try_from(y).ok())
            .and_then(|(x, y)| self.image.get_pixel_mut_checked(x, y))
        else {
            return;
        };
        for (old, new) in pixel.0.iter_mut().zip([r, g, b]) {
            let (from, to, part) = (i32::from(*old), i32::from(new), i32::from(a));
            *old = (from + (to - from) * part / 255) as u8;
        }
    }

    fn fill(&mut self, area: Area, clip: Area, colour: Colour) {
        let [left, top, right, bottom] = overlap(area, clip);
        for y in top..bottom {
            for x in left..right {
                self.dot(x, y, colour);
            }
        }
    }

    fn outline(&mut self, area: Area, clip: Area) {
        let [left, top, right, bottom] = area;
        for side in [
            [left, top, right, top + 1],
            [left, bottom - 1, right, bottom],
            [left, top, left + 1, bottom],
            [right - 1, top, right, bottom],
        ] {
            self.fill(side, clip, MARK);
        }
    }

    fn picture(&mut self, shown: &Shown, area: Area, clip: Area) {
        let hud = self.hud;
        let found = self
            .pictures
            .entry(shown.name.clone())
            .or_insert_with(|| hud.picture(&shown.name));
        let Some(picture) = found.take() else {
            return self.outline(area, clip);
        };
        let (width, height) = (area[2] - area[0], area[3] - area[1]);
        let [corner_width, corner_height, drawn_width, drawn_height] =
            shown.corners.unwrap_or_default();
        let [left, top, right, bottom] = overlap(area, clip);
        let tint = shown.tint.unwrap_or([255; 4]);
        // A picture turned a quarter of the way round is as wide as it was
        // tall.
        let turns = shown.turns % 4;
        let (across, down) = if turns % 2 == 1 {
            (picture.height, picture.width)
        } else {
            (picture.width, picture.height)
        };
        for y in top..bottom {
            let v = place(
                y - area[1],
                height,
                down as i32,
                (corner_height, drawn_height),
                shown.stretched,
            );
            for x in left..right {
                let u = place(
                    x - area[0],
                    width,
                    across as i32,
                    (corner_width, drawn_width),
                    shown.stretched,
                );
                let (u, v) = if shown.tiled {
                    (u % across, v % down)
                } else {
                    (u, v)
                };
                if u < across && v < down {
                    let (w, h) = (picture.width, picture.height);
                    // Back to where that point was before the turn.
                    let (u, v) = match turns {
                        1 => (v, h - 1 - u),
                        2 => (w - 1 - u, h - 1 - v),
                        3 => (w - 1 - v, u),
                        _ => (u, v),
                    };
                    let pixel = picture.pixels[v * picture.width + u];
                    let mixed = std::array::from_fn(|i| {
                        (u16::from(pixel[i]) * u16::from(tint[i]) / 255) as u8
                    });
                    self.dot(x, y, mixed);
                }
            }
        }
        self.pictures.insert(shown.name.clone(), Some(picture));
    }

    fn words(&mut self, text: &Text, area: Area, clip: Area) {
        let hud = self.hud;
        let font = [text.family.as_str(), "TF2 Secondary", "TF2"]
            .into_iter()
            .find(|family| {
                self.fonts
                    .entry((*family).to_owned())
                    .or_insert_with(|| FontVec::try_from_vec(hud.font(family)?).ok())
                    .is_some()
            });
        let Some(font) = font.and_then(|family| {
            self.fonts
                .get_mut(family)?
                .take()
                .map(|f| (family.to_owned(), f))
        }) else {
            return;
        };
        let (family, font) = font;
        let line = hud
            .fonts()
            .iter()
            .find(|f| f.name == family)
            .and_then(|f| f.line)
            .unwrap_or([0.95, 0.25]);
        let em = (text.pixels as f32 / (line[0] + line[1])).floor().max(1.0);
        let units = font.units_per_em().unwrap_or(1000.0);
        let scale = PxScale::from(em * font.height_unscaled() / units);
        let lines: Vec<&str> = text.words.lines().collect();
        let tall = text.pixels * lines.len() as i32;
        let spare = area[3] - area[1] - tall;
        let top = area[1] + spare * i32::from(text.down) / 2;
        let mut marks = Vec::new();
        {
            let sized = font.as_scaled(scale);
            for (i, words) in lines.into_iter().enumerate() {
                let wide: f32 = words
                    .chars()
                    .map(|c| sized.h_advance(font.glyph_id(c)))
                    .sum();
                let room = (area[2] - area[0]) as f32 - wide;
                let mut x = area[0] as f32
                    + match text.across {
                        0 => text.inset as f32,
                        1 => room / 2.0,
                        _ => room - text.inset as f32,
                    };
                let y = (top + text.pixels * i as i32) as f32 + line[0] * em;
                for c in words.chars() {
                    let id = font.glyph_id(c);
                    if let Some(shape) =
                        font.outline_glyph(id.with_scale_and_position(scale, point(x, y)))
                    {
                        let start = shape.px_bounds().min;
                        shape.draw(|dx, dy, part| {
                            marks.push((
                                start.x as i32 + dx as i32,
                                start.y as i32 + dy as i32,
                                part,
                            ));
                        });
                    }
                    x += sized.h_advance(id);
                }
            }
        }
        // Letters are cut off by their own box too.
        let [left, top, right, bottom] = overlap(area, clip);
        for (x, y, part) in marks {
            if (left..right).contains(&x) && (top..bottom).contains(&y) {
                let [r, g, b, a] = text.colour;
                self.dot(x, y, [r, g, b, (f32::from(a) * part.clamp(0.0, 1.0)) as u8]);
            }
        }
        self.fonts.insert(family, Some(font));
    }
}

/// Which pixel of a picture shows at some distance along its place.
fn place(at: i32, room: i32, size: i32, (corner, drawn): (i32, i32), stretched: bool) -> usize {
    let whole = |n: i32| usize::try_from(n).unwrap_or(0);
    if !stretched {
        return whole(at);
    }
    let stretch = |at: i32, room: i32, size: i32| {
        (i64::from(at) * i64::from(size) / i64::from(room.max(1))) as i32
    };
    if corner <= 0 || drawn <= 0 || room <= drawn * 2 || size <= corner * 2 {
        return whole(stretch(at, room, size).min(size - 1));
    }
    let end = room - drawn;
    whole(if at < drawn {
        stretch(at, drawn, corner)
    } else if at >= end {
        size - corner + stretch(at - end, drawn, corner)
    } else {
        corner + stretch(at - drawn, end - drawn, size - corner * 2)
    })
}

#[cfg(test)]
mod tests {
    use super::place;

    #[test]
    fn corners_keep_their_size() {
        let at = |n| place(n, 100, 30, (10, 20), true);
        assert_eq!(
            [at(0), at(19), at(20), at(79), at(80), at(99)],
            [0, 9, 10, 19, 20, 29]
        );
        assert_eq!(place(50, 100, 30, (0, 0), true), 15);
        assert_eq!(place(50, 100, 30, (0, 0), false), 50);
    }
}
