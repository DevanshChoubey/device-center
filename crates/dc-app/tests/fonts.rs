//! The app embeds the same Inter file the mock loads.

#![expect(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::chunks_exact_to_as_chunks,
    reason = "integration-test helper outside #[test] functions reads the font's own tables"
)]

use dc_app::theme::fonts;

// derived-doc: design/mock/index.html:12, commit 2428585 loads "fonts/InterVariable.ttf"; the app embeds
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

/// The family name (name ID 1, Windows platform) in an sfnt file's `name` table.
fn family_name(font: &[u8]) -> Option<String> {
    let be16 = |at: usize| -> Option<usize> {
        let b = font.get(at..at.checked_add(2)?)?;
        Some(usize::from(u16::from_be_bytes([*b.first()?, *b.get(1)?])))
    };
    let be32 = |at: usize| -> Option<usize> {
        let b = font.get(at..at.checked_add(4)?)?;
        usize::try_from(u32::from_be_bytes(b.try_into().ok()?)).ok()
    };
    let tables = be16(4)?;
    let name_at = (0..tables).find_map(|i| {
        let rec = 12 + 16 * i;
        (font.get(rec..rec + 4)? == b"name").then(|| be32(rec + 8))?
    })?;
    let count = be16(name_at + 2)?;
    let strings = name_at + be16(name_at + 4)?;
    (0..count).find_map(|i| {
        let rec = name_at + 6 + 12 * i;
        let (platform, name_id) = (be16(rec)?, be16(rec + 6)?);
        if platform != 3 || name_id != 1 {
            return None;
        }
        let (len, off) = (be16(rec + 8)?, be16(rec + 10)?);
        let raw = font.get(strings + off..strings + off + len)?;
        let units: Vec<u16> = raw
            .chunks_exact(2)
            .map(|p| u16::from_be_bytes([p[0], p[1]]))
            .collect();
        String::from_utf16(&units).ok()
    })
}

#[test]
fn the_installed_face_is_inter_by_family_name() {
    // observed: the font file's own `name` table (ID 1, platform 3) reads "Inter Variable"
    // (read from assets/fonts/InterVariable.ttf, 2026-11-30).
    assert_eq!(family_name(fonts::INTER).as_deref(), Some("Inter Variable"));
    // The face egui is given for both families is that file, not a default.
    let defs = fonts::definitions();
    assert_eq!(defs.font_data.len(), 1);
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        let names = &defs.families[&family];
        assert_eq!(names.len(), 1);
        let data = &defs.font_data[&names[0]];
        assert_eq!(family_name(&data.font).as_deref(), Some("Inter Variable"));
    }
}
