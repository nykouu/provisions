//! Some HUD files are saved as UTF-16. They are edited as UTF-8 and turned
//! back on saving.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Encoding {
    /// Left exactly as found. Usually UTF-8, sometimes an old Windows code page.
    Bytes,
    Utf16Le,
}

/// Turns a file into editable bytes. UTF-16 that can't be converted both ways
/// without loss is left as raw bytes, so saving can never change it.
pub(crate) fn decode(raw: Vec<u8>) -> (Vec<u8>, Encoding) {
    if raw.starts_with(&[0xFF, 0xFE]) && raw.len().is_multiple_of(2) {
        let units: Vec<u16> = raw[2..]
            .as_chunks()
            .0
            .iter()
            .map(|&pair| u16::from_le_bytes(pair))
            .collect();
        if let Ok(text) = String::from_utf16(&units) {
            return (text.into_bytes(), Encoding::Utf16Le);
        }
    }
    (raw, Encoding::Bytes)
}

pub(crate) fn encode(source: &[u8], encoding: Encoding) -> Vec<u8> {
    match encoding {
        Encoding::Bytes => source.to_vec(),
        Encoding::Utf16Le => {
            // Edits only ever insert `&str`, so this is always valid UTF-8.
            let text = String::from_utf8_lossy(source);
            let mut out = vec![0xFF, 0xFE];
            out.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
            out
        }
    }
}
