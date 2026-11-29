//! The mock's SVG icons and device drawings.
//!
//! The sources are the mock's own markup (`design/mock/index.html`, commit 3c2d043: icons
//! :489-512, :393, :396, :397; drawings :514-518), one file each under `assets/`, with an
//! `xmlns` added because a standalone SVG needs it. `currentColor` and `var(--card)` are
//! substituted before rasterising, since an SVG file outside a page has no CSS to resolve them.

use egui::Color32;

/// The 26 icons of the mock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Icon {
    /// `assets/icons/chev.svg`.
    Chev,
    /// `assets/icons/back.svg`.
    Back,
    /// `assets/icons/home.svg`.
    Home,
    /// `assets/icons/nc.svg`.
    Nc,
    /// `assets/icons/ambient.svg`.
    Ambient,
    /// `assets/icons/off.svg`.
    Off,
    /// `assets/icons/bolt.svg`.
    Bolt,
    /// `assets/icons/warn.svg`.
    Warn,
    /// `assets/icons/info.svg`.
    Info,
    /// `assets/icons/sound.svg`.
    Sound,
    /// `assets/icons/hand.svg`.
    Hand,
    /// `assets/icons/battery.svg`.
    Battery,
    /// `assets/icons/link.svg`.
    Link,
    /// `assets/icons/ear.svg`.
    Ear,
    /// `assets/icons/find.svg`.
    Find,
    /// `assets/icons/about.svg`.
    About,
    /// `assets/icons/heart.svg`.
    Heart,
    /// `assets/icons/steps.svg`.
    Steps,
    /// `assets/icons/moon.svg`.
    Moon,
    /// `assets/icons/bell.svg`.
    Bell,
    /// `assets/icons/lock.svg`.
    Lock,
    /// `assets/icons/trash.svg`.
    Trash,
    /// `assets/icons/speaker.svg`.
    Speaker,
    /// `assets/icons/search.svg`.
    Search,
    /// `assets/icons/plus.svg`.
    Plus,
    /// `assets/icons/gear.svg`.
    Gear,
}

impl Icon {
    /// Every icon, in the mock's order.
    pub const ALL: [Self; 26] = [
        Self::Chev,
        Self::Back,
        Self::Home,
        Self::Nc,
        Self::Ambient,
        Self::Off,
        Self::Bolt,
        Self::Warn,
        Self::Info,
        Self::Sound,
        Self::Hand,
        Self::Battery,
        Self::Link,
        Self::Ear,
        Self::Find,
        Self::About,
        Self::Heart,
        Self::Steps,
        Self::Moon,
        Self::Bell,
        Self::Lock,
        Self::Trash,
        Self::Speaker,
        Self::Search,
        Self::Plus,
        Self::Gear,
    ];

    /// The SVG source, with `currentColor` still in it.
    pub const fn source(self) -> &'static str {
        match self {
            Self::Chev => include_str!("../../assets/icons/chev.svg"),
            Self::Back => include_str!("../../assets/icons/back.svg"),
            Self::Home => include_str!("../../assets/icons/home.svg"),
            Self::Nc => include_str!("../../assets/icons/nc.svg"),
            Self::Ambient => include_str!("../../assets/icons/ambient.svg"),
            Self::Off => include_str!("../../assets/icons/off.svg"),
            Self::Bolt => include_str!("../../assets/icons/bolt.svg"),
            Self::Warn => include_str!("../../assets/icons/warn.svg"),
            Self::Info => include_str!("../../assets/icons/info.svg"),
            Self::Sound => include_str!("../../assets/icons/sound.svg"),
            Self::Hand => include_str!("../../assets/icons/hand.svg"),
            Self::Battery => include_str!("../../assets/icons/battery.svg"),
            Self::Link => include_str!("../../assets/icons/link.svg"),
            Self::Ear => include_str!("../../assets/icons/ear.svg"),
            Self::Find => include_str!("../../assets/icons/find.svg"),
            Self::About => include_str!("../../assets/icons/about.svg"),
            Self::Heart => include_str!("../../assets/icons/heart.svg"),
            Self::Steps => include_str!("../../assets/icons/steps.svg"),
            Self::Moon => include_str!("../../assets/icons/moon.svg"),
            Self::Bell => include_str!("../../assets/icons/bell.svg"),
            Self::Lock => include_str!("../../assets/icons/lock.svg"),
            Self::Trash => include_str!("../../assets/icons/trash.svg"),
            Self::Speaker => include_str!("../../assets/icons/speaker.svg"),
            Self::Search => include_str!("../../assets/icons/search.svg"),
            Self::Plus => include_str!("../../assets/icons/plus.svg"),
            Self::Gear => include_str!("../../assets/icons/gear.svg"),
        }
    }
}

