//! Models no owner has confirmed (derived-private: PN-OPPO-151): recognised and read, and every
//! change refused with "not confirmed on this model yet" before a byte goes out.
//!
//! derived-private: PN-OPPO-11 (product id `00 <id LE>`), PN-OPPO-12 (a SET is the slot's bit),
//! PN-OPPO-13 (a report is the report child's bit), PN-OPPO-16 (the preset id is the `0x0406` id),
//! PN-OPPO-22 (the switch read); each model's entry is cited where its script is. The replies are
//! laid out by hand from those; no byte was copied from our encoder.

use dc_protocol::oppo::guard::NOT_CONFIRMED;
use dc_protocol::oppo::models::{AncLevel, Feature, NoiseMode, OppoEqPreset};

use super::*;
use crate::oppo::OppoSetting;

fn oppo(s: &DeviceSnapshot) -> &crate::oppo::OppoReadings {
    s.oppo.as_ref().unwrap()
}

async fn write(script: &Script, setting: OppoSetting) -> (Harness, Result<WriteOutcome, ApiError>) {
    let mut h = start(&script.text(), None).await;
    h.init_done().await;
    h.at(1000).await;
    let outcome = h.set(Setting::Oppo(setting)).await.await.unwrap();
    (h, outcome)
}

/// Every setting reading of a model with no data: unknown, never "not on" the model.
fn reads_no_data(s: &DeviceSnapshot) {
    fn why<T>(r: &Reading<T>) -> Option<&str> {
        match r {
            Reading::Unsupported { reason } => Some(reason),
            Reading::Value { .. } | Reading::Error(_) => None,
        }
    }
    let o = oppo(s);
    let no_data = Some("no data for this model yet");
    assert_eq!(why(&o.noise_control), no_data);
    assert_eq!(why(&o.eq_preset), no_data);
    assert_eq!(why(&o.bass_level), no_data);
    for f in Feature::ALL {
        assert_eq!(why(o.switch(f)), no_data, "{f:?}");
    }
}

/// The refusal of an unconfirmed model: the guard's reason, never "not on".
fn not_confirmed(outcome: &Result<WriteOutcome, ApiError>) -> bool {
    matches!(outcome, Err(ApiError::NotSupported { reason }) if *reason == NOT_CONFIRMED)
}

/// The switch ids of the Buds Ace 3, in `statusQuery` order (`06` is left out: game sound).
const ACE3_IDS: [u8; 5] = [0x04, 0x11, 0x18, 0x1B, 0x1D];

impl Script {
    /// A `OnePlus` Buds Ace 3 (`066414`, reply `00 14 64 06`; PN-OPPO-168): the Nord Buds 4 tree
    /// reporting Transparency (report child slot 8, `00 01`), preset id 1 (Bass, mode 12), wear
    /// detection on and the other switches off.
    pub(super) fn buds_ace3() -> Self {
        let pairs = [(0x04, 1), (0x11, 0), (0x18, 0), (0x1B, 0), (0x1D, 0)];
        Self::head("OnePlus Buds Ace 3", [0x14, 0x64, 0x06])
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
            .push_step(step(0x010C, &[1, 1], &[0x00, 1, 1, 0x00, 0x01]))
            .push_step(step(
                0x010D,
                &feature_request(&ACE3_IDS),
                &feature_reply(&pairs),
            ))
            .push_step(step(0x010F, &[], &[0x00, 0x01]))
            .with_gestures()
    }

    /// An OPPO Enco W11 (`061010`, reply `00 10 10 06`; PN-OPPO-180): no `statusQuery`, no noise
    /// or preset data, so only the battery is read.
    fn enco_w11() -> Self {
        Self::head("OPPO Enco W11", [0x10, 0x10, 0x06])
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
            .with_gestures()
    }
}

