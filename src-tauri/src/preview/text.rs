//! Text that may be UTF-8, UTF-16 or the system code page. What comes out is only ever painted as
//! plain text.

use windows::Win32::Globalization::{MultiByteToWideChar, CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    Utf16Le,
    Utf16Be,
    Ansi,
}

impl Encoding {
    pub fn label(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Utf16Le => "UTF-16 LE",
            Self::Utf16Be => "UTF-16 BE",
            Self::Ansi => "ANSI",
        }
    }
}

pub struct Decoded {
    pub text: String,
    pub encoding: Encoding,
}

/// Characters that cut a UTF-8 text in the middle are not a reason to call it binary.
fn utf8_valid(bytes: &[u8], cut: bool) -> bool {
    match std::str::from_utf8(bytes) {
        Ok(_) => true,
        Err(e) => cut && e.error_len().is_none() && bytes.len() - e.valid_up_to() < 4,
    }
}

fn utf16(bytes: &[u8], big: bool) -> String {
    let units = bytes.as_chunks::<2>().0.iter().map(|c| {
        if big {
            u16::from_be_bytes([c[0], c[1]])
        } else {
            u16::from_le_bytes([c[0], c[1]])
        }
    });
    char::decode_utf16(units)
        .map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

/// UTF-16 without a mark: text in Latin scripts has a zero byte every other byte.
fn guess_utf16(bytes: &[u8]) -> Option<bool> {
    let pairs = bytes.len() / 2;
    if pairs < 4 {
        return None;
    }
    let (mut even, mut odd) = (0usize, 0usize);
    for c in bytes.as_chunks::<2>().0 {
        even += usize::from(c[0] == 0);
        odd += usize::from(c[1] == 0);
    }
    if odd * 10 >= pairs * 3 && even == 0 {
        Some(false)
    } else if even * 10 >= pairs * 3 && odd == 0 {
        Some(true)
    } else {
        None
    }
}

fn ansi(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    // SAFETY: both calls read `bytes` and write the buffer sized by the first one.
    unsafe {
        let n = MultiByteToWideChar(CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), bytes, None);
        if n <= 0 {
            return String::from_utf8_lossy(bytes).into_owned();
        }
        let mut wide = vec![0u16; n as usize];
        let n = MultiByteToWideChar(
            CP_ACP,
            MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0),
            bytes,
            Some(&mut wide),
        );
        String::from_utf16_lossy(&wide[..n.max(0) as usize])
    }
}

/// The text of `bytes`, or `None` if it is binary. `cut`: the bytes are the start of a longer
/// file. `known`: the extension says it is text, so a legacy code page is believed.
pub fn decode(bytes: &[u8], cut: bool, known: bool) -> Option<Decoded> {
    let done = |text: String, encoding| Some(Decoded { text, encoding });
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return utf8_valid(rest, cut)
            .then(|| String::from_utf8_lossy(rest).into_owned())
            .and_then(|t| done(t, Encoding::Utf8));
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return done(utf16(rest, false), Encoding::Utf16Le);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return done(utf16(rest, true), Encoding::Utf16Be);
    }
    if let Some(big) = guess_utf16(bytes) {
        let enc = if big {
            Encoding::Utf16Be
        } else {
            Encoding::Utf16Le
        };
        return done(utf16(bytes, big), enc);
    }
    if bytes.contains(&0) {
        return None;
    }
    if utf8_valid(bytes, cut) {
        let end = std::str::from_utf8(bytes).map_or_else(|e| e.valid_up_to(), |s| s.len());
        return done(
            String::from_utf8_lossy(&bytes[..end]).into_owned(),
            Encoding::Utf8,
        );
    }
    if known {
        return done(ansi(bytes), Encoding::Ansi);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_cut_in_the_middle_of_a_character_is_still_text() {
        let full = "añadir ñandú".as_bytes();
        let cut = &full[..full.len() - 1];
        let d = decode(cut, true, false).unwrap();
        assert_eq!(d.encoding, Encoding::Utf8);
        assert!(d.text.starts_with("añadir"));
        assert!(decode(cut, false, false).is_none());
    }

    #[test]
    fn utf16_with_and_without_a_mark() {
        let mut le = vec![0xFF, 0xFE];
        le.extend("hola mundo".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(decode(&le, false, false).unwrap().text, "hola mundo");
        let bare: Vec<u8> = "hola mundo"
            .encode_utf16()
            .flat_map(u16::to_be_bytes)
            .collect();
        let d = decode(&bare, false, false).unwrap();
        assert_eq!(
            (d.text.as_str(), d.encoding),
            ("hola mundo", Encoding::Utf16Be)
        );
    }

    #[test]
    fn binary_is_not_text() {
        assert!(decode(&[0x4D, 0x5A, 0x90, 0, 3, 0, 0, 0, 4, 0], false, true).is_none());
    }

    #[test]
    fn a_legacy_page_is_only_believed_for_a_text_extension() {
        let latin = [b'c', b'a', b'f', 0xE9];
        assert!(decode(&latin, false, false).is_none());
        let d = decode(&latin, false, true).unwrap();
        assert_eq!(d.encoding, Encoding::Ansi);
        assert!(d.text.starts_with("caf"));
    }
}
