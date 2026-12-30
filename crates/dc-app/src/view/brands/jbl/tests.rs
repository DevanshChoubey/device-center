//! The lines of the kit's states are the kit's own tests; these are what this page decides.
//! Expected texts are the mock's (design/mock/brands/jbl.js) or dc-api's reasons as sentences.

use dc_api::{AncState, GfpsReadings};
use dc_core::{DeviceClass, DeviceId, LinkState, ReadError, Reading, WriteState};

use super::*;
use crate::view::fixtures::{at, live_at, now};

fn read<T>(value: T) -> Reading<WriteState<T>> {
    Reading::Value {
        value: WriteState::Confirmed(value),
        freshness: live_at("2026-11-25T14:32:00Z"),
    }
}

fn no<T>(reason: &str) -> Reading<T> {
    Reading::Unsupported {
        reason: reason.to_owned(),
    }
}

/// A device of `model` with every reading; what `model` lacks is taken away by the caller.
fn device(model: &'static str, class: DeviceClass) -> DeviceSnapshot {
    let mut s = DeviceSnapshot::not_connected(
        DeviceId::from_bytes([6; 16]),
        Some("Train Cans".to_owned()),
        Some(model),
        Some(class),
    );
    s.link = LinkState::Connected {
        since: at("2026-11-25T14:00:00Z"),
    };
    // of the models here one alone has these
    let live = model == "JBL Live 770NC";
    s.jbl = Some(Box::new(JblReadings {
        voice_prompts: if live { read(true) } else { no("x") },
        voice_aware: if live { read(VoiceAware::Off) } else { no("x") },
        balance: if live { read(0) } else { no("x") },
        power_off: if live { read(PowerOff::Never) } else { no("x") },
        adaptive_noise_cancelling: no("x"),
        auto_compensation: no("x"),
        auto_play: if live { read(true) } else { no("x") },
        left_touch: no("x"),
        right_touch: no("x"),
        noise_control: read(NoiseMode::NoiseCancelling),
        noise_cancelling_level: read(6),
        equalizer: read(Equalizer::Bass),
        spatial_sound: read(SpatialSound::Music),
        low_volume_equalizer: read(false),
        link_refused: None,
    }));
    s
}

fn drawn(s: &DeviceSnapshot) -> (Vec<Group>, String) {
    match page(s, &Writes::new(), &now()) {
        Some(Page::Groups { groups, footnote }) => (groups, footnote.unwrap_or_default()),
        other => panic!("not groups: {other:?}"),
    }
}

fn titles(groups: &[Group]) -> Vec<(&str, Vec<&str>)> {
    groups
        .iter()
        .map(|g| {
            let rows = g
                .rows
                .iter()
                .map(|r| match r {
                    Row::ModeStrip(_) => "strip",
                    Row::Choice(c) => c.title.as_str(),
                    Row::Switch(s) => s.title.as_str(),
                    Row::Slider(s) => s.title.as_str(),
                    Row::Value(v) => v.title.as_str(),
                    Row::Reason(text) => text.as_str(),
                })
                .collect();
            (g.title.as_str(), rows)
        })
        .collect()
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "compared with what a control writes, which is an `Option`"
)]
fn set(setting: JblSetting) -> Option<Setting> {
    Some(Setting::Jbl(setting))
}

#[test]
fn a_device_without_jbl_readings_has_no_page() {
    let mut s = device("JBL Live 770NC", DeviceClass::Headphones);
    s.jbl = None;
    assert_eq!(page(&s, &Writes::new(), &now()), None);
}

