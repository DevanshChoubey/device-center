//! The theme matches the approved mock point to point: the mock's own CSS is the oracle.

#![allow(
    clippy::float_arithmetic,
    clippy::float_cmp,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::if_not_else,
    reason = "integration-test helpers outside #[test] functions parse the mock's CSS"
)]

use std::collections::BTreeMap;

use dc_app::theme::color::{Mix, mix};
use dc_app::theme::size;
use dc_app::theme::text::{self, TextSpec};
use dc_app::theme::tokens::{Material, OFF_TONE, Palette, TONES, ThemeMode, palette, tone_for};
use egui::Color32;

// derived-doc: the approved mock, design/mock/index.html (NOTES.md: approved 2026-11-29).
const MOCK: &str = include_str!("../../../design/mock/index.html");

/// The declarations of the first rule whose selector line is exactly `selector`.
fn rule_body(selector: &str) -> String {
    let mut out = String::new();
    let mut open = false;
    for line in MOCK.lines() {
        let t = line.trim();
        if !open {
            if let Some(rest) = t.strip_prefix(selector) {
                let rest = rest.trim_start();
                if let Some(after) = rest.strip_prefix('{') {
                    open = true;
                    out.push_str(after);
                    out.push('\n');
                    if after.contains('}') {
                        break;
                    }
                }
            }
        } else {
            out.push_str(t);
            out.push('\n');
            if t.contains('}') {
                break;
            }
        }
    }
    assert!(!out.is_empty(), "rule {selector:?} not in the mock");
    out
}

/// The value of `prop` in the rule `selector`.
fn css(selector: &str, prop: &str) -> String {
    let body = rule_body(selector);
    for decl in body.split([';', '}', '\n']) {
        let decl = decl.trim();
        if let Some(v) = decl.strip_prefix(prop).and_then(|r| r.strip_prefix(':')) {
            return v.trim().to_owned();
        }
    }
    panic!("{prop} not in rule {selector:?}");
}

fn px(selector: &str, prop: &str) -> f32 {
    let v = css(selector, prop);
    v.trim_end_matches("px")
        .parse()
        .unwrap_or_else(|_| panic!("{selector} {prop} = {v}"))
}

/// `--name: value;` pairs of one rule.
fn vars(selector: &str) -> BTreeMap<String, String> {
    let body = rule_body(selector);
    let mut map = BTreeMap::new();
    for decl in body.split([';', '\n']) {
        if let Some((k, v)) = decl.trim().split_once(':')
            && let Some(name) = k.trim().strip_prefix("--")
        {
            map.insert(
                name.to_owned(),
                v.trim().trim_end_matches('}').trim().to_owned(),
            );
        }
    }
    map
}

fn hex(s: &str) -> Color32 {
    let h = s.trim_start_matches('#');
    let n = u32::from_str_radix(h, 16).unwrap();
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}

fn css_color(s: &str) -> Color32 {
    if s.starts_with('#') {
        return hex(s);
    }
    let inner = s
        .strip_prefix("rgba(")
        .and_then(|r| r.strip_suffix(')'))
        .unwrap();
    let p: Vec<&str> = inner.split(',').map(str::trim).collect();
    // CSS rounds an alpha byte half up (0.9 -> 229.5 -> 230).
    let a: f64 = p[3].parse().unwrap();
    Color32::from_rgba_unmultiplied(
        p[0].parse().unwrap(),
        p[1].parse().unwrap(),
        p[2].parse().unwrap(),
        (a * 255.0 + 0.5).floor() as u8,
    )
}

fn expected(vars: &BTreeMap<String, String>, name: &str) -> Color32 {
    css_color(vars.get(name).unwrap_or_else(|| panic!("--{name} missing")))
}

fn assert_palette(p: &Palette, v: &BTreeMap<String, String>, window: Color32) {
    let e = |n: &str| expected(v, n);
    assert_eq!(p.window, window, "window");
    assert_eq!(p.glass, e("glass"), "glass");
    assert_eq!(p.glass_hi, e("glass-hi"), "glass-hi");
    assert_eq!(p.line, e("line"), "line");
    assert_eq!(p.surface, e("surface"), "surface");
    assert_eq!(p.surface_2, e("surface-2"), "surface-2");
    assert_eq!(p.surface_3, e("surface-3"), "surface-3");
    assert_eq!(p.card, e("card"), "card");
    assert_eq!(p.text, e("text"), "text");
    assert_eq!(p.text_2, e("text-2"), "text-2");
    assert_eq!(p.text_3, e("text-3"), "text-3");
    assert_eq!(p.sep, e("sep"), "sep");
    assert_eq!(p.fill, e("fill"), "fill");
    assert_eq!(p.fill_2, e("fill-2"), "fill-2");
    assert_eq!(p.accent, e("accent"), "accent");
    assert_eq!(p.green, e("green"), "green");
    assert_eq!(p.orange, e("orange"), "orange");
    assert_eq!(p.red, e("red"), "red");
}

