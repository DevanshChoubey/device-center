use super::{AudioMode, AutoPowerOff, Form, MODELS, ModelIdError, model_from_id};
use crate::model::{SENNHEISER_UUID, Uuid128};

const M4_PRESETS: [(&str, [i8; 5]); 8] = [
    // derived-upstream: deviceConfigs/MomentumWireless4.js:25-32, c7d169b (tenths of a dB)
    ("flat", [0, 0, 0, 0, 0]),
    ("rock", [0, 20, 25, 15, -20]),
    ("pop", [0, -25, 0, 25, 0]),
    ("dance", [35, 20, -15, 15, 30]),
    ("hipHop", [30, 15, -15, 0, -15]),
    ("classical", [-20, -15, 0, 35, 40]),
    ("movie", [0, 0, 20, 20, -20]),
    ("jazz", [-32, 0, 22, 22, 0]),
];

fn model(id: &str) -> &'static super::SennheiserModel {
    MODELS.iter().find(|m| m.id == id).expect("model in table")
}

#[test]
fn uuid_is_the_vendor_service() {
    // derived-upstream: senhBudsDevice.js:19, c7d169b
    assert_eq!(
        Some(SENNHEISER_UUID),
        Uuid128::parse("a2129ff3-081b-4c45-8afe-469d9c4842ec")
    );
}

#[test]
fn seven_models_in_upstream_list_order() {
    // derived-upstream: senhBudsConfig.js:11-19, c7d169b (MomentumTrueWireless3 is not in the list)
    let ids: Vec<&str> = MODELS.iter().map(|m| m.id).collect();
    assert_eq!(
        ids,
        [
            "M5AEBT", "M4AEBT", "MTW4", "HDBT", "ACAEBT", "ATW1", "ACPAEBT"
        ]
    );
}

#[test]
fn momentum4_reply_matches() {
    // derived-upstream: senhBudsSocket.js:501-508, c7d169b (first space-separated token)
    let found = model_from_id(b"M4AEBT 02").expect("ascii").expect("known");
    assert_eq!(found.id, "M4AEBT");
    assert_eq!(found.name, "Momentum Wireless 4");
}

#[test]
fn first_token_only() {
    // derived-upstream: senhBudsSocket.js:507, c7d169b (`split(' ')[0]`)
    let found = model_from_id(b"HDBT xyz M4AEBT")
        .expect("ascii")
        .expect("known");
    assert_eq!(found.id, "HDBT");
}

#[test]
fn match_is_exact_not_a_prefix() {
    // derived-upstream: senhBudsSocket.js:508, c7d169b (`model.id` is an array, so `includes` is
    // element equality, not substring)
    assert_eq!(model_from_id(b"M4AEB").expect("ascii"), None);
    assert_eq!(model_from_id(b"M4AEBTX").expect("ascii"), None);
}

#[test]
fn unknown_token_is_none() {
    // derived-upstream: senhBudsConfig.js:11-19, c7d169b (MTW3 has a config file but no list entry)
    assert_eq!(model_from_id(b"MTW3").expect("ascii"), None);
    assert_eq!(model_from_id(b" M4AEBT").expect("ascii"), None);
}

#[test]
fn bad_replies_are_errors() {
    // Our rule: upstream decodes lossily; a reply that is not ASCII text is not a model id.
    assert_eq!(model_from_id(&[0xff]), Err(ModelIdError::NotAscii));
    assert_eq!(model_from_id(&[]), Err(ModelIdError::Empty));
}

#[test]
fn momentum5_matches_despite_the_upstream_key_typo() {
    // derived-upstream: deviceConfigs/MomentumWireless5.js:5, c7d169b. The file spells the key
    // `modalais`, so upstream's lookup can never match; we match on the intended id.
    let found = model_from_id(b"M5AEBT 01").expect("ascii").expect("known");
    assert_eq!(found.name, "Momentum Wireless 5");
}

