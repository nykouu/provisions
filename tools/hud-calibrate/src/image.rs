//! Just enough to read the `.tga` files that TF2's `screenshot` command makes.

use hud_layout::{Rect, Screen};

pub struct Image {
    pub screen: Screen,
    /// Blue, green, red for each pixel, from the top left.
    pixels: Vec<[u8; 3]>,
}

impl Image {
    pub fn from_tga(bytes: &[u8]) -> Result<Self, &'static str> {
        let header = bytes.get(..18).ok_or("the picture is empty")?;
        let depth = usize::from(header[16]) / 8;
        if header[1] != 0 || header[2] != 2 || !(3..=4).contains(&depth) {
            return Err("only plain .tga screenshots from the game can be read");
        }
        let width = usize::from(u16::from_le_bytes([header[12], header[13]]));
        let height = usize::from(u16::from_le_bytes([header[14], header[15]]));
        let start = 18 + usize::from(header[0]);
        let data = bytes
            .get(start..start + width * height * depth)
            .ok_or("the picture is cut short")?;
        let mut rows: Vec<&[u8]> = data.chunks_exact((width * depth).max(1)).collect();
        if header[17] & 0x20 == 0 {
            rows.reverse();
        }
        let pixels = rows
            .into_iter()
            .flat_map(|row| row.chunks_exact(depth).map(|p| [p[0], p[1], p[2]]))
            .collect();
        Ok(Self {
            screen: Screen {
                width: width as i32,
                height: height as i32,
            },
            pixels,
        })
    }

    /// The area covered by a colour, and how many pixels of it there are.
    /// `within` leaves out the rest of the picture.
    pub fn find(&self, colour: [u8; 3], within: Rect) -> Option<(Rect, usize)> {
        const TOLERANCE: u8 = 6;
        const SHORTEST: usize = 6;
        let [r, g, b] = colour;
        let width = self.screen.width as usize;
        let within = within.overlap(Rect {
            x: 0,
            y: 0,
            width: self.screen.width,
            height: self.screen.height,
        })?;
        let columns = within.x as usize..(within.x + within.width) as usize;
        let rows = within.y as usize..(within.y + within.height) as usize;
        let mut count = 0;
        let (mut left, mut top, mut right, mut bottom) = (usize::MAX, usize::MAX, 0, 0);
        let matches = |pixel: &[u8; 3]| {
            pixel
                .iter()
                .zip([b, g, r])
                .all(|(&a, b)| a.abs_diff(b) <= TOLERANCE)
        };
        for y in rows {
            let row = &self.pixels[y * width..(y + 1) * width];
            let mut x = columns.start;
            while x < columns.end {
                let run = row[x..columns.end]
                    .iter()
                    .take_while(|p| matches(p))
                    .count();
                // Shorter runs are the game world happening to match.
                if run >= SHORTEST {
                    left = left.min(x);
                    right = right.max(x + run);
                    top = top.min(y);
                    bottom = bottom.max(y + 1);
                    count += run;
                }
                x += run.max(1);
            }
        }
        (count > 0).then(|| {
            let rect = Rect {
                x: left as i32,
                y: top as i32,
                width: (right - left) as i32,
                height: (bottom - top) as i32,
            };
            (self.include_soft_edges(rect, colour), count)
        })
    }

    /// The game can smooth edges, which mixes the outermost pixels with what's
    /// behind. They still belong to the box if they're mostly its colour.
    fn include_soft_edges(&self, mut rect: Rect, [r, g, b]: [u8; 3]) -> Rect {
        let colour = [b, g, r];
        let mostly_box = |x: i32, y: i32, dx: i32, dy: i32| {
            let edge = self.pixel(x, y);
            let behind = self.pixel(x + 2 * dx, y + 2 * dy);
            edge.zip(behind).is_some_and(|(edge, behind)| {
                // A mix of two colours is never outside them.
                let mixed = (0..3).all(|i| {
                    let (low, high) = (colour[i].min(behind[i]), colour[i].max(behind[i]));
                    (low..=high).contains(&edge[i])
                });
                mixed && difference(edge, colour) < difference(edge, behind)
            })
        };
        let (x, y) = (rect.x + rect.width / 2, rect.y + rect.height / 2);
        if mostly_box(rect.x + rect.width, y, 1, 0) {
            rect.width += 1;
        }
        if mostly_box(x, rect.y + rect.height, 0, 1) {
            rect.height += 1;
        }
        if mostly_box(rect.x - 1, y, -1, 0) {
            rect.x -= 1;
            rect.width += 1;
        }
        if mostly_box(x, rect.y - 1, 0, -1) {
            rect.y -= 1;
            rect.height += 1;
        }
        rect
    }

    fn pixel(&self, x: i32, y: i32) -> Option<[u8; 3]> {
        let Screen { width, height } = self.screen;
        if !(0..width).contains(&x) || !(0..height).contains(&y) {
            return None;
        }
        self.pixels.get((y * width + x) as usize).copied()
    }
}

fn difference(a: [u8; 3], b: [u8; 3]) -> u32 {
    a.iter()
        .zip(b)
        .map(|(&a, b)| u32::from(a.abs_diff(b)))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_box_and_ignores_specks() {
        // 20 by 10, with an 8 by 3 box at 4, 2 and a speck in the corner.
        let mut tga = vec![0; 18];
        tga[2] = 2;
        tga[12] = 20;
        tga[14] = 10;
        tga[16] = 24;
        for y in (0..10).rev() {
            for x in 0..20 {
                let inside = (4..12).contains(&x) && (2..5).contains(&y);
                let on = inside || (x, y) == (0, 9);
                // The right edge is soft: mostly box at 12, mostly not at 3.
                tga.extend(match (on, x) {
                    (true, _) => [100, 200, 40],
                    (_, 12) if (2..5).contains(&y) => [70, 140, 28],
                    (_, 3) if (2..5).contains(&y) => [30, 60, 12],
                    _ => [0; 3],
                });
            }
        }
        let image = Image::from_tga(&tga).unwrap();
        let all = Rect {
            x: 0,
            y: 0,
            width: 20,
            height: 10,
        };
        let (rect, count) = image.find([40, 200, 100], all).unwrap();
        let expected = Rect {
            x: 4,
            y: 2,
            width: 9,
            height: 3,
        };
        assert_eq!((rect, count), (expected, 24));
        assert!(image.find([200, 0, 0], all).is_none());
        assert!(Image::from_tga(&tga[..100]).is_err());
    }
}
