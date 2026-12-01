//! Hashes already calculated, in a file of their own. A hash is only used for the same file (volume
//! and file ID) with the same size and the same modification time.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::files::{FileFacts, FileKey};

/// The last byte is the version of the format.
const MAGIC: &[u8; 8] = b"SCDUPH\0\x01";
const RECORD: usize = 8 + 16 + 8 + 8 + 16 + 1 + 16;
/// About 70 MB: a limit for a damaged file.
const MAX_ENTRIES: usize = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hashes {
    pub size: u64,
    pub modified: u64,
    pub partial: u128,
    pub full: Option<u128>,
}

#[derive(Debug, Default)]
pub struct HashCache {
    entries: HashMap<FileKey, Hashes>,
}

pub fn default_cache_path() -> PathBuf {
    crate::index::default_app_local_dir().join("duplicate-hashes.bin")
}

impl HashCache {
    /// A missing, damaged or different version file is an empty cache.
    pub fn load(path: &Path) -> Self {
        let max = (MAGIC.len() + MAX_ENTRIES * RECORD + 4) as u64;
        if fs::metadata(path).map_or(true, |m| m.len() > max) {
            return Self::default();
        }
        fs::read(path)
            .ok()
            .and_then(|b| Self::decode(&b))
            .unwrap_or_default()
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let (body, crc) = bytes.split_at_checked(bytes.len().checked_sub(4)?)?;
        if crc32fast::hash(body).to_le_bytes() != crc {
            return None;
        }
        let records = body.strip_prefix(MAGIC)?;
        let (records, rest) = records.as_chunks::<RECORD>();
        if !rest.is_empty() {
            return None;
        }
        let u64_at =
            |r: &[u8], i: usize| Some(u64::from_le_bytes(r.get(i..i + 8)?.try_into().ok()?));
        let u128_at =
            |r: &[u8], i: usize| Some(u128::from_le_bytes(r.get(i..i + 16)?.try_into().ok()?));
        let mut entries = HashMap::with_capacity(records.len());
        for r in records {
            let key = FileKey {
                volume: u64_at(r, 0)?,
                id: u128_at(r, 8)?,
            };
            entries.insert(
                key,
                Hashes {
                    size: u64_at(r, 24)?,
                    modified: u64_at(r, 32)?,
                    partial: u128_at(r, 40)?,
                    full: if r[56] == 1 {
                        Some(u128_at(r, 57)?)
                    } else {
                        None
                    },
                },
            );
        }
        Some(Self { entries })
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let mut out = Vec::with_capacity(MAGIC.len() + self.entries.len() * RECORD + 4);
        out.extend_from_slice(MAGIC);
        for (key, h) in &self.entries {
            out.extend_from_slice(&key.volume.to_le_bytes());
            out.extend_from_slice(&key.id.to_le_bytes());
            out.extend_from_slice(&h.size.to_le_bytes());
            out.extend_from_slice(&h.modified.to_le_bytes());
            out.extend_from_slice(&h.partial.to_le_bytes());
            out.push(u8::from(h.full.is_some()));
            out.extend_from_slice(&h.full.unwrap_or(0).to_le_bytes());
        }
        let crc = crc32fast::hash(&out);
        out.extend_from_slice(&crc.to_le_bytes());
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let temp = path.with_extension("tmp");
        fs::write(&temp, &out).map_err(|e| e.to_string())?;
        fs::rename(&temp, path).map_err(|e| e.to_string())
    }

    pub fn get(&self, facts: &FileFacts) -> Option<Hashes> {
        self.entries
            .get(&facts.key)
            .filter(|h| h.size == facts.size && h.modified == facts.modified)
            .copied()
    }

    pub fn put(&mut self, facts: &FileFacts, partial: u128, full: Option<u128>) {
        if self.entries.len() >= MAX_ENTRIES && !self.entries.contains_key(&facts.key) {
            return;
        }
        self.entries.insert(
            facts.key,
            Hashes {
                size: facts.size,
                modified: facts.modified,
                partial,
                full,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(size: u64, modified: u64) -> FileFacts {
        FileFacts {
            key: FileKey { volume: 7, id: 9 },
            size,
            modified,
            attributes: 0,
            links: 1,
        }
    }

    #[test]
    fn a_hash_survives_the_file_and_stops_counting_when_the_file_changes() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("h.bin");
        let mut cache = HashCache::default();
        cache.put(&facts(10, 100), 1, Some(2));
        cache.save(&path).unwrap();
        let back = HashCache::load(&path);
        assert_eq!(back.get(&facts(10, 100)).unwrap().full, Some(2));
        assert_eq!(back.get(&facts(10, 101)), None);
        assert_eq!(back.get(&facts(11, 100)), None);
    }

    #[test]
    fn a_damaged_or_foreign_file_is_an_empty_cache() {
        let dir = tempfile::TempDir::new().unwrap();
        let path = dir.path().join("h.bin");
        let mut cache = HashCache::default();
        cache.put(&facts(10, 100), 1, None);
        cache.save(&path).unwrap();
        let mut bytes = fs::read(&path).unwrap();
        bytes[20] ^= 1;
        fs::write(&path, &bytes).unwrap();
        assert!(HashCache::load(&path).entries.is_empty());
        fs::write(&path, b"x").unwrap();
        assert!(HashCache::load(&path).entries.is_empty());
    }
}
