//! Local, still PNGs for the keyboard screen. The preview and the sender use the same bits.
//! No file names or image data in errors or logs.

use std::fs::File;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::{Repaint, Ticket};

const WIDTH: usize = 128;
const HEIGHT: usize = 40;
const MAX_FILE: u64 = 8 * 1024 * 1024;
const MAX_SIDE: u32 = 4096;
const MAX_PIXELS: u32 = 8_388_608;

/// One monochrome frame, independent of the keyboard's wire format.
#[derive(Clone, PartialEq, Eq)]
pub struct Picture([u8; 640]);

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Picture").finish_non_exhaustive()
    }
}

impl Picture {
    /// A prepared 128 by 40 bitmap, in the order documented by [`Self::as_bytes`].
    pub const fn from_bytes(rows: [u8; 640]) -> Self {
        Self(rows)
    }

    /// Rows from top to bottom, 16 bytes per row, most significant bit on the left. One lights a pixel.
    pub const fn as_bytes(&self) -> &[u8; 640] {
        &self.0
    }
}

/// Local preview failures. No device has been opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PictureError {
    /// The path could not be read as a regular file.
    #[error("Choose a picture file you can open on this computer.")]
    File,
    /// Something other than a PNG.
    #[error("Save it as a PNG first.")]
    Format,
    /// The decoder could not read a complete image.
    #[error("This PNG is damaged or incomplete. Save a new copy and try again.")]
    Damaged,
    /// An animated PNG.
    #[error("Choose a still PNG. The keyboard can show one picture at a time.")]
    Animated,
    /// The file or decoded image exceeded a budget.
    #[error("Choose a PNG up to 8 MiB and 8 megapixels, with each side at most 4096 pixels.")]
    TooLarge,
    /// A preview is still being decoded.
    #[error("A picture is still loading. Try again in a moment.")]
    Busy,
}

/// One shared preview slot per front end. Dropping a ticket never opens or writes a keyboard.
#[derive(Default)]
pub struct Loader {
    busy: Arc<AtomicBool>,
}

struct Permit(Arc<AtomicBool>);

impl Drop for Permit {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

impl Loader {
    /// Read and fit one PNG off the UI thread. While decoding, another request is refused
    /// even if the previous window abandoned its ticket.
    #[must_use]
    pub fn load_file(
        &self,
        path: PathBuf,
        repaint: Repaint,
    ) -> Ticket<Result<Picture, PictureError>> {
        if self.busy.swap(true, Ordering::Acquire) {
            return Ticket::ready(Ok(Err(PictureError::Busy)));
        }
        let permit = Permit(Arc::clone(&self.busy));
        let (ticket, done) = Ticket::pending(repaint);
        // If the thread cannot start, dropping the closure frees the permit and answers Shutdown.
        let _worker = std::thread::Builder::new()
            .name("keyboard-picture".to_owned())
            .spawn(move || {
                if !done.abandoned() {
                    let result = read(&path);
                    drop(permit);
                    done.complete(Ok(result));
                }
            });
        ticket
    }
}

/// Read one local PNG. Blocks the calling thread. In a window use [`Loader::load_file`].
///
/// # Errors
/// Returns [`PictureError`] for an unreadable file, invalid or animated PNG, or excessive size.
pub fn read(path: &Path) -> Result<Picture, PictureError> {
    crate::ui_guard::may_block("picture::read");
    if !path.is_file() {
        return Err(PictureError::File);
    }
    let file = File::open(path).map_err(|_| PictureError::File)?;
    let meta = file.metadata().map_err(|_| PictureError::File)?;
    if !meta.is_file() {
        return Err(PictureError::File);
    }
    if meta.len() > MAX_FILE {
        return Err(PictureError::TooLarge);
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| PictureError::File)?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(PictureError::TooLarge);
    }
    decode(&bytes)
}

fn decode(bytes: &[u8]) -> Result<Picture, PictureError> {
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(PictureError::Format);
    }
    let mut options = png::DecodeOptions::default();
    options.set_ignore_checksums(false);
    options.set_skip_ancillary_crc_failures(false);
    options.set_ignore_text_chunk(true);
    options.set_ignore_iccp_chunk(true);
    let mut decoder = png::Decoder::new_with_options(Cursor::new(bytes), options);
    decoder.set_limits(png::Limits {
        bytes: 16 * 1024 * 1024,
    });
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let header = decoder
        .read_header_info()
        .map_err(|_| PictureError::Damaged)?;
    let (w, h) = (header.width, header.height);
    if w > MAX_SIDE || h > MAX_SIDE || w.saturating_mul(h) > MAX_PIXELS {
        return Err(PictureError::TooLarge);
    }
    let mut reader = decoder.read_info().map_err(|_| PictureError::Damaged)?;
    if reader.info().animation_control.is_some() {
        return Err(PictureError::Animated);
    }
    let size = reader.output_buffer_size().ok_or(PictureError::TooLarge)?;
    let mut data = vec![0; size];
    let frame = reader
        .next_frame(&mut data)
        .map_err(|_| PictureError::Damaged)?;
    reader.finish().map_err(|_| PictureError::Damaged)?;
    if frame.width != w
        || frame.height != h
        || frame.bit_depth != png::BitDepth::Eight
        || frame.color_type == png::ColorType::Indexed
        || frame.buffer_size() != size
    {
        return Err(PictureError::Damaged);
    }
    Ok(Raster {
        data: &data,
        samples: frame.color_type.samples(),
        width: w as usize,
        height: h as usize,
    }
    .fit())
}

