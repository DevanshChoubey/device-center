//! Reads a PNG file and makes it fit the small screen of a keyboard: 128 by 40 dots, each on or off. The file stays where it is; nothing keeps a copy.

use std::fs::File;
use std::io::{Cursor, Read as _};
use std::path::Path;

pub use dc_protocol::input::screen::{HEIGHT, Picture, WIDTH};
use png::{ColorType, Decoder, Limits, Transformations};

/// How many dots such a screen has: from left to right, and from top to bottom.
pub const SCREEN_DOTS: (u8, u8) = (128, 40);
/// The longest file that is read.
const MOST_BYTES: u64 = 20 * 1024 * 1024;
/// The widest and the highest picture, and the most dots. Looked at before anything is unpacked.
const MOST_SIDE: u32 = 8192;
const MOST_DOTS: u64 = 24_000_000;
/// The most memory the reader of PNG files may take beside the picture itself.
const MOST_MEMORY: usize = 64 * 1024 * 1024;
/// The first bytes of every PNG file.
const FIRST: [u8; 8] = *b"\x89PNG\r\n\x1a\n";
/// From here on a dot is on.
const HALF: i32 = 128;

/// Why a file could not be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PictureError {
    /// It is not there, or may not be read.
    #[error("the file could not be read")]
    NotRead,
    /// The file, or the picture in it, is too big.
    #[error("the picture is too big: at most 8192 dots on a side, 24 million in all, and 20 MB")]
    TooBig,
    /// It does not begin as a PNG file does, whatever its name says.
    #[error("this is not a PNG. Save it as PNG first")]
    NotPng,
    /// It begins as one, and is damaged.
    #[error("this PNG file is damaged")]
    NoPicture,
}

/// Reads the picture at `path` and makes it fit: the whole picture, in the middle, dark around it.
///
/// It can take a moment, so not on the thread of a window.
///
/// # Errors
/// [`PictureError`].
pub fn read_picture(path: &Path) -> Result<Picture, PictureError> {
    let file = File::open(path).map_err(|_| PictureError::NotRead)?;
    let kind = file.metadata().map_err(|_| PictureError::NotRead)?;
    if !kind.is_file() {
        return Err(PictureError::NotRead);
    }
    if kind.len() > MOST_BYTES {
        return Err(PictureError::TooBig);
    }
    let mut bytes = Vec::new();
    // It can grow while it is read.
    let read = file.take(MOST_BYTES).read_to_end(&mut bytes);
    read.map_err(|_| PictureError::NotRead)?;
    fitted(&bytes)
}

/// The same of the bytes of a file.
fn fitted(bytes: &[u8]) -> Result<Picture, PictureError> {
    if !bytes.starts_with(&FIRST) {
        return Err(PictureError::NotPng);
    }
    let mut decoder = Decoder::new_with_limits(Cursor::new(bytes), Limits { bytes: MOST_MEMORY });
    decoder.set_transformations(Transformations::normalize_to_color8());
    let no = |_| PictureError::NoPicture;
    let (width, height) = decoder.read_header_info().map_err(no)?.size();
    let dots = u64::from(width).saturating_mul(u64::from(height));
    if width > MOST_SIDE || height > MOST_SIDE || dots > MOST_DOTS {
        return Err(PictureError::TooBig);
    }
    let mut reader = decoder.read_info().map_err(no)?;
    let size = reader.output_buffer_size().ok_or(PictureError::TooBig)?;
    let mut data = vec![0; size];
    let frame = reader.next_frame(&mut data).map_err(no)?;
    let channels = match frame.color_type {
        ColorType::Grayscale => 1,
        ColorType::GrayscaleAlpha => 2,
        ColorType::Rgb => 3,
        ColorType::Rgba => 4,
        // They were unpacked to colours.
        ColorType::Indexed => return Err(PictureError::NoPicture),
    };
    let image = Image {
        data: &data,
        line: frame.line_size,
        channels,
        width: usize::try_from(width).unwrap_or(0),
        height: usize::try_from(height).unwrap_or(0),
    };
    Ok(dithered(&image.fit()))
}

struct Image<'a> {
    data: &'a [u8],
    line: usize,
    channels: usize,
    width: usize,
    height: usize,
}

/// How bright each dot of the screen is to be, row by row.
type Greys = Vec<i32>;

/// `value` of `from`, on a scale of `to`.
fn scaled(value: usize, from: usize, to: usize) -> usize {
    let all = value.saturating_mul(to);
    all.checked_div(from).unwrap_or(0)
}

