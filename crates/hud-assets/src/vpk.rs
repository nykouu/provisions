use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const SIGNATURE: u32 = 0x55AA_1234;
/// Marks a file stored in the index itself rather than a numbered archive.
const IN_INDEX: u16 = 0x7FFF;

/// Why an archive or a file in it couldn't be read.
#[derive(Debug)]
#[non_exhaustive]
pub enum VpkError {
    /// The disk said no.
    Io(io::Error),
    /// This isn't a VPK index, or it's a version TF2 doesn't use.
    NotAnIndex,
    /// The index ends early or contradicts itself.
    Damaged,
    /// There's no file with that name in the archive.
    NotFound,
}

impl fmt::Display for VpkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "couldn't read the archive: {error}"),
            Self::NotAnIndex => f.write_str("this isn't a game archive that Provisions knows"),
            Self::Damaged => f.write_str("the game archive is damaged"),
            Self::NotFound => f.write_str("that file isn't in the game archive"),
        }
    }
}

impl std::error::Error for VpkError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for VpkError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

#[derive(Debug)]
struct Entry {
    crc: u32,
    /// The first bytes of the file, kept in the index for speed.
    preload: Vec<u8>,
    archive: u16,
    offset: u32,
    length: u32,
}

/// One of the game's archives: an index ending in `_dir.vpk`, plus numbered
/// files beside it that hold the data.
#[derive(Debug)]
pub struct Vpk {
    index: PathBuf,
    /// Where data stored in the index itself begins.
    data_start: u64,
    entries: BTreeMap<String, Entry>,
}

impl Vpk {
    /// Reads the index, such as `tf2_misc_dir.vpk`.
    pub fn open(index: impl Into<PathBuf>) -> Result<Self, VpkError> {
        let index = index.into();
        let bytes = fs::read(&index)?;
        let mut reader = Reader { bytes: &bytes };
        if reader.u32().map_err(|_| VpkError::NotAnIndex)? != SIGNATURE {
            return Err(VpkError::NotAnIndex);
        }
        let version = reader.u32()?;
        let tree_length = reader.u32()? as usize;
        let header_length = match version {
            1 => 12,
            2 => {
                reader.take(16)?;
                28
            }
            _ => return Err(VpkError::NotAnIndex),
        };
        let mut tree = Reader {
            bytes: reader.take(tree_length)?,
        };

        let mut entries = BTreeMap::new();
        loop {
            let extension = tree.string()?;
            if extension.is_empty() {
                break;
            }
            loop {
                let folder = tree.string()?;
                if folder.is_empty() {
                    break;
                }
                loop {
                    let name = tree.string()?;
                    if name.is_empty() {
                        break;
                    }
                    let crc = tree.u32()?;
                    let preload_length = tree.u16()?;
                    let archive = tree.u16()?;
                    let offset = tree.u32()?;
                    let length = tree.u32()?;
                    if tree.u16()? != 0xFFFF {
                        return Err(VpkError::Damaged);
                    }
                    let entry = Entry {
                        crc,
                        preload: tree.take(preload_length.into())?.to_vec(),
                        archive,
                        offset,
                        length,
                    };
                    entries.insert(full_path(&folder, &name, &extension), entry);
                }
            }
        }
        Ok(Self {
            index,
            data_start: (header_length + tree_length) as u64,
            entries,
        })
    }

    /// Every file's path, in lower case with forward slashes, sorted.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    /// Whether the archive has this file. Ignores upper and lower case.
    pub fn contains(&self, path: &str) -> bool {
        self.entries.contains_key(&normalise(path))
    }

    /// Reads one file and checks that it arrived intact.
    pub fn read(&self, path: &str) -> Result<Vec<u8>, VpkError> {
        let entry = self
            .entries
            .get(&normalise(path))
            .ok_or(VpkError::NotFound)?;
        let mut bytes = entry.preload.clone();
        if entry.length > 0 {
            let (file, start) = if entry.archive == IN_INDEX {
                (self.index.clone(), self.data_start)
            } else {
                (self.archive_path(entry.archive)?, 0)
            };
            let mut file = File::open(file)?;
            file.seek(SeekFrom::Start(start + u64::from(entry.offset)))?;
            file.take(entry.length.into()).read_to_end(&mut bytes)?;
        }
        if bytes.len() != entry.preload.len() + entry.length as usize || crc32(&bytes) != entry.crc
        {
            return Err(VpkError::Damaged);
        }
        Ok(bytes)
    }

