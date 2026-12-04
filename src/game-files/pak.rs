use std::io::{Read, Seek, SeekFrom};

use flate2::read::ZlibDecoder;

use super::{Error, Result};

const MAX_TABLE_BYTES: u64 = 16 * 1024 * 1024;

const MAX_DEPTH: usize = 32;

const MAX_PATH_BYTES: usize = 512;

const MIN_ENTRY_BYTES: u64 = 6;

const FILE_FIELDS_BYTES: usize = 24;

pub(super) const MAX_FILE_BYTES: u32 = 64 * 1024 * 1024;

const FOLDER: u8 = 0;
const FILE: u8 = 1;

pub(super) struct PakFile {
    pub(super) path: String,
    pub(super) data: FileData,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct FileData {
    offset: u64,

    stored: u32,

    len: u32,
    compressed: bool,
}

impl FileData {
    pub(super) fn len(self) -> u32 {
        self.len
    }

    #[cfg(test)]
    pub(super) fn stored(self) -> u32 {
        self.stored
    }
}

pub(super) fn list_files<R: Read + Seek>(pak: &mut R, len: u64) -> Result<Vec<PakFile>> {
    let table = read_file_table(pak, len)?;
    let mut table = Table {
        rest: &table,
        pak_len: len,
    };
    let mut files = Vec::new();
    let (kind, _) = table.entry_head()?;
    if kind != FOLDER {
        return Err(Error::RootNotAFolder);
    }
    let mut path = String::new();
    let count = table.child_count(&path)?;
    table.read_children(count, &mut path, 1, &mut files)?;
    Ok(files)
}

pub(super) fn read_file<R: Read + Seek>(pak: &mut R, data: FileData) -> Result<Vec<u8>> {
    if data.len > MAX_FILE_BYTES {
        return Err(Error::FileTooLarge {
            len: data.len,
            max: MAX_FILE_BYTES,
        });
    }
    pak.seek(SeekFrom::Start(data.offset))?;
    let stored = pak.take(u64::from(data.stored));
    let mut content = Vec::with_capacity(usize::try_from(data.len).unwrap_or_default());
    let one_byte_past_the_full_size = u64::from(data.len) + 1;
    if data.compressed {
        ZlibDecoder::new(stored)
            .take(one_byte_past_the_full_size)
            .read_to_end(&mut content)
            .map_err(Error::Unpack)?;
    } else {
        stored
            .take(one_byte_past_the_full_size)
            .read_to_end(&mut content)?;
    }
    if content.len() != usize::try_from(data.len).unwrap_or(usize::MAX) {
        return Err(Error::WrongSize {
            len: data.len,
            got: content.len(),
        });
    }
    Ok(content)
}

fn read_file_table<R: Read + Seek>(pak: &mut R, len: u64) -> Result<Vec<u8>> {
    let mut header = [0; 12];
    if len < 12 {
        return Err(Error::NotAPak);
    }
    pak.seek(SeekFrom::Start(0))?;
    pak.read_exact(&mut header)?;
    if header.get(..4) != Some(b"FORM") || header.get(8..) != Some(b"PAC1") {
        return Err(Error::NotAPak);
    }
    let mut at: u64 = 12;
    while len - at >= 8 {
        let mut chunk = [0; 8];
        pak.seek(SeekFrom::Start(at))?;
        pak.read_exact(&mut chunk)?;
        let [m0, m1, m2, m3, s0, s1, s2, s3] = chunk;
        let size = u64::from(u32::from_be_bytes([s0, s1, s2, s3]));
        let payload = at + 8;
        if size > len - payload {
            return Err(Error::ChunkOutsidePak { at });
        }
        if [m0, m1, m2, m3] == *b"FILE" {
            if size > MAX_TABLE_BYTES {
                return Err(Error::FileTableTooLarge {
                    len: size,
                    max: MAX_TABLE_BYTES,
                });
            }
            let mut table = vec![0; usize::try_from(size).map_err(|_| Error::NoFileTable)?];
            pak.read_exact(&mut table)?;
            return Ok(table);
        }
        at = payload + size;
    }
    Err(Error::NoFileTable)
}

struct Table<'a> {
    rest: &'a [u8],
    pak_len: u64,
}

impl<'a> Table<'a> {
    fn read_children(
        &mut self,
        count: u32,
        path: &mut String,
        depth: usize,
        files: &mut Vec<PakFile>,
    ) -> Result<()> {
        for _ in 0..count {
            let (kind, name) = self.entry_head()?;
            let folder_len = path.len();
            if !path.is_empty() {
                path.push('/');
            }
            path.push_str(&String::from_utf8_lossy(name));
            if path.len() > MAX_PATH_BYTES {
                return Err(Error::PathTooLong {
                    path: path.clone(),
                    max: MAX_PATH_BYTES,
                });
            }
            match kind {
                FOLDER => {
                    if depth >= MAX_DEPTH {
                        return Err(Error::TooDeep {
                            path: path.clone(),
                            max: MAX_DEPTH,
                        });
                    }
                    let count = self.child_count(path)?;
                    self.read_children(count, path, depth + 1, files)?;
                }
                FILE => {
                    let data = self.file_data(path)?;
                    files.push(PakFile {
                        path: path.clone(),
                        data,
                    });
                }
                kind => {
                    return Err(Error::BadEntryKind {
                        path: path.clone(),
                        kind,
                    });
                }
            }
            path.truncate(folder_len);
        }
        Ok(())
    }

    fn entry_head(&mut self) -> Result<(u8, &'a [u8])> {
        let [kind, name_len] = *self.take::<2>()?;
        let (name, rest) = self
            .rest
            .split_at_checked(usize::from(name_len))
            .ok_or(Error::FileTableEnds)?;
        self.rest = rest;
        Ok((kind, name))
    }

    fn child_count(&mut self, path: &str) -> Result<u32> {
        let count = u32::from_le_bytes(*self.take::<4>()?);
        let rest = u64::try_from(self.rest.len()).unwrap_or(u64::MAX);
        if u64::from(count) * MIN_ENTRY_BYTES > rest {
            return Err(Error::TooManyChildren {
                path: path.to_owned(),
                count,
            });
        }
        Ok(count)
    }

    fn file_data(&mut self, path: &str) -> Result<FileData> {
        let [
            o0,
            o1,
            o2,
            o3,
            c0,
            c1,
            c2,
            c3,
            l0,
            l1,
            l2,
            l3,
            _,
            _,
            _,
            _,
            _,
            _,
            compressed,
            _,
            _,
            _,
            _,
            _,
        ] = *self.take::<FILE_FIELDS_BYTES>()?;
        let offset = u64::from(u32::from_le_bytes([o0, o1, o2, o3]));
        let len = u32::from_le_bytes([l0, l1, l2, l3]);
        let compressed = compressed != 0;
        let stored = if compressed {
            u32::from_le_bytes([c0, c1, c2, c3])
        } else {
            len
        };
        let end = offset + u64::from(stored);
        if end > self.pak_len {
            return Err(Error::FileOutsidePak {
                path: path.to_owned(),
                end,
                len: self.pak_len,
            });
        }
        Ok(FileData {
            offset,
            stored,
            len,
            compressed,
        })
    }

    fn take<const N: usize>(&mut self) -> Result<&'a [u8; N]> {
        let (bytes, rest) = self
            .rest
            .split_first_chunk::<N>()
            .ok_or(Error::FileTableEnds)?;
        self.rest = rest;
        Ok(bytes)
    }
}

#[cfg(test)]
#[path = "pak_tests.rs"]
mod tests;