#[test]
fn the_live_770nc_has_its_modes_and_sounds() {
    let mut s = device("JBL Live 770NC", DeviceClass::Headphones);
    s.jbl.as_mut().unwrap().noise_cancelling_level = no("this setting is not verified");
    let (groups, note) = drawn(&s);
    assert_eq!(
        titles(&groups),
        [
            ("Noise control", vec!["strip"]),
            (
                "Sound",
                vec![
                    "Equalizer",
                    "Spatial sound",
                    "Low-volume equalizer",
                    "Balance"
                ]
            ),
            (
                "More settings",
                vec![
                    "VoiceAware",
                    "Pause when taken off",
                    "Voice prompts",
                    "Automatic power off"
                ]
            )
        ]
    );
    assert_eq!(
        note,
        "Every setting shows what the headphones last confirmed. As far as we know, nobody has tried to change the automatic play and \
         pause on this model yet. A change counts only when the headphones confirm it."
    );
    let Row::ModeStrip(strip) = &groups[0].rows[0] else {
        panic!("no strip");
    };
    let labels: Vec<_> = strip.block.buttons.iter().map(|b| b.label).collect();
    assert_eq!(
        labels,
        ["Noise Cancelling", "Ambient Aware", "TalkThru", "Off"]
    );
    assert_eq!(strip.write(0), None, "it is on");
    assert_eq!(
        strip.write(2),
        set(JblSetting::NoiseControl(NoiseMode::TalkThru))
    );
    assert_eq!(
        strip.write(3),
        set(JblSetting::NoiseControl(NoiseMode::Off))
    );
    let [
        Row::Choice(eq),
        Row::Choice(spatial),
        Row::Switch(low),
        Row::Slider(_),
    ] = groups[1].rows.as_slice()
    else {
        panic!("{:?}", groups[1].rows);
    };
    let presets: Vec<_> = eq.options.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(
        presets,
        ["Jazz", "Vocal", "Bass", "Club", "Studio", "Extreme bass"]
    );
    assert!(eq.options[2].on);
    assert_eq!(eq.write(3), set(JblSetting::Equalizer(Equalizer::Club)));
    assert_eq!(
        spatial.write(0),
        set(JblSetting::SpatialSound(SpatialSound::Off))
    );
    assert_eq!(low.write(), set(JblSetting::LowVolumeEqualizer(true)));
}