struct Raster<'a> {
    data: &'a [u8],
    samples: usize,
    width: usize,
    height: usize,
}

#[allow(
    clippy::arithmetic_side_effects,
    reason = "decoded PNGs have nonzero sides <= 4096, at most 2^23 pixels, 1 to 4 samples each, and output at most 128 by 40"
)]
impl Raster<'_> {
    // Centre the whole picture on a black background. Round the shorter side to the nearest pixel.
    fn fit(&self) -> Picture {
        let (w, h) = if self.width * HEIGHT >= self.height * WIDTH {
            (
                WIDTH,
                ((self.height * WIDTH + self.width / 2) / self.width).max(1),
            )
        } else {
            (
                ((self.width * HEIGHT + self.height / 2) / self.height).max(1),
                HEIGHT,
            )
        };
        let left = (WIDTH - w) / 2;
        let top = (HEIGHT - h) / 2;
        let mut rows = [0_u8; 640];
        for (y, row) in rows
            .as_chunks_mut::<{ WIDTH / 8 }>()
            .0
            .iter_mut()
            .skip(top)
            .take(h)
            .enumerate()
        {
            for x in 0..w {
                let col = left + x;
                if self.lit(x, y, w, h)
                    && let Some(byte) = row.get_mut(col / 8)
                {
                    *byte |= 0x80 >> (col % 8);
                }
            }
        }
        Picture::from_bytes(rows)
    }

    // Area-weighted box filter. Measure overlap in units of 1/w by 1/h source pixels.
    // Total weight per output pixel is width * height, even for fractional edges.
    fn lit(&self, x: usize, y: usize, w: usize, h: usize) -> bool {
        let (left, right) = (x * self.width, (x + 1) * self.width);
        let (top, bottom) = (y * self.height, (y + 1) * self.height);
        let mut sum = 0_u64;
        for i in top / h..bottom.div_ceil(h) {
            let dy = bottom.min((i + 1) * h) - top.max(i * h);
            for j in left / w..right.div_ceil(w) {
                let dx = right.min((j + 1) * w) - left.max(j * w);
                let start = (i * self.width + j) * self.samples;
                if let Some(pixel) = self.data.get(start..start + self.samples) {
                    sum += (dx * dy) as u64 * Self::intensity(pixel);
                }
            }
        }
        sum >= (self.width * self.height) as u64 * 128 * 255 * 1000
    }

    // Integer luma with transparency composited onto black. Maximum 255 * 255 * 1000.
    fn intensity(pixel: &[u8]) -> u64 {
        let (r, g, b, a) = match *pixel {
            [v] => (v, v, v, 255),
            [v, a] => (v, v, v, a),
            [r, g, b] => (r, g, b, 255),
            [r, g, b, a] => (r, g, b, a),
            _ => return 0,
        };
        (299 * u64::from(r) + 587 * u64::from(g) + 114 * u64::from(b)) * u64::from(a)
    }
}

#[cfg(test)]
mod tests {
    // derived-doc: https://www.w3.org/TR/png-3/ (read 2026-12-29), sections 4.5, 5, 11.
    // Synthetic sample values and dimensions. The expected 128 x 40 bitmaps below are
    // calculated directly from the black canvas, centred fit and 128 brightness threshold.
    use super::*;
    use png::{BitDepth, ColorType, Encoder};

    fn png_file(w: u32, h: u32, color: ColorType, samples: &[u8]) -> Vec<u8> {
        let mut data = Vec::new();
        {
            let mut encoder = Encoder::new(&mut data, w, h);
            encoder.set_color(color);
            encoder.set_depth(BitDepth::Eight);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(samples)
                .unwrap();
        }
        data
    }

    #[test]
    fn row_order_high_bits_and_threshold_are_exact() {
        let mut pixels = vec![0; 128 * 40];
        pixels[0] = 128;
        pixels[1] = 127;
        pixels[7] = 255;
        pixels[9] = 200;
        pixels[127] = 255;
        pixels[5119] = 255;
        let mut expected = [0; 640];
        expected[0] = 0x81;
        expected[1] = 0x40;
        expected[15] = 1;
        expected[639] = 1;
        let frame = decode(&png_file(128, 40, ColorType::Grayscale, &pixels)).unwrap();
        assert_eq!(frame.as_bytes(), &expected);
        assert!(!format!("{frame:?}").contains("129"));
    }

