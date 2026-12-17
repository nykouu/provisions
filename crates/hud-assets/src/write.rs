//! Writes `.vtf` pictures.

use crate::Picture;

/// Clamped at the edges, with no smaller copies and eight bits of opacity.
/// Other people's HUDs use the same.
const FLAGS: u32 = 0x4 | 0x8 | 0x100 | 0x200 | 0x2000;
const BGRA: u32 = 12;
const NO_PICTURE: u32 = u32::MAX;
const HEADER: usize = 80;

/// Turns a picture into a `.vtf` file. `None` if its sides aren't powers of
/// two, which the game needs, or don't match its pixels.
pub fn write_vtf(picture: &Picture) -> Option<Vec<u8>> {
    let side = |side: usize| {
        let fits = side.is_power_of_two() && side <= 4096;
        fits.then(|| u16::try_from(side).ok())?
    };
    let (width, height) = (side(picture.width)?, side(picture.height)?);
    if picture.pixels.len() != picture.width * picture.height {
        return None;
    }
    let mut file = Vec::with_capacity(HEADER + picture.pixels.len() * 4);
    file.extend(b"VTF\0");
    for number in [7, 2, HEADER as u32] {
        file.extend(number.to_le_bytes());
    }
    file.extend(width.to_le_bytes());
    file.extend(height.to_le_bytes());
    file.extend(FLAGS.to_le_bytes());
    // One frame, starting from the first.
    file.extend([1, 0, 0, 0]);
    file.extend([0; 4]);
    // How it reflects light, which nothing in a HUD does.
    for _ in 0..3 {
        file.extend(1.0f32.to_le_bytes());
    }
    file.extend([0; 4]);
    file.extend(1.0f32.to_le_bytes());
    file.extend(BGRA.to_le_bytes());
    file.push(1);
    file.extend(NO_PICTURE.to_le_bytes());
    file.extend([0, 0]);
    // Not a stack of pictures.
    file.extend(1u16.to_le_bytes());
    file.resize(HEADER, 0);
    for [r, g, b, a] in &picture.pixels {
        file.extend([*b, *g, *r, *a]);
    }
    Some(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read_vtf;

    #[test]
    fn reads_back_the_same() {
        let picture = Picture {
            width: 4,
            height: 2,
            pixels: (0..8).map(|i| [i, 2 * i, 3 * i, 255 - i]).collect(),
        };
        let file = write_vtf(&picture).unwrap();
        assert_eq!(file.len(), 80 + 32);
        assert_eq!(read_vtf(&file).unwrap(), picture);
    }

    #[test]
    fn odd_sizes_are_refused() {
        let pixels = vec![[0; 4]; 12];
        let picture = Picture {
            width: 3,
            height: 4,
            pixels,
        };
        assert_eq!(write_vtf(&picture), None);
        let short = Picture {
            width: 4,
            ..picture
        };
        assert_eq!(write_vtf(&short), None);
    }
}
