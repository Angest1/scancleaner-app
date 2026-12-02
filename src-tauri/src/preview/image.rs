//! What an image file says about itself in its first bytes, so a decompression bomb is refused
//! before anything decodes it. Nothing here decodes pixels.

/// The kinds of image the window can show as they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Png,
    Jpeg,
    Gif,
    Webp,
    Bmp,
    Ico,
}

impl Format {
    pub fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Gif => "image/gif",
            Self::Webp => "image/webp",
            Self::Bmp => "image/bmp",
            Self::Ico => "image/x-icon",
        }
    }
}

/// The format by signature, whatever the name says.
pub fn sniff(head: &[u8]) -> Option<Format> {
    if head.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(Format::Png)
    } else if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(Format::Jpeg)
    } else if head.starts_with(b"GIF87a") || head.starts_with(b"GIF89a") {
        Some(Format::Gif)
    } else if head.len() >= 12 && &head[..4] == b"RIFF" && &head[8..12] == b"WEBP" {
        Some(Format::Webp)
    } else if head.starts_with(b"BM") && head.len() >= 26 {
        Some(Format::Bmp)
    } else if head.starts_with(&[0, 0, 1, 0]) && head.len() >= 22 {
        Some(Format::Ico)
    } else {
        None
    }
}

fn le16(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from(u16::from_le_bytes(
        b.get(at..at + 2)?.try_into().ok()?,
    )))
}

fn le32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn be16(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from(u16::from_be_bytes(
        b.get(at..at + 2)?.try_into().ok()?,
    )))
}

/// Width and height from the header. `None`: the header is cut or does not make sense.
pub fn dimensions(format: Format, head: &[u8]) -> Option<(u32, u32)> {
    let (w, h) = match format {
        Format::Png => (
            u32::from_be_bytes(head.get(16..20)?.try_into().ok()?),
            u32::from_be_bytes(head.get(20..24)?.try_into().ok()?),
        ),
        Format::Gif => (le16(head, 6)?, le16(head, 8)?),
        Format::Bmp => {
            if le32(head, 14)? == 12 {
                (le16(head, 18)?, le16(head, 20)?)
            } else {
                let h = le32(head, 22)? as i32;
                (le32(head, 18)?, h.unsigned_abs())
            }
        }
        Format::Ico => {
            let (w, h) = (u32::from(*head.get(6)?), u32::from(*head.get(7)?));
            (if w == 0 { 256 } else { w }, if h == 0 { 256 } else { h })
        }
        Format::Webp => webp(head)?,
        Format::Jpeg => jpeg(head)?,
    };
    (w > 0 && h > 0).then_some((w, h))
}

fn webp(head: &[u8]) -> Option<(u32, u32)> {
    match head.get(12..16)? {
        b"VP8 " => Some((le16(head, 26)? & 0x3FFF, le16(head, 28)? & 0x3FFF)),
        b"VP8L" => {
            let bits = le32(head, 21)?;
            Some(((bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1))
        }
        b"VP8X" => {
            let at = |i: usize| -> Option<u32> {
                Some(
                    u32::from(*head.get(i)?)
                        | u32::from(*head.get(i + 1)?) << 8
                        | u32::from(*head.get(i + 2)?) << 16,
                )
            };
            Some((at(24)? + 1, at(27)? + 1))
        }
        _ => None,
    }
}

/// Walks the segments until the first frame header.
fn jpeg(head: &[u8]) -> Option<(u32, u32)> {
    let mut i = 2;
    while i + 4 <= head.len() {
        if head[i] != 0xFF {
            i += 1;
            continue;
        }
        let marker = head[i + 1];
        if marker == 0xFF {
            i += 1;
            continue;
        }
        if (0xD0..=0xD9).contains(&marker) || marker == 0x01 {
            i += 2;
            continue;
        }
        let len = be16(head, i + 2)? as usize;
        if matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
            return Some((be16(head, i + 7)?, be16(head, i + 5)?));
        }
        if marker == 0xDA {
            return None;
        }
        i += 2 + len.max(2);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut v = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        v.extend(w.to_be_bytes());
        v.extend(h.to_be_bytes());
        v
    }

    #[test]
    fn png_size_is_read_from_the_header() {
        let head = png(30_000, 20_000);
        assert_eq!(sniff(&head), Some(Format::Png));
        assert_eq!(dimensions(Format::Png, &head), Some((30_000, 20_000)));
    }

    #[test]
    fn jpeg_size_is_found_after_other_segments() {
        let mut v = vec![0xFF, 0xD8, 0xFF, 0xE1, 0x00, 0x06, 1, 2, 3, 4];
        v.extend([0xFF, 0xC0, 0x00, 0x11, 8, 0x01, 0xE0, 0x02, 0x80]);
        v.extend([0; 12]);
        assert_eq!(dimensions(Format::Jpeg, &v), Some((640, 480)));
    }

    #[test]
    fn a_cut_header_has_no_size() {
        assert_eq!(dimensions(Format::Png, &png(1, 1)[..20]), None);
        assert_eq!(dimensions(Format::Jpeg, &[0xFF, 0xD8, 0xFF, 0xE0]), None);
    }

    #[test]
    fn gif_and_bmp_sizes() {
        let mut g = b"GIF89a".to_vec();
        g.extend([10, 0, 20, 0]);
        assert_eq!(dimensions(Format::Gif, &g), Some((10, 20)));
        let mut b = vec![0u8; 30];
        b[..2].copy_from_slice(b"BM");
        b[14] = 40;
        b[18] = 7;
        b[22..26].copy_from_slice(&(-9i32).to_le_bytes());
        assert_eq!(dimensions(Format::Bmp, &b), Some((7, 9)));
    }

    #[test]
    fn the_name_does_not_matter_only_the_signature() {
        assert_eq!(sniff(b"MZ\x90\0 and so on, not an image at all"), None);
    }
}
