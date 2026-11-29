//! The embedded font: Inter, the only face of every family.

use egui::{Context, FontData, FontDefinitions, FontFamily};

/// The Inter variable font, the same file the mock loads (`tests/fonts.rs` checks it).
pub const INTER: &[u8] = include_bytes!("../../../../assets/fonts/InterVariable.ttf");

const NAME: &str = "Inter";

/// Inter as the only font of both the Proportional and the Monospace family. Egui's default
/// fonts are not built in (their licence is not allowed), so there is no fallback.
pub fn definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::empty();
    fonts.font_data.insert(
        NAME.to_owned(),
        std::sync::Arc::new(FontData::from_static(INTER)),
    );
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts.families.insert(family, vec![NAME.to_owned()]);
    }
    fonts
}

/// Registers [`definitions`] with the context.
pub fn install(ctx: &Context) {
    ctx.set_fonts(definitions());
}