/// The device drawings of the mock (`ART`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Art {
    /// `assets/art/headphones.svg`.
    Headphones,
    /// `assets/art/earbuds.svg`.
    Earbuds,
    /// `assets/art/watch.svg`.
    Watch,
    /// `assets/art/mic.svg`.
    Mic,
}

impl Art {
    /// Every drawing, in the mock's order.
    pub const ALL: [Self; 4] = [Self::Headphones, Self::Earbuds, Self::Watch, Self::Mic];

    /// The SVG source, with `currentColor` and `var(--card)` still in it.
    pub const fn source(self) -> &'static str {
        match self {
            Self::Headphones => include_str!("../../assets/art/headphones.svg"),
            Self::Earbuds => include_str!("../../assets/art/earbuds.svg"),
            Self::Watch => include_str!("../../assets/art/watch.svg"),
            Self::Mic => include_str!("../../assets/art/mic.svg"),
        }
    }
}

/// How a drawing is dressed, from the mock's three uses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ArtStyle {
    /// The hero: stroke 3, filled with the card colour, and a CSS `drop-shadow()` applied when
    /// rasterised (mock :217). `drop_shadow` is `(dy, blur, alpha)` of the black shadow, in CSS
    /// pixels of the drawing's box (the mock has `0 18px 30px` at 28%).
    Stage {
        /// The shadow as `(dy, blur, alpha)`.
        drop_shadow: (f32, f32, f32),
    },
    /// A device card's drawing: stroke 3, filled with the card colour (mock :290). Its shadow is
    /// the caller's.
    Card,
    /// The sidebar chip: stroke 8, no fill (mock :786).
    Chip,
}

/// The side of the drawing's viewBox, in its own units (all four are 120 by 120).
const ART_VIEWBOX: f32 = 120.0;
/// Largest raster side. A texture past this is a bug in the caller.
const MAX_RASTER: f32 = 8192.0;

/// `color` as an SVG paint: `#rrggbb`, or `rgba()` with the unmultiplied channels when not opaque.
fn css_color(color: Color32) -> String {
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    if a == u8::MAX {
        format!("#{r:02x}{g:02x}{b:02x}")
    } else {
        format!("rgba({r},{g},{b},{:.3})", f32::from(a) / 255.0)
    }
}

/// The icon's SVG with `currentColor` replaced by `color`.
pub fn icon_source(icon: Icon, color: Color32) -> String {
    icon.source().replace("currentColor", &css_color(color))
}