#[test]
fn tokens_match_mock_css() {
    let light = vars(":root");
    let mut dark = light.clone();
    dark.extend(vars("[data-theme=\"dark\"]"));
    // Mock :12-61. The window variable is translucent here; the solid one is the next test.
    for material in [Material::Translucent, Material::Solid] {
        let win = |v: &BTreeMap<String, String>, solid: &str| match material {
            Material::Translucent => expected(v, "window"),
            Material::Solid => css_color(solid),
        };
        let l = palette(ThemeMode::Light, material);
        assert_palette(
            &l,
            &light,
            win(&light, &css("body[data-blur=\"off\"]", "--window")),
        );
        let d = palette(ThemeMode::Dark, material);
        assert_palette(
            &d,
            &dark,
            win(
                &dark,
                &css("body[data-blur=\"off\"][data-theme=\"dark\"]", "--window"),
            ),
        );
    }
}

#[test]
fn solid_window_colours() {
    // derived-doc: design/mock/index.html:366-367 (Adwaita window_bg).
    assert_eq!(
        palette(ThemeMode::Dark, Material::Solid).window,
        hex("#242424")
    );
    assert_eq!(
        palette(ThemeMode::Light, Material::Solid).window,
        hex("#fafafb")
    );
}

#[test]
fn translucent_window_colours() {
    // derived-doc: design/mock/index.html:19 and :42 (rgba(247,248,252,.84), rgba(20,22,30,.82)).
    assert_eq!(
        palette(ThemeMode::Light, Material::Translucent).window,
        Color32::from_rgba_unmultiplied(247, 248, 252, 214)
    );
    assert_eq!(
        palette(ThemeMode::Dark, Material::Translucent).window,
        Color32::from_rgba_unmultiplied(20, 22, 30, 209)
    );
}

#[test]
fn mix_with_transparent_is_alpha() {
    // derived-doc: https://www.w3.org/TR/css-color-5/#color-mix (read 2026-11-30): 30% of an
    // opaque colour and 70% of transparent is the colour at alpha 0.3; 255 * 0.3 = 76.5, which
    // rounds to 77 (mock :105 uses this for the active nav item).
    let c = mix(hex("#6c7bff"), 30, Mix::Transparent);
    assert_eq!(c, Color32::from_rgba_unmultiplied(108, 123, 255, 77));
}

#[test]
fn mix_two_colours() {
    // Hand computed from the spec's formula: 0.14*#6c7bff + 0.86*#232633 per channel is
    // (45.22, 49.9, 79.56) -> (45, 50, 80) = #2d3250 (the hero base, mock :214, dark).
    assert_eq!(
        mix(hex("#6c7bff"), 14, Mix::Color(hex("#232633"))),
        hex("#2d3250")
    );
}

#[test]
fn mix_ends_are_the_operands() {
    // derived-doc: color-mix 100% keeps the first colour, 0% the second (spec, same section).
    let b = hex("#232633");
    assert_eq!(mix(hex("#6c7bff"), 100, Mix::Color(b)), hex("#6c7bff"));
    assert_eq!(mix(hex("#6c7bff"), 0, Mix::Color(b)), b);
}

#[test]
fn mix_premultiplies_alpha() {
    // derived-doc: spec, same section: channels are weighted by alpha. 40% of opaque white and
    // 60% of rgba(0,0,0,100/255): premultiplied (.4,.4,.4,.4) + (0,0,0,.2353) gives alpha
    // .6353 (162/255) and rgb .4/.6353 = .6296 (160.6 -> 161).
    let b = Color32::from_rgba_unmultiplied(0, 0, 0, 100);
    let [r, g, bl, a] = mix(Color32::WHITE, 40, Mix::Color(b)).to_srgba_unmultiplied();
    assert_eq!(a, 162);
    for ch in [r, g, bl] {
        assert!((i32::from(ch) - 161).abs() <= 1, "channel {ch}");
    }
}