impl Image<'_> {
    /// How bright a dot is, 0 to 255. What can be seen through is dark, as the screen is.
    fn grey(&self, x: usize, y: usize) -> u32 {
        let at = y.saturating_mul(self.line);
        let at = at.saturating_add(x.saturating_mul(self.channels));
        let end = at.saturating_add(self.channels);
        let bytes = self.data.get(at..end).unwrap_or(&[]);
        // The usual share of each colour in how bright a dot looks.
        let of_colours = |colours: &[u8]| {
            let all = colours.iter().zip([299_u32, 587, 114]);
            let sum = all.map(|(v, share)| u32::from(*v).saturating_mul(share));
            sum.sum::<u32>().checked_div(1000).unwrap_or(0)
        };
        let (grey, alpha) = match bytes {
            [grey] => (u32::from(*grey), 255),
            [grey, alpha] => (u32::from(*grey), u32::from(*alpha)),
            [colours @ .., alpha] if self.channels == 4 => (of_colours(colours), u32::from(*alpha)),
            colours => (of_colours(colours), 255),
        };
        grey.saturating_mul(alpha).checked_div(255).unwrap_or(0)
    }

    /// The mean of everything between these dots; at least one is looked at.
    fn mean(&self, (left, right): (usize, usize), (top, bottom): (usize, usize)) -> i32 {
        let (mut sum, mut count) = (0_u64, 0_u64);
        for y in top..bottom.max(top.saturating_add(1)) {
            for x in left..right.max(left.saturating_add(1)) {
                sum = sum.saturating_add(self.grey(x, y).into());
                count = count.saturating_add(1);
            }
        }
        let mean = sum.checked_div(count).unwrap_or(0);
        i32::try_from(mean).unwrap_or(0)
    }

    /// The whole picture as large as it can be on the screen, in its middle.
    fn fit(&self) -> Greys {
        let wide = self.width.saturating_mul(HEIGHT) >= self.height.saturating_mul(WIDTH);
        let (w, h) = if wide {
            (WIDTH, scaled(self.height, self.width, WIDTH).max(1))
        } else {
            (scaled(self.width, self.height, HEIGHT).max(1), HEIGHT)
        };
        let middle = |all: usize, part: usize| all.saturating_sub(part).checked_div(2).unwrap_or(0);
        let (left, top) = (middle(WIDTH, w), middle(HEIGHT, h));
        let mut out = vec![0; WIDTH.saturating_mul(HEIGHT)];
        for (at, grey) in out.iter_mut().enumerate() {
            let (x, y) = (
                at.checked_rem(WIDTH).unwrap_or(0),
                at.checked_div(WIDTH).unwrap_or(0),
            );
            let (Some(x), Some(y)) = (x.checked_sub(left), y.checked_sub(top)) else {
                continue;
            };
            if x < w && y < h {
                let span = |n: usize, of: usize, all: usize| {
                    (scaled(n, of, all), scaled(n.saturating_add(1), of, all))
                };
                *grey = self.mean(span(x, w, self.width), span(y, h, self.height));
            }
        }
        out
    }
}