/// The drawing's SVG for `style`, `stroke` replacing `currentColor` and `card` replacing
/// `var(--card)`, for a box of `px` CSS pixels (which scales a `Stage` shadow).
pub fn art_source(art: Art, style: ArtStyle, stroke: Color32, card: Color32, px: f32) -> String {
    let src = art.source();
    match style {
        ArtStyle::Chip => src
            // Like the mock's JS `replace`, only the first (root) stroke width.
            .replacen(r#"stroke-width="3""#, r#"stroke-width="8""#, 1)
            .replace(r#"fill="var(--card)""#, r#"fill="none""#)
            .replace("currentColor", &css_color(stroke)),
        ArtStyle::Card => dress(src, stroke, card),
        ArtStyle::Stage {
            drop_shadow: (dy, blur, alpha),
        } => {
            let dressed = dress(src, stroke, card);
            // CSS pixels of the box to viewBox units.
            let k = if px > 0.0 { ART_VIEWBOX / px } else { 1.0 };
            let filter = format!(
                concat!(
                    r##"<defs><filter id="ds" x="-50%" y="-50%" width="200%" height="200%">"##,
                    r##"<feDropShadow dx="0" dy="{dy}" stdDeviation="{sd}" "##,
                    r##"flood-color="#000000" flood-opacity="{alpha}"/></filter></defs>"##,
                    r##"<g filter="url(#ds)">"##,
                ),
                dy = dy * k,
                // CSS blur radius is two standard deviations (css-backgrounds-3).
                sd = blur / 2.0 * k,
                alpha = alpha,
            );
            // Wrap the shapes after the root tag; the root's own attributes stay on the root.
            match (dressed.find('>'), dressed.rfind("</svg>")) {
                (Some(open), Some(close)) if open < close => format!(
                    "{}{}{}</g>{}",
                    &dressed[..=open],
                    filter,
                    &dressed[open + 1..close],
                    &dressed[close..]
                ),
                _ => dressed,
            }
        }
    }
}

fn dress(src: &str, stroke: Color32, card: Color32) -> String {
    src.replace("currentColor", &css_color(stroke))
        .replace("var(--card)", &css_color(card))
}

/// The raster's side in device pixels for a box of `px` points at `pixels_per_point`, or `None`
/// when that is not a usable size (zero, negative, NaN, or past 8192).
pub fn raster_size(px: f32, pixels_per_point: f32) -> Option<u32> {
    let side = (px * pixels_per_point).round();
    (1.0..=MAX_RASTER).contains(&side).then_some(side as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Color32;

    // derived-doc: design/mock/index.html:786: the sidebar chip is the art with
    // `stroke-width="3"` replaced by 8 and every `fill="var(--card)"` by `fill="none"`.
    #[test]
    fn chip_style_has_no_fill() {
        let s = art_source(
            Art::Headphones,
            ArtStyle::Chip,
            Color32::WHITE,
            Color32::RED,
            40.0,
        );
        assert!(!s.contains("var(--card)"));
        assert!(!s.contains("#ff0000"), "no card colour is used: {s}");
        assert!(s.contains(r#"stroke-width="8""#));
        assert!(!s.contains(r#"stroke-width="3""#));
        assert_eq!(
            s.matches(r#"fill="none""#).count(),
            1 + 2,
            "root + 2 rects: {s}"
        );
    }

    // derived-doc: design/mock/index.html:515, :290.
    #[test]
    fn card_style_fills_with_the_card_colour() {
        let s = art_source(
            Art::Headphones,
            ArtStyle::Card,
            Color32::WHITE,
            Color32::from_rgb(1, 2, 3),
            68.0,
        );
        assert!(s.contains(r##"fill="#010203""##));
        assert!(s.contains(r##"stroke="#ffffff""##));
        assert!(!s.contains("currentColor") && !s.contains("var(--card)"));
        assert!(!s.contains("<filter"));
    }

    // derived-doc: design/mock/index.html:217: the hero's `drop-shadow(0 18px 30px rgba(0,0,0,.28))`
    // is in CSS pixels of the 170 px box; the 120-unit viewBox is 120/170 of that.
    #[test]
    fn stage_style_adds_a_drop_shadow_filter() {
        let s = art_source(
            Art::Headphones,
            ArtStyle::Stage {
                drop_shadow: (18.0, 30.0, 0.28),
            },
            Color32::WHITE,
            Color32::BLUE,
            170.0,
        );
        assert!(s.contains("<filter"));
        assert!(s.contains(r#"flood-opacity="0.28""#));
        let attr = |name: &str| -> f32 {
            let rest = s.split(&format!(r#"{name}=""#)).nth(1).unwrap();
            rest.split('"').next().unwrap().parse().unwrap()
        };
        assert!((attr("dy") - 18.0 * 120.0 / 170.0).abs() < 1e-4, "{s}");
        assert!(
            (attr("stdDeviation") - 15.0 * 120.0 / 170.0).abs() < 1e-4,
            "{s}"
        );
        assert!(s.contains(r#"filter="url(#ds)""#));
    }

    // derived-doc: https://www.w3.org/TR/SVG11/coords.html#ViewBoxAttribute: the viewBox scales
    // to the target size; a 170 px box at 2 pixels per point is 340 device pixels.
    #[test]
    fn raster_size_follows_ppp() {
        assert_eq!(raster_size(170.0, 2.0), Some(340));
        assert_eq!(raster_size(14.0, 1.0), Some(14));
        assert_eq!(raster_size(16.0, 1.5), Some(24));
        assert_eq!(raster_size(0.0, 2.0), None);
        assert_eq!(raster_size(f32::NAN, 2.0), None);
        assert_eq!(raster_size(100_000.0, 2.0), None);
    }

    #[test]
    fn icon_colour_replaces_current_colour() {
        let s = icon_source(Icon::Bolt, Color32::from_rgb(255, 128, 0));
        assert!(s.contains(r##"fill="#ff8000""##), "{s}");
        assert!(!s.contains("currentColor"));
        let t = icon_source(Icon::Bolt, Color32::from_rgba_unmultiplied(255, 0, 0, 128));
        assert!(t.contains("rgba(255,0,0,0.502)"), "{t}");
    }
}
