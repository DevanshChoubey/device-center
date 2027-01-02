//! The average of a few lines of the root window.

use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{ConnectionExt as _, ImageFormat, ImageOrder};

use super::Look;

/// The lines of the screen that are looked at.
const LINES: u16 = 9;
/// Every dot of a line that is counted.
const EVERY: usize = 8;

pub(super) fn look() -> Option<Look<[u8; 3]>> {
    let (connection, screen) = x11rb::connect(None).ok()?;
    let setup = connection.setup();
    let root = setup.roots.get(screen)?.root;
    let depth = setup.roots.get(screen)?.root_depth;
    // Four bytes for each dot, the lowest first: what every desktop of today has.
    let plain = matches!(depth, 24 | 30 | 32)
        && setup.image_byte_order == ImageOrder::LSB_FIRST
        && depth != 30;
    if !plain {
        return None;
    }
    Some(Box::new(move || {
        let size = connection.get_geometry(root).ok()?.reply().ok()?;
        let mut sum = Sum::default();
        for line in 0..LINES {
            let y = u32::from(size.height)
                .checked_mul(u32::from(line).checked_mul(2)?.checked_add(1)?)?
                .checked_div(u32::from(LINES).checked_mul(2)?)?;
            let image = connection
                .get_image(
                    ImageFormat::Z_PIXMAP,
                    root,
                    0,
                    i16::try_from(y).ok()?,
                    size.width,
                    1,
                    u32::MAX,
                )
                .ok()?
                .reply()
                .ok()?;
            sum.add(&image.data);
        }
        sum.mean()
    }))
}

/// The sum of the colours of dots given as blue, green, red and one more byte.
#[derive(Default)]
struct Sum {
    red: u64,
    green: u64,
    blue: u64,
    dots: u64,
}

impl Sum {
    fn add(&mut self, data: &[u8]) {
        for dot in data.as_chunks::<4>().0.iter().step_by(EVERY) {
            let [blue, green, red, _] = *dot;
            self.red = self.red.saturating_add(u64::from(red));
            self.green = self.green.saturating_add(u64::from(green));
            self.blue = self.blue.saturating_add(u64::from(blue));
            self.dots = self.dots.saturating_add(1);
        }
    }

    fn mean(&self) -> Option<[u8; 3]> {
        let of = |sum: u64| u8::try_from(sum.checked_div(self.dots)?).ok();
        Some([of(self.red)?, of(self.green)?, of(self.blue)?])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mean_is_of_the_dots_counted() {
        let mut sum = Sum::default();
        assert_eq!(sum.mean(), None);
        // Blue, green, red: the first of every eight dots counts.
        let mut line = vec![0_u8; 4 * 16];
        line[..4].copy_from_slice(&[10, 20, 30, 0]);
        line[32..36].copy_from_slice(&[30, 40, 50, 0]);
        sum.add(&line);
        assert_eq!(sum.mean(), Some([40, 30, 20]));
    }
}
