//! Colour tokens: the mock's `:root` and `[data-theme="dark"]` variables, and the device tones.

use egui::Color32;

/// Light or dark. Follows the system theme and defaults to dark (mock `body data-theme="dark"`,
/// design/mock/index.html:388).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeMode {
    /// The default.
    #[default]
    Dark,
    /// The light theme.
    Light,
}

impl ThemeMode {
    /// The mode for `ctx.system_theme()`: dark when the system does not say.
    pub fn from_system(theme: Option<egui::Theme>) -> Self {
        match theme {
            Some(egui::Theme::Light) => Self::Light,
            Some(egui::Theme::Dark) | None => Self::Dark,
        }
    }
}

/// How the window is drawn (NOTES.md, "Window material").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Material {
    /// A solid window background (GNOME's `window_bg` when the desktop cannot blur).
    #[default]
    Solid,
    /// A translucent window background over a blurred desktop.
    Translucent,
}

impl Material {
    /// The material the window draws: [`Material::Solid`] on every platform in M2. The plan keeps
    /// [`Material::Translucent`] for M3 and says "Material is always 'Linux, no desktop blur'"
    /// (docs/superpowers/plans/2026-11-30-m2-app-shell.md:250, :74-75; Windows and macOS
    /// vibrancy is M3, :50).
    pub fn native() -> Self {
        Self::Solid
    }
}

/// The mock's colour variables for one theme and material. Translucent colours are
/// premultiplied, as egui draws them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    /// Whether this is the dark theme's palette, set by the theme (`[data-theme="dark"]`,
    /// design/mock/index.html:41, commit 2428585), not worked out from a colour.
    dark: bool,
    /// `--window`.
    pub window: Color32,
    /// `--glass`.
    pub glass: Color32,
    /// `--glass-hi`.
    pub glass_hi: Color32,
    /// `--line`.
    pub line: Color32,
    /// `--surface`.
    pub surface: Color32,
    /// `--surface-2`.
    pub surface_2: Color32,
    /// `--surface-3`.
    pub surface_3: Color32,
    /// `--card`.
    pub card: Color32,
    /// `--text`.
    pub text: Color32,
    /// `--text-2`.
    pub text_2: Color32,
    /// `--text-3`.
    pub text_3: Color32,
    /// `--sep`.
    pub sep: Color32,
    /// `--fill`.
    pub fill: Color32,
    /// `--fill-2`.
    pub fill_2: Color32,
    /// `--accent`.
    pub accent: Color32,
    /// `--green`.
    pub green: Color32,
    /// `--orange`.
    pub orange: Color32,
    /// `--red`.
    pub red: Color32,
    /// `--orange-text`: stale, lost and warning text and icons.
    pub orange_text: Color32,
    /// `--red-text`: failure lines, Forget, the red button fill.
    pub red_text: Color32,
    /// `--green-text`: the ok tag, a done step, the charging bolt fill.
    pub green_text: Color32,
    /// `--on-tone`: the label on the selected mode, on any device tone.
    pub on_tone: Color32,
    /// `--on-accent`: the label on a primary button.
    pub on_accent: Color32,
    /// `--on-status`: a label or glyph on a `--red-text` or `--green-text` fill.
    pub on_status: Color32,
    /// `--on-orange`: the Home badge number on the orange fill.
    pub on_orange: Color32,
    /// `--focus`: the keyboard focus ring (the accent).
    pub focus: Color32,
    /// `--text-2a`: secondary text. Replaces `--text-2`, which stays only because a test pins it.
    pub text_2a: Color32,
    /// `--text-3a`: large or UI-part grey only, never small text. Replaces `--text-3`.
    pub text_3a: Color32,
}

impl Palette {
    /// Whether this is the dark theme's palette (either material: they differ only in the window
    /// background). For the few things that differ by theme beyond colour, such as the dialog's
    /// shadow (design/mock/index.html:37, :60).
    pub fn is_dark(&self) -> bool {
        self.dark
    }
}

const fn c(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied_const(r, g, b, a)
}

// derived-doc: design/mock/index.html:12-40, commit 2428585 (`:root`, the light theme).
const LIGHT: Palette = Palette {
    dark: false,
    window: c(247, 248, 252, 214),
    glass: c(255, 255, 255, 140),
    glass_hi: c(255, 255, 255, 230),
    line: c(20, 24, 40, 20),
    surface: c(255, 255, 255, 235),
    surface_2: c(20, 24, 40, 11),
    surface_3: c(20, 24, 40, 20),
    card: c(255, 255, 255, 255),
    text: c(18, 20, 27, 255),
    text_2: c(18, 20, 27, 153),
    text_3: c(18, 20, 27, 92),
    sep: c(18, 20, 27, 18),
    fill: c(18, 20, 27, 15),
    fill_2: c(18, 20, 27, 31),
    accent: c(79, 93, 255, 255),
    green: c(34, 180, 85, 255),
    orange: c(240, 138, 0, 255),
    red: c(229, 55, 45, 255),
    orange_text: c(0x8f, 0x4b, 0x00, 255),
    red_text: c(0xc6, 0x2d, 0x24, 255),
    green_text: c(0x0f, 0x6b, 0x34, 255),
    on_tone: c(0x14, 0x16, 0x3a, 255),
    on_accent: c(255, 255, 255, 255),
    on_status: c(255, 255, 255, 255),
    on_orange: c(0x1f, 0x11, 0x00, 255),
    focus: c(79, 93, 255, 255),
    text_2a: c(18, 20, 27, 168),
    text_3a: c(18, 20, 27, 138),
};

