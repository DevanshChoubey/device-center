//! The mock's SVG icons and device drawings.
//!
//! The sources are the mock's own markup (`design/mock/index.html`, commit 3c2d043: icons
//! :489-512, :393, :396, :397; drawings :514-518), one file each under `assets/`, with an
//! `xmlns` added because a standalone SVG needs it. `currentColor` and `var(--card)` are
//! substituted before rasterising, since an SVG file outside a page has no CSS to resolve them.

use std::collections::HashMap;

use egui::load::SizeHint;
use egui::{Color32, ColorImage, Context, TextureHandle, TextureOptions};

/// The 31 icons of the mock: the 27 of the first mock and the Add flow's four (`I2`, design/mock/
/// index.html:1123-1128, commit ad7aa27).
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
    /// `assets/icons/wind.svg`.
    Wind,
    /// `assets/icons/adaptive.svg`.
    Adaptive,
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
    /// `assets/icons/bt.svg` (the Add flow's Bluetooth mark, design/mock/index.html:1124 `I2.bt`).
    Bt,
    /// `assets/icons/check.svg` (`I2.check`, :1125).
    Check,
    /// `assets/icons/cross.svg` (`I2.cross`, :1126).
    Cross,
    /// `assets/icons/dot.svg` (`I2.dot`, :1127).
    Dot,
    /// `assets/icons/unlink.svg`: the tray's Disconnect button (`IF.unlink`, New features,
    /// approved by the owner 2026-12-05).
    Unlink,
    /// `assets/icons/mic.svg` (design/mock/index.html `IF.mic`).
    Microphone,
    /// `assets/icons/mouse.svg` (design/mock/batteries.js `ICON.mouse`).
    Mouse,
    /// `assets/icons/keyboard.svg` (design/mock/batteries.js `ICON.keyboard`).
    Keyboard,
    /// `assets/icons/controller.svg` (design/mock/batteries.js `ICON.controller`).
    Controller,
    /// `assets/icons/headset.svg` (design/mock/batteries.js `ICON.headset`).
    Headset,
    /// `assets/icons/earbuds.svg` (design/mock/batteries.js `ICON.earbuds`).
    Earbuds,
    /// `assets/icons/stylus.svg` (design/mock/batteries.js `ICON.stylus`).
    Stylus,
    /// `assets/icons/putback.svg` (design/mock/inputs.js `ICO.back`).
    PutBack,
    /// `assets/icons/depth.svg` (design/mock/inputs.js `ICO.depth`).
    Depth,
}

impl Icon {
    /// Every icon, in the mock's order.
    pub const ALL: [Self; 42] = [
        Self::Chev,
        Self::Back,
        Self::Home,
        Self::Nc,
        Self::Ambient,
        Self::Wind,
        Self::Adaptive,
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
        Self::Bt,
        Self::Check,
        Self::Cross,
        Self::Dot,
        Self::Unlink,
        Self::Microphone,
        Self::Mouse,
        Self::Keyboard,
        Self::Controller,
        Self::Headset,
        Self::Earbuds,
        Self::Stylus,
        Self::PutBack,
        Self::Depth,
    ];

    /// The SVG source, with `currentColor` still in it.
    pub const fn source(self) -> &'static str {
        match self {
            Self::Chev => include_str!("../../assets/icons/chev.svg"),
            Self::Back => include_str!("../../assets/icons/back.svg"),
            Self::Home => include_str!("../../assets/icons/home.svg"),
            Self::Nc => include_str!("../../assets/icons/nc.svg"),
            Self::Ambient => include_str!("../../assets/icons/ambient.svg"),
            Self::Wind => include_str!("../../assets/icons/wind.svg"),
            Self::Adaptive => include_str!("../../assets/icons/adaptive.svg"),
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
            Self::Bt => include_str!("../../assets/icons/bt.svg"),
            Self::Check => include_str!("../../assets/icons/check.svg"),
            Self::Cross => include_str!("../../assets/icons/cross.svg"),
            Self::Dot => include_str!("../../assets/icons/dot.svg"),
            Self::Unlink => include_str!("../../assets/icons/unlink.svg"),
            Self::Microphone => include_str!("../../assets/icons/mic.svg"),
            Self::Mouse => include_str!("../../assets/icons/mouse.svg"),
            Self::Keyboard => include_str!("../../assets/icons/keyboard.svg"),
            Self::Controller => include_str!("../../assets/icons/controller.svg"),
            Self::Headset => include_str!("../../assets/icons/headset.svg"),
            Self::Earbuds => include_str!("../../assets/icons/earbuds.svg"),
            Self::Stylus => include_str!("../../assets/icons/stylus.svg"),
            Self::PutBack => include_str!("../../assets/icons/putback.svg"),
            Self::Depth => include_str!("../../assets/icons/depth.svg"),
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
    /// `assets/art/mouse.svg` (design/mock/inputs.js `ART_IN`).
    Mouse,
    /// `assets/art/keyboard.svg`.
    Keyboard,
    /// `assets/art/buttons.svg` (design/mock/inputs.js `mouseArt`): a mouse from above, for the numbers of its
    /// buttons.
    Buttons,
}

impl Art {
    /// Every drawing, in the mock's order.
    pub const ALL: [Self; 7] = [
        Self::Headphones,
        Self::Earbuds,
        Self::Watch,
        Self::Mic,
        Self::Mouse,
        Self::Keyboard,
        Self::Buttons,
    ];

