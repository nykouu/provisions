//! Writes `.vtf` pictures.

use crate::Picture;

/// Clamped at the edges, with no smaller copies and eight bits of opacity.
/// Other people's HUDs use the same.
const FLAGS: u32 = 0x4 | 0x8 | 0x100 | 0x200 | 0x2000;
const BGRA: u32 = 12;
const DXT5: u32 = 15;
const NO_PICTURE: u32 = u32::MAX;
const HEADER: usize = 80;

/// Turns a picture into a `.vtf` file. `None` if its sides aren't powers of
/// two, which the game needs, or don't match its pixels.
///
/// More than one picture makes a moving one. Those are packed into a quarter
/// of the space, at the cost of a little detail. They all have to be the same
/// size.
pub fn write_vtf(frames: &[Picture]) -> Option<Vec<u8>> {
    let first = frames.first()?;
    let side = |side: usize| {
        let fits = side.is_power_of_two() && side <= 4096;
        fits.then(|| u16::try_from(side).ok())?
    };
    let (width, height) = (side(first.width)?, side(first.height)?);
    let count = u16::try_from(frames.len()).ok()?;
    let alike = |frame: &Picture| {
        (frame.width, frame.height) == (first.width, first.height)
            && frame.pixels.len() == first.width * first.height
    };
    if !frames.iter().all(alike) {
        return None;
    }
    // Blocks are four pixels wide, so tiny pictures stay as they are.
    let packed = frames.len() > 1 && first.width >= 4 && first.height >= 4;
    let bytes = first.pixels.len() * if packed { 1 } else { 4 };
    let mut file = Vec::with_capacity(HEADER + bytes * frames.len());
    file.extend(b"VTF\0");
    for number in [7, 2, HEADER as u32] {
        file.extend(number.to_le_bytes());
    }
    file.extend(width.to_le_bytes());
    file.extend(height.to_le_bytes());
    file.extend(FLAGS.to_le_bytes());
    file.extend(count.to_le_bytes());
    // Starting from the first.
    file.extend([0, 0]);
    file.extend([0; 4]);
    // How it reflects light, which nothing in a HUD does.
    for _ in 0..3 {
        file.extend(1.0f32.to_le_bytes());
    }
    file.extend([0; 4]);
    file.extend(1.0f32.to_le_bytes());
    file.extend(if packed { DXT5 } else { BGRA }.to_le_bytes());
    file.push(1);
    file.extend(NO_PICTURE.to_le_bytes());
    file.extend([0, 0]);
    // Not a stack of pictures.
    file.extend(1u16.to_le_bytes());
    file.resize(HEADER, 0);
    for frame in frames {
        if packed {
            pack(frame, &mut file);
        } else {
            for [r, g, b, a] in &frame.pixels {
                file.extend([*b, *g, *r, *a]);
            }
        }
    }
    Some(file)
}

/// Writes a picture as blocks of four by four pixels. Each has two colours and
/// two opacities, and every pixel picks a step between them.
fn pack(picture: &Picture, file: &mut Vec<u8>) {
    for top in (0..picture.height).step_by(4) {
        for left in (0..picture.width).step_by(4) {
            let block: [[u8; 4]; 16] = std::array::from_fn(|i| {
                picture.pixels[(top + i / 4) * picture.width + left + i % 4]
            });
            file.extend(pack_opacity(&block));
            file.extend(pack_colours(&block));
        }
    }
}

fn pack_opacity(block: &[[u8; 4]; 16]) -> [u8; 8] {
    let values = block.map(|pixel| i32::from(pixel[3]));
    let low = values.into_iter().min().unwrap_or(0);
    let high = values.into_iter().max().unwrap_or(0);
    let mut out = [0; 8];
    (out[0], out[1]) = (high as u8, low as u8);
    if high > low {
        let mut picks = 0u64;
        for (i, value) in values.into_iter().enumerate() {
            // Steps count down from the highest, with the two ends first.
            let step = ((high - value) * 7 + (high - low) / 2) / (high - low);
            let pick = match step {
                0 => 0,
                7 => 1,
                step => step + 1,
            };
            picks |= (pick as u64) << (i * 3);
        }
        out[2..].copy_from_slice(&picks.to_le_bytes()[..6]);
    }
    out
}