// The mock's rows and words (design/mock/brands/jbl.js, scene `jbl`); what each sends is dc-api's (docs/jbl-id-audit.md).
#[test]
fn the_live_770nc_has_its_balance_voice_and_power_off() {
    let mut s = device("JBL Live 770NC", DeviceClass::Headphones);
    s.jbl.as_mut().unwrap().balance = read(-5);
    let (groups, _) = drawn(&s);
    let Some(Row::Slider(balance)) = groups[1].rows.last() else {
        panic!("{:?}", groups[1].rows);
    };
    assert_eq!(
        (balance.value, balance.words.as_str()),
        (-5, "5 to the left")
    );
    assert_eq!(
        balance.targets.last().copied(),
        set(JblSetting::Balance(15))
    );
    let [
        Row::Choice(voice),
        Row::Switch(worn),
        Row::Switch(prompts),
        Row::Choice(power_off),
    ] = groups[2].rows.as_slice()
    else {
        panic!("{:?}", groups[2].rows);
    };
    let labels = |c: &crate::view::kit::Choice| {
        c.options
            .iter()
            .map(|o| o.label.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(labels(voice), ["Off", "Low", "Medium", "High"]);
    assert_eq!(voice.write(2), set(JblSetting::VoiceAware(VoiceAware::Mid)));
    assert_eq!(worn.write(), set(JblSetting::AutoPlay(false)));
    assert_eq!(prompts.write(), set(JblSetting::VoicePrompts(false)));
    assert_eq!(
        labels(power_off),
        ["Never", "30 minutes", "1 hour", "2 hours"]
    );
    assert!(power_off.options[0].on);
    assert_eq!(
        power_off.write(3),
        set(JblSetting::PowerOff(PowerOff::After(120)))
    );
}

// A curve of the maker's app, or none, is said and selects no preset.
#[test]
fn a_curve_that_is_no_preset_selects_none() {
    let mut s = device("JBL Live 770NC", DeviceClass::Headphones);
    s.jbl.as_mut().unwrap().equalizer = read(Equalizer::Custom);
    let (groups, _) = drawn(&s);
    let Row::Choice(eq) = &groups[1].rows[0] else {
        panic!("no choice");
    };
    assert!(eq.options.iter().all(|o| !o.on));
    assert_eq!(eq.notes, ["Equalizer: Custom. No option is selected."]);
}

#[test]
fn earbuds_have_the_level_as_a_slider() {
    let mut s = device("JBL Tune Flex 2", DeviceClass::Earbuds);
    let j = s.jbl.as_mut().unwrap();
    j.spatial_sound = no("x");
    j.low_volume_equalizer = no("x");
    let (groups, _) = drawn(&s);
    let Row::Slider(level) = &groups[0].rows[1] else {
        panic!("no slider");
    };
    assert_eq!((level.words.as_str(), level.position()), ("6 of 7", 5));
    assert_eq!(level.write(0), set(JblSetting::NoiseCancellingLevel(1)));
    assert_eq!(titles(&groups)[1], ("Sound", vec!["Equalizer"]));
}

// provenance: observed (Wave Buds 2, 2026-09-17; ncr/omarchy-headphones a342576
// docs/captures/jbl-wave-buds-2.txt:65). Until 2026-12-22 off had one source, and this test wanted
// three segments and the reason.
#[test]
fn the_wave_buds_2_have_the_four_modes_and_nothing_else() {
    let mut s = device("JBL Wave Buds 2", DeviceClass::Earbuds);
    let j = s.jbl.as_mut().unwrap();
    j.noise_cancelling_level = no("x");
    j.equalizer = no("x");
    j.spatial_sound = no("x");
    j.low_volume_equalizer = no("x");
    j.noise_control = read(NoiseMode::Off);
    let (groups, _) = drawn(&s);
    assert_eq!(titles(&groups), [("Noise control", vec!["strip"])]);
    let Row::ModeStrip(strip) = &groups[0].rows[0] else {
        panic!("no strip");
    };
    let on: Vec<_> = strip
        .block
        .buttons
        .iter()
        .map(|b| (b.label, b.on))
        .collect();
    assert_eq!(
        on,
        [
            ("Noise Cancelling", false),
            ("Ambient Aware", false),
            ("TalkThru", false),
            ("Off", true)
        ]
    );
}

#[test]
fn a_model_that_is_only_read_has_no_control() {
    // no model of the table is only read since 2026-12-25; a name that is not in it takes nothing either
    let mut s = device("JBL Tune Nothing", DeviceClass::Earbuds);
    let j = s.jbl.as_mut().unwrap();
    j.noise_cancelling_level = no("x");
    j.equalizer = no("x");
    j.spatial_sound = no("x");
    j.low_volume_equalizer = no("x");
    j.noise_control = read(NoiseMode::TalkThru);
    let (groups, note) = drawn(&s);
    let [Row::Value(v)] = groups[0].rows.as_slice() else {
        panic!("{:?}", groups[0].rows);
    };
    assert_eq!(v.value.as_deref(), Some("TalkThru"));
    assert_eq!(
        note,
        "Device Center only shows the settings of this model. Change them in the JBL Headphones app."
    );
}

// Our rule H2: where nobody is known to have tried a change on the model, the page says so, and names it when the others were tried.
#[test]
fn a_change_nobody_tried_is_named_under_the_page() {
    for (model, words) in [
        ("JBL Tune 780NC", None),
        (
            "JBL Live 770NC",
            Some("tried to change the automatic play and pause on"),
        ),
        ("JBL TUNE BUDS", Some("tried a change on this model")),
        (
            "JBL Wave Buds 2",
            Some("tried to change the balance, the automatic power off and the touch controls on"),
        ),
        (
            "JBL Tune Flex 2",
            Some("tried to change the voice prompts, the balance, spatial sound,"),
        ),
        (
            "JBL Tune Buds 2",
            Some("tried to change the noise cancelling level, the voice prompts,"),
        ),
    ] {
        let (_, note) = drawn(&device(model, DeviceClass::Earbuds));
        assert!(note.starts_with(CONFIRMED_NOTE), "{note}");
        assert_eq!(note.contains("nobody has"), words.is_some(), "{note}");
        assert!(words.is_none_or(|w| note.contains(w)), "{model}: {note}");
    }
}

// Scenes `jbl-three`, `jbl-new` and `jbl-plain`. provenance: derived-doc, the maker's files (`jbl/bases.rs` of the protocol crate).
#[test]
fn a_page_has_what_the_model_has() {
    let mut s = device("JBL WAVE FLEX", DeviceClass::Earbuds);
    let bare = |s: &mut DeviceSnapshot| {
        let j = s.jbl.as_mut().unwrap();
        j.noise_cancelling_level = no("x");
        j.equalizer = no("x");
        j.spatial_sound = no("x");
        j.low_volume_equalizer = no("x");
    };
    bare(&mut s);
    let (groups, _) = drawn(&s);
    let Row::ModeStrip(strip) = &groups[0].rows[0] else {
        panic!("no strip");
    };
    let labels: Vec<_> = strip.block.buttons.iter().map(|b| b.label).collect();
    assert_eq!(labels, ["Ambient Aware", "TalkThru", "Off"]);

    // The mode can only be read, and the rest is changed: not called a model that is only shown.
    let mut s = device("JBL Live 780NC", DeviceClass::Headphones);
    bare(&mut s);
    let j = s.jbl.as_mut().unwrap();
    j.adaptive_noise_cancelling = read(true);
    j.auto_compensation = read(false);
    let (groups, note) = drawn(&s);
    assert_eq!(
        titles(&groups),
        [(
            "Noise control",
            vec![
                "Noise control",
                "Adaptive noise cancelling",
                "Automatic compensation"
            ]
        )]
    );
    assert!(
        note.contains("nobody has tried a change on this model"),
        "{note}"
    );
    let [_, Row::Switch(adaptive), Row::Switch(compensation)] = groups[0].rows.as_slice() else {
        panic!("{:?}", groups[0].rows);
    };
    assert_eq!(
        adaptive.write(),
        set(JblSetting::AdaptiveNoiseCancelling(false))
    );
    assert_eq!(
        compensation.write(),
        set(JblSetting::AutoCompensation(true))
    );

    let mut s = device("JBL Tune 520BT", DeviceClass::Headphones);
    bare(&mut s);
    let j = s.jbl.as_mut().unwrap();
    j.noise_control = no("x");
    j.balance = read(0);
    let (groups, _) = drawn(&s);
    assert_eq!(titles(&groups), [("Sound", vec!["Balance"])]);
}

const NO_LINK: &str = "no JBL control link was found; close the JBL app on your phone, then \
                       reconnect the device to try again";
const NO_LINK_LINE: &str = "No JBL control link was found; close the JBL app on your phone, then \
                            reconnect the device to try again.";

fn without_link(s: &mut DeviceSnapshot) {
    s.jbl = Some(Box::new(JblReadings {
        noise_control: no(NO_LINK),
        noise_cancelling_level: no(NO_LINK),
        equalizer: no(NO_LINK),
        spatial_sound: no(NO_LINK),
        low_volume_equalizer: no(NO_LINK),
        voice_prompts: no(NO_LINK),
        voice_aware: no(NO_LINK),
        balance: no(NO_LINK),
        power_off: no(NO_LINK),
        adaptive_noise_cancelling: no(NO_LINK),
        auto_compensation: no(NO_LINK),
        auto_play: no(NO_LINK),
        left_touch: no(NO_LINK),
        right_touch: no(NO_LINK),
        link_refused: Some(NO_LINK.to_owned()),
    }));
}

#[test]
fn a_device_read_over_fast_pair_has_that_page_and_the_reason() {
    let mut s = device("JBL Wave Buds 2", DeviceClass::Earbuds);
    without_link(&mut s);
    s.gfps = Some(GfpsReadings {
        noise_control: read(AncState::Off),
        noise_modes: Reading::Error(ReadError::NoReply),
        noise_modes_now: Reading::Error(ReadError::NoReply),
        model_id: Reading::Error(ReadError::NotReported),
    });
    let (groups, note) = drawn(&s);
    assert_eq!(note, fastpair::NOTHING_TO_CHANGE);
    let titles = titles(&groups);
    assert_eq!(titles[1].0, "Google Fast Pair");
    assert_eq!(titles[2], ("JBL controls", vec![NO_LINK_LINE]));
}

#[test]
fn a_device_with_neither_link_says_why_in_the_row() {
    let mut s = device("JBL Live 770NC", DeviceClass::Headphones);
    without_link(&mut s);
    let (groups, _) = drawn(&s);
    let [Row::Value(v)] = groups[0].rows.as_slice() else {
        panic!("{:?}", groups[0].rows);
    };
    assert_eq!(
        (v.value.as_deref(), v.sub.as_deref()),
        (None, Some(NO_LINK_LINE))
    );
}

// `jbl-buds-touch`: what each gesture does is under the row, and touch controls that could not be put back are left alone.
#[test]
fn the_touch_controls_say_what_each_gesture_does() {
    let mut s = device("JBL Tune Flex 2", DeviceClass::Earbuds);
    let j = s.jbl.as_mut().unwrap();
    j.left_touch = read(TouchSet::NoiseControl);
    j.right_touch = read(TouchSet::Other);
    let (groups, _) = drawn(&s);
    let group = groups.iter().find(|g| g.title == "Touch controls").unwrap();
    let [Row::Choice(left), Row::Choice(right)] = group.rows.as_slice() else {
        panic!("not two choices");
    };
    assert_eq!(left.title, "Left earbud");
    let options: Vec<_> = left.options.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(options, ["Playback", "Noise control", "Volume", "Nothing"]);
    assert_eq!(
        left.sub.as_deref(),
        Some("One tap goes to the next noise control mode, two turn TalkThru on or off")
    );
    assert_eq!(
        left.write(2),
        Some(Setting::Jbl(JblSetting::LeftTouch(TouchSet::Volume)))
    );
    assert!(left.enabled && !right.enabled);
}
