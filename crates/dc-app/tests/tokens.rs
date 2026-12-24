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
use dc_app::theme::text::{self, TextSpec};
use dc_app::theme::tokens::{
    GALAXY_TONE, Material, OFF_TONE, Palette, TONES, ThemeMode, ToneFamily, device_tone, palette,
    tone_for,
};
use dc_app::theme::{effect, size, tokens};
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
    let raw = vars.get(name).unwrap_or_else(|| panic!("--{name} missing"));
    // `--focus: var(--accent)`: one level of alias, resolved in the same theme.
    if let Some(alias) = raw.strip_prefix("var(--").and_then(|r| r.strip_suffix(')')) {
        return expected(vars, alias);
    }
    // The mock comments a declaration after its value (`#ffffff;   /* ... */`).
    css_color(raw.split("/*").next().unwrap_or(raw).trim())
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
    assert_contrast_tokens(p, v);
}

/// The P0-5 contrast tokens (NOTES.md, "P0-5 Contrast").
fn assert_contrast_tokens(p: &Palette, v: &BTreeMap<String, String>) {
    let e = |n: &str| expected(v, n);
    assert_eq!(p.orange_text, e("orange-text"), "orange-text");
    assert_eq!(p.red_text, e("red-text"), "red-text");
    assert_eq!(p.green_text, e("green-text"), "green-text");
    assert_eq!(p.on_tone, e("on-tone"), "on-tone");
    assert_eq!(p.on_accent, e("on-accent"), "on-accent");
    assert_eq!(p.on_status, e("on-status"), "on-status");
    assert_eq!(p.on_orange, e("on-orange"), "on-orange");
    assert_eq!(p.focus, e("focus"), "focus");
    assert_eq!(p.text_2a, e("text-2a"), "text-2a");
    assert_eq!(p.text_3a, e("text-3a"), "text-3a");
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
    // derived-doc: design/mock/index.html:366-367, commit 2428585 (Adwaita window_bg).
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
    // derived-doc: design/mock/index.html:19, commit 2428585 and :42 (rgba(247,248,252,.84), rgba(20,22,30,.82)).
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
    // derived-doc: the device tones in mock order, design/mock/index.html:500, :509, :525, :531, :538,
    // commit ad7aa27 (the same five as :445-:474 at commit 2428585). Only the device records of the
    // mock's `D` table count (lines opening with `id: "`); scan rows and copy strings do not. The
    // Galaxy-family record (`fam: "galaxy"`, :516, tone #ec6aa5) is a family tone, not a palette
    // slot: the Galaxy build pins it (Galaxy plan Task 3).
    let want = ["#6c7bff", "#b67cff", "#ff9a3d", "#2fc9b4", "#93a0b8"];
    let records: Vec<&str> = MOCK
        .lines()
        .map(str::trim_start)
        .filter(|l| l.starts_with("id: \""))
        .collect();
    let galaxy: Vec<&str> = records
        .iter()
        .filter(|l| l.contains("fam: \"galaxy\""))
        .filter_map(|l| l.split("tone: \"").nth(1))
        .filter_map(|r| r.split('"').next())
        .collect();
    assert_eq!(galaxy, ["#ec6aa5"]);
    let in_mock: Vec<&str> = records
        .iter()
        .filter(|l| !l.contains("fam: \"galaxy\""))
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
fn galaxy_takes_its_family_tone_at_any_position() {
    // derived-doc: design/mock/index.html:516 at commit ad7aa27 (`fam: "galaxy"`, `tone:
    // "#ec6aa5"`) and owner ruling 14: the family tone does not depend on the list position.
    assert_eq!(GALAXY_TONE, hex("#ec6aa5"));
    for i in 0..200_usize {
        assert_eq!(device_tone(ToneFamily::Galaxy, i), GALAXY_TONE, "index {i}");
    }
}

#[test]
fn positional_tones_are_unchanged() {
    // derived-doc: the five positional tones are the mock's (see `tone_order`); a Positional
    // device keeps `tone_for`.
    for i in 0..200_usize {
        assert_eq!(
            device_tone(ToneFamily::Positional, i),
            tone_for(i),
            "index {i}"
        );
    }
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
    spec_matches(text::EQ_FREQ, ".eq-band span", 400);
    spec_matches(text::EQ_VALUE, ".eq-band b", 400);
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

// ---- Widget kit (Task 12) ----

/// The numbers of a CSS value such as `30px 6px 10px` or `0 16px`, in order.
fn nums(selector: &str, prop: &str) -> Vec<f32> {
    css(selector, prop)
        .split_whitespace()
        .map(|t| {
            t.trim_end_matches("px")
                .parse()
                .unwrap_or_else(|_| panic!("{selector} {prop}: {t}"))
        })
        .collect()
}

#[test]
fn widget_sizes_match_mock_css() {
    // derived-doc: each constant against its rule (the line cite is on the constant in size.rs).
    assert_eq!(
        nums(".group-title", "margin"),
        [
            size::GROUP_TITLE_MARGIN_TOP,
            size::GROUP_TITLE_MARGIN_SIDE,
            size::GROUP_TITLE_MARGIN_BOTTOM
        ]
    );
    assert_eq!(css(".group", "border"), "1px solid var(--line)");
    assert_eq!(size::GROUP_BORDER_WIDTH, 1.0);
    assert_eq!(size::ROW_GAP, px(".row", "gap"));
    assert_eq!(nums(".row", "padding"), [size::ROW_PAD_Y, size::ROW_PAD_X]);
    assert_eq!(size::ROW_SEP_INSET_ICON, px(".row + .row::before", "left"));
    assert_eq!(size::ROW_SEP_INSET, px(".row + .row::before", "right"));
    assert_eq!(
        size::ROW_SEP_INSET,
        px(
            ".row.plain + .row.plain::before, .row.noicon + .row::before, .row + .row.noicon::before",
            "left"
        )
    );
    assert_eq!(size::ROW_ICON_GLYPH, px(".row-icon svg", "width"));
    assert_eq!(size::ROW_SUB_MARGIN_TOP, nums(".row-sub", "margin-top")[0]);
    assert_eq!(size::CHEV_SIZE, px(".chev", "width"));
    assert_eq!(size::SWITCH_KNOB_INSET, px(".switch::after", "top"));
    assert_eq!(size::SWITCH_KNOB_INSET, px(".switch::after", "left"));
    assert_eq!(size::SWITCH_KNOB_LEFT_ON, px(".switch.on::after", "left"));
    assert_eq!(nums(".btn", "padding"), [0.0, size::BTN_PAD_X]);
    assert_eq!(nums(".btn.small", "padding"), [0.0, size::BTN_SMALL_PAD_X]);
    assert_eq!(size::RANGE_TRACK_HEIGHT, px("input[type=range]", "height"));
    assert_eq!(
        size::RANGE_TRACK_RADIUS,
        px("input[type=range]", "border-radius")
    );
    assert_eq!(
        size::RANGE_THUMB,
        px("input[type=range]::-webkit-slider-thumb", "width")
    );
}

#[test]
fn widget_sizes_of_fresh_banner_and_seg_match_mock_css() {
    // derived-doc: each constant against its rule (the line cite is on the constant in size.rs).
    assert_eq!(size::FRESH_GAP, px(".fresh", "gap"));
    assert_eq!(size::FRESH_DOT, px(".fresh i", "width"));
    assert!(css(".fresh.live i", "box-shadow").starts_with("0 0 0 3px"));
    assert_eq!(size::FRESH_DOT_RING, 3.0);
    assert!(css(".fresh.off i", "border").starts_with("1.5px"));
    assert_eq!(size::FRESH_DOT_OFF_BORDER, 1.5);
    assert_eq!(size::FRESH_CAPSULE_HEIGHT, px(".hero .fresh", "height"));
    assert_eq!(
        nums(".hero .fresh", "padding"),
        [0.0, size::FRESH_CAPSULE_PAD_X]
    );
    assert_eq!(size::BANNER_GAP, px(".banner", "gap"));
    assert_eq!(
        nums(".banner", "padding"),
        [size::BANNER_PAD_Y, size::BANNER_PAD_X]
    );
    assert_eq!(size::BANNER_MARGIN_TOP, px(".banner", "margin-top"));
    assert_eq!(
        size::BANNER_LINE_HEIGHT,
        css(".banner", "line-height").parse::<f32>().unwrap()
    );
    assert_eq!(size::BANNER_ICON, px(".banner svg", "width"));
    assert_eq!(size::BANNER_ICON_TOP, px(".banner svg", "margin-top"));
    assert_eq!(nums(".seg", "padding"), [size::SEG_PAD]);
    assert_eq!(
        nums(".seg button", "padding"),
        [size::SEG_BTN_PAD_Y, size::SEG_BTN_PAD_X]
    );
}

#[test]
fn widget_text_specs_match_mock_css() {
    // derived-doc: design/mock/index.html:66, commit 2428585 (body 13px), :187, :191, :175, :316-317, :244, :252.
    let body = px("body", "font-size");
    assert_eq!(text::ROW_VALUE.size, body);
    assert!(css_opt(".row-value", "font-size").is_none());
    assert_eq!(text::BTN.size, body);
    assert!(css_opt(".btn", "font-size").is_none());
    assert_eq!(
        text::BTN.weight,
        css(".btn", "font-weight").parse::<u16>().unwrap()
    );
    spec_matches(text::BTN_SMALL, ".btn.small", 600);
    spec_matches(text::SEG_BUTTON, ".seg button", 400);
    assert_eq!(text::SEG_BUTTON_ON.size, text::SEG_BUTTON.size);
    assert_eq!(
        text::SEG_BUTTON_ON.weight,
        css(".seg button.on", "font-weight").parse::<u16>().unwrap()
    );
    assert_eq!(text::BANNER.size, body);
    assert_eq!(text::BANNER.line_height, Some(1.45));
    assert_eq!(text::BANNER.weight, 400);
    assert_eq!(
        text::BANNER_BOLD.weight,
        css(".banner b", "font-weight").parse::<u16>().unwrap()
    );
    assert_eq!(text::BANNER_BOLD.size, body);
    assert_eq!(text::BANNER_BOLD.line_height, text::BANNER.line_height);
}

/// `x y blur rgba(0,0,0,a)` of a `box-shadow` value.
fn black_shadow(value: &str) -> (f32, f32, f32, f32) {
    let (offsets, rgba) = value.split_once("rgba(0,0,0,").unwrap();
    let mut t = offsets
        .split_whitespace()
        .map(|t| t.trim_end_matches("px").parse::<f32>().unwrap());
    let (x, y, blur) = (t.next().unwrap(), t.next().unwrap(), t.next().unwrap());
    (x, y, blur, rgba.trim_end_matches(')').parse().unwrap())
}

#[test]
fn widget_effects_match_mock_css() {
    use dc_app::theme::effect::{self, BlackShadow};
    // derived-doc: design/mock/index.html:181, commit 2428585, :184, :185, :194, :196, :317.
    let shadow = |s: BlackShadow| (s.x, s.y, s.blur, s.alpha);
    assert_eq!(
        shadow(effect::SWITCH_KNOB_SHADOW),
        black_shadow(&css(".switch::after", "box-shadow"))
    );
    assert_eq!(
        shadow(effect::RANGE_THUMB_SHADOW),
        black_shadow(&css(
            "input[type=range]::-webkit-slider-thumb",
            "box-shadow"
        ))
    );
    assert_eq!(
        shadow(effect::SEG_ON_SHADOW),
        black_shadow(&css(".seg button.on", "box-shadow"))
    );
    let opacity = |sel: &str| css(sel, "opacity").parse::<f32>().unwrap();
    assert_eq!(effect::PENDING_OPACITY, opacity(".switch.pending"));
    assert_eq!(effect::DISABLED_OPACITY, opacity(".switch:disabled"));
    assert_eq!(
        effect::RANGE_DISABLED_OPACITY,
        opacity("input[type=range]:disabled")
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "one table of mock-CSS-vs-constant pairs; splitting it would only scatter the table"
)]
fn widget_kit_ii_sizes_match_mock_css() {
    // derived-doc: design/mock/index.html:99-128, commit 2428585, :228-240, :254-275, :298-307, :327-340,
    // :355-358 (each constant's line cite is on it in size.rs).
    assert_eq!(size::BATT_GAP, px(".batteries", "gap"));
    assert_eq!(size::BATT_MARGIN_TOP, px(".batteries", "margin-top"));
    assert_eq!(size::BATT_MAX_WIDTH, px(".batt", "max-width"));
    assert_eq!(size::BATT_NUM_GAP, px(".batt-num", "gap"));
    assert_eq!(size::BATT_BOLT, px(".batt-num .bolt", "width"));
    assert_eq!(size::BATT_BAR_HEIGHT, px(".batt-bar", "height"));
    assert_eq!(size::BATT_BAR_RADIUS, px(".batt-bar", "border-radius"));
    assert_eq!(
        nums(".batt-bar", "margin"),
        [size::BATT_BAR_MARGIN_TOP, 0.0, size::BATT_BAR_MARGIN_BOTTOM]
    );
    assert_eq!(size::MB_GAP, px(".minibatt", "gap"));
    assert_eq!(size::MB_MARGIN_TOP, px(".minibatt", "margin-top"));
    assert_eq!(size::MB_ITEM_GAP, px(".mb", "gap"));
    assert_eq!(size::MB_BAR_WIDTH, px(".mb-bar", "width"));
    assert_eq!(size::MB_BAR_HEIGHT, px(".mb-bar", "height"));
    assert_eq!(size::MB_BAR_RADIUS, px(".mb-bar", "border-radius"));
    assert_eq!(css(".mb-bar", "border"), "1.5px solid var(--text-3)");
    assert_eq!(size::MB_BAR_BORDER, 1.5);
    assert_eq!(size::MB_BAR_PAD, px(".mb-bar", "padding"));
    assert_eq!(size::MB_FILL_RADIUS, px(".mb-bar b", "border-radius"));
    assert_eq!(size::MB_CAP_OVERHANG, -px(".mb-bar::after", "right"));
    assert_eq!(size::MB_CAP_TOP, px(".mb-bar::after", "top"));
    assert_eq!(size::MB_CAP_WIDTH, px(".mb-bar::after", "width"));
    assert_eq!(size::MB_CAP_HEIGHT, px(".mb-bar::after", "height"));
    assert_eq!(
        nums(".mb-bar::after", "border-radius"),
        [0.0, size::MB_CAP_RADIUS, size::MB_CAP_RADIUS, 0.0]
    );

    assert_eq!(size::MODES_GAP, px(".modes", "gap"));
    assert_eq!(size::MODES_PAD, px(".modes", "padding"));
    assert_eq!(size::MODES_MARGIN, px(".modes", "margin"));
    assert_eq!(size::MODE_HEIGHT, px(".mode", "height"));
    assert_eq!(size::MODE_GAP, px(".mode", "gap"));
    assert_eq!(size::MODE_ICON, px(".mode svg", "width"));
    assert_eq!(size::MODE_SPIN, px(".mode .spin", "width"));
    assert_eq!(
        css(".mode.pending", "outline"),
        format!("{}px dashed var(--tone)", size::MODE_OUTLINE)
    );
    assert_eq!(
        -size::MODE_OUTLINE_INSET,
        px(".mode.pending", "outline-offset")
    );
    assert_eq!(
        nums(".mode-status", "padding"),
        [0.0, size::MODE_STATUS_PAD_X, size::MODE_STATUS_PAD_BOTTOM]
    );
    assert_eq!(size::MODE_STATUS_GAP, px(".mode-status", "gap"));
    assert_eq!(
        size::MODE_STATUS_MIN_HEIGHT,
        px(".mode-status", "min-height")
    );
    assert_eq!(size::EQ_HEIGHT, px(".eq", "height"));
    assert_eq!(
        nums(".eq", "padding"),
        [size::EQ_PAD_TOP, size::EQ_PAD_X, size::EQ_PAD_BOTTOM],
    );
    assert_eq!(size::EQ_GAP, px(".eq", "gap"));
    assert_eq!(size::EQ_BAND_GAP, px(".eq-band", "gap"));
    assert_eq!(size::SLIDER_ROW_GAP, px(".slider-row", "gap"));
    assert_eq!(
        nums(".slider-row", "padding"),
        [
            size::SLIDER_ROW_PAD_TOP,
            size::SLIDER_ROW_PAD_X,
            size::SLIDER_ROW_PAD_BOTTOM
        ]
    );
    assert_eq!(size::SLIDER_LABEL_WIDTH, px(".slider-row .lbl", "width"));
    assert_eq!(size::SLIDER_VALUE_WIDTH, px(".slider-row .val", "width"));
    assert_eq!(
        nums(".tray .modes", "margin"),
        [
            size::TRAY_MODES_MARGIN_TOP,
            0.0,
            size::TRAY_MODES_MARGIN_BOTTOM,
            size::TRAY_MODES_MARGIN_LEFT
        ]
    );
    assert_eq!(size::TRAY_MODES_PAD, px(".tray .modes", "padding"));
    assert_eq!(size::TRAY_MODES_GAP, px(".tray .modes", "gap"));
    assert_eq!(size::TRAY_MODE_HEIGHT, px(".tray .mode", "height"));
    assert_eq!(size::TRAY_MODE_GAP, px(".tray .mode", "gap"));
    assert_eq!(size::TRAY_MODE_ICON, px(".tray .mode svg", "width"));
    assert_eq!(
        nums(".tray .mode", "padding"),
        [0.0, size::TRAY_MODE_PAD_X],
        "`padding: 0 4px`"
    );

    assert_eq!(size::NAV_ITEM_GAP, px(".nav-item", "gap"));
    assert_eq!(size::NAV_ITEM_MIN_HEIGHT, px(".nav-item", "min-height"));
    assert_eq!(
        size::NAV_ITEM_BORDER_RADIUS,
        px(".nav-item", "border-radius")
    );
    assert_eq!(
        nums(".nav-item", "padding"),
        [
            size::NAV_ITEM_PAD_Y,
            size::NAV_ITEM_PAD_RIGHT,
            size::NAV_ITEM_PAD_Y,
            size::NAV_ITEM_PAD_LEFT
        ]
    );
    assert_eq!(size::NAV_AVATAR_SIZE, px(".nav-avatar", "width"));
    assert_eq!(size::NAV_CHIP_SIZE, px(".nav-chip", "width"));
    assert_eq!(size::NAV_CHIP_GLYPH, px(".nav-chip svg", "width"));
    assert_eq!(size::NAV_BOLT, px(".nav-avatar .bolt", "width"));
    assert_eq!(size::NAV_BOLT_OFFSET, px(".nav-avatar .bolt", "right"));
    assert_eq!(size::NAV_BOLT_GLYPH, px(".nav-avatar .bolt svg", "width"));
    assert_eq!(
        size::NAV_TEXT_LINE_HEIGHT,
        css(".nav-text", "line-height").parse::<f32>().unwrap()
    );
    assert_eq!(size::NAV_BADGE_HEIGHT, px(".nav-badge", "height"));
    assert_eq!(size::NAV_BADGE_MIN_WIDTH, px(".nav-badge", "min-width"));
    assert_eq!(nums(".nav-badge", "padding"), [0.0, size::NAV_BADGE_PAD_X]);

    assert_eq!(size::DIALOG_WIDTH, px(".dialog", "width"));
    assert_eq!(size::DIALOG_BORDER_RADIUS, px(".dialog", "border-radius"));
    assert_eq!(
        nums(".dialog", "padding"),
        [
            size::DIALOG_PAD_TOP,
            size::DIALOG_PAD_X,
            size::DIALOG_PAD_BOTTOM
        ]
    );
    assert_eq!(size::DIALOG_ICON_SIZE, px(".dialog-icon", "width"));
    assert_eq!(
        css(".dialog-icon", "margin"),
        format!("0 auto {}px", size::DIALOG_ICON_MARGIN_BOTTOM)
    );
    assert_eq!(
        css(".dialog h2", "margin"),
        format!("0 0 {}px", size::DIALOG_TITLE_MARGIN_BOTTOM)
    );
    assert_eq!(
        css(".dialog p", "margin"),
        format!("0 0 {}px", size::DIALOG_BODY_MARGIN_BOTTOM)
    );
    assert_eq!(size::FACTS_BORDER_RADIUS, px(".facts", "border-radius"));
    assert_eq!(
        nums(".facts", "margin"),
        [size::FACTS_MARGIN_TOP, 0.0, size::FACTS_MARGIN_BOTTOM]
    );
    assert_eq!(size::FACTS_GAP, px(".facts div", "gap"));
    assert_eq!(
        nums(".facts div", "padding"),
        [size::FACTS_PAD_Y, size::FACTS_PAD_X]
    );
    assert_eq!(size::DIALOG_ACTIONS_GAP, px(".dialog-actions", "gap"));
    assert_eq!(
        size::DIALOG_BTN_HEIGHT,
        px(".dialog-actions .btn", "height")
    );
}

#[test]
fn widget_kit_ii_text_specs_match_mock_css() {
    // derived-doc: design/mock/index.html:99-128, commit 2428585, :230-239, :299-307, :333-337, :355-358.
    spec_matches(text::BATT_NUM, ".batt-num", 400);
    spec_matches(text::BATT_NUM_UNIT, ".batt-num small", 400);
    spec_matches(text::BATT_LABEL, ".batt-label", 400);
    spec_matches(text::NAV_NAME, ".nav-name", 400);
    spec_matches(text::NAV_SUB, ".nav-sub", 400);
    // The bold run and the dimmed name take their size from the line they are in; only the
    // weight is theirs.
    let weight = |sel: &str| css(sel, "font-weight").parse::<u16>().unwrap();
    assert_eq!(text::NAV_SUB_BOLD.size, px(".nav-sub", "font-size"));
    assert_eq!(text::NAV_SUB_BOLD.weight, weight(".nav-sub b"));
    assert_eq!(text::NAV_NAME_DIM.size, px(".nav-name", "font-size"));
    assert_eq!(text::NAV_NAME_DIM.weight, weight(".nav-item.dim .nav-name"));
    assert_eq!(text::NAV_SUB_BOLD_DIM.size, px(".nav-sub", "font-size"));
    assert_eq!(
        text::NAV_SUB_BOLD_DIM.weight,
        weight(".nav-item.dim .nav-sub b")
    );
    spec_matches(text::NAV_BADGE, ".nav-badge", 400);
    spec_matches(text::MODE_LABEL, ".mode span", 400);
    // The tray's label only changes the size; the weight is `.mode span`'s.
    assert_eq!(
        text::TRAY_MODE_LABEL.size,
        px(".tray .mode span", "font-size")
    );
    assert_eq!(text::TRAY_MODE_LABEL.weight, text::MODE_LABEL.weight);
    assert_eq!(text::MINIBATT_BOLD.size, px(".mb", "font-size"));
    assert_eq!(text::MINIBATT_BOLD.weight, weight(".mb strong"));
    spec_matches(text::SLIDER_LABEL, ".slider-row .lbl", 400);
    assert_eq!(
        text::MINIBATT_BOLD_STALE.weight,
        css(".minibatt.stale .mb strong", "font-weight")
            .parse::<u16>()
            .unwrap()
    );
    assert_eq!(text::MINIBATT_BOLD_STALE.size, text::MINIBATT.size);
    // `.dialog p` is the body's 13 px with line-height 1.5; its `<b>` is bold.
    assert_eq!(text::DIALOG_BODY.size, px("body", "font-size"));
    assert_eq!(text::DIALOG_BODY.line_height, Some(1.5));
    assert_eq!(css(".dialog p", "line-height"), "1.5");
    assert_eq!(
        text::DIALOG_BODY_BOLD.line_height,
        text::DIALOG_BODY.line_height
    );
    assert_eq!(text::FACTS_ROW.size, px(".facts div", "font-size"));
    assert_eq!(text::FACTS_VALUE.size, text::FACTS_ROW.size);
    assert_eq!(text::MODE_STATUS.size, px(".mode-status", "font-size"));
}

#[test]
fn widget_kit_ii_effects_match_mock_css() {
    use dc_app::theme::effect;
    // derived-doc: design/mock/index.html:266, commit 2428585, :269, :329, :105-106, :330, :37, :60.
    assert_eq!(
        effect::MODE_DISABLED_OPACITY,
        css(".mode:disabled", "opacity").parse::<f32>().unwrap()
    );
    let on = css(".mode.on", "box-shadow");
    assert!(
        on.starts_with(&format!(
            "0 {}px {}px color-mix(in srgb, var(--tone) {}%, transparent)",
            effect::MODE_ON_SHADOW.y,
            effect::MODE_ON_SHADOW.blur,
            effect::MODE_ON_SHADOW.percent
        )),
        "{on}"
    );
    assert!(
        on.ends_with(&format!(
            "inset 0 1px 0 rgba(255,255,255,.{})",
            (effect::MODE_ON_HIGHLIGHT_ALPHA * 10.0).round()
        )),
        "{on}"
    );
    let [r, g, b] = effect::SCRIM_RGB;
    assert_eq!(
        css(".scrim", "background").split(';').next().unwrap(),
        format!("rgba({r},{g},{b},.35)")
    );
    assert_eq!(effect::SCRIM_ALPHA, 0.35);
    assert_eq!(
        css(".nav-item.active", "background"),
        format!(
            "linear-gradient({}deg, color-mix(in srgb, var(--tone) {}%, transparent), color-mix(in srgb, var(--tone) {}%, transparent))",
            effect::NAV_ACTIVE_ANGLE_DEG,
            effect::NAV_ACTIVE_FROM_PERCENT,
            effect::NAV_ACTIVE_TO_PERCENT
        )
    );
    assert!(css(".nav-item.active", "box-shadow").starts_with(&format!(
        "inset 0 0 0 {}px color-mix(in srgb, var(--tone) {}%, transparent)",
        size::NAV_ACTIVE_RING,
        effect::NAV_ACTIVE_RING_PERCENT
    )));
    // The dialog's shadow is `--shadow`, which differs by theme.
    let shadow = |layers: &[effect::RgbaShadow; 2]| {
        layers
            .iter()
            .map(|l| {
                let [r, g, b] = l.rgb;
                let spread = if l.spread > 0.0 {
                    format!(" {}", l.spread)
                } else {
                    String::new()
                };
                format!(
                    "{} {} {}{spread} rgba({r}, {g}, {b}, {})",
                    l.x, l.y, l.blur, l.alpha
                )
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let unit = |v: &str| v.replace("px", "");
    assert_eq!(
        shadow(&effect::DIALOG_SHADOW_LIGHT),
        unit(&vars(":root")["shadow"])
    );
    assert_eq!(
        shadow(&effect::DIALOG_SHADOW_DARK),
        unit(&vars("[data-theme=\"dark\"]")["shadow"])
    );
    assert_eq!(css(".dialog", "box-shadow"), "var(--shadow)");
}

// derived-doc: design/mock/index.html:112, commit 2428585 (`.nav-chip`: tone 26% over transparent, ink tone 65%
// over --text); :267 (`.mode.pending` is a 2 px dashed outline; Chromium's dash is 3 widths on, 2 off, G26).
#[test]
fn nav_chip_percents_and_outline_dash_match_the_mock() {
    use dc_app::theme::{effect, size};
    let chip = format!(
        "{} {}",
        css(".nav-chip", "background"),
        css(".nav-chip", "color")
    );
    assert!(
        chip.contains(&format!(
            "var(--tone) {}%, transparent",
            effect::NAV_CHIP_BG_PERCENT
        )),
        "{chip}"
    );
    assert!(
        chip.contains(&format!(
            "var(--tone) {}%, var(--text)",
            effect::NAV_CHIP_INK_PERCENT
        )),
        "{chip}"
    );
    assert_eq!(
        css(".mode.pending", "outline").split_whitespace().next(),
        Some("2px")
    );
    assert_eq!(size::MODE_OUTLINE_DASH, 3.0 * size::MODE_OUTLINE);
    assert_eq!(size::MODE_OUTLINE_DASH_GAP, 2.0 * size::MODE_OUTLINE);
}

#[test]
fn is_dark_tells_the_themes_apart_in_both_materials() {
    for material in [Material::Solid, Material::Translucent] {
        assert!(palette(ThemeMode::Dark, material).is_dark());
        assert!(!palette(ThemeMode::Light, material).is_dark());
    }
}

#[test]
#[expect(
    clippy::cognitive_complexity,
    reason = "one table of mock-CSS-vs-constant pairs; splitting it would only scatter the table"
)]
fn shell_sizes_match_mock_css() {
    // derived-doc: design/mock/index.html:76-157, commit 2428585 (the line cite is on each
    // constant in size.rs).
    assert_eq!(
        nums(".sidebar", "margin"),
        [
            size::SIDEBAR_MARGIN_TOP,
            size::SIDEBAR_MARGIN_RIGHT,
            size::SIDEBAR_MARGIN_BOTTOM,
            size::SIDEBAR_MARGIN_LEFT
        ]
    );
    assert_eq!(css(".sidebar", "border"), "1px solid var(--line)");
    assert_eq!(size::SIDEBAR_BORDER_WIDTH, 1.0);
    assert_eq!(nums(".titlebar", "padding"), [0.0, size::TITLEBAR_PAD_X]);
    assert_eq!(size::DOTS_GAP, px(".dots", "gap"));
    assert_eq!(size::DOT_SIZE, px(".dots i", "width"));
    assert_eq!(size::DOT_SIZE, px(".dots i", "height"));
    assert_eq!(
        nums(".search-row", "margin"),
        [
            size::SEARCH_MARGIN_TOP,
            size::SEARCH_MARGIN_X,
            size::SEARCH_MARGIN_BOTTOM
        ]
    );
    assert_eq!(nums(".search", "padding"), [0.0, size::SEARCH_PAD_X]);
    assert_eq!(size::SEARCH_GAP, px(".search", "gap"));
    assert_eq!(size::SEARCH_ICON, px(".search svg", "width"));
    assert_eq!(
        nums(".nav", "padding"),
        [0.0, size::NAV_PAD_X, size::NAV_PAD_BOTTOM]
    );
    assert_eq!(
        nums(".nav-label", "padding"),
        [
            size::NAV_LABEL_PAD_TOP,
            size::NAV_LABEL_PAD_X,
            size::NAV_LABEL_PAD_BOTTOM
        ]
    );
    assert_eq!(size::NAV_HOME_PAD_LEFT, px(".nav-home", "padding-left"));
    assert_eq!(size::NAV_HOME_CHIP_SIZE, px(".nav-home .nav-chip", "width"));
    assert_eq!(nums(".sidebar-foot", "padding"), [size::FOOT_PAD]);
    assert_eq!(size::FOOT_GAP, px(".sidebar-foot", "gap"));
    assert_eq!(size::ADD_BTN_GAP, px(".add-btn", "gap"));
    assert_eq!(size::ADD_BTN_ICON, px(".add-btn svg", "width"));
    assert_eq!(size::GEAR_ICON, px(".gear-btn svg", "width"));
    assert_eq!(css(".add-btn", "border"), "1px solid var(--line)");
    assert_eq!(css(".gear-btn", "border"), "1px solid var(--line)");
    assert_eq!(size::FOOT_BTN_BORDER, 1.0);
    assert_eq!(size::MAIN_BAR_TOP, px(".main-bar", "top"));
    assert_eq!(size::MAIN_BAR_SIDE, px(".main-bar", "left"));
    assert_eq!(size::MAIN_BAR_SIDE, px(".main-bar", "right"));
    assert_eq!(size::MAIN_BAR_HEIGHT, px(".main-bar", "height"));
    assert_eq!(size::MAIN_BAR_GAP, px(".main-bar", "gap"));
    assert_eq!(
        nums(".back, .main-title", "padding"),
        [0.0, size::CAPSULE_PAD_X]
    );
    assert_eq!(css(".back, .main-title", "border"), "1px solid var(--line)");
    assert_eq!(size::CAPSULE_BORDER_WIDTH, 1.0);
    assert_eq!(size::BACK_PAD_LEFT, px(".back", "padding-left"));
    assert_eq!(size::BACK_GAP, px(".back", "gap"));
    assert_eq!(size::BACK_ICON, px(".back svg", "width"));
    assert_eq!(
        nums(".content", "padding"),
        [
            size::CONTENT_PAD_TOP,
            size::CONTENT_PAD_X,
            size::CONTENT_PAD_BOTTOM
        ]
    );
    assert_eq!(
        size::CONTENT_PAD_TOP_WITH_BAR,
        px(".main-bar:not(:empty) + .content", "padding-top")
    );
    assert!(
        MOCK.contains(&format!("scrollTop > {}", size::SCROLLED_AFTER)),
        "the scroll threshold"
    );
}

#[test]
fn shell_colours_and_effects_match_mock_css() {
    // derived-doc: design/mock/index.html:38, :61, :90, :138, commit 2428585.
    for (colour, hex_value) in [
        (tokens::DOT_CLOSE, "#ff5f57"),
        (tokens::DOT_MINIMIZE, "#febc2e"),
        (tokens::DOT_MAXIMIZE, "#28c840"),
    ] {
        assert_eq!(colour, hex(hex_value));
    }
    for (spec, selector) in [
        (effect::FLOAT_SHADOW_LIGHT, ":root"),
        (effect::FLOAT_SHADOW_DARK, "[data-theme=\"dark\"]"),
    ] {
        let float = vars(selector).get("float").cloned().unwrap();
        let [r, g, b] = spec.rgb;
        let expected = format!(
            "0 {}px {}px rgba({r}, {g}, {b}, {})",
            spec.y, spec.blur, spec.alpha
        );
        assert_eq!(spec.x, 0.0);
        assert!(float.starts_with(&expected), "{float} vs {expected}");
        assert_eq!(spec.spread, 0.0);
    }
    let active = css(".add-btn.active, .gear-btn.active", "background");
    assert!(
        active.contains(&format!(
            "var(--accent) {}%, transparent",
            effect::FOOT_ACTIVE_BG_PERCENT
        )),
        "{active}"
    );
    let border = css(".add-btn.active, .gear-btn.active", "border-color");
    assert!(
        border.contains(&format!(
            "var(--accent) {}%, transparent",
            effect::FOOT_ACTIVE_BORDER_PERCENT
        )),
        "{border}"
    );
}

#[test]
fn shell_text_specs_match_mock_css() {
    // derived-doc: design/mock/index.html:98, :152, commit 2428585.
    spec_matches(text::NAV_LABEL_COUNT, ".nav-label small", 400);
    assert_eq!(text::BACK.size, px("body", "font-size"));
    assert_eq!(text::BACK.weight.to_string(), css(".back", "font-weight"));
}

#[test]
fn the_check_page_matches_the_mock_css() {
    // derived-doc: design/mock/index.html, `.chk-*` ("Check my device", approved 2026-12-23).
    spec_matches(text::CHECK_TEXT, ".chk-text", 400);
    spec_matches(text::CHECK_NOTE, ".chk-note", 400);
    assert_eq!(
        css(".chk-text", "padding"),
        format!("{}px {}px", size::CHECK_TEXT_Y, size::CHECK_TEXT_X)
    );
    assert_eq!(size::CHECK_HEAD_BOTTOM, px(".chk-head", "margin-bottom"));
    assert_eq!(size::CHECK_ACTIONS_GAP, px(".chk-actions", "gap"));
    assert_eq!(
        css(".chk-actions", "margin"),
        format!("{}px 0 0", size::CHECK_ACTIONS_TOP)
    );
    assert_eq!(
        css(".chk-note", "margin"),
        format!("{}px {}px 0", size::CHECK_NOTE_TOP, size::CHECK_LEAD_X)
    );
    let lead = format!(
        "{}px {}px {}px",
        size::CHECK_LEAD_TOP,
        size::CHECK_LEAD_X,
        size::CHECK_LEAD_BOTTOM
    );
    assert_eq!(css(".chk-lead", "margin"), lead);
}

/// `design/mock/NOTES.md`, "Notifications button".
#[test]
fn the_bell_and_its_popover_have_the_mocks_sizes() {
    use dc_app::theme::notices as n;
    for (name, value, selector, prop) in [
        ("BELL_SIZE", n::BELL_SIZE, ".bell-btn", "width"),
        ("BELL_SIZE", n::BELL_SIZE, ".bell-btn", "height"),
        ("BELL_ICON", n::BELL_ICON, ".bell-btn svg", "width"),
        ("BELL_GAP", n::BELL_GAP, ".search-row", "gap"),
        ("BADGE_SIDE", n::BADGE_SIDE, ".bell-badge", "min-width"),
        ("BADGE_SIDE", n::BADGE_SIDE, ".bell-badge", "height"),
        ("BADGE_OUT", -n::BADGE_OUT, ".bell-badge", "top"),
        ("BADGE_OUT", -n::BADGE_OUT, ".bell-badge", "right"),
        ("POPOVER_WIDTH", n::POPOVER_WIDTH, ".notices", "width"),
        (
            "POPOVER_PAD",
            f32::from(n::POPOVER_PAD),
            ".notices",
            "padding",
        ),
        ("ROW_PAD", n::ROW_PAD, ".notice", "padding"),
        ("ROW_GAP", n::ROW_GAP, ".notice", "gap"),
        ("ROW_RADIUS", n::ROW_RADIUS, ".notice", "border-radius"),
        ("CLEAR_SIZE", n::CLEAR_SIZE, ".notice-x", "width"),
        ("CLEAR_SIZE", n::CLEAR_SIZE, ".notice-x", "height"),
        ("CLEAR_GLYPH", n::CLEAR_GLYPH, ".notice-x svg", "width"),
    ] {
        assert_eq!(value, px(selector, prop), "{name}: {selector} {prop}");
    }
    assert_eq!(nums(".bell-badge", "padding"), [0.0, n::BADGE_PAD_X]);
    assert_eq!(
        nums(".notices-head", "padding"),
        [n::HEAD_PAD_Y, n::HEAD_PAD_X]
    );
    assert_eq!(nums(".notices-empty", "padding"), [n::EMPTY_PAD_Y, 0.0]);
}
