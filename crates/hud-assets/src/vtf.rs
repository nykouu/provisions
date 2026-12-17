//! Reads the pictures in TF2's `.vtf` files.

use std::fmt;

/// A picture as plain pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// Width in pixels.
    pub width: usize,
    /// Height in pixels.
    pub height: usize,
    /// Red, green, blue and opacity for each pixel, from the top left.
    pub pixels: Vec<[u8; 4]>,
}

/// A picture that may move.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    /// The pictures it goes through, all the same size. There's always one.
    pub frames: Vec<Picture>,
    /// How many of them to show each second.
    pub rate: f32,
}

impl From<Picture> for Clip {
    fn from(picture: Picture) -> Self {
        Self {
            frames: vec![picture],
            rate: 0.0,
        }
    }
}

/// Why a picture couldn't be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VtfError {
    /// It isn't a `.vtf` file, or is from another kind of game.
    NotVtf,
    /// It ends too early.
    CutShort,
    /// It stores its pixels in a way that HUDs don't use.
    Unsupported(i32),
}

impl fmt::Display for VtfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotVtf => f.write_str("this isn't a VTF picture"),
            Self::CutShort => f.write_str("the picture is cut short"),
            Self::Unsupported(format) => write!(f, "picture format {format} can't be read yet"),
        }
    }
}

impl std::error::Error for VtfError {}

/// The biggest side worth reading. Files hold smaller copies of themselves, so
/// anything larger uses one of those.
const BIGGEST: usize = 2048;

/// Reads the first frame of a `.vtf` file.
pub fn read_vtf(bytes: &[u8]) -> Result<Picture, VtfError> {
    read(bytes, BIGGEST, 1)?.pop().ok_or(VtfError::CutShort)
}

/// Reads every frame of a `.vtf` file. Files hold smaller copies of their
/// pictures, and those are used if there are too many pixels otherwise.
pub fn read_vtf_frames(bytes: &[u8], most_pixels: usize) -> Result<Vec<Picture>, VtfError> {
    let side = |at: usize| {
        let b = bytes.get(at..at + 2).ok_or(VtfError::CutShort)?;
        Ok(usize::from(u16::from_le_bytes([b[0], b[1]])).max(1))
    };
    let (width, height, frames) = (side(16)?, side(18)?, side(24)?);
    if frames == 1 {
        return Ok(vec![read_vtf(bytes)?]);
    }
    let mut biggest = width.max(height).min(BIGGEST);
    while biggest > 1 && {
        let shrink = width.max(height).div_ceil(biggest);
        (width / shrink) * (height / shrink) * frames > most_pixels
    } {
        biggest /= 2;
    }
    read(bytes, biggest, frames)
}