#[tokio::test(start_paused = true)]
async fn an_unconfirmed_oneplus_model_is_recognised_and_read() {
    let mut h = start(&Script::buds_ace3().text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Buds Ace 3"));
    assert_eq!(brand_of(&s), Some(Brand::OnePlus));
    assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
    let o = oppo(&s);
    assert_eq!(o.product_id, Some(0x06_6414));
    assert_eq!(
        o.noise_control,
        confirmed(NoiseMode::Transparency, snapshot_at(110))
    );
    assert_eq!(o.in_ear_detection, confirmed(true, snapshot_at(130)));
    assert_eq!(o.spatial_audio, confirmed(false, snapshot_at(130)));
    assert_eq!(o.eq_preset, confirmed(OppoEqPreset::Bass, snapshot_at(150)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// Every kind of change the row's data allows is refused, and no SET goes out (the script has none,
// so one would be a mismatch).
#[tokio::test(start_paused = true)]
async fn an_unconfirmed_oneplus_model_takes_no_change() {
    let high = NoiseMode::NoiseCancelling {
        level: Some(AncLevel::High),
    };
    for setting in [
        OppoSetting::NoiseControl(high),
        OppoSetting::EqPreset(OppoEqPreset::Balanced),
        OppoSetting::Switch(Feature::InEarDetection, false),
        OppoSetting::Switch(Feature::SpatialAudio, true),
    ] {
        let (h, outcome) = write(&Script::buds_ace3(), setting).await;
        assert!(not_confirmed(&outcome), "{setting:?}: {outcome:?}");
        h.at(3000).await;
        assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    }
}

// A row with no setting data: the battery is read, every setting reads "no data for this model
// yet" (nothing says the model lacks it), nothing else is asked, and a change is refused as not
// confirmed, not as missing from the model.
#[tokio::test(start_paused = true)]
async fn a_bare_unconfirmed_model_reads_its_battery_and_takes_no_change() {
    let mut h = start(&Script::enco_w11().text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Enco W11"));
    reads_no_data(&s);
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());

    let off = OppoSetting::NoiseControl(NoiseMode::Off);
    let (h, outcome) = write(&Script::enco_w11(), off).await;
    assert!(not_confirmed(&outcome), "{outcome:?}");
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// The `OnePlus` Buds' second id (`068414`, reply `00 14 84 06`; PN-OPPO-170, PN-OPPO-146) is the
// Buds' row.
#[tokio::test(start_paused = true)]
async fn the_second_id_of_the_oneplus_buds_is_the_buds() {
    let script = Script::head("OnePlus Buds", [0x14, 0x84, 0x06])
        .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
        .with_gestures();
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Buds"));
    assert_eq!(brand_of(&s), Some(Brand::OnePlus));
    assert_eq!(
        crate::oppo::model(&s).map(|m| m.product_id),
        Some(0x06_0414)
    );
    reads_no_data(&s);
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

/// The switch ids of the Enco Free4, in `statusQuery` order.
const FREE4_IDS: [u8; 5] = [0x04, 0x11, 0x18, 0x06, 0x1B];

impl Script {
    /// An OPPO Enco Free4 (`068C10`, reply `00 10 8C 06`; PN-OPPO-200): the Nord Buds 4 tree with
    /// Adaptive at slot 11, which it reports (`00 08`); presets none of ours, so no equalizer read;
    /// game mode on, the other switches off.
    fn enco_free4() -> Self {
        Self::free4("OPPO Enco Free4", [0x10, 0x8C, 0x06])
    }

    /// The same for the Enco Free4 Dynaudio (`06C010`; PN-OPPO-211), which has the same tree and switches.
    pub(super) fn enco_free4_dynaudio() -> Self {
        Self::free4("OPPO Enco Free4 Dynaudio", [0x10, 0xC0, 0x06])
    }

    fn free4(name: &'static str, id: [u8; 3]) -> Self {
        let pairs = [(0x04, 0), (0x11, 0), (0x18, 0), (0x06, 1), (0x1B, 0)];
        Self::head(name, id)
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
            .push_step(step(0x010C, &[1, 1], &[0x00, 1, 1, 0x00, 0x08]))
            .push_step(step(
                0x010D,
                &feature_request(&FREE4_IDS),
                &feature_reply(&pairs),
            ))
            .with_gestures()
    }
}

#[tokio::test(start_paused = true)]
async fn an_unconfirmed_oppo_model_is_recognised_read_and_never_written() {
    let mut h = start(&Script::enco_free4().text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Enco Free4"));
    assert_eq!(brand_of(&s), Some(Brand::Oppo));
    let o = oppo(&s);
    assert_eq!(
        o.noise_control,
        confirmed(NoiseMode::Adaptive, snapshot_at(110))
    );
    assert_eq!(o.game_mode, confirmed(true, snapshot_at(130)));
    assert!(matches!(
        &o.eq_preset,
        Reading::Unsupported { reason } if reason == "this model's equalizer presets are not supported yet"
    ));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());

    // no record shows a change on a pair with this product id
    for setting in [
        OppoSetting::NoiseControl(NoiseMode::Off),
        OppoSetting::NoiseControl(NoiseMode::Adaptive),
        OppoSetting::EqPreset(OppoEqPreset::Balanced),
        OppoSetting::Switch(Feature::GameMode, false),
        OppoSetting::Switch(Feature::SpatialAudio, true),
    ] {
        let (h, outcome) = write(&Script::enco_free4(), setting).await;
        assert!(not_confirmed(&outcome), "{setting:?}: {outcome:?}");
        h.at(3000).await;
        assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    }
}

/// The switch ids of the realme Buds Wireless 6 ANC: `statusQuery`, then `1A` (`windMode`) and `1D`
/// (`bassBands` 3); `09` is already in the list.
const W6_ANC_IDS: [u8; 6] = [0x06, 0x09, 0x11, 0x1B, 0x1A, 0x1D];

impl Script {
    /// A realme Buds Wireless 6 ANC (`052052`, reply `00 52 20 05`; PN-OPPO-221): a neckband with
    /// `oneButton` (one battery), the realme levels tree reporting Medium (slot 4, `10`), preset id 3
    /// (Clear Bass, mode 104), wind noise reduction on and the other switches off.
    fn wireless6_anc() -> Self {
        let pairs = [
            (0x06, 0),
            (0x09, 0),
            (0x11, 0),
            (0x1B, 0),
            (0x1A, 1),
            (0x1D, 0),
        ];
        Self::head("Realme Buds Wireless 6 ANC", [0x52, 0x20, 0x05])
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
            .push_step(step(0x010C, &[1, 1], &[0x00, 1, 1, 0x10]))
            .push_step(step(
                0x010D,
                &feature_request(&W6_ANC_IDS),
                &feature_reply(&pairs),
            ))
            .push_step(step(0x010F, &[], &[0x00, 0x03]))
            .with_gestures()
    }
}

#[tokio::test(start_paused = true)]
async fn an_unconfirmed_realme_model_is_recognised_read_and_never_written() {
    let mut h = start(&Script::wireless6_anc().text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Buds Wireless 6 ANC"));
    assert_eq!(brand_of(&s), Some(Brand::Realme));
    let parts: Vec<Part> = s.battery.iter().map(|p| p.part).collect();
    assert_eq!(parts, [Part::Single]);
    let o = oppo(&s);
    let mid = NoiseMode::NoiseCancelling {
        level: Some(AncLevel::Mid),
    };
    assert_eq!(o.noise_control, confirmed(mid, snapshot_at(110)));
    assert_eq!(o.wind_noise, confirmed(true, snapshot_at(130)));
    assert_eq!(
        o.eq_preset,
        confirmed(OppoEqPreset::ClearBass, snapshot_at(150))
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());

    for setting in [
        OppoSetting::NoiseControl(NoiseMode::Transparency),
        OppoSetting::EqPreset(OppoEqPreset::Balanced),
        OppoSetting::Switch(Feature::WindNoise, false),
        OppoSetting::BassLevel(1),
    ] {
        let (h, outcome) = write(&Script::wireless6_anc(), setting).await;
        assert!(not_confirmed(&outcome), "{setting:?}: {outcome:?}");
        h.at(3000).await;
        assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    }
}

impl Script {
    /// A DIZO `GoPods` (`C70A70`, reply `00 70 0A C7`; PN-OPPO-240): no setting data, so only the
    /// battery is read.
    fn dizo_gopods() -> Self {
        Self::head("DIZO GoPods", [0x70, 0x0A, 0xC7])
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
            .with_gestures()
    }
}

#[tokio::test(start_paused = true)]
async fn an_unconfirmed_dizo_model_is_recognised_read_and_never_written() {
    let mut h = start(&Script::dizo_gopods().text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("GoPods"));
    assert_eq!(brand_of(&s), Some(Brand::Dizo));
    assert_eq!(s.parts, &[Part::Left, Part::Right, Part::Case]);
    reads_no_data(&s);
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());

    let vocal = OppoSetting::EqPreset(OppoEqPreset::Vocal);
    let (h, outcome) = write(&Script::dizo_gopods(), vocal).await;
    assert!(not_confirmed(&outcome), "{outcome:?}");
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// A realme Buds Air 3 (`060812`, reply `00 12 08 06`; PN-OPPO-222): no setting data, so only the
// battery is read and every setting reads "no data for this model yet".
#[tokio::test(start_paused = true)]
async fn an_unconfirmed_realme_model_with_no_data_reads_no_data() {
    let script = Script::head("realme Buds Air 3", [0x12, 0x08, 0x06])
        .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
        .with_gestures();
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Buds Air 3"));
    assert_eq!(brand_of(&s), Some(Brand::Realme));
    reads_no_data(&s);
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

impl Script {
    /// An OPPO Enco M33 (`050C10`, reply `00 10 0C 05`; PN-OPPO-175), a neckband without
    /// `oneButton` whose battery reply carries one entry, part 1 at 30 (`01 01 1E`, the layout of
    /// PN-OPPO-241 and PN-OPPO-243; no capture of this model). The flat tree reports Off (slot 1,
    /// `02`), dynamic bass is off and the preset id is 3 (Clear Vocals, mode 3).
    fn enco_m33() -> Self {
        Self::head("OPPO Enco M33", [0x10, 0x0C, 0x05])
            .push_step(step(0x0106, &[], &[0x00, 1, 1, 0x1E]))
            .push_step(step(0x010C, &[1, 1], &[0x00, 1, 1, 0x02]))
            .push_step(step(
                0x010D,
                &feature_request(&[0x1D]),
                &feature_reply(&[(0x1D, 0)]),
            ))
            .push_step(step(0x010F, &[], &[0x00, 0x03]))
            .with_gestures()
    }
}

// A neckband without `oneButton` is a row again: it shows the one battery its reply carries, no
// buds and no case, and reads its settings; every change is refused as not confirmed.
#[tokio::test(start_paused = true)]
async fn an_unconfirmed_neckband_shows_the_parts_its_reply_carries() {
    let mut h = start(&Script::enco_m33().text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Enco M33"));
    assert_eq!(brand_of(&s), Some(Brand::Oppo));
    assert_eq!(s.parts, &[Part::Single]);
    assert_eq!(
        *part_battery(&s, Part::Single),
        Reading::Value {
            value: battery(30, false),
            freshness: snapshot_at(90),
        }
    );
    let o = oppo(&s);
    assert_eq!(o.noise_control, confirmed(NoiseMode::Off, snapshot_at(110)));
    assert_eq!(o.dynamic_bass, confirmed(false, snapshot_at(130)));
    assert_eq!(
        o.eq_preset,
        confirmed(OppoEqPreset::Vocal, snapshot_at(150))
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());

    let off = OppoSetting::NoiseControl(NoiseMode::Transparency);
    let (h, outcome) = write(&Script::enco_m33(), off).await;
    assert!(not_confirmed(&outcome), "{outcome:?}");
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-private: the Buds Ace 3 entry lists game mode `06` with game sound and `bassEngine`
// (PN-OPPO-168); its row leaves both out on purpose (PN-OPPO-18, PN-OPPO-244), so after a read they
// say "not supported yet", never "not on" the model; nothing is asked for them.
#[tokio::test(start_paused = true)]
async fn a_setting_left_out_on_purpose_reads_not_ported_yet() {
    let mut h = start(&Script::buds_ace3().text(), None).await;
    let s = h.init_done().await;
    let o = oppo(&s);
    assert!(
        matches!(&o.game_mode, Reading::Unsupported { reason } if reason == "not supported yet"),
        "{:?}",
        o.game_mode
    );
    assert!(
        matches!(&o.bass_level, Reading::Unsupported { reason } if reason == "not supported yet"),
        "{:?}",
        o.bass_level
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}