fn pack_colours(block: &[[u8; 4]; 16]) -> [u8; 8] {
    // Nobody sees the colour of a clear pixel.
    let seen: Vec<[f32; 3]> = block
        .iter()
        .filter(|pixel| pixel[3] > 0)
        .map(|&[r, g, b, _]| [r, g, b].map(f32::from))
        .collect();
    let mut out = [0; 8];
    if seen.is_empty() {
        return out;
    }
    let count = seen.len() as f32;
    let middle: [f32; 3] = std::array::from_fn(|i| seen.iter().map(|c| c[i]).sum::<f32>() / count);
    let off = |c: &[f32; 3]| -> [f32; 3] { std::array::from_fn(|i| c[i] - middle[i]) };
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    // The direction that the colours vary the most in.
    let far = seen
        .iter()
        .map(off)
        .max_by(|a, b| dot(*a, *a).total_cmp(&dot(*b, *b)))
        .unwrap_or([0.0; 3]);
    let mut axis = far;
    for _ in 0..4 {
        let mut next = [0.0; 3];
        for colour in seen.iter().map(off) {
            let along = dot(colour, axis);
            for i in 0..3 {
                next[i] += colour[i] * along;
            }
        }
        let length = dot(next, next).sqrt();
        if length < 1e-3 {
            break;
        }
        axis = next.map(|n| n / length);
    }
    let length = dot(axis, axis).sqrt().max(1e-6);
    let axis = axis.map(|n| n / length);
    let along = seen.iter().map(|c| dot(off(c), axis));
    let (low, high) = along.fold((f32::MAX, f32::MIN), |(low, high), at| {
        (low.min(at), high.max(at))
    });
    let end = |at: f32| -> u16 {
        let [r, g, b] = std::array::from_fn(|i| (middle[i] + axis[i] * at).clamp(0.0, 255.0));
        let round = |c: f32, most: f32| (c / 255.0 * most).round() as u16;
        round(r, 31.0) << 11 | round(g, 63.0) << 5 | round(b, 31.0)
    };
    let (a, b) = (end(high), end(low));
    // The larger one goes first, which means that there are four steps.
    let (first, last) = (a.max(b), a.min(b));
    out[..2].copy_from_slice(&first.to_le_bytes());
    out[2..4].copy_from_slice(&last.to_le_bytes());
    if first == last {
        return out;
    }
    let unpack = |c: u16| {
        [
            f32::from(c >> 11) * 255.0 / 31.0,
            f32::from(c >> 5 & 63) * 255.0 / 63.0,
            f32::from(c & 31) * 255.0 / 31.0,
        ]
    };
    let (start, finish) = (unpack(first), unpack(last));
    let whole: [f32; 3] = std::array::from_fn(|i| finish[i] - start[i]);
    let size = dot(whole, whole).max(1.0);
    let mut picks = 0u32;
    for (i, &[r, g, b, _]) in block.iter().enumerate() {
        let colour = [r, g, b].map(f32::from);
        let from: [f32; 3] = std::array::from_fn(|i| colour[i] - start[i]);
        let step = (dot(from, whole) / size * 3.0).round().clamp(0.0, 3.0) as usize;
        picks |= [0, 2, 3, 1][step] << (i * 2);
    }
    out[4..].copy_from_slice(&picks.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{read_vtf, read_vtf_frames};

    #[test]
    fn reads_back_the_same() {
        let picture = Picture {
            width: 4,
            height: 2,
            pixels: (0..8).map(|i| [i, 2 * i, 3 * i, 255 - i]).collect(),
        };
        let file = write_vtf(std::slice::from_ref(&picture)).unwrap();
        assert_eq!(file.len(), 80 + 32);
        assert_eq!(read_vtf(&file).unwrap(), picture);
    }

    #[test]
    fn moving_pictures_come_back_nearly_the_same() {
        let frame = |n: u32| Picture {
            width: 16,
            height: 8,
            pixels: (0..128)
                .map(|i| {
                    let (x, y) = (i % 16, i / 16);
                    [x * 9 + n * 20, 200 - x * 9, 40, y * 30].map(|c| c as u8)
                })
                .collect(),
        };
        let frames: Vec<Picture> = (0..3).map(frame).collect();
        let file = write_vtf(&frames).unwrap();
        assert_eq!(file.len(), 80 + 3 * 128);
        let back = read_vtf_frames(&file, usize::MAX).unwrap();
        assert_eq!(back.len(), 3);
        for (frame, back) in frames.iter().zip(&back) {
            for (a, b) in frame.pixels.iter().zip(&back.pixels) {
                for i in 0..4 {
                    let seen = i == 3 || a[3] > 0;
                    assert!(!seen || a[i].abs_diff(b[i]) <= 10, "{a:?} became {b:?}");
                }
            }
        }
        assert_eq!(read_vtf(&file).unwrap(), back[0]);
    }

    #[test]
    fn odd_sizes_are_refused() {
        let pixels = vec![[0; 4]; 12];
        let picture = Picture {
            width: 3,
            height: 4,
            pixels,
        };
        let short = Picture {
            width: 4,
            ..picture.clone()
        };
        assert_eq!(write_vtf(&[picture]), None);
        assert_eq!(write_vtf(&[short]), None);
        assert_eq!(write_vtf(&[]), None);
    }
}
