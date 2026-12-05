//! WCAG contrast of every text and UI-part pair in NOTES.md "P0-5 Contrast", computed from the
//! theme (not from the mock): 4.5:1 for text, 3:1 for large text and UI parts.

#![allow(
    clippy::float_arithmetic,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::many_single_char_names,
    clippy::panic,
    reason = "contrast maths in an integration test"
)]

use dc_app::theme::color::{Mix, mix};
use dc_app::theme::tokens::{GALAXY_TONE, Material, OFF_TONE, Palette, TONES, ThemeMode, palette};
use egui::Color32;

// derived-doc: WCAG 2.x, https://www.w3.org/TR/WCAG21/#dfn-contrast-ratio and
// #dfn-relative-luminance (read 2026-12-01).
fn channel(v: u8) -> f64 {
    let s = f64::from(v) / 255.0;
    if s <= 0.039_28 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance(c: Color32) -> f64 {
    let [r, g, b, _] = c.to_srgba_unmultiplied();
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

/// `top` (any alpha) composited over the opaque `under`.
fn over(top: Color32, under: Color32) -> Color32 {
    let [tr, tg, tb, ta] = top.to_srgba_unmultiplied();
    let alpha = f32::from(ta) / 255.0;
    let [ur, ug, ub, _] = under.to_srgba_unmultiplied();
    let blend = |x: u8, y: u8| (f32::from(x) * alpha + f32::from(y) * (1.0 - alpha)).round() as u8;
    Color32::from_rgb(blend(tr, ur), blend(tg, ug), blend(tb, ub))
}

fn ratio(fg: Color32, bg: Color32) -> f64 {
    let fg = over(fg, bg);
    let (a, b) = (luminance(fg), luminance(bg));
    let (hi, lo) = if a > b { (a, b) } else { (b, a) };
    (hi + 0.05) / (lo + 0.05)
}

const TEXT: f64 = 4.5;
const LARGE: f64 = 3.0;

fn check(failures: &mut Vec<String>, name: &str, fg: Color32, bg: Color32, needs: f64) {
    let got = ratio(fg, bg);
    if got < needs {
        failures.push(format!("{name}: {got:.2}:1, needs {needs}:1"));
    }
}

fn all_tones() -> Vec<(&'static str, Color32)> {
    let mut v: Vec<_> = TONES.iter().map(|t| ("tone", *t)).collect();
    v.push(("galaxy", GALAXY_TONE));
    v
}

fn pairs(mode: ThemeMode) -> Vec<String> {
    let p: Palette = palette(mode, Material::Solid);
    let mut f = Vec::new();
    for (surface, bg) in [("window", p.window), ("card", p.card)] {
        let n = |what: &str| format!("{mode:?} {what} on {surface}");
        check(&mut f, &n("text-2a"), p.text_2a, bg, TEXT);
        check(&mut f, &n("text-3a (large/UI)"), p.text_3a, bg, LARGE);
        check(&mut f, &n("orange-text"), p.orange_text, bg, TEXT);
        check(&mut f, &n("red-text"), p.red_text, bg, TEXT);
        check(&mut f, &n("green-text"), p.green_text, bg, TEXT);
        check(&mut f, &n("focus (UI)"), p.focus, bg, LARGE);
        check(&mut f, &n("text"), p.text, bg, TEXT);
    }
    // Buttons and badges.
    check(
        &mut f,
        "primary: on-accent on accent",
        p.on_accent,
        p.accent,
        TEXT,
    );
    check(
        &mut f,
        "red button: on-status on red-text",
        p.on_status,
        p.red_text,
        TEXT,
    );
    check(
        &mut f,
        "bolt: on-status on green-text",
        p.on_status,
        p.green_text,
        LARGE,
    );
    check(
        &mut f,
        "badge: on-orange on orange",
        p.on_orange,
        p.orange,
        TEXT,
    );
    // The selected mode: one ink on every tone.
    for (name, tone) in all_tones() {
        check(
            &mut f,
            &format!("on-tone on {name} {tone:?}"),
            p.on_tone,
            tone,
            TEXT,
        );
    }
    f.extend(tint_pairs(&p));
    f
}

/// Text on tints and on the selected sidebar row.
fn tint_pairs(p: &Palette) -> Vec<String> {
    let mut f = Vec::new();
    // Tags on their 20% tint over a card.
    let ok = over(mix(p.green, 20, Mix::Transparent), p.card);
    let warn = over(mix(p.orange, 20, Mix::Transparent), p.card);
    check(&mut f, "tag ok", p.green_text, ok, TEXT);
    check(&mut f, "tag warn", p.orange_text, warn, TEXT);
    // The warn banner tint, drawn on the window.
    let banner = over(mix(p.orange, 12, Mix::Color(p.surface)), p.window);
    check(&mut f, "orange-text on banner", p.orange_text, banner, TEXT);
    check(&mut f, "banner icon (UI)", p.orange_text, banner, LARGE);
    check(&mut f, "text on banner", p.text, banner, TEXT);
    // The selected sidebar row: the tone at 30% over the window. Grey is the only tone a lost
    // device has; the others carry secondary text.
    for (name, tone) in all_tones().into_iter().chain([("off", OFF_TONE)]) {
        let row = over(mix(tone, 30, Mix::Transparent), p.window);
        check(
            &mut f,
            &format!("text on selected row {name}"),
            p.text,
            row,
            TEXT,
        );
        check(
            &mut f,
            &format!("text-2a on selected row {name}"),
            p.text_2a,
            row,
            TEXT,
        );
    }
    let lost_row = over(mix(OFF_TONE, 30, Mix::Transparent), p.window);
    check(
        &mut f,
        "orange-text on lost selected row",
        p.orange_text,
        lost_row,
        TEXT,
    );
    f
}

#[test]
fn every_text_and_ui_pair_meets_wcag_in_both_themes() {
    let mut failures = pairs(ThemeMode::Light);
    failures.extend(pairs(ThemeMode::Dark));
    assert!(
        failures.is_empty(),
        "contrast failures:\n{}",
        failures.join("\n")
    );
}

#[test]
fn the_legacy_greys_are_kept_but_would_fail() {
    // `--text-2` and `--text-3` stay at their pinned values; the contrast-safe replacements
    // above are what the screens draw. text-3 as small text is below 4.5:1 in both themes.
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        let p = palette(mode, Material::Solid);
        assert!(ratio(p.text_3, p.window) < TEXT, "{mode:?}");
        assert!(
            ratio(p.text_3a, p.window) > ratio(p.text_3, p.window),
            "{mode:?}"
        );
    }
}