// derived-doc: design/mock/index.html:41-61, commit 2428585 (`[data-theme="dark"]`).
const DARK: Palette = Palette {
    dark: true,
    window: c(20, 22, 30, 209),
    glass: c(255, 255, 255, 18),
    glass_hi: c(255, 255, 255, 41),
    line: c(255, 255, 255, 23),
    surface: c(255, 255, 255, 14),
    surface_2: c(255, 255, 255, 13),
    surface_3: c(255, 255, 255, 26),
    card: c(35, 38, 51, 255),
    text: c(243, 244, 248, 255),
    text_2: c(236, 238, 246, 158),
    text_3: c(236, 238, 246, 92),
    sep: c(255, 255, 255, 18),
    fill: c(255, 255, 255, 18),
    fill_2: c(255, 255, 255, 36),
    accent: c(128, 144, 255, 255),
    green: c(61, 220, 111, 255),
    orange: c(255, 170, 51, 255),
    red: c(255, 90, 80, 255),
    orange_text: c(0xff, 0xaa, 0x33, 255),
    red_text: c(0xff, 0x5a, 0x50, 255),
    green_text: c(0x3d, 0xdc, 0x6f, 255),
    on_tone: c(0x14, 0x16, 0x3a, 255),
    on_accent: c(0x14, 0x16, 0x3a, 255),
    on_status: c(0x14, 0x16, 0x3a, 255),
    on_orange: c(0x1f, 0x11, 0x00, 255),
    focus: c(128, 144, 255, 255),
    text_2a: c(236, 238, 246, 204),
    text_3a: c(236, 238, 246, 138),
};

/// The solid window background, light: design/mock/index.html:367 (`#fafafb`).
const SOLID_WINDOW_LIGHT: Color32 = Color32::from_rgb(0xfa, 0xfa, 0xfb);
/// The solid window background, dark: design/mock/index.html:368 (`#242424`).
const SOLID_WINDOW_DARK: Color32 = Color32::from_rgb(0x24, 0x24, 0x24);

/// The palette for a theme and material. Only the window background differs between materials.
pub fn palette(mode: ThemeMode, material: Material) -> Palette {
    let (base, solid) = match mode {
        ThemeMode::Dark => (DARK, SOLID_WINDOW_DARK),
        ThemeMode::Light => (LIGHT, SOLID_WINDOW_LIGHT),
    };
    match material {
        Material::Translucent => base,
        Material::Solid => Palette {
            window: solid,
            ..base
        },
    }
}

/// The device tones, in the mock's device order (design/mock/index.html:445, :454, :461, :467,
/// :474, commit 2428585): indigo, violet, amber, teal, steel.
pub const TONES: [Color32; 5] = [
    Color32::from_rgb(0x6c, 0x7b, 0xff),
    Color32::from_rgb(0xb6, 0x7c, 0xff),
    Color32::from_rgb(0xff, 0x9a, 0x3d),
    Color32::from_rgb(0x2f, 0xc9, 0xb4),
    Color32::from_rgb(0x93, 0xa0, 0xb8),
];

/// The tone of a device that is not live: `.hero.off`, `.card.off` (design/mock/index.html:216),
/// and a dimmed sidebar item (:788, inline `--tone`).
pub const OFF_TONE: Color32 = Color32::from_rgb(0x7d, 0x82, 0x93);

/// How many tones there are before they repeat.
const TONE_COUNT: usize = TONES.len();

/// The tone of the device at `index` in the sidebar order; the five tones repeat.
///
/// Total without a fallback: the index is reduced modulo the number of tones (so it is always below
/// the array length), the array is rotated left by that, and its first element is taken by an
/// irrefutable pattern. `tests/tokens.rs` checks the result against [`TONES`] for 200 indices.
pub fn tone_for(index: usize) -> Color32 {
    let mut rotated = TONES;
    rotated.rotate_left(index % TONE_COUNT);
    let [first, ..] = rotated;
    first
}

/// The Galaxy family's tone: its devices take it at any list position (design/mock/index.html:516
/// at commit ad7aa27, `fam: "galaxy"`, `tone: "#ec6aa5"`; owner ruling 14).
pub const GALAXY_TONE: Color32 = Color32::from_rgb(0xec, 0x6a, 0xa5);

/// Where a device's tone comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToneFamily {
    /// The Galaxy family's own tone, [`GALAXY_TONE`].
    Galaxy,
    /// One of the five tones by list position, [`tone_for`].
    Positional,
}

/// The tone of a device of `family` at `index` in the sidebar order: [`GALAXY_TONE`] for Galaxy,
/// [`tone_for`] for everything else.
pub fn device_tone(family: ToneFamily, index: usize) -> Color32 {
    match family {
        ToneFamily::Galaxy => GALAXY_TONE,
        ToneFamily::Positional => tone_for(index),
    }
}

/// The titlebar's close dot (`.dots i:nth-child(1)`, design/mock/index.html:90).
pub const DOT_CLOSE: Color32 = Color32::from_rgb(0xff, 0x5f, 0x57);
/// The titlebar's minimise dot (`.dots i:nth-child(2)`, design/mock/index.html:90).
pub const DOT_MINIMIZE: Color32 = Color32::from_rgb(0xfe, 0xbc, 0x2e);
/// The titlebar's maximise dot (`.dots i:nth-child(3)`, design/mock/index.html:90).
pub const DOT_MAXIMIZE: Color32 = Color32::from_rgb(0x28, 0xc8, 0x40);