#[test]
fn tone_order() {
    // derived-doc: the device tones in mock order, design/mock/index.html:444, :453, :460, :466, :473.
    let want = ["#6c7bff", "#b67cff", "#ff9a3d", "#2fc9b4", "#93a0b8"];
    let in_mock: Vec<&str> = MOCK
        .lines()
        .filter_map(|l| l.split("tone: \"").nth(1))
        .filter_map(|r| r.split('"').next())
        .collect();
    assert_eq!(in_mock, want);
    for (i, w) in want.iter().enumerate() {
        assert_eq!(TONES[i], hex(w));
        assert_eq!(tone_for(i), hex(w));
    }
    assert_eq!(tone_for(5), hex("#6c7bff"));
    assert_eq!(tone_for(7), hex("#ff9a3d"));
}

#[test]
fn tone_for_cycles_the_five_tones_for_any_index() {
    // derived-doc: plan call 7 (tones repeat in mock order); every index maps to TONES[i % 5],
    // so there is no index that reaches a fallback.
    for i in 0..200_usize {
        assert_eq!(tone_for(i), TONES[i % 5], "index {i}");
    }
    assert_eq!(tone_for(usize::MAX), TONES[usize::MAX % 5]);
}

#[test]
fn mix_rounds_a_tie_half_up() {
    // derived-doc: CSS rounds a channel byte half up (same convention as the alpha byte in
    // css_color above, 0.9 -> 229.5 -> 230). 50% white + 50% black is .5 * 255 = 127.5 -> 128.
    assert_eq!(
        mix(Color32::WHITE, 50, Mix::Color(Color32::BLACK)),
        Color32::from_rgb(128, 128, 128)
    );
}

#[test]
fn off_tone() {
    // derived-doc: mock :216 (.hero.off). A dimmed sidebar item uses the same grey: navHtml sets
    // the tone inline (design/mock/index.html:788, `--tone:#7d8293`), which wins over
    // `.nav-item.dim { --tone: #8b90a0 }` (:122), so that second grey is never drawn.
    assert_eq!(OFF_TONE, hex(&css(".hero.off", "--tone")));
}

#[test]
fn theme_follows_the_system_and_defaults_to_dark() {
    assert_eq!(ThemeMode::from_system(None), ThemeMode::Dark);
    assert_eq!(
        ThemeMode::from_system(Some(egui::Theme::Dark)),
        ThemeMode::Dark
    );
    assert_eq!(
        ThemeMode::from_system(Some(egui::Theme::Light)),
        ThemeMode::Light
    );
}

#[test]
fn native_material_is_solid_everywhere_in_m2() {
    // derived-doc: docs/superpowers/plans/2026-11-30-m2-app-shell.md:250 ("Material is always
    // 'Linux, no desktop blur'"), :74-75 (Translucent is kept for M3, nothing in M2 verifies it)
    // and :50 (Windows and macOS vibrancy is M3). So no platform draws Translucent yet.
    assert_eq!(Material::native(), Material::Solid);
}

fn coords(spec: TextSpec) -> Vec<([u8; 4], f32)> {
    let f = text::format(spec, Color32::WHITE);
    f.coords
        .as_ref()
        .iter()
        .map(|(t, v)| (t.to_be_bytes(), *v))
        .collect()
}

#[test]
fn text_coords_follow_size() {
    // derived-doc: mock .hero-name (:221) font-size 36px weight 700 -> opsz clamps to 32;
    // body 13px -> opsz 14 (the font's opsz axis runs 14..32).
    assert_eq!(
        coords(text::HERO_NAME),
        vec![(*b"wght", 700.0), (*b"opsz", 32.0)]
    );
    assert_eq!(
        coords(text::BODY),
        vec![(*b"wght", 400.0), (*b"opsz", 14.0)]
    );
    assert_eq!(
        coords(text::GROUP_TITLE),
        vec![(*b"wght", 650.0), (*b"opsz", 17.0)]
    );
}

#[test]
fn letter_spacing_is_em_times_size() {
    // derived-doc: mock .hero-name letter-spacing -0.03em at 36px = -1.08px.
    let f = text::format(text::HERO_NAME, Color32::WHITE);
    assert!((f.extra_letter_spacing - -1.08).abs() < 1e-4);
    assert_eq!(f.font_id.size, 36.0);
    // line-height 1.05 is a multiplier of the size: 37.8px.
    assert!((f.line_height.unwrap() - 37.8).abs() < 1e-4);
    assert_eq!(text::format(text::BODY, Color32::RED).line_height, None);
    assert_eq!(text::format(text::BODY, Color32::RED).color, Color32::RED);
}

