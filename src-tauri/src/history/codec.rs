//! The history file of a volume: a header and one LZ4 frame per snapshot, each with its own CRC.
//! A damaged frame ends the read: the snapshots before it are kept. A file that cannot be read is
//! an empty history.

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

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

/// What a history file holds.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Read {
    pub snapshots: Vec<Snapshot>,
    /// Some frame could not be read (and was skipped if the frames after it could be found).
    pub damaged: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ReadError {
    /// The file could not be read now (locked, no permission): it may be fine later.
    Transient(String),
    /// It is not a history file of this version, or it is too big to be one.
    Foreign,
}

pub fn decode_file(bytes: &[u8]) -> Result<Read, ReadError> {
    if bytes.is_empty() {
        return Ok(Read::default());
    }
    let Some(body) = bytes.strip_prefix(MAGIC) else {
        return Err(ReadError::Foreign);
    };
    let mut out = Read::default();
    let mut r = Reader(body);
    while !r.0.is_empty() {
        let (Some(raw_len), Some(packed_len), Some(crc)) = (r.u32(), r.u32(), r.u32()) else {
            out.damaged = true;
            break;
        };
        let (raw_len, packed_len) = (raw_len as usize, packed_len as usize);
        // The frame is skipped by its length when its contents are bad; if the length itself is
        // not believable the frames after it cannot be found.
        let Some(packed) = r.take(packed_len).filter(|_| raw_len <= MAX_RAW) else {
            out.damaged = true;
            break;
        };
        let snapshot = (crc32fast::hash(packed) == crc)
            .then(|| lz4_flex::block::decompress(packed, raw_len).ok())
            .flatten()
            .and_then(|raw| decode(&raw));
        match snapshot {
            Some(s) => out.snapshots.push(s),
            None => out.damaged = true,
        }
    }
    Ok(out)
}

/// A file that is not there is an empty history; any other failure to read it is an error, so
/// that nothing is written over a file that may be fine.
pub fn read(path: &Path) -> Result<Read, ReadError> {
    match fs::metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Read::default()),
        Err(e) => return Err(ReadError::Transient(e.to_string())),
        Ok(m) if m.len() > MAX_FILE => return Err(ReadError::Foreign),
        Ok(_) => {}
    }
    match fs::read(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Read::default()),
        Err(e) => Err(ReadError::Transient(e.to_string())),
        Ok(bytes) => decode_file(&bytes),
    }
}

/// For showing: whatever can be read, nothing if the file cannot be.
pub fn load(path: &Path) -> Vec<Snapshot> {
    read(path).map(|r| r.snapshots).unwrap_or_default()
}

/// Writes a temporary file next to the final one and renames it over.
pub fn save(path: &Path, snapshots: &[Snapshot]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let temp = path.with_extension(format!(
        "{}-{}.tmp",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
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
        assert_eq!(decode_file(&encode_file(&all)).unwrap().snapshots, all);
    }

    fn three() -> Vec<Snapshot> {
        vec![
            snap(1, Kind::Daily, &[("a", 1)]),
            snap(2, Kind::Daily, &[("b", 2)]),
            snap(3, Kind::Daily, &[("c", 3)]),
        ]
    }

    #[test]
    fn a_damaged_frame_in_the_middle_loses_only_itself() {
        let all = three();
        let first = encode_file(&all[..1]).len();
        let mut bytes = encode_file(&all);
        // One byte inside the payload of the second frame.
        bytes[first + 12 + 3] ^= 0xFF;
        let read = decode_file(&bytes).unwrap();
        assert!(read.damaged);
        assert_eq!(read.snapshots, [all[0].clone(), all[2].clone()]);
    }

    #[test]
    fn a_frame_with_an_impossible_length_keeps_the_ones_before() {
        let all = three();
        let first = encode_file(&all[..1]).len();
        let mut bytes = encode_file(&all);
        bytes[first + 4..first + 8].copy_from_slice(&u32::MAX.to_le_bytes());
        let read = decode_file(&bytes).unwrap();
        assert!(read.damaged);
        assert_eq!(read.snapshots, all[..1]);
    }

    #[test]
    fn another_version_or_garbage_is_foreign_and_nothing_is_an_empty_history() {
        assert_eq!(decode_file(b""), Ok(Read::default()));
        assert_eq!(
            decode_file(b"not a history file at all"),
            Err(ReadError::Foreign)
        );
        let mut other_version = encode_file(&[snap(1, Kind::Daily, &[])]);
        other_version[7] = 9;
        assert_eq!(decode_file(&other_version), Err(ReadError::Foreign));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("h.schist");
        fs::write(&path, [0xFFu8; 64]).unwrap();
        assert_eq!(read(&path), Err(ReadError::Foreign));
        assert!(load(&path).is_empty());
        assert_eq!(
            read(&dir.path().join("missing.schist")),
            Ok(Read::default())
        );
    }

    #[test]
    fn a_failure_that_is_not_a_missing_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        // A folder where the file should be cannot be read as a file.
        let path = dir.path().join("h.schist");
        fs::create_dir(&path).unwrap();
        assert!(matches!(read(&path), Err(ReadError::Transient(_))));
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
