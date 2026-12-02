//! The first page of a PDF as a PNG, drawn by Windows (`Windows.Data.Pdf`). It gets the bytes
//! already read from the checked handle, never the path, and runs on the shell thread with COM
//! and its time limit. Any failure is `None`: the caller falls back to the thumbnail.

use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Storage::Streams::{DataReader, DataWriter, InMemoryRandomAccessStream};

use super::{shell, IMAGE_MAX_BYTES, IMAGE_MAX_PIXELS};

/// The longest side of the picture, in pixels: enough for the panel, far from the pixel limit.
const LONGEST_SIDE: f32 = 1600.0;

/// A page drawn as a PNG.
pub struct Page {
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// Width and height to draw a page of `w` × `h` (device-independent pixels) at: its longest side
/// at most `LONGEST_SIDE`. `None`: a size that makes no sense or goes over the pixel limit.
fn fit(w: f32, h: f32) -> Option<(u32, u32)> {
    if !(w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0) {
        return None;
    }
    let scale = (LONGEST_SIDE / w.max(h)).min(1.0);
    let (w, h) = (
        (w * scale).round().max(1.0) as u32,
        (h * scale).round().max(1.0) as u32,
    );
    (u64::from(w) * u64::from(h) <= IMAGE_MAX_PIXELS).then_some((w, h))
}

fn render(bytes: &[u8]) -> windows::core::Result<Option<Page>> {
    let input = InMemoryRandomAccessStream::new()?;
    let writer = DataWriter::CreateDataWriter(&input)?;
    writer.WriteBytes(bytes)?;
    writer.StoreAsync()?.get()?;
    writer.FlushAsync()?.get()?;
    writer.DetachStream()?;
    input.Seek(0)?;
    let doc = PdfDocument::LoadFromStreamAsync(&input)?.get()?;
    if doc.PageCount()? == 0 {
        return Ok(None);
    }
    let page = doc.GetPage(0)?;
    let size = page.Size()?;
    let Some((width, height)) = fit(size.Width, size.Height) else {
        return Ok(None);
    };
    let options = PdfPageRenderOptions::new()?;
    options.SetDestinationWidth(width)?;
    options.SetDestinationHeight(height)?;
    let output = InMemoryRandomAccessStream::new()?;
    page.RenderWithOptionsToStreamAsync(&output, &options)?
        .get()?;
    let len = output.Size()?;
    if len == 0 || len > IMAGE_MAX_BYTES {
        return Ok(None);
    }
    let reader = DataReader::CreateDataReader(&output.GetInputStreamAt(0)?)?;
    let got = reader.LoadAsync(len as u32)?.get()?;
    let mut png = vec![0u8; got as usize];
    reader.ReadBytes(&mut png)?;
    Ok(png
        .starts_with(b"\x89PNG\r\n\x1a\n")
        .then_some(Page { png, width, height }))
}

/// The first page of the PDF in `bytes`, or `None` if Windows cannot draw it in time.
pub fn first_page(bytes: Vec<u8>) -> Option<Page> {
    shell::run_with_com(move || render(&bytes).ok().flatten()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_keeps_its_shape_and_never_goes_over_the_limits() {
        assert_eq!(fit(612.0, 792.0), Some((612, 792)));
        assert_eq!(fit(3200.0, 1600.0), Some((1600, 800)));
        assert_eq!(fit(1.0e7, 1.0), Some((1600, 1)));
        assert_eq!(fit(0.0, 10.0), None);
        assert_eq!(fit(f32::NAN, 10.0), None);
    }

    #[test]
    fn what_is_not_a_pdf_is_not_drawn() {
        assert!(first_page(b"%PDF-1.4 but nothing after".to_vec()).is_none());
        assert!(first_page(Vec::new()).is_none());
    }
}