    /// The SVG source, with `currentColor` and `var(--card)` still in it.
    pub const fn source(self) -> &'static str {
        match self {
            Self::Headphones => include_str!("../../assets/art/headphones.svg"),
            Self::Earbuds => include_str!("../../assets/art/earbuds.svg"),
            Self::Watch => include_str!("../../assets/art/watch.svg"),
            Self::Mic => include_str!("../../assets/art/mic.svg"),
            Self::Mouse => include_str!("../../assets/art/mouse.svg"),
            Self::Keyboard => include_str!("../../assets/art/keyboard.svg"),
            Self::Buttons => include_str!("../../assets/art/buttons.svg"),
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
    /// A device card's drawing: stroke 3, filled with the card colour, with the mock's
    /// `drop-shadow(0 8px 14px rgba(0,0,0,.25))` (:290); build it with [`ArtStyle::card`].
    Card {
        /// The shadow as `(dy, blur, alpha)`.
        drop_shadow: (f32, f32, f32),
    },
    /// The sidebar chip: stroke 8, no fill (mock :789, commit 2428585).
    Chip,
}

impl ArtStyle {
    /// The card drawing as the mock has it (design/mock/index.html:290).
    pub const fn card() -> Self {
        Self::Card {
            drop_shadow: (8.0, 14.0, 0.25),
        }
    }
}

/// The reach of a drawing's shadow past its box on every side, in CSS pixels: the offset plus
/// three standard deviations (a Gaussian is under 0.3% beyond that), rounded up. The texture of
/// a shadowed drawing is the box plus this margin on each side, with the art unmoved in the
/// middle; callers draw the texture over the box expanded by this much. `Chip` has none.
pub fn shadow_margin(style: ArtStyle) -> f32 {
    match style {
        ArtStyle::Stage { drop_shadow } | ArtStyle::Card { drop_shadow } => {
            let (dy, blur, _) = drop_shadow;
            (dy.abs() + 3.0 * blur).ceil().max(0.0)
        }
        ArtStyle::Chip => 0.0,
    }
}

/// The side of the drawing's viewBox, in its own units (all are 120 by 120).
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
        ArtStyle::Card {
            drop_shadow: shadow,
        }
        | ArtStyle::Stage {
            drop_shadow: shadow,
        } => {
            let (dy, blur, alpha) = shadow;
            let dressed = dress(src, stroke, card);
            // CSS pixels of the box to viewBox units.
            let k = if px > 0.0 { ART_VIEWBOX / px } else { 1.0 };
            // The canvas grows by the shadow's reach on every side; the art keeps its size and
            // place (it is still at 0..120 in user units, the viewBox now starts at -m).
            let m = shadow_margin(style) * k;
            let w = ART_VIEWBOX + 2.0 * m;
            let dressed = dressed.replacen(
                r#"viewBox="0 0 120 120""#,
                &format!(r#"viewBox="{} {} {w} {w}""#, -m, -m),
                1,
            );
            let filter = format!(
                concat!(
                    r##"<defs><filter id="ds" filterUnits="userSpaceOnUse" "##,
                    r##"x="{x}" y="{x}" width="{w}" height="{w}">"##,
                    r##"<feDropShadow dx="0" dy="{dy}" stdDeviation="{sd}" "##,
                    r##"flood-color="#000000" flood-opacity="{alpha}"/></filter></defs>"##,
                    r##"<g filter="url(#ds)">"##,
                ),
                x = -m,
                w = w,
                dy = dy * k,
                // For `filter: drop-shadow()` the third length is the standard deviation itself
                // (Filter Effects 1, section 13.1.10, ED 22 Sep 2026), unlike `box-shadow`.
                sd = blur * k,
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

fn default_of<T: Default>() -> T {
    T::default()
}

/// Rasterises SVG `source` into a `side` by `side` image (the drawings and icons are square).
///
/// # Errors
/// The renderer's message when the source is not a valid SVG or the size cannot be allocated.
pub(crate) fn rasterise(source: &str, side: u32) -> Result<ColorImage, String> {
    egui_extras::image::load_svg_bytes_with_size(
        source.as_bytes(),
        SizeHint::Size {
            width: side,
            height: side,
            maintain_aspect_ratio: true,
        },
        // The renderer's default options; its type lives in resvg, which is not a direct dependency.
        &default_of(),
    )
}

/// What a cached texture was made from. Floats are keyed by their bits.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Key {
    Icon {
        icon: Icon,
        color: Color32,
        px: u32,
        ppp: u32,
    },
    Art {
        art: Art,
        style: StyleKey,
        stroke: Color32,
        card: Color32,
        px: u32,
        ppp: u32,
    },
}

/// [`ArtStyle`] as a hashable key.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum StyleKey {
    Stage([u32; 3]),
    Card([u32; 3]),
    Chip,
}

impl StyleKey {
    fn of(style: ArtStyle) -> Self {
        let bits = |(a, b, c): (f32, f32, f32)| [a.to_bits(), b.to_bits(), c.to_bits()];
        match style {
            ArtStyle::Stage { drop_shadow } => Self::Stage(bits(drop_shadow)),
            ArtStyle::Card { drop_shadow } => Self::Card(bits(drop_shadow)),
            ArtStyle::Chip => Self::Chip,
        }
    }
}

/// Textures of the mock's icons and drawings, rasterised once per distinct request.
///
/// The key is the variant, style, colours, size and `pixels_per_point`, so a change of any of
/// them makes a new texture, and the SVG is built only on a miss. There is no eviction: the set
/// is fixed and small (26 icons, 4 drawings, a handful of sizes, colours and scales), so it
/// stays bounded for the session. A failed rasterisation is cached as a blank texture too.
#[derive(Default)]
pub struct Svgs {
    cache: HashMap<Key, TextureHandle>,
}

impl Svgs {
    /// The icon in `color` for a box of `px` points.
    pub fn icon(&mut self, ctx: &Context, icon: Icon, color: Color32, px: f32) -> TextureHandle {
        let key = Key::Icon {
            icon,
            color,
            px: px.to_bits(),
            ppp: ctx.pixels_per_point().to_bits(),
        };
        self.get(ctx, key, px, || icon_source(icon, color))
    }

    /// The drawing in `style` for a box of `px` points. `stroke` replaces `currentColor` and
    /// `card` replaces `var(--card)`.
    ///
    /// A shadowed style returns a texture larger than the box by [`shadow_margin`] on every
    /// side: draw it over the box expanded by that margin.
    pub fn art(
        &mut self,
        ctx: &Context,
        art: Art,
        style: ArtStyle,
        stroke: Color32,
        card: Color32,
        px: f32,
    ) -> TextureHandle {
        let key = Key::Art {
            art,
            style: StyleKey::of(style),
            stroke,
            card,
            px: px.to_bits(),
            ppp: ctx.pixels_per_point().to_bits(),
        };
        let total = px + 2.0 * shadow_margin(style);
        self.get(ctx, key, total, || art_source(art, style, stroke, card, px))
    }

    /// The cached texture for `key`, or the one rasterised from `source()` at `total` points.
    fn get(
        &mut self,
        ctx: &Context,
        key: Key,
        total: f32,
        source: impl FnOnce() -> String,
    ) -> TextureHandle {
        if let Some(tex) = self.cache.get(&key) {
            return tex.clone();
        }
        let image = raster_size(total, ctx.pixels_per_point())
            .ok_or_else(|| format!("no usable raster size for {total} points"))
            .and_then(|side| rasterise(&source(), side));
        let image = image.unwrap_or_else(|err| {
            // The sources are fixed assets, so this is a bug; draw nothing rather than panic.
            tracing::error!(%err, "svg did not rasterise");
            ColorImage::filled([1, 1], Color32::TRANSPARENT)
        });
        let tex = ctx.load_texture("svg", image, TextureOptions::LINEAR);
        self.cache.insert(key, tex.clone());
        tex
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Color32;

    // derived-doc: design/mock/index.html:789, commit 2428585: the sidebar chip is the art with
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

    // derived-doc: design/mock/index.html:517, commit 2428585, :290.
    #[test]
    fn card_style_fills_with_the_card_colour() {
        let s = art_source(
            Art::Headphones,
            ArtStyle::card(),
            Color32::WHITE,
            Color32::from_rgb(1, 2, 3),
            68.0,
        );
        assert!(s.contains(r##"fill="#010203""##));
        assert!(s.contains(r##"stroke="#ffffff""##));
        assert!(!s.contains("currentColor") && !s.contains("var(--card)"));
    }

    /// The numeric value of the first `name="..."` attribute in `s`.
    fn attr(s: &str, name: &str) -> f32 {
        let rest = s.split(&format!(r#"{name}=""#)).nth(1).unwrap();
        rest.split('"').next().unwrap().parse().unwrap()
    }

    // derived-doc: design/mock/index.html:217, commit 2428585: the hero's `drop-shadow(0 18px 30px rgba(0,0,0,.28))`
    // is in CSS pixels of the 170 px box; the 120-unit viewBox is 120/170 of that.
    // derived-doc: https://drafts.csswg.org/filter-effects-1/#funcdef-filter-drop-shadow, section
    // 13.1.10 (Editor's Draft of 22 Sep 2026, read 2026-11-30): the equivalent markup is
    // `<feGaussianBlur stdDeviation="[radius]"/>`, and section 6.1 says the third length is "the
    // standard deviation instead of blur radius". So stdDeviation is the 30 px itself, not 15.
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
        assert!((attr(&s, "flood-opacity") - 0.28).abs() < 1e-6, "{s}");
        assert!((attr(&s, "dy") - 18.0 * 120.0 / 170.0).abs() < 1e-4, "{s}");
        assert!(
            (attr(&s, "stdDeviation") - 30.0 * 120.0 / 170.0).abs() < 1e-4,
            "{s}"
        );
        assert!(s.contains(r#"filter="url(#ds)""#));
    }

    // The shadow is not clipped to the art's box in CSS, so the texture is the box plus a margin
    // of the shadow's reach (offset plus three standard deviations) on every side.
    // derived-doc: https://drafts.csswg.org/filter-effects-1/#funcdef-filter-drop-shadow (a
    // Gaussian is under 0.3% beyond three standard deviations; Gaussian definition, filter
    // effects 1 section 13.1.10).
    #[test]
    fn shadow_margin_is_offset_plus_three_sigma() {
        let hero = ArtStyle::Stage {
            drop_shadow: (18.0, 30.0, 0.28),
        };
        assert_eq!(shadow_margin(hero), 108.0);
        assert_eq!(shadow_margin(ArtStyle::card()), 8.0 + 42.0);
        assert_eq!(shadow_margin(ArtStyle::Chip), 0.0);
    }

    // The mock (design/mock/index.html:217) does not clip the hero's shadow at the art's 170 px
    // box. Below the box the shadow is still visible and fades out smoothly to nothing at the
    // texture's edge, with no hard step at the old boundary.
    // derived-doc: https://drafts.csswg.org/filter-effects-1/#funcdef-filter-drop-shadow: the
    // shadow is the art's alpha, offset by dy and blurred with sigma 30, so 31 px below the
    // headphones' bottom edge (y = 98/120 of 170 = 139 px) it is still well inside one sigma.
    #[test]
    fn hero_shadow_below_the_art_box_is_not_clipped() {
        let style = ArtStyle::Stage {
            drop_shadow: (18.0, 30.0, 0.28),
        };
        let margin = shadow_margin(style);
        let side = (170.0 + 2.0 * margin) as u32;
        let src = art_source(Art::Headphones, style, Color32::WHITE, Color32::BLUE, 170.0);
        let img = rasterise(&src, side).unwrap();
        assert_eq!(img.size, [side as usize, side as usize]);
        // The column under the left ear cup (x = 25 of 120 units, so 25 * 170 / 120 px in).
        let col = (margin + 25.0 * 170.0 / 120.0) as usize;
        let alpha = |y: usize| i32::from(img.pixels[y * side as usize + col].a());
        let boundary = (margin + 170.0) as usize;
        assert!(
            alpha(boundary + 1) >= 4,
            "shadow vanishes at the old boundary"
        );
        assert!(
            (alpha(boundary - 1) - alpha(boundary + 1)).abs() <= 3,
            "hard edge at the old boundary"
        );
        assert!(alpha(boundary + 40) < alpha(boundary + 1), "it fades");
        assert!(
            alpha(side as usize - 1) <= 2,
            "it has faded out at the edge"
        );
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

    /// `set_pixels_per_point` applies from the next pass, so run one.
    fn set_ppp(ctx: &egui::Context, ppp: f32) {
        ctx.set_pixels_per_point(ppp);
        drain(ctx);
    }

    /// Takes the pending texture uploads, which egui insists are handled before it is dropped.
    fn drain(ctx: &egui::Context) {
        ctx.run_ui(egui::RawInput::default(), |_| {})
            .textures_delta
            .clear();
    }

    // derived-doc: https://www.w3.org/TR/SVG11/coords.html#ViewBoxAttribute (the viewBox scales to
    // the target size): a 170 px drawing at 2 pixels per point is 340 by 340 device pixels.
    #[test]
    fn svg_rasterises_at_ppp() {
        let ctx = egui::Context::default();
        set_ppp(&ctx, 2.0);
        assert_eq!(ctx.pixels_per_point(), 2.0);
        let mut svgs = Svgs::default();
        let tex = svgs.art(
            &ctx,
            Art::Headphones,
            ArtStyle::Chip,
            Color32::WHITE,
            Color32::BLUE,
            170.0,
        );
        assert_eq!(tex.size(), [340, 340]);
        // A shadowed drawing adds its margin on every side (and nothing else changes).
        let hero = ArtStyle::Stage {
            drop_shadow: (18.0, 30.0, 0.28),
        };
        let tex = svgs.art(
            &ctx,
            Art::Headphones,
            hero,
            Color32::WHITE,
            Color32::BLUE,
            170.0,
        );
        assert_eq!(tex.size(), [772, 772], "(170 + 2 * 108) * 2");
        drain(&ctx);
    }

    // derived-doc: design/mock/index.html:494 (commit 2428585): `nc` is a ring and a disc of
    // `currentColor` filling the middle of its 26 unit box, so the centre pixel is the colour.
    #[test]
    fn icon_centre_pixel_has_the_colour() {
        let src = icon_source(Icon::Nc, Color32::from_rgb(255, 0, 0));
        let img = rasterise(&src, 26).unwrap();
        assert_eq!(img.size, [26, 26]);
        assert_eq!(img.pixels[13 * 26 + 13], Color32::from_rgb(255, 0, 0));
        // The corner is outside the drawing.
        assert_eq!(img.pixels[0], Color32::TRANSPARENT);
    }

    #[test]
    fn same_arguments_share_one_texture_and_others_do_not() {
        let ctx = egui::Context::default();
        let mut svgs = Svgs::default();
        let a = svgs.icon(&ctx, Icon::Bolt, Color32::WHITE, 16.0);
        let b = svgs.icon(&ctx, Icon::Bolt, Color32::WHITE, 16.0);
        assert_eq!(a.id(), b.id());
        let other_colour = svgs.icon(&ctx, Icon::Bolt, Color32::BLACK, 16.0);
        let other_size = svgs.icon(&ctx, Icon::Bolt, Color32::WHITE, 20.0);
        assert_ne!(a.id(), other_colour.id());
        assert_ne!(a.id(), other_size.id());
        set_ppp(&ctx, 2.0);
        let other_ppp = svgs.icon(&ctx, Icon::Bolt, Color32::WHITE, 16.0);
        assert_ne!(a.id(), other_ppp.id());
        assert_eq!(other_ppp.size(), [32, 32]);
        drain(&ctx);
    }

    // derived-doc: design/mock/index.html:290, commit 2428585 (`drop-shadow(0 8px 14px rgba(0,0,0,.25))`).
    #[test]
    fn card_style_carries_the_mocks_shadow() {
        assert_eq!(
            ArtStyle::card(),
            ArtStyle::Card {
                drop_shadow: (8.0, 14.0, 0.25)
            }
        );
        let s = art_source(
            Art::Watch,
            ArtStyle::card(),
            Color32::WHITE,
            Color32::BLUE,
            68.0,
        );
        assert!(s.contains("<filter"));
        // 68 px box: the viewBox is 120/68 of CSS pixels.
        assert!((attr(&s, "dy") - 8.0 * 120.0 / 68.0).abs() < 1e-4, "{s}");
        assert!(
            (attr(&s, "stdDeviation") - 14.0 * 120.0 / 68.0).abs() < 1e-4,
            "{s}"
        );
        assert!((attr(&s, "flood-opacity") - 0.25).abs() < 1e-6, "{s}");
    }
}
