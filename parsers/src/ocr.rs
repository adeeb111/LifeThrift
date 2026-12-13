//! OCR adapter. On Windows we use the OCR engine built into Windows 10/11:
//! offline, no install, no admin rights. Other platforms plug in their own
//! (Apple Vision on iOS/macOS, ML Kit on Android) through the same trait.

use crate::receipt::TextLine;
use crate::{ParseError, Result};

/// Largest image read: 100 megapixels, about 400 MB once decoded (a phone photo is 12-50; receipts and screenshots far less).
pub const MAX_PIXELS: u64 = 100_000_000;

pub trait Ocr {
    fn recognize(&self, image: &[u8]) -> Result<Vec<TextLine>>;
    fn name(&self) -> &'static str;
}

pub fn default_engine() -> Box<dyn Ocr> {
    #[cfg(windows)]
    {
        Box::new(windows_ocr::WindowsOcr)
    }
    #[cfg(not(windows))]
    {
        Box::new(NoOcr)
    }
}

pub struct NoOcr;

impl Ocr for NoOcr {
    fn recognize(&self, _image: &[u8]) -> Result<Vec<TextLine>> {
        Err(ParseError::Unsupported("no OCR engine on this platform yet; type the receipt in or import a PDF".into()))
    }
    fn name(&self) -> &'static str {
        "none"
    }
}

#[cfg(windows)]
mod windows_ocr {
    use super::*;
    use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat, BitmapTransform, ColorManagementMode, ExifOrientationMode};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream};

    pub struct WindowsOcr;

    fn err(e: windows::core::Error) -> ParseError {
        ParseError::Ocr(e.message().to_string())
    }

    impl Ocr for WindowsOcr {
        fn name(&self) -> &'static str {
            "windows.media.ocr"
        }

        fn recognize(&self, image: &[u8]) -> Result<Vec<TextLine>> {
            let stream = InMemoryRandomAccessStream::new().map_err(err)?;
            let writer = DataWriter::CreateDataWriter(&stream).map_err(err)?;
            writer.WriteBytes(image).map_err(err)?;
            writer.StoreAsync().map_err(err)?.get().map_err(err)?;
            writer.FlushAsync().map_err(err)?.get().map_err(err)?;
            writer.DetachStream().map_err(err)?;
            stream.Seek(0).map_err(err)?;

            let decoder = BitmapDecoder::CreateAsync(&stream).map_err(err)?.get().map_err(err)?;
            let (w, h) = (decoder.OrientedPixelWidth().map_err(err)?, decoder.OrientedPixelHeight().map_err(err)?);
            // The size comes from the header; Windows decodes the full image before scaling it,
            // so a few-MB file claiming 900 megapixels would cost gigabytes. Refuse it here.
            if u64::from(w) * u64::from(h) > MAX_PIXELS {
                return Err(ParseError::TooLarge(format!("image is {w} x {h} pixels; the most is 100 megapixels")));
            }
            let max = OcrEngine::MaxImageDimension().map_err(err)?;
            let scale = (max as f64 / w.max(h) as f64).min(1.0);
            let transform = BitmapTransform::new().map_err(err)?;
            transform.SetScaledWidth(((w as f64 * scale) as u32).max(1)).map_err(err)?;
            transform.SetScaledHeight(((h as f64 * scale) as u32).max(1)).map_err(err)?;
            let bitmap = decoder
                .GetSoftwareBitmapTransformedAsync(
                    BitmapPixelFormat::Bgra8,
                    BitmapAlphaMode::Premultiplied,
                    &transform,
                    ExifOrientationMode::RespectExifOrientation,
                    ColorManagementMode::DoNotColorManage,
                )
                .map_err(err)?
                .get()
                .map_err(err)?;

            let engine = OcrEngine::TryCreateFromUserProfileLanguages()
                .map_err(|_| ParseError::Ocr("no OCR language pack installed in Windows".into()))?;
            let result = engine.RecognizeAsync(&bitmap).map_err(err)?.get().map_err(err)?;
            let inv = 1.0 / scale as f32;
            let mut out = vec![];
            for line in result.Lines().map_err(err)? {
                let text = line.Text().map_err(err)?.to_string_lossy();
                let mut bbox: Option<[f32; 4]> = None;
                for word in line.Words().map_err(err)? {
                    let r = word.BoundingRect().map_err(err)?;
                    let (x, y, x2, y2) = (r.X * inv, r.Y * inv, (r.X + r.Width) * inv, (r.Y + r.Height) * inv);
                    bbox = Some(match bbox {
                        None => [x, y, x2 - x, y2 - y],
                        Some([bx, by, bw, bh]) => {
                            let nx = bx.min(x);
                            let ny = by.min(y);
                            [nx, ny, (bx + bw).max(x2) - nx, (by + bh).max(y2) - ny]
                        }
                    });
                }
                out.push(TextLine { text, bbox });
            }
            // Windows returns lines roughly top-to-bottom; make it strict so totals land last.
            out.sort_by(|a, b| {
                let ay = a.bbox.map(|b| b[1]).unwrap_or(0.0);
                let by = b.bbox.map(|b| b[1]).unwrap_or(0.0);
                ay.partial_cmp(&by).unwrap_or(std::cmp::Ordering::Equal)
            });
            Ok(merge_same_row(out))
        }
    }

    /// OCR often splits "MILK 2L" and "5.99" into two lines on the same row; join them.
    fn merge_same_row(lines: Vec<TextLine>) -> Vec<TextLine> {
        let mut out: Vec<TextLine> = vec![];
        for l in lines {
            if let (Some(prev), Some(b)) = (out.last_mut(), l.bbox) {
                if let Some(pb) = prev.bbox {
                    let overlap = (pb[1] + pb[3]).min(b[1] + b[3]) - pb[1].max(b[1]);
                    if overlap > 0.5 * pb[3].min(b[3]) {
                        let (left, right) = if pb[0] <= b[0] { (prev.text.clone(), l.text.clone()) } else { (l.text.clone(), prev.text.clone()) };
                        prev.text = format!("{left} {right}");
                        let nx = pb[0].min(b[0]);
                        let ny = pb[1].min(b[1]);
                        prev.bbox = Some([nx, ny, (pb[0] + pb[2]).max(b[0] + b[2]) - nx, (pb[1] + pb[3]).max(b[1] + b[3]) - ny]);
                        continue;
                    }
                }
            }
            out.push(l);
        }
        out
    }
}
