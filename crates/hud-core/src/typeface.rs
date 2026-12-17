//! Reads the one thing about a font file that browsers don't use but TF2 does.

/// How far a line reaches above and below the baseline, for a font size of 1.
///
/// Font files have up to three answers. The game uses the one meant for
/// Windows, on every system.
pub(crate) fn line(font: &[u8]) -> Option<[f32; 2]> {
    let half = |at: usize| Some(u16::from_be_bytes(font.get(at..at + 2)?.try_into().ok()?));
    let word = |at: usize| Some(u32::from_be_bytes(font.get(at..at + 4)?.try_into().ok()?));
    let table = |name: &[u8]| {
        (0..usize::from(half(4)?))
            .map(|i| 12 + i * 16)
            .find(|&at| font.get(at..at + 4) == Some(name))
            .and_then(|at| usize::try_from(word(at + 8)?).ok())
    };
    let size = f32::from(half(table(b"head")?.checked_add(18)?)?);
    let windows = table(b"OS/2")?;
    let above = f32::from(half(windows.checked_add(74)?)?);
    let below = f32::from(half(windows.checked_add(76)?)?);
    (size > 0.0 && above + below > 0.0).then(|| [above / size, below / size])
}

#[cfg(test)]
mod tests {
    use super::line;

    fn font() -> Vec<u8> {
        let mut font = vec![0; 12];
        font[5] = 2;
        for (name, start) in [(b"head", 44u32), (b"OS/2", 100)] {
            font.extend(name);
            font.extend([0; 4]);
            font.extend(start.to_be_bytes());
            font.extend([0; 4]);
        }
        font.resize(178, 0);
        font[62..64].copy_from_slice(&1000u16.to_be_bytes());
        font[174..176].copy_from_slice(&900u16.to_be_bytes());
        font[176..178].copy_from_slice(&200u16.to_be_bytes());
        font
    }

    #[test]
    fn reads_the_windows_line() {
        assert_eq!(line(&font()), Some([0.9, 0.2]));
    }

    #[test]
    fn damaged_fonts_have_no_line() {
        for end in 0..font().len() {
            assert_eq!(line(&font()[..end]), None);
        }
        assert_eq!(line(&[0xFF; 300]), None);
    }
}