fn spec_matches(spec: TextSpec, selector: &str, weight_default: u16) {
    assert_eq!(spec.size, px(selector, "font-size"), "{selector} size");
    let w = css_opt(selector, "font-weight").map_or(weight_default, |w| w.parse().unwrap());
    assert_eq!(spec.weight, w, "{selector} weight");
    let ls = css_opt(selector, "letter-spacing")
        .map_or(0.0, |v| v.trim_end_matches("em").parse::<f32>().unwrap());
    assert_eq!(spec.letter_spacing_em, ls, "{selector} letter-spacing");
    let lh = css_opt(selector, "line-height").map(|v| v.parse::<f32>().unwrap());
    assert_eq!(spec.line_height, lh, "{selector} line-height");
}

fn css_opt(selector: &str, prop: &str) -> Option<String> {
    let body = rule_body(selector);
    body.split([';', '}', '\n']).find_map(|d| {
        d.trim()
            .strip_prefix(prop)
            .and_then(|r| r.strip_prefix(':'))
            .map(|v| v.trim().to_owned())
    })
}

#[test]
fn text_specs_match_mock_css() {
    // derived-doc: each style against its rule (the line cite is on the constant in size.rs / text.rs).
    spec_matches(text::BODY, "body", 400);
    spec_matches(text::NAV_NAME, ".nav-name", 400);
    spec_matches(text::NAV_SUB, ".nav-sub", 400);
    spec_matches(text::NAV_LABEL, ".nav-label", 400);
    spec_matches(text::NAV_BADGE, ".nav-badge", 400);
    spec_matches(text::MAIN_TITLE, ".main-title", 400);
    spec_matches(text::GROUP_TITLE, ".group-title", 400);
    spec_matches(text::ROW_TITLE, ".row-title", 400);
    spec_matches(text::ROW_SUB, ".row-sub", 400);
    spec_matches(text::FOOTNOTE, ".footnote", 400);
    spec_matches(text::FRESH, ".fresh", 400);
    spec_matches(text::HERO_NAME, ".hero-name", 400);
    spec_matches(text::HERO_MODEL, ".hero-model", 400);
    spec_matches(text::BATT_NUM, ".batt-num", 400);
    spec_matches(text::BATT_NUM_UNIT, ".batt-num small", 400);
    spec_matches(text::BATT_LABEL, ".batt-label", 400);
    spec_matches(text::MODE_LABEL, ".mode span", 400);
    spec_matches(text::MODE_STATUS, ".mode-status", 400);
    spec_matches(text::SLIDER_LABEL, ".slider-row .lbl", 400);
    spec_matches(text::HOME_TITLE, ".home-head h1", 400);
    spec_matches(text::HOME_SUB, ".home-head p", 400);
    spec_matches(text::CARD_NAME, ".card-name", 400);
    spec_matches(text::CARD_MODE, ".card-mode", 400);
    spec_matches(text::MINIBATT, ".mb", 400);
    spec_matches(text::METRIC_VALUE, ".metric b", 400);
    spec_matches(text::DIALOG_TITLE, ".dialog h2", 700);
    spec_matches(text::FACTS_ROW, ".facts div", 400);
    spec_matches(text::TRAY_FOOT_BUTTON, ".tray-foot button", 400);
}