/// Dots that are only on or off, as many of them as the picture is bright there: what each dot is wrong by goes to its neighbours (Floyd and
/// Steinberg).
fn dithered(greys: &Greys) -> Picture {
    let mut left = greys.clone();
    let mut picture = Picture::default();
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let at = y.saturating_mul(WIDTH).saturating_add(x);
            let now = left.get(at).copied().unwrap_or(0);
            let on = now >= HALF;
            if on {
                picture.light(x, y);
            }
            let wrong = now.saturating_sub(if on { 255 } else { 0 });
            let mut give = |to: usize, share: i32| {
                if let Some(grey) = left.get_mut(to) {
                    let part = wrong.saturating_mul(share).checked_div(16).unwrap_or(0);
                    *grey = grey.saturating_add(part);
                }
            };
            let below = at.saturating_add(WIDTH);
            let (first, last) = (x == 0, x.saturating_add(1) == WIDTH);
            if !last {
                give(at.saturating_add(1), 7);
                give(below.saturating_add(1), 1);
            }
            if !first {
                give(below.saturating_sub(1), 3);
            }
            give(below, 5);
        }
    }
    picture
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PNG file of this size; `dot` gives the bytes of each dot.
    fn file(
        (width, height): (u32, u32),
        colour: ColorType,
        dot: impl Fn(u32, u32) -> Vec<u8>,
    ) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(colour);
        let mut writer = encoder.write_header().unwrap();
        let data: Vec<u8> = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .flat_map(|(x, y)| dot(x, y))
            .collect();
        writer.write_image_data(&data).unwrap();
        drop(writer);
        out
    }

    #[test]
    fn the_dots_are_those_of_the_screen() {
        assert_eq!(
            (WIDTH, HEIGHT),
            (SCREEN_DOTS.0.into(), SCREEN_DOTS.1.into())
        );
    }

    fn lit(picture: &Picture) -> usize {
        let all = (0..HEIGHT).flat_map(|y| (0..WIDTH).map(move |x| (x, y)));
        all.filter(|(x, y)| picture.is_lit(*x, *y)).count()
    }

    #[test]
    fn a_picture_of_the_right_size_keeps_every_dot() {
        let stripes = |x: u32, _| vec![if x.is_multiple_of(2) { 255 } else { 0 }];
        let picture = fitted(&file((128, 40), ColorType::Grayscale, stripes)).unwrap();
        assert!(
            (0..HEIGHT).all(|y| (0..WIDTH).all(|x| picture.is_lit(x, y) == x.is_multiple_of(2)))
        );
    }

    #[test]
    fn a_picture_is_shown_whole_in_the_middle_and_dark_around_it() {
        let white = |_, _| vec![255, 255, 255];
        // As high as the screen: 40 by 40 dots, 44 dark ones on each side.
        let square = fitted(&file((400, 400), ColorType::Rgb, white)).unwrap();
        assert_eq!(lit(&square), 1600);
        assert!(square.is_lit(44, 0) && square.is_lit(83, 39));
        assert!(!square.is_lit(43, 0) && !square.is_lit(84, 39));
        // As wide as the screen, and a single dot.
        let flat = fitted(&file((1280, 100), ColorType::Rgb, white)).unwrap();
        assert_eq!(lit(&flat), 128 * 10);
        assert!(flat.is_lit(0, 15) && !flat.is_lit(0, 14) && !flat.is_lit(0, 25));
        assert_eq!(
            lit(&fitted(&file((1, 1), ColorType::Rgb, white)).unwrap()),
            1600
        );
        // So thin that nothing would be left of it.
        assert_eq!(
            lit(&fitted(&file((4000, 1), ColorType::Rgb, white)).unwrap()),
            128
        );
    }

    #[test]
    fn grey_is_a_share_of_the_dots_and_what_can_be_seen_through_is_dark() {
        let of = |value: u8| {
            let grey = fitted(&file((128, 40), ColorType::Grayscale, |_, _| vec![value]));
            lit(&grey.unwrap())
        };
        assert_eq!((of(0), of(255)), (0, 5120));
        for value in [64, 128, 192] {
            let expected = 5120 * usize::from(value) / 255;
            assert!(of(value).abs_diff(expected) < 100, "{value}: {}", of(value));
        }
        let through = |x: u32, _| vec![255, 255, 255, if x < 64 { 255 } else { 0 }];
        let half = fitted(&file((128, 40), ColorType::Rgba, through)).unwrap();
        assert_eq!(lit(&half), 64 * 40);
        assert!(half.is_lit(63, 20) && !half.is_lit(64, 20));
    }

    /// Only the first bytes of a file that says it is that big: nothing of it may be unpacked.
    fn says(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = file((1, 1), ColorType::Grayscale, |_, _| vec![0]);
        bytes[16..20].copy_from_slice(&width.to_be_bytes());
        bytes[20..24].copy_from_slice(&height.to_be_bytes());
        let mut sum = u32::MAX;
        for byte in &bytes[12..29] {
            sum ^= u32::from(*byte);
            for _ in 0..8 {
                sum = (sum >> 1) ^ (0xEDB8_8320 & (0_u32.wrapping_sub(sum & 1)));
            }
        }
        bytes[29..33].copy_from_slice(&(!sum).to_be_bytes());
        bytes
    }

    #[test]
    fn a_picture_that_is_too_big_is_refused_before_it_is_unpacked() {
        for (width, height) in [(8193, 1), (1, 8193), (8192, 8192), (u32::MAX >> 1, 2)] {
            assert_eq!(fitted(&says(width, height)), Err(PictureError::TooBig));
        }
        // One that is not whole.
        assert_eq!(fitted(&says(100, 100)), Err(PictureError::NoPicture));
    }

    #[test]
    fn a_file_that_is_no_picture_says_so() {
        for bytes in [&b""[..], b"\xFF\xD8\xFF\xE0 a JPEG", b"GIF89a", b"\x89PNG"] {
            assert_eq!(fitted(bytes), Err(PictureError::NotPng));
        }
        assert_eq!(fitted(b"\x89PNG\r\n\x1a\n"), Err(PictureError::NoPicture));
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read_picture(dir.path()), Err(PictureError::NotRead));
        let path = dir.path().join("picture.png");
        assert_eq!(read_picture(&path), Err(PictureError::NotRead));
        let long = File::create(&path).unwrap();
        long.set_len(MOST_BYTES + 1).unwrap();
        assert_eq!(read_picture(&path), Err(PictureError::TooBig));
        std::fs::write(&path, file((2, 2), ColorType::Rgb, |_, _| vec![9, 9, 9])).unwrap();
        assert!(read_picture(&path).is_ok());
    }

    proptest::proptest! {
        #[test]
        fn any_bytes_end_without_harm(
            tail in proptest::collection::vec(proptest::num::u8::ANY, 0..200),
            keep in 0_usize..80,
        ) {
            let mut bytes = file((9, 9), ColorType::Rgba, |x, y| {
                vec![u8::try_from(x.saturating_mul(y)).unwrap(), 3, 200, 130]
            });
            bytes.truncate(keep);
            bytes.extend(tail);
            let _ = fitted(&bytes);
        }
    }
}
