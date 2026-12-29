//! Models no owner has confirmed (derived-private: PN-OPPO-151): recognised and read, and every
//! change that no public source opens refused with "not confirmed on this model yet" before a byte goes
//! out. The bytes of what the maker's own list opens are typed out from it (docs/oppo-id-audit.md, "Opened by
//! the maker's own list").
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

/// The answer to a read of the noise mode that reports `event`.
fn reports(event: &[u8]) -> Step {
    step(0x010C, &[1, 1], &[&[0, 1, 1], event].concat())
}

/// `setting` is sent with `payload` and counts once `read` says it, not on the acknowledgement alone: where
/// the earbuds still say what they said, it is not confirmed.
async fn takes(
    script: fn() -> Script,
    setting: OppoSetting,
    (command, payload): (u16, &[u8]),
    (read, before): (Step, Step),
) {
    for (read, want) in [
        (read, WriteOutcome::Confirmed),
        (before, WriteOutcome::NotConfirmed),
    ] {
        let mut set = step(command, payload, &[0]);
        set.at = Some(1000);
        let script = script().push_step(set).push_step(read);
        // On the heap: a snapshot holds the readings of every brand, and this future several of them.
        let (_h, outcome) = Box::pin(write(&script, setting)).await;
        assert_eq!(outcome, Ok(want), "{setting:?}");
    }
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

// The maker's list opens noise control (strong 4) and the equalizer (Balanced 0). Every other kind of change
// the row's data allows is refused, and no SET goes out (the script has none, so one would be a mismatch).
#[tokio::test(start_paused = true)]
async fn an_unconfirmed_oneplus_model_takes_only_what_the_makers_list_opens() {
    let high = NoiseMode::NoiseCancelling {
        level: Some(AncLevel::High),
    };
    takes(
        Script::buds_ace3,
        OppoSetting::NoiseControl(high),
        (0x0404, &[1, 1, 0x10]),
        (reports(&[0x10]), reports(&[0, 1])),
    )
    .await;
    takes(
        Script::buds_ace3,
        OppoSetting::EqPreset(OppoEqPreset::Balanced),
        (0x0406, &[0]),
        (step(0x010F, &[], &[0, 0]), step(0x010F, &[], &[0, 1])),
    )
    .await;
    // `wearDetection`: `0403 04`.
    let wear = |on| {
        let pairs = [(0x04, on), (0x11, 0), (0x18, 0), (0x1B, 0), (0x1D, 0)];
        step(0x010D, &feature_request(&ACE3_IDS), &feature_reply(&pairs))
    };
    takes(
        Script::buds_ace3,
        OppoSetting::Switch(Feature::InEarDetection, false),
        (0x0403, &[0x04, 0]),
        (wear(0), wear(1)),
    )
    .await;
    for setting in [
        OppoSetting::Switch(Feature::HighRes, true),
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
    /// Adaptive at slot 11, which it reports (`00 08`); preset id 1; game mode on, the other switches off.
    fn enco_free4() -> Self {
        Self::free4("OPPO Enco Free4", [0x10, 0x8C, 0x06])
            .push_step(step(0x010F, &[], &[0x00, 0x01]))
            .with_gestures()
    }

    /// The same for the Enco Free4 Dynaudio (`06C010`; PN-OPPO-211), which has the same tree and switches.
    pub(super) fn enco_free4_dynaudio() -> Self {
        Self::free4("OPPO Enco Free4 Dynaudio", [0x10, 0xC0, 0x06])
            .push_step(step(0x010F, &[], &[0x00, 0x01]))
            .with_gestures()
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
    }
}

#[tokio::test(start_paused = true)]
async fn an_enco_free4_is_read_and_changes_only_what_two_sources_open() {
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
    // "Pure vocals" is 1: Omega-Destroyer/PairFree 629c134, `data/oneplus/devices.json` L10142-L10168.
    assert_eq!(
        o.eq_preset.value().map(|v| *v.shown()),
        Some(OppoEqPreset::Vocal)
    );
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());

    // 3D audio dropped the link of a sister model, and high-res audio does on every one. For dual connection only the
    // value it already had was written, and turning it on restarted a sister model. (The hearing profile is the maker's
    // own list's, on a link that lists switch changes.)
    for setting in [
        OppoSetting::EqPreset(OppoEqPreset::Balanced),
        OppoSetting::Switch(Feature::DualConnection, true),
        OppoSetting::Switch(Feature::HighRes, true),
        OppoSetting::Switch(Feature::SpatialAudio, true),
    ] {
        let (h, outcome) = write(&Script::enco_free4(), setting).await;
        assert!(not_confirmed(&outcome), "{setting:?}: {outcome:?}");
        h.at(3000).await;
        assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    }

    // Xocks/Enco-Free4-Control-for-macOS 0a665dc docs/Protocol_Notes.md L8: off is written with bit 0 and reported with
    // bit 3.
    let mut off = step(0x0404, &[1, 1, 1], &[0]);
    off.at = Some(1000);
    let script =
        Script::enco_free4()
            .push_step(off)
            .push_step(step(0x010C, &[1, 1], &[0, 1, 1, 8]));
    let (h, outcome) = write(&script, OppoSetting::NoiseControl(NoiseMode::Off)).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

/// The switch ids of the realme Buds Wireless 6 ANC: `statusQuery`, then `1A` (`windMode`) and `1D`
/// (`bassBands` 3); `09` is already in the list.
const W6_ANC_IDS: [u8; 7] = [0x06, 0x09, 0x11, 0x1B, 0x1A, 0x1D, 0x08];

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
async fn an_unconfirmed_realme_model_is_recognised_and_takes_only_what_the_makers_list_opens() {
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

    // Transparency 1 and Nature Balance 0 (realme.json L209-L242 and L244-L274).
    takes(
        Script::wireless6_anc,
        OppoSetting::NoiseControl(NoiseMode::Transparency),
        (0x0404, &[1, 1, 2]),
        (reports(&[2]), reports(&[0x10])),
    )
    .await;
    takes(
        Script::wireless6_anc,
        OppoSetting::EqPreset(OppoEqPreset::Balanced),
        (0x0406, &[0]),
        (step(0x010F, &[], &[0, 0]), step(0x010F, &[], &[0, 3])),
    )
    .await;
    for setting in [
        // The list has the bass page, not switch 29.
        OppoSetting::Switch(Feature::DynamicBass, true),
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

// A realme Buds Q2s (`060C12`, reply `00 12 0C 06`; PN-OPPO-223): no setting data, so only the
// battery is read and every setting reads "no data for this model yet".
#[tokio::test(start_paused = true)]
async fn an_unconfirmed_realme_model_with_no_data_reads_no_data() {
    let script = Script::head("realme Buds Q2s", [0x12, 0x0C, 0x06])
        .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
        .with_gestures();
    let mut h = start(&script.text(), None).await;
    let s = h.init_done().await;
    assert_eq!(s.model, Some("Buds Q2s"));
    assert_eq!(brand_of(&s), Some(Brand::Realme));
    reads_no_data(&s);
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

/// The switch ids of the realme Buds Air 3, in the order of its row.
const AIR3_IDS: [u8; 5] = [0x04, 0x11, 0x06, 0x1A, 0x08];

// A realme Buds Air 3 (`060812`, reply `00 12 08 06`): its settings are the maker's data (Omega-Destroyer/PairFree
// 629c134, `data/oneplus/realme.json` L10825-L10889). In-ear detection is changed (an owner's test,
// `guard::TWO_SOURCES`), and noise control by the maker's own list (off 0, `guard::official`), as is wind
// noise reduction (26).
#[tokio::test(start_paused = true)]
async fn a_realme_buds_air_3_is_read_and_changes_what_public_sources_open() {
    let switches = |wear| {
        step(
            0x010D,
            &feature_request(&AIR3_IDS),
            &feature_reply(&[(0x04, wear), (0x11, 0), (0x06, 0), (0x1A, 1), (0x08, 0)]),
        )
    };
    let air3 = || {
        Script::head("realme Buds Air 3", [0x12, 0x08, 0x06])
            .push_step(step(0x0106, &[], &[0x00, 3, 1, 0x50, 2, 0x4b, 3, 0x3c]))
            .push_step(step(0x010C, &[1, 1], &[0x00, 1, 1, 0x08]))
            .push_step(switches(1))
            .with_gestures()
    };
    let mut wear_off = step(0x0403, &[0x04, 0], &[0]);
    wear_off.at = Some(1000);
    let script = air3().push_step(wear_off).push_step(switches(0));
    let off = OppoSetting::Switch(Feature::InEarDetection, false);
    let (h, outcome) = write(&script, off).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    let mut noise_off = step(0x0404, &[1, 1, 1], &[0]);
    noise_off.at = Some(1000);
    let script = air3().push_step(noise_off).push_step(reports(&[1]));
    let (_h, outcome) = write(&script, OppoSetting::NoiseControl(NoiseMode::Off)).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    let mut wind_off = step(0x0403, &[0x1A, 0], &[0]);
    wind_off.at = Some(1000);
    let read = step(
        0x010D,
        &feature_request(&AIR3_IDS),
        &feature_reply(&[(0x04, 1), (0x11, 0), (0x06, 0), (0x1A, 0), (0x08, 0)]),
    );
    let script = air3().push_step(wind_off).push_step(read);
    let wind = OppoSetting::Switch(Feature::WindNoise, false);
    let (_h, outcome) = write(&script, wind).await;
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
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
// buds and no case, and reads its settings; the bass level is refused while its dynamic bass is off.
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

    let level = OppoSetting::BassLevel(1);
    let (h, outcome) = write(&Script::enco_m33(), level).await;
    let off = "the bass level can only be changed while dynamic bass is on";
    assert_eq!(outcome, Err(ApiError::NotSupported { reason: off }));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// derived-private: the Buds Ace 3 entry lists game mode `06` with game sound (PN-OPPO-168); its row leaves it out on
// purpose (PN-OPPO-18), so after a read it says "not supported yet", never "not on" the model; nothing is asked for it.
// Its bass level was the same until 2026-12-29 and is read now.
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
    assert_eq!(o.bass_level, confirmed(2i8, snapshot_at(170)));
    h.at(3000).await;
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

/// `script` with the answer to the bitmap request (`0x8100`): switch changes (bit 7) and gestures (3), and the bits
/// 41 and 49 clear. Synthetic input, nine bytes as the captured answers.
fn with_link(mut script: Script) -> Script {
    script.reply(0x0100, &[0x00, 0b1000_1000, 0, 0, 0, 0, 0, 0, 0, 0]);
    script
}

// Two public sources open these on the Enco Free4 Dynaudio (`guard::TWO_SOURCES`): the bytes are
// biu-ykxl/oppo-enco-controller docs/VERIFIED.md:76-80, 4cfd976 (`0403 <id> 01`, answered `00`). The change counts
// only when the read says it: an acknowledgement alone is not enough.
#[tokio::test(start_paused = true)]
async fn an_opened_switch_is_changed_once_the_read_back_shows_it() {
    let reply = |game: u8, dual: u8| {
        feature_reply(&[(0x04, 0), (0x11, dual), (0x18, 0), (0x06, game), (0x1B, 0)])
    };
    for (feature, id, game, dual) in [
        (Feature::GameMode, 0x06, 0, 0),
        (Feature::DualConnection, 0x11, 1, 1),
    ] {
        let on = feature == Feature::DualConnection;
        for (read, outcome) in [
            (reply(game, dual), WriteOutcome::Confirmed),
            (reply(1, 0), WriteOutcome::NotConfirmed),
        ] {
            let mut set = step(0x0403, &[id, u8::from(on)], &[0]);
            set.at = Some(1000);
            let script = with_link(Script::enco_free4_dynaudio())
                .push_step(set)
                .push_step(step(0x010D, &feature_request(&FREE4_IDS), &read));
            let (_h, got) = write(&script, OppoSetting::Switch(feature, on)).await;
            assert_eq!(got, Ok(outcome), "{feature:?}");
        }
    }
    // On a link that did not say how switches are changed nothing goes out.
    let game = OppoSetting::Switch(Feature::GameMode, false);
    let (h, outcome) = write(&Script::enco_free4_dynaudio(), game).await;
    assert!(
        matches!(outcome, Err(ApiError::NotSupported { .. })) && !not_confirmed(&outcome),
        "{outcome:?}"
    );
    assert_eq!(h.transport.mismatches(), Vec::<String>::new());
}

// A change nobody has tried goes out only where the earbuds list the command (bit 8 for noise control, bit 10 for the
// equalizer: `Omega-Destroyer/PairFree` docs/oneplus/CAPABILITIES.md L15 and L17, 629c134). These list
// switch changes alone.
#[tokio::test(start_paused = true)]
async fn an_untried_change_the_earbuds_do_not_list_is_not_sent() {
    for setting in [
        OppoSetting::NoiseControl(NoiseMode::Off),
        OppoSetting::EqPreset(OppoEqPreset::Balanced),
    ] {
        let (h, outcome) = write(&with_link(Script::buds_ace3()), setting).await;
        let listed = dc_protocol::oppo::guard::NOT_LISTED;
        assert!(
            matches!(&outcome, Err(ApiError::NotSupported { reason }) if *reason == listed),
            "{setting:?}: {outcome:?}"
        );
        h.at(3000).await;
        assert_eq!(h.transport.mismatches(), Vec::<String>::new());
    }
}