// derived-doc: each constant against its rule (the line cite is on the constant in size.rs / text.rs).
const SIZE_CASES: [(&str, f32, &str, &str); 39] = [
    ("WINDOW_WIDTH", size::WINDOW_WIDTH, ".window", "width"),
    ("WINDOW_HEIGHT", size::WINDOW_HEIGHT, ".window", "height"),
    (
        "WINDOW_BORDER_RADIUS",
        size::WINDOW_BORDER_RADIUS,
        ".window",
        "border-radius",
    ),
    (
        "SIDEBAR_BORDER_RADIUS",
        size::SIDEBAR_BORDER_RADIUS,
        ".sidebar",
        "border-radius",
    ),
    (
        "TITLEBAR_HEIGHT",
        size::TITLEBAR_HEIGHT,
        ".titlebar",
        "height",
    ),
    ("SEARCH_HEIGHT", size::SEARCH_HEIGHT, ".search", "height"),
    (
        "NAV_ITEM_MIN_HEIGHT",
        size::NAV_ITEM_MIN_HEIGHT,
        ".nav-item",
        "min-height",
    ),
    (
        "NAV_AVATAR_SIZE",
        size::NAV_AVATAR_SIZE,
        ".nav-avatar",
        "width",
    ),
    ("NAV_CHIP_SIZE", size::NAV_CHIP_SIZE, ".nav-chip", "width"),
    (
        "NAV_HOME_MIN_HEIGHT",
        size::NAV_HOME_MIN_HEIGHT,
        ".nav-home",
        "min-height",
    ),
    (
        "NAV_BADGE_HEIGHT",
        size::NAV_BADGE_HEIGHT,
        ".nav-badge",
        "height",
    ),
    ("ADD_BTN_HEIGHT", size::ADD_BTN_HEIGHT, ".add-btn", "height"),
    ("GEAR_BTN_SIZE", size::GEAR_BTN_SIZE, ".gear-btn", "width"),
    (
        "BACK_HEIGHT",
        size::BACK_HEIGHT,
        ".back, .main-title",
        "height",
    ),
    (
        "CONTENT_MAX",
        size::CONTENT_MAX,
        ".content-inner",
        "max-width",
    ),
    (
        "GROUP_BORDER_RADIUS",
        size::GROUP_BORDER_RADIUS,
        ".group",
        "border-radius",
    ),
    ("ROW_MIN_HEIGHT", size::ROW_MIN_HEIGHT, ".row", "min-height"),
    ("ROW_ICON_SIZE", size::ROW_ICON_SIZE, ".row-icon", "width"),
    ("SWITCH_WIDTH", size::SWITCH_WIDTH, ".switch", "width"),
    ("SWITCH_HEIGHT", size::SWITCH_HEIGHT, ".switch", "height"),
    ("SWITCH_KNOB", size::SWITCH_KNOB, ".switch::after", "width"),
    ("BTN_HEIGHT", size::BTN_HEIGHT, ".btn", "height"),
    (
        "BTN_SMALL_HEIGHT",
        size::BTN_SMALL_HEIGHT,
        ".btn.small",
        "height",
    ),
    (
        "HERO_BORDER_RADIUS",
        size::HERO_BORDER_RADIUS,
        ".hero",
        "border-radius",
    ),
    ("HERO_ART_SIZE", size::HERO_ART_SIZE, ".hero-art", "width"),
    ("BATT_MAX_WIDTH", size::BATT_MAX_WIDTH, ".batt", "max-width"),
    (
        "BATT_BAR_HEIGHT",
        size::BATT_BAR_HEIGHT,
        ".batt-bar",
        "height",
    ),
    (
        "BANNER_BORDER_RADIUS",
        size::BANNER_BORDER_RADIUS,
        ".banner",
        "border-radius",
    ),
    ("MODE_HEIGHT", size::MODE_HEIGHT, ".mode", "height"),
    (
        "CARD_BORDER_RADIUS",
        size::CARD_BORDER_RADIUS,
        ".card",
        "border-radius",
    ),
    ("CARD_ART_SIZE", size::CARD_ART_SIZE, ".card-art", "width"),
    ("MB_BAR_WIDTH", size::MB_BAR_WIDTH, ".mb-bar", "width"),
    ("MB_BAR_HEIGHT", size::MB_BAR_HEIGHT, ".mb-bar", "height"),
    (
        "EQ_BAND_SLIDER_HEIGHT",
        size::EQ_BAND_SLIDER_HEIGHT,
        ".eq-band input",
        "height",
    ),
    ("DIALOG_WIDTH", size::DIALOG_WIDTH, ".dialog", "width"),
    (
        "DIALOG_BORDER_RADIUS",
        size::DIALOG_BORDER_RADIUS,
        ".dialog",
        "border-radius",
    ),
    (
        "DIALOG_ICON_SIZE",
        size::DIALOG_ICON_SIZE,
        ".dialog-icon",
        "width",
    ),
    ("TRAY_WIDTH", size::TRAY_WIDTH, ".tray", "width"),
    (
        "TRAY_BORDER_RADIUS",
        size::TRAY_BORDER_RADIUS,
        ".tray",
        "border-radius",
    ),
];

#[test]
fn sizes_match_mock_css() {
    // derived-doc: each constant against its rule (the line cite is on the constant in size.rs / text.rs).
    for (name, value, selector, prop) in SIZE_CASES {
        assert_eq!(value, px(selector, prop), "{name}: {selector} {prop}");
    }
    assert_eq!(size::SIDEBAR_COL, 272.0);
    assert!(css(".window", "grid-template-columns").starts_with("272px"));
}