    #[test]
    fn fit_centres_square_and_wide_images_without_stretching() {
        let square = decode(&png_file(1, 1, ColorType::Rgb, &[0, 255, 0])).unwrap();
        // 40 lit pixels centred at x=44..84 in every row. Green alone reaches threshold.
        let expected = [0, 0, 0, 0, 0, 15, 255, 255, 255, 255, 240, 0, 0, 0, 0, 0];
        assert_eq!(square.as_bytes().as_slice(), expected.repeat(40));
        let wide = decode(&png_file(128, 1, ColorType::Grayscale, &[255; 128])).unwrap();
        let mut row = [0_u8; 640];
        row[304..320].fill(255);
        assert_eq!(wide.as_bytes(), &row);
    }

    #[test]
    fn transparent_white_is_black_and_red_is_below_threshold() {
        for (color, pixel) in [
            (ColorType::Rgba, &[255, 255, 255, 0][..]),
            (ColorType::Rgb, &[255, 0, 0][..]),
            (ColorType::GrayscaleAlpha, &[255, 127][..]),
        ] {
            let image = decode(&png_file(1, 1, color, pixel)).unwrap();
            assert_eq!(image.as_bytes(), &[0; 640]);
        }
    }

    #[test]
    fn palette_transparency_and_sixteen_bit_samples() {
        let mut indexed = vec![];
        {
            let mut encoder = Encoder::new(&mut indexed, 2, 1);
            encoder.set_color(ColorType::Indexed);
            encoder.set_depth(BitDepth::One);
            encoder.set_palette([255, 255, 255, 255, 255, 255].as_slice());
            encoder.set_trns([0, 255].as_slice());
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&[0b0100_0000])
                .unwrap();
        }
        let mut gray = vec![];
        {
            let mut encoder = Encoder::new(&mut gray, 2, 1);
            encoder.set_color(ColorType::Grayscale);
            encoder.set_depth(BitDepth::Sixteen);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&[0x7f, 0xff, 0x80, 0])
                .unwrap();
        }
        // Only the right half of the 80-pixel-wide picture is white. Columns 64..104.
        let expected = [0, 0, 0, 0, 0, 0, 0, 0, 255, 255, 255, 255, 255, 0, 0, 0];
        for data in [indexed, gray] {
            assert_eq!(
                decode(&data).unwrap().as_bytes().as_slice(),
                expected.repeat(40)
            );
        }
    }

    #[test]
    fn downsampling_uses_the_whole_area_including_fractional_edges() {
        // Three source pixels span two destinations. A lone bright middle contributes
        // only 1/3 of each. The outside pixels together contribute 2/3 of each.
        for (stripe, expected) in [([0, 255, 0], 0), ([255, 0, 255], 255)] {
            let pixels = stripe.repeat(64 * 60);
            let image = decode(&png_file(192, 60, ColorType::Grayscale, &pixels)).unwrap();
            assert_eq!(image.as_bytes(), &[expected; 640]);
        }
    }

    #[test]
    fn incomplete_corrupt_or_non_pngs_never_produce_a_frame() {
        assert_eq!(decode(b"\xff\xd8\xff"), Err(PictureError::Format));
        let mut data = png_file(1, 1, ColorType::Grayscale, &[255]);
        let truncated = data.len().saturating_sub(12);
        assert_eq!(decode(&data[..truncated]), Err(PictureError::Damaged));
        *data.last_mut().unwrap() ^= 1;
        assert_eq!(decode(&data), Err(PictureError::Damaged));
    }

    #[test]
    fn animation_and_large_headers_are_refused_before_pixels_are_needed() {
        for (w, h, animated, error) in [
            (4097, 1, false, PictureError::TooLarge),
            (1, 4097, false, PictureError::TooLarge),
            (4096, 2049, false, PictureError::TooLarge),
            (1, 1, true, PictureError::Animated),
        ] {
            let mut bytes = Vec::new();
            {
                let mut encoder = Encoder::new(&mut bytes, w, h);
                if animated {
                    encoder.set_animated(2, 0).unwrap();
                }
                let mut writer = encoder.write_header().unwrap();
                if animated {
                    writer.write_image_data(&[255]).unwrap();
                    writer.write_image_data(&[0]).unwrap();
                }
            }
            assert_eq!(decode(&bytes), Err(error));
        }
    }

    #[test]
    fn file_limits_and_async_preview_do_not_need_a_keyboard() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("still");
        assert_eq!(read(dir.path()), Err(PictureError::File));
        assert_eq!(read(&path), Err(PictureError::File));
        File::create(&path).unwrap().set_len(MAX_FILE + 1).unwrap();
        assert_eq!(read(&path), Err(PictureError::TooLarge));
        std::fs::write(&path, png_file(1, 1, ColorType::Grayscale, &[0])).unwrap();
        let loader = Loader::default();
        loader.busy.store(true, Ordering::Release);
        assert_eq!(
            loader
                .load_file(path.clone(), Arc::new(|| {}))
                .wait()
                .unwrap(),
            Err(PictureError::Busy)
        );
        drop(Permit(Arc::clone(&loader.busy)));
        let ticket = {
            let _frame = crate::ui_guard::Frame::enter();
            loader.load_file(path, Arc::new(|| {}))
        };
        assert_eq!(ticket.wait().unwrap().unwrap().as_bytes(), &[0; 640]);
        assert!(!loader.busy.load(Ordering::Acquire));
    }
}