    fn archive_path(&self, number: u16) -> Result<PathBuf, VpkError> {
        let name = self.index.file_name().and_then(|n| n.to_str());
        let stem = name
            .and_then(|n| n.strip_suffix("_dir.vpk"))
            .ok_or(VpkError::NotAnIndex)?;
        let folder = self.index.parent().unwrap_or(Path::new(""));
        Ok(folder.join(format!("{stem}_{number:03}.vpk")))
    }
}

fn normalise(path: &str) -> String {
    path.replace('\\', "/").to_ascii_lowercase()
}

/// A single space stands for "none" in the index.
fn full_path(folder: &str, name: &str, extension: &str) -> String {
    let mut path = String::new();
    if folder != " " {
        path.push_str(folder);
        path.push('/');
    }
    if name != " " {
        path.push_str(name);
    }
    if extension != " " {
        path.push('.');
        path.push_str(extension);
    }
    normalise(&path)
}

struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8], VpkError> {
        if length > self.bytes.len() {
            return Err(VpkError::Damaged);
        }
        let (taken, rest) = self.bytes.split_at(length);
        self.bytes = rest;
        Ok(taken)
    }

    fn u16(&mut self) -> Result<u16, VpkError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Result<u32, VpkError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn string(&mut self) -> Result<String, VpkError> {
        let length = self
            .bytes
            .iter()
            .position(|&b| b == 0)
            .ok_or(VpkError::Damaged)?;
        let text = String::from_utf8_lossy(self.take(length)?).into_owned();
        self.take(1)?;
        Ok(text)
    }
}

const CRC_TABLE: [u32; 256] = {
    let mut table = [0; 256];
    let mut i = 0;
    while i < 256 {
        let mut crc = i as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
};

fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0, |crc, &byte| {
        (crc >> 8) ^ CRC_TABLE[((crc ^ u32::from(byte)) & 0xFF) as usize]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny version 2 archive: one file in the index, one split between the
    /// index and archive 0.
    fn sample(folder: &Path) -> PathBuf {
        let mut tree = Vec::new();
        let mut file = |name: &str, whole: &[u8], preload: &[u8], archive: u16, length: u32| {
            tree.extend(name.as_bytes());
            tree.push(0);
            tree.extend(crc32(whole).to_le_bytes());
            tree.extend((preload.len() as u16).to_le_bytes());
            tree.extend(archive.to_le_bytes());
            tree.extend(0u32.to_le_bytes());
            tree.extend(length.to_le_bytes());
            tree.extend(0xFFFFu16.to_le_bytes());
            tree.extend(preload);
        };
        file("hudchat", b"chat", b"", IN_INDEX, 4);
        file("HudHealth", b"health", b"hea", 0, 3);
        let mut body = b"res\0resource/UI\0".to_vec();
        body.extend(tree);
        body.extend([0, 0, 0]);

        let mut index = SIGNATURE.to_le_bytes().to_vec();
        index.extend(2u32.to_le_bytes());
        index.extend((body.len() as u32).to_le_bytes());
        index.extend([0; 16]);
        index.extend(body);
        index.extend(b"chat");
        fs::create_dir_all(folder).unwrap();
        fs::write(folder.join("test_000.vpk"), b"lth").unwrap();
        let path = folder.join("test_dir.vpk");
        fs::write(&path, index).unwrap();
        path
    }

    #[test]
    fn reads_files_from_both_places() {
        let folder = std::env::temp_dir().join(format!("provisions-vpk-{}", std::process::id()));
        let vpk = Vpk::open(sample(&folder)).unwrap();
        let paths: Vec<_> = vpk.paths().collect();
        assert_eq!(
            paths,
            ["resource/ui/hudchat.res", "resource/ui/hudhealth.res"]
        );
        assert_eq!(vpk.read("resource/ui/hudchat.res").unwrap(), b"chat");
        assert_eq!(vpk.read("Resource\\UI\\HudHealth.res").unwrap(), b"health");
        assert!(matches!(vpk.read("nope.res"), Err(VpkError::NotFound)));

        fs::write(folder.join("test_000.vpk"), b"LTH").unwrap();
        assert!(matches!(
            vpk.read("resource/ui/hudhealth.res"),
            Err(VpkError::Damaged)
        ));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn rejects_other_files() {
        let path = std::env::temp_dir().join(format!("provisions-not-{}.vpk", std::process::id()));
        fs::write(&path, b"hello").unwrap();
        assert!(matches!(Vpk::open(&path), Err(VpkError::NotAnIndex)));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn checksum_is_standard() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }
}