/// Reads some frames, at a size that isn't bigger than asked if there is one.
fn read(bytes: &[u8], biggest: usize, wanted_frames: usize) -> Result<Vec<Picture>, VtfError> {
    let word = |at: usize| -> Result<u32, VtfError> {
        let b = bytes.get(at..at + 4).ok_or(VtfError::CutShort)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let half = |at: usize| -> Result<usize, VtfError> {
        let b = bytes.get(at..at + 2).ok_or(VtfError::CutShort)?;
        Ok(usize::from(u16::from_le_bytes([b[0], b[1]])))
    };
    let byte = |at: usize| bytes.get(at).copied().ok_or(VtfError::CutShort);

    if bytes.get(..4) != Some(b"VTF\0") || word(4)? != 7 || word(8)? > 5 {
        return Err(VtfError::NotVtf);
    }
    let minor = word(8)?;
    let (width, height) = (half(16)?, half(18)?);
    let frames = half(24)?.max(1);
    let format = Format::new(word(52)? as i32)?;
    let mips = usize::from(byte(56)?).max(1);
    let small = Format::new(word(57)? as i32).ok();
    let (small_width, small_height) = (usize::from(byte(61)?), usize::from(byte(62)?));
    if width == 0 || height == 0 {
        return Err(VtfError::NotVtf);
    }

    // Newer files list where each part is. Older ones put a tiny copy first.
    let mut start = word(12)? as usize + small.map_or(0, |f| f.bytes(small_width, small_height));
    if minor >= 3 {
        for i in 0..(word(68)? as usize).min(32) {
            let entry = 80 + i * 8;
            if bytes.get(entry..entry + 3) == Some(&[0x30, 0, 0]) {
                start = word(entry + 4)? as usize;
            }
        }
    }

    // Smallest first, with every frame of one size before the next size.
    let side = |full: usize, mip: usize| (full >> mip).max(1);
    let wanted = (0..mips)
        .find(|&mip| side(width, mip).max(side(height, mip)) <= biggest)
        .unwrap_or(mips - 1);
    for mip in (wanted + 1)..mips {
        start += format.bytes(side(width, mip), side(height, mip)) * frames;
    }
    let (width, height) = (side(width, wanted), side(height, wanted));
    let size = format.bytes(width, height);
    (0..wanted_frames.min(frames))
        .map(|frame| {
            let data = bytes
                .get(start + size * frame..)
                .and_then(|rest| rest.get(..size))
                .ok_or(VtfError::CutShort)?;
            Ok(Picture {
                width,
                height,
                pixels: format.unpack(data, width, height),
            })
        })
        .collect()
}

/// How pixels are stored.
#[derive(Clone, Copy)]
enum Format {
    /// Whole bytes: how many, and which one holds each channel. 4 means that
    /// the pixel is solid, and 5 that it's white.
    Bytes(usize, [usize; 4]),
    Dxt1,
    Dxt3,
    Dxt5,
}

impl Format {
    fn new(number: i32) -> Result<Self, VtfError> {
        Ok(match number {
            0 => Self::Bytes(4, [0, 1, 2, 3]),
            1 => Self::Bytes(4, [3, 2, 1, 0]),
            2 => Self::Bytes(3, [0, 1, 2, 4]),
            3 => Self::Bytes(3, [2, 1, 0, 4]),
            5 => Self::Bytes(1, [0, 0, 0, 4]),
            6 => Self::Bytes(2, [0, 0, 0, 1]),
            8 => Self::Bytes(1, [5, 5, 5, 0]),
            11 => Self::Bytes(4, [1, 2, 3, 0]),
            12 => Self::Bytes(4, [2, 1, 0, 3]),
            16 => Self::Bytes(4, [2, 1, 0, 4]),
            13 | 20 => Self::Dxt1,
            14 => Self::Dxt3,
            15 => Self::Dxt5,
            other => return Err(VtfError::Unsupported(other)),
        })
    }

    fn bytes(self, width: usize, height: usize) -> usize {
        let blocks = width.div_ceil(4) * height.div_ceil(4);
        match self {
            Self::Bytes(size, _) => width * height * size,
            Self::Dxt1 => blocks * 8,
            Self::Dxt3 | Self::Dxt5 => blocks * 16,
        }
    }

    fn unpack(self, data: &[u8], width: usize, height: usize) -> Vec<[u8; 4]> {
        if let Self::Bytes(size, places) = self {
            // Nothing is four bytes in, so 4 and 5 both come out as 255.
            let channel = |pixel: &[u8], place: usize| pixel.get(place).copied().unwrap_or(255);
            return data
                .chunks_exact(size)
                .map(|p| places.map(|place| channel(p, place)))
                .collect();
        }
        let mut pixels = vec![[0; 4]; width * height];
        let size = if matches!(self, Self::Dxt1) { 8 } else { 16 };
        for (i, block) in data.chunks_exact(size).enumerate() {
            let (left, top) = (i % width.div_ceil(4) * 4, i / width.div_ceil(4) * 4);
            let colours = unpack_colours(&block[size - 8..], matches!(self, Self::Dxt1));
            for (j, mut pixel) in colours.into_iter().enumerate() {
                match self {
                    Self::Dxt3 => pixel[3] = (block[j / 2] >> (j % 2 * 4) & 15) * 17,
                    Self::Dxt5 => pixel[3] = unpack_opacity(block, j),
                    _ => {}
                }
                let (x, y) = (left + j % 4, top + j / 4);
                if x < width && y < height {
                    pixels[y * width + x] = pixel;
                }
            }
        }
        pixels
    }
}

/// Sixteen pixels that share two colours and the steps between them.
fn unpack_colours(block: &[u8], can_be_clear: bool) -> [[u8; 4]; 16] {
    let ends = [
        u16::from_le_bytes([block[0], block[1]]),
        u16::from_le_bytes([block[2], block[3]]),
    ];
    let [a, b] = ends.map(|c| {
        let (r, g, b) = (c >> 11, c >> 5 & 63, c & 31);
        [r << 3 | r >> 2, g << 2 | g >> 4, b << 3 | b >> 2]
    });
    let mix = |x: u16, y: u16, of: u16| -> [u8; 4] {
        let channel = |i: usize| ((a[i] * x + b[i] * y) / of) as u8;
        [channel(0), channel(1), channel(2), 255]
    };
    let palette = if can_be_clear && ends[0] <= ends[1] {
        [mix(1, 0, 1), mix(0, 1, 1), mix(1, 1, 2), [0; 4]]
    } else {
        [mix(1, 0, 1), mix(0, 1, 1), mix(2, 1, 3), mix(1, 2, 3)]
    };
    let picks = u32::from_le_bytes([block[4], block[5], block[6], block[7]]);
    std::array::from_fn(|i| palette[(picks >> (i * 2) & 3) as usize])
}

/// The same idea for opacity, with eight steps.
fn unpack_opacity(block: &[u8], pixel: usize) -> u8 {
    let (a, b) = (u32::from(block[0]), u32::from(block[1]));
    let picks = block[2..8]
        .iter()
        .rev()
        .fold(0u64, |all, &byte| all << 8 | u64::from(byte));
    let pick = (picks >> (pixel * 3) & 7) as u32;
    let value = match pick {
        0 => a,
        1 => b,
        _ if a > b => ((8 - pick) * a + (pick - 1) * b) / 7,
        6 => 0,
        7 => 255,
        _ => ((6 - pick) * a + (pick - 1) * b) / 5,
    };
    value as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(minor: u32, format: i32, size: (u16, u16), mips: u8, body: &[u8]) -> Vec<u8> {
        let mut out = vec![0; 80];
        out[..4].copy_from_slice(b"VTF\0");
        out[4..8].copy_from_slice(&7u32.to_le_bytes());
        out[8..12].copy_from_slice(&minor.to_le_bytes());
        out[12..16].copy_from_slice(&80u32.to_le_bytes());
        out[16..18].copy_from_slice(&size.0.to_le_bytes());
        out[18..20].copy_from_slice(&size.1.to_le_bytes());
        out[24] = 1;
        out[52..56].copy_from_slice(&format.to_le_bytes());
        out[56] = mips;
        out[57..61].copy_from_slice(&(-1i32).to_le_bytes());
        out.extend(body);
        out
    }

    #[test]
    fn plain_pixels() {
        // A 1 by 1 copy comes before the real picture.
        let body = [9, 9, 9, 9, 1, 2, 3, 4, 5, 6, 7, 8];
        let picture = read_vtf(&file(2, 12, (2, 1), 2, &body)).unwrap();
        assert_eq!((picture.width, picture.height), (2, 1));
        assert_eq!(picture.pixels, [[3, 2, 1, 4], [7, 6, 5, 8]]);
        let solid = read_vtf(&file(2, 3, (1, 1), 1, &[1, 2, 3])).unwrap();
        assert_eq!(solid.pixels, [[3, 2, 1, 255]]);
        let mask = read_vtf(&file(2, 8, (1, 1), 1, &[40])).unwrap();
        assert_eq!(mask.pixels, [[255, 255, 255, 40]]);
    }

    #[test]
    fn packed_pixels() {
        // Pure red and pure blue, picked by the first two pixels.
        let colours = [0x00, 0xF8, 0x1F, 0x00, 0b0100, 0, 0, 0];
        let picture = read_vtf(&file(2, 13, (4, 4), 1, &colours)).unwrap();
        assert_eq!(picture.pixels[0], [255, 0, 0, 255]);
        assert_eq!(picture.pixels[1], [0, 0, 255, 255]);

        let mut block = vec![200, 100, 0b001_000, 0, 0, 0, 0, 0];
        block.extend(colours);
        let picture = read_vtf(&file(2, 15, (4, 4), 1, &block)).unwrap();
        assert_eq!(picture.pixels[0], [255, 0, 0, 200]);
        assert_eq!(picture.pixels[1], [0, 0, 255, 100]);
        // Sizes that aren't a multiple of four still use whole blocks.
        let small = read_vtf(&file(2, 15, (2, 3), 1, &block)).unwrap();
        assert_eq!(small.pixels.len(), 6);
    }

    #[test]
    fn damaged_files_are_refused() {
        let good = file(2, 15, (4, 4), 1, &[0; 16]);
        assert!(read_vtf(&good).is_ok());
        for end in 0..good.len() {
            assert!(read_vtf(&good[..end]).is_err());
        }
        assert_eq!(read_vtf(b"PNG"), Err(VtfError::NotVtf));
        let odd = file(2, 22, (4, 4), 1, &[0; 99]);
        assert_eq!(read_vtf(&odd), Err(VtfError::Unsupported(22)));
        let huge = file(2, 0, (65535, 65535), 1, &[0; 99]);
        assert!(read_vtf(&huge).is_err());
    }
}
