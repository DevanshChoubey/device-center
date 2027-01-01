//! The device page of each brand of `view::brands` that has no picture of its own, drawn whole in both
//! themes against `tests/snapshots/page_<name>_<theme>.png`. A page is one session, replayed to the end of
//! its first reading; what the values are and where the bytes come from is in the header of its fixture.
//! The brand's own test checks what is said; the pictures are for what only an eye finds.
#![cfg(feature = "snapshots")]

mod rig;

use dc_api::testing::ReplayOptions;
use dc_app::route::SubPage;
use rig::{Rig, Screen, ThemeMode};

/// The picture's name and the session. Two of a brand where the page differs much by model.
const PAGES: [(&str, &str); 26] = [
    ("airpods_pro_2", "airpods_pro_2_init_derived.txt"),
    ("cambridge_a100", "cambridge_a100_init_derived.txt"),
    ("cmf_buds_pro_2", "nothing_cmf_buds_pro_2_init_derived.txt"),
    ("earfun_air_pro_4", "earfun_air_pro_4_init_derived.txt"),
    ("edifier_x5_pro", "edifier_x5_pro_observed.txt"),
    ("fast_pair_buds", "gfps_buds_init_derived.txt"),
    ("fast_pair_headphones", "gfps_headphones_init_derived.txt"),
    ("iqoo_tws_2", "iqoo_tws_2_derived.txt"),
    ("jbl_live_buds_3", "jbl_live_buds_3_init_derived.txt"),
    ("jbl_live_770nc", "jbl_live_770nc_derived.txt"),
    ("jbl_tune_flex_2", "jbl_tune_flex_2_init_derived.txt"),
    ("momentum_4", "momentum_4_init_derived.txt"),
    ("nothing_ear", "nothing_ear_init_derived.txt"),
    ("pixel_buds", "pixel_buds_init_derived.txt"),
    ("pixel_buds_a_series", "pixel_buds_a_series_derived.txt"),
    ("pixel_buds_pro_2", "pixel_buds_pro_2_init_derived.txt"),
    ("qcy_h3_pro", "qcy_h3_pro_init_derived.txt"),
    ("qcy_melobuds_pro", "qcy_melobuds_pro_init_derived.txt"),
    ("redmi_buds_6_play", "redmi_buds_6_play_init_derived.txt"),
    (
        "soundcore_liberty_4_nc",
        "soundcore_liberty_4_nc_init_derived.txt",
    ),
    (
        "soundcore_liberty_5_pro",
        "soundcore_liberty_5_pro_derived.txt",
    ),
    ("soundcore_r50i_vi", "soundcore_r50i_vi_derived.txt"),
    ("soundpeats_h3", "soundpeats_h3_init_derived.txt"),
    (
        "tozo_aerosound6_pro",
        "tozo_aerosound6_pro_init_derived.txt",
    ),
    ("motorola_buds_2", "motorola_buds_2_init_derived.txt"),
    ("vivo_tws_4", "vivo_tws_4_init_derived.txt"),
];

const LAST_ROW: &str = "Forget This Device\u{2026}";
/// More than the longest page needs; the picture is cut to the page's own height.
const TALLEST: f32 = 6_000.0;
/// What is under the last row: its lower half, the card's edge and the page's end.
const BELOW: f32 = 90.0;

#[expect(
    clippy::float_arithmetic,
    reason = "test support: the page's height in points"
)]
fn whole_page(fixture: &str, theme: ThemeMode) -> Rig {
    let mut rig = Rig::new(fixture, ReplayOptions::default(), theme);
    rig.at("14:28:02");
    // past the longest wait for an answer, 5 s
    rig.advance_ms(6_000);
    rig.show(Screen::Device);
    rig.resize(1140.0, TALLEST, 1.0);
    let height = (rig.top_of(LAST_ROW) + BELOW).ceil().max(780.0);
    rig.resize(1140.0, height, 1.0);
    rig
}

#[test]
fn every_brand_page_matches_its_snapshot() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (name, fixture) in PAGES {
        for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
            let mut rig = whole_page(fixture, mode);
            rig.snapshot(&format!("page_{name}_{theme}"));
            results.extend(rig.take_snapshot_results());
        }
    }
}

/// A change that the earbuds did not make (scene `peats-mode-failed`): the old mode stays, and the page says so.
#[test]
fn a_change_the_earbuds_did_not_make_matches_its_snapshot() {
    use dc_app::view::labels::ModeStatus;
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        let mut rig = whole_page("soundpeats_h3_kept_derived.txt", mode);
        rig.click("Transparency");
        rig.advance_ms(11_000);
        let Some(ModeStatus::Line { text, failed: true }) = rig.drawn_mode_status() else {
            panic!("{:?}", rig.drawn_mode_status());
        };
        assert_eq!(
            text,
            "SOUNDPEATS H3 did not confirm Transparency. Still on Off."
        );
        rig.snapshot(&format!("page_soundpeats_h3_not_confirmed_{theme}"));
        results.extend(rig.take_snapshot_results());
    }
}

/// The noise control cycle of a Galaxy model that has Adaptive in it (scene `galaxy-cycle`).
#[test]
fn the_cycle_with_adaptive_matches_its_snapshot() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (theme, mode) in [("dark", ThemeMode::Dark), ("light", ThemeMode::Light)] {
        let mut rig = Rig::new(
            "galaxy_mock_buds4pro_derived.txt",
            ReplayOptions::default(),
            mode,
        );
        rig.at("14:28:02");
        rig.show(Screen::Sub(SubPage::GalaxyControls));
        rig.snapshot(&format!("galaxy_controls_cycle_buds4_{theme}"));
        results.extend(rig.take_snapshot_results());
    }
}
