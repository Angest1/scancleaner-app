//! The history file of a volume: a header and one LZ4 frame per snapshot, each with its own CRC.
//! A damaged frame ends the read: the snapshots before it are kept. A file that cannot be read is
//! an empty history.

use std::fs;
use std::path::Path;

use super::{Kind, Snapshot};

/// The last byte is the version of the format.
const MAGIC: &[u8; 8] = b"SCHIST\0\x01";
/// A bound for a damaged frame.
const MAX_RAW: usize = 32 * 1024 * 1024;
const MAX_FILE: u64 = 256 * 1024 * 1024;

fn encode(s: &Snapshot) -> Vec<u8> {
    let mut o = Vec::with_capacity(64 + s.folders.len() * 64);
    o.push(s.kind as u8);
    for v in [
        s.taken_at as u64,
        s.total_bytes,
        s.free_bytes,
        s.indexed_bytes,
    ] {
        o.extend_from_slice(&v.to_le_bytes());
    }
    o.extend_from_slice(&(s.categories.len() as u16).to_le_bytes());
    for (id, bytes) in &s.categories {
        o.push(*id);
        o.extend_from_slice(&bytes.to_le_bytes());
    }
    o.extend_from_slice(&(s.folders.len() as u32).to_le_bytes());
    for (path, bytes) in &s.folders {
        let p = path.as_bytes();
        o.extend_from_slice(&(p.len().min(u16::MAX as usize) as u16).to_le_bytes());
        o.extend_from_slice(&p[..p.len().min(u16::MAX as usize)]);
        o.extend_from_slice(&bytes.to_le_bytes());
    }
    o
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
}

fn decode(raw: &[u8]) -> Option<Snapshot> {
    let mut r = Reader(raw);
    let kind = match r.u8()? {
        0 => Kind::Daily,
        1 => Kind::PreClean,
        _ => return None,
    };
    let taken_at = r.u64()? as i64;
    let (total_bytes, free_bytes, indexed_bytes) = (r.u64()?, r.u64()?, r.u64()?);
    let mut categories = Vec::new();
    for _ in 0..r.u16()? {
        categories.push((r.u8()?, r.u64()?));
    }
    let count = r.u32()? as usize;
    // Each folder takes at least 10 bytes: a bigger count is a damaged frame.
    if count > r.0.len() / 10 {
        return None;
    }
    let mut folders = Vec::with_capacity(count);
    for _ in 0..count {
        let len = r.u16()? as usize;
        let path = String::from_utf8(r.take(len)?.to_vec()).ok()?;
        folders.push((path, r.u64()?));
    }
    Some(Snapshot {
        kind,
        taken_at,
        total_bytes,
        free_bytes,
        indexed_bytes,
        categories,
        folders,
    })
}

pub fn encode_file(snapshots: &[Snapshot]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    for s in snapshots {
        let raw = encode(s);
        let packed = lz4_flex::block::compress(&raw);
        out.extend_from_slice(&(raw.len() as u32).to_le_bytes());
        out.extend_from_slice(&(packed.len() as u32).to_le_bytes());
        out.extend_from_slice(&crc32fast::hash(&packed).to_le_bytes());
        out.extend_from_slice(&packed);
    }
    out
}

pub fn decode_file(bytes: &[u8]) -> Vec<Snapshot> {
    let mut out = Vec::new();
    let Some(body) = bytes.strip_prefix(MAGIC) else {
        return out;
    };
    let mut r = Reader(body);
    while let (Some(raw_len), Some(packed_len), Some(crc)) = (r.u32(), r.u32(), r.u32()) {
        let (raw_len, packed_len) = (raw_len as usize, packed_len as usize);
        let Some(packed) = r.take(packed_len) else {
            break;
        };
        if raw_len > MAX_RAW || crc32fast::hash(packed) != crc {
            break;
        }
        match lz4_flex::block::decompress(packed, raw_len)
            .ok()
            .and_then(|raw| decode(&raw))
        {
            Some(s) => out.push(s),
            None => break,
        }
    }
    out
}

pub fn load(path: &Path) -> Vec<Snapshot> {
    if fs::metadata(path).map_or(true, |m| m.len() > MAX_FILE) {
        return Vec::new();
    }
    fs::read(path).map(|b| decode_file(&b)).unwrap_or_default()
}

/// Writes a temporary file next to the final one and renames it over.
pub fn save(path: &Path, snapshots: &[Snapshot]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&temp, encode_file(snapshots)).map_err(|e| e.to_string())?;
    fs::rename(&temp, path).map_err(|e| {
        let _ = fs::remove_file(&temp);
        e.to_string()
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn snap(taken_at: i64, kind: Kind, folders: &[(&str, u64)]) -> Snapshot {
        Snapshot {
            kind,
            taken_at,
            total_bytes: 500,
            free_bytes: 200,
            indexed_bytes: 280,
            categories: vec![(0, 10), (7, 20)],
            folders: folders.iter().map(|(p, b)| (p.to_string(), *b)).collect(),
        }
    }

    #[test]
    fn round_trips() {
        let all = vec![
            snap(100, Kind::Daily, &[("a", 1), ("a\\b", 2)]),
            snap(200, Kind::PreClean, &[]),
        ];
        assert_eq!(decode_file(&encode_file(&all)), all);
    }

    #[test]
    fn a_damaged_frame_keeps_the_ones_before() {
        let all = vec![
            snap(1, Kind::Daily, &[("a", 1)]),
            snap(2, Kind::Daily, &[("b", 2)]),
            snap(3, Kind::Daily, &[("c", 3)]),
        ];
        let mut bytes = encode_file(&all);
        let last = bytes.len() - 2;
        bytes[last] ^= 0xFF;
        assert_eq!(decode_file(&bytes), all[..2]);
    }

    #[test]
    fn unreadable_files_are_an_empty_history() {
        assert!(decode_file(b"").is_empty());
        assert!(decode_file(b"not a history file at all").is_empty());
        let mut other_version = encode_file(&[snap(1, Kind::Daily, &[])]);
        other_version[7] = 9;
        assert!(decode_file(&other_version).is_empty());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("h.schist");
        fs::write(&path, [0xFFu8; 64]).unwrap();
        assert!(load(&path).is_empty());
        assert!(load(&dir.path().join("missing.schist")).is_empty());
    }

    #[test]
    fn saves_atomically_and_reads_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("h.schist");
        let all = vec![snap(1, Kind::Daily, &[("a", 1)])];
        save(&path, &all).unwrap();
        assert_eq!(load(&path), all);
        let leftovers = fs::read_dir(path.parent().unwrap()).unwrap().count();
        assert_eq!(leftovers, 1);
    }
}