#[test]
fn momentum4_caps() {
    // derived-upstream: deviceConfigs/MomentumWireless4.js:4-68, c7d169b
    let m = model("M4AEBT");
    assert_eq!(m.form, Form::Headband);
    assert_eq!(
        m.notifications,
        [0x00, 0x02, 0x03, 0x04, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d]
    );
    let c = &m.caps;
    assert!(c.noise_control && c.adaptive && c.anti_wind && c.bass_boost);
    assert_eq!(c.sidetone_levels, 5);
    assert_eq!(
        c.auto_power_off,
        [
            AutoPowerOff::Never,
            AutoPowerOff::Min15,
            AutoPowerOff::Min30,
            AutoPowerOff::Min60
        ]
    );
    assert_eq!(
        c.audio_modes,
        [
            AudioMode::Off,
            AudioMode::Eq,
            AudioMode::Podcast,
            AudioMode::Personalized
        ]
    );
    let eq = c.eq.as_ref().expect("eq");
    assert_eq!(eq.displayed_hz, [63, 250, 1000, 4000, 8000]);
    assert_eq!(eq.range_tenths, 60);
    assert_eq!(eq.presets, M4_PRESETS);
    assert!(!c.crossfeed);
    // MomentumWireless4.js has no `transPause`; only HDB630.js sets it.
    assert!(!c.pause_on_transparency);
    assert!(c.on_head_detection && c.smart_pause && c.auto_answer && c.comfort_call && c.codec);
}

#[test]
fn hdb630_caps() {
    // derived-upstream: deviceConfigs/HDB630.js:4-92, c7d169b
    let m = model("HDBT");
    assert_eq!(m.form, Form::Headband);
    assert_eq!(
        m.notifications,
        [0x00, 0x02, 0x03, 0x04, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d]
    );
    let c = &m.caps;
    assert!(c.crossfeed && c.pause_on_transparency && c.noise_control && c.adaptive);
    assert_eq!(c.sidetone_levels, 5);
    assert_eq!(
        c.audio_modes,
        [
            AudioMode::Off,
            AudioMode::Eq,
            AudioMode::Podcast,
            AudioMode::Personalized,
            AudioMode::Peq
        ]
    );
    let eq = c.eq.as_ref().expect("eq");
    assert_eq!(eq.displayed_hz, [50, 250, 800, 3000, 8000]);
    assert_eq!(eq.presets, M4_PRESETS);
}

#[test]
fn basic_models_have_no_controls() {
    // derived-upstream: deviceConfigs/{MomentumWireless5,MomentumTrueWireless4,AccentumWireless,
    // AccentumTrueWireless,AccentumPlusWireless}.js, c7d169b: every setting block is commented
    // out and only registerNotification 00, 02, 03 is live.
    for id in ["M5AEBT", "MTW4", "ACAEBT", "ATW1", "ACPAEBT"] {
        let m = model(id);
        assert_eq!(m.notifications, [0x00, 0x02, 0x03], "{id}");
        let c = &m.caps;
        assert!(
            !(c.noise_control
                || c.adaptive
                || c.anti_wind
                || c.bass_boost
                || c.crossfeed
                || c.comfort_call
                || c.pause_on_transparency
                || c.on_head_detection
                || c.smart_pause
                || c.auto_answer
                || c.codec),
            "{id}"
        );
        assert!(
            c.audio_modes.is_empty() && c.auto_power_off.is_empty(),
            "{id}"
        );
        assert!(c.eq.is_none(), "{id}");
        assert_eq!(c.sidetone_levels, 0, "{id}");
    }
    assert_eq!(model("MTW4").form, Form::Earbuds);
    assert_eq!(model("ATW1").form, Form::Earbuds);
    assert_eq!(model("M5AEBT").form, Form::Headband);
}

#[test]
fn auto_power_off_minutes_and_wire_seconds() {
    // derived-upstream: deviceConfigs/MomentumWireless4.js:50 (minutes 0, 15, 30, 60);
    // senhBudsSocket.js:1212 and :1229 carry them as seconds (checked in the message tests).
    assert_eq!(AutoPowerOff::Never.minutes(), 0);
    assert_eq!(AutoPowerOff::Min60.minutes(), 60);
}
