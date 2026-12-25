//! The tray icon's pictures: the app icon (packaging/icon/device-center.svg), drawn here so a
//! desktop shows it even when no package installed the theme icon.

use dc_api::desktop::tray::TrayIcon;

const SOURCE: &str = include_str!("../../../../packaging/icon/device-center.svg");
/// The mark for a low battery, over the icon's top right corner (design/mock/tray-batteries.js
/// `app`): red on a white ring, so that it is seen on the blue and on any panel.
const MARK: &str = "<circle cx=\"196\" cy=\"60\" r=\"60\" fill=\"#ffffff\"/>\
                    <circle cx=\"196\" cy=\"60\" r=\"44\" fill=\"#ff3b30\"/></svg>";
/// The sizes trays ask for most.
const SIDES: [u32; 3] = [22, 32, 64];

/// The icon in each of the sizes `SIDES`; a size that cannot be drawn is left out.
pub fn pictures() -> Vec<TrayIcon> {
    drawn(SOURCE)
}

/// [`pictures`] with the mark for a low battery.
pub fn marked_pictures() -> Vec<TrayIcon> {
    drawn(&SOURCE.replace("</svg>", MARK))
}

fn drawn(source: &str) -> Vec<TrayIcon> {
    SIDES
        .iter()
        .filter_map(|side| crate::paint::svg::rasterise(source, *side).ok())
        .filter_map(|image| {
            let width = i32::try_from(image.size[0]).ok()?;
            let height = i32::try_from(image.size[1]).ok()?;
            // ARGB32 in network byte order, not premultiplied.
            let argb = image
                .pixels
                .iter()
                .flat_map(|p| {
                    let [r, g, b, a] = p.to_srgba_unmultiplied();
                    [a, r, g, b]
                })
                .collect();
            Some(TrayIcon {
                width,
                height,
                argb,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // "Only if it stays readable at every size": in the smallest there is a spot of clear red, and
    // the plain icon has none.
    #[test]
    fn the_mark_is_red_in_every_size() {
        let red = |icon: &TrayIcon| {
            let spots = icon.argb.chunks(4);
            spots
                .filter(|p| p[0] == 255 && p[1] > 230 && p[2] < 90 && p[3] < 80)
                .count()
        };
        let marked = marked_pictures();
        assert_eq!(marked.len(), SIDES.len());
        for (icon, side) in marked.iter().zip(SIDES) {
            let side = usize::try_from(side).unwrap();
            assert!(red(icon) * 25 > side * side, "{side}: {} red", red(icon));
        }
        assert!(pictures().iter().all(|i| red(i) == 0));
    }

    #[test]
    fn every_size_is_drawn_with_one_argb_word_per_pixel_and_is_not_blank() {
        let icons = pictures();
        assert_eq!(
            icons
                .iter()
                .map(|i| (i.width, i.height))
                .collect::<Vec<_>>(),
            [(22, 22), (32, 32), (64, 64)]
        );
        for icon in &icons {
            let pixels = usize::try_from(icon.width * icon.height).unwrap();
            assert_eq!(icon.argb.len(), pixels * 4);
            assert!(
                icon.argb.chunks(4).any(|p| p[0] == 255),
                "some pixel is opaque"
            );
        }
    }
}
