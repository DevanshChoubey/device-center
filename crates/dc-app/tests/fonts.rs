//! The app embeds the same Inter file the mock loads.

use dc_app::theme::fonts;

// derived-doc: design/mock/index.html:14 loads "fonts/InterVariable.ttf"; the app embeds
// assets/fonts/InterVariable.ttf (rule F6: the same font, so text measures the same).
const MOCK_FONT: &[u8] = include_bytes!("../../../design/mock/fonts/InterVariable.ttf");
const APP_FONT: &[u8] = include_bytes!("../../../assets/fonts/InterVariable.ttf");

#[test]
fn mock_and_app_fonts_are_the_same_files() {
    assert!(MOCK_FONT == APP_FONT);
    assert!(fonts::INTER == APP_FONT);
}

#[test]
fn install_makes_inter_the_only_font_of_both_families() {
    let ctx = egui::Context::default();
    fonts::install(&ctx);
    // Fonts apply on the next pass.
    let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
    // No renderer here: the texture updates are dropped on purpose.
    output.textures_delta.clear();
    let widths: Vec<f32> = [egui::FontFamily::Proportional, egui::FontFamily::Monospace]
        .into_iter()
        .map(|family| {
            ctx.fonts_mut(|f| {
                f.layout_no_wrap(
                    "iiiiWWWW".to_owned(),
                    egui::FontId::new(13.0, family),
                    egui::Color32::WHITE,
                )
                .size()
                .x
            })
        })
        .collect();
    // Both families lay out with the one proportional face: identical, non-zero widths.
    assert!(widths[0] > 0.0);
    assert!((widths[0] - widths[1]).abs() < f32::EPSILON);
}
