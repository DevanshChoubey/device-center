//! The settings of Edifier devices on their device page (gap G138): noise control, what else the
//! model has, and that the model is not known. Mock: `design/mock/brands/edifier.js`.
//!
//! What a model has and which values it takes is dc-api's answer. A mode group it does not know, and
//! a device without a control channel, have an `Unsupported` reading whose reason the noise control
//! row shows. A value that can only be read has no control.

use dc_api::edifier::{
    EdifierReadings, EdifierSetting, EqPreset, FAMILY_LABEL, Ldac, NoiseMode, SoundMode,
    TouchAction,
};
use dc_api::{DeviceSnapshot, POWER_OFF_WHILE_PLAYING, Setting, SettingsSupport};
use dc_core::{ReadError, Reading, WriteState};

use crate::view::device::NO_SETTINGS_YET;
use crate::view::kit::{Face, Field, Kit, Page, Segment, has};
use crate::view::time::Now;
use crate::writes::Writes;

/// The row's title and its group's.
const NOISE: &str = "Noise control";
/// The line under noise control: the title of the page names no model.
const MODEL_NOT_KNOWN: &str = "Device Center does not know which Edifier model this is.";
/// The most modes the strip holds; more are chips.
const STRIP: usize = 5;

/// The settings of `s`, or `None` for a device this module does not draw. See [`crate::view::kit`].
pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<Page> {
    let e = s.edifier.as_ref()?;
    let more = has(&e.sound_mode)
        || has(&e.equalizer)
        || has(&e.ldac)
        || !e.touch.is_empty()
        || !e.power_off_choices.is_empty();
    let readings_only = s.settings == SettingsSupport::ReadingsOnly;
    if readings_only && !more && !has(&e.noise_control) {
        return None;
    }
    let mut k = Kit::new(s, writes, now);
    if readings_only {
        k.values_only(NO_SETTINGS_YET);
    }
    // A model without noise control has no row for it, unless there is nothing else to say why of.
    if has(&e.noise_control) || !more {
        k.group(NOISE);
        noise_control(&mut k, e);
        if model_not_known(s) && answered(&e.noise_control) {
            k.reason(MODEL_NOT_KNOWN);
        }
    }
    k.group("Sound");
    pick(
        &mut k,
        "Sound mode",
        &e.sound_mode,
        &e.sound_modes,
        sound,
        EdifierSetting::SoundMode,
    );
    pick(
        &mut k,
        "Equalizer",
        &e.equalizer,
        &e.eq_presets,
        preset,
        EdifierSetting::Equalizer,
    );
    if has(&e.ldac) {
        k.value("LDAC", Field::reported(&e.ldac), |v| ldac(*v).to_owned());
    }
    touch(&mut k, e);
    power_off(&mut k, e);
    Some(k.finish())
}

/// What each tap and hold does, on earbuds that said what theirs are.
fn touch(k: &mut Kit<'_>, e: &EdifierReadings) {
    if e.touch.is_empty() {
        return;
    }
    k.group("Touch controls");
    let said = |action: &TouchAction| action.words().to_owned();
    for one in &e.touch {
        let gesture = one.gesture;
        let options: Vec<_> = one.choices.iter().map(|a| (a.words(), *a)).collect();
        k.choice(gesture.words(), &one.reading, &options, said, |action| {
            Setting::Edifier(EdifierSetting::Touch(gesture, action))
        });
        if let Some(before) = one.before {
            let label = format!("Put back: {}", before.words());
            k.choice(
                &format!("{}, before the first change", gesture.words()),
                &one.reading,
                &[(label.as_str(), before)],
                said,
                |_| Setting::Edifier(EdifierSetting::PutBackTouch(gesture)),
            )
            .offer();
        }
    }
}

/// After how long the earbuds turn themselves off, on those that named their menu.
fn power_off(k: &mut Kit<'_>, e: &EdifierReadings) {
    if e.power_off_choices.is_empty() {
        return;
    }
    k.group("Power");
    let said = |minutes: &u16| match minutes {
        0 => "Never".to_owned(),
        n => format!("{n} minutes"),
    };
    let options: Vec<_> = e.power_off_choices.iter().map(|m| (said(m), *m)).collect();
    let row = k.choice("Turn off after", &e.power_off, &options, said, |m| {
        Setting::Edifier(EdifierSetting::PowerOffTimer(m))
    });
    row.sub(POWER_OFF_WHILE_PLAYING);
    if let Some(WriteState::NotConfirmed { last_confirmed, .. }) = e.power_off.value() {
        row.not_confirmed_says(format!(
            "Not confirmed: the earbuds report {}.",
            said(last_confirmed)
        ));
    }
    if let Some(before) = e.power_off_before {
        let label = format!("Put back: {}", said(&before));
        k.choice(
            "Turn off after, before the first change",
            &e.power_off,
            &[(label.as_str(), before)],
            said,
            |_| Setting::Edifier(EdifierSetting::PutBackPowerOffTimer),
        )
        .offer();
    }
}

/// Whether the device is listed without a model of its own.
fn model_not_known(s: &DeviceSnapshot) -> bool {
    s.model.is_none_or(|model| model == FAMILY_LABEL)
}

fn noise_control(k: &mut Kit<'_>, e: &EdifierReadings) {
    let field = &e.noise_control;
    let to = |mode| Setting::Edifier(EdifierSetting::NoiseControl(mode));
    let said = |mode: &NoiseMode| words(*mode).to_owned();
    if e.noise_modes.len() > STRIP {
        let options: Vec<_> = e
            .noise_modes
            .iter()
            .map(|m| (segment(*m).label, *m))
            .collect();
        k.choice(NOISE, field, &options, said, to);
    } else {
        let segments: Vec<_> = e.noise_modes.iter().map(|m| segment(*m)).collect();
        k.modes(NOISE, field, &segments, said, to);
    }
}

/// A row of a setting the model has: chips, or the value alone when nothing can be asked for.
fn pick<T: Copy + PartialEq>(
    k: &mut Kit<'_>,
    title: &str,
    reading: &Reading<WriteState<T>>,
    takes: &[T],
    words: fn(T) -> &'static str,
    to: fn(T) -> EdifierSetting,
) {
    if !has(reading) {
        return;
    }
    let said = |v: &T| words(*v).to_owned();
    if takes.is_empty() {
        k.value(title, reading, said);
    } else {
        let options: Vec<_> = takes.iter().map(|v| (words(*v), *v)).collect();
        k.choice(title, reading, &options, said, |v| Setting::Edifier(to(v)));
    }
}

fn segment(mode: NoiseMode) -> Segment<NoiseMode> {
    let (face, label) = match mode {
        NoiseMode::NoiseCancelling => (Face::NoiseCancelling, "Noise Cancelling"),
        NoiseMode::Ambient => (Face::Transparency, "Ambient"),
        NoiseMode::Off => (Face::Off, "Off"),
        NoiseMode::Deep => (Face::NoiseCancelling, "Deep"),
        NoiseMode::Comfort => (Face::NoiseCancelling, "Comfort"),
        NoiseMode::Light => (Face::NoiseCancelling, "Light"),
        NoiseMode::Broadband => (Face::NoiseCancelling, "Broadband"),
        NoiseMode::Adaptive => (Face::NoiseCancelling, "Adaptive"),
        NoiseMode::Wind => (Face::Wind, "Wind"),
    };
    Segment::new(face, label, mode)
}

/// A mode in a sentence, as `dcx` words it.
fn words(mode: NoiseMode) -> &'static str {
    match mode {
        NoiseMode::NoiseCancelling => "Noise cancelling",
        NoiseMode::Ambient => "Ambient sound",
        NoiseMode::Off => "Off",
        NoiseMode::Deep => "Deep noise cancelling",
        NoiseMode::Comfort => "Comfort noise cancelling",
        NoiseMode::Light => "Light noise cancelling",
        NoiseMode::Broadband => "Broadband noise cancelling",
        NoiseMode::Adaptive => "Adaptive noise cancelling",
        NoiseMode::Wind => "Wind noise reduction",
    }
}

fn sound(mode: SoundMode) -> &'static str {
    match mode {
        SoundMode::Music => "Music",
        SoundMode::Game => "Game",
        SoundMode::Spatial => "Spatial sound",
    }
}

fn preset(preset: EqPreset) -> &'static str {
    match preset {
        EqPreset::Classic => "Classic",
        EqPreset::Pop => "Pop",
        EqPreset::Classical => "Classical",
        EqPreset::Rock => "Rock",
        EqPreset::Dynamic => "Dynamic",
        EqPreset::Vocal => "Vocal",
        EqPreset::Bass => "Bass",
        EqPreset::Treble => "Treble",
        EqPreset::Custom => "Custom",
    }
}

fn ldac(v: Ldac) -> &'static str {
    match v {
        Ldac::Off => "Off",
        Ldac::Khz48 => "Up to 48 kHz",
        Ldac::Khz96 => "Up to 96 kHz",
    }
}

/// Whether there is more to say than why nothing was read: the earbuds sent a mode, or dc-api
/// says why it cannot be used.
fn answered<T>(reading: &Reading<T>) -> bool {
    match reading {
        Reading::Value { .. }
        | Reading::Unsupported { .. }
        | Reading::Error(ReadError::InvalidValue { .. }) => true,
        Reading::Error(_) => false,
    }
}

#[cfg(test)]
mod tests {
    //! The lines of the kit's states are the kit's own tests; these are what this page decides.
    //! Expected texts are the mock's (design/mock/brands/edifier.js) or dc-api's reasons as
    //! sentences.

    use dc_api::edifier::{Gesture, SETTABLE_MODES, TouchReading};
    use dc_core::{DeviceClass, DeviceId, LinkState};

    use super::*;
    use crate::view::fixtures::{at, live_at, now};
    use crate::view::galaxy::WriteLine;
    use crate::view::kit::{Choice, ModeStrip, Row};

    fn buds(noise_control: Reading<WriteState<NoiseMode>>) -> DeviceSnapshot {
        let mut s = DeviceSnapshot::not_connected(
            DeviceId::from_bytes([6; 16]),
            Some("Shelf Buds".to_owned()),
            None,
            Some(DeviceClass::Earbuds),
        );
        s.link = LinkState::Connected {
            since: at("2026-11-25T14:00:00Z"),
        };
        s.edifier = Some(EdifierReadings {
            touch: Vec::new(),
            power_off: unsupported("not on this model"),
            power_off_choices: Vec::new(),
            power_off_before: None,
            noise_control,
            sound_mode: unsupported("not on this model"),
            equalizer: unsupported("not on this model"),
            ldac: unsupported("not on this model"),
            noise_modes: SETTABLE_MODES.to_vec(),
            sound_modes: Vec::new(),
            eq_presets: Vec::new(),
        });
        s.settings = SettingsSupport::CliOnly;
        s
    }

    /// Headphones of a known model, as dc-api lists a W820NB Double Gold.
    fn headphones() -> DeviceSnapshot {
        let mut s = buds(live(WriteState::Confirmed(NoiseMode::Off)));
        s.model = Some("W820NB Double Gold");
        let e = s.edifier.as_mut().unwrap();
        e.sound_mode = live(WriteState::Confirmed(SoundMode::Game));
        e.sound_modes = vec![SoundMode::Music, SoundMode::Game];
        e.equalizer = live(WriteState::Confirmed(EqPreset::Pop));
        e.eq_presets = vec![EqPreset::Classic, EqPreset::Pop];
        e.ldac = live(Ldac::Khz96);
        s
    }

    fn live<T>(value: T) -> Reading<T> {
        Reading::Value {
            value,
            freshness: live_at("2026-11-25T14:32:00Z"),
        }
    }

    fn unsupported<T>(reason: &str) -> Reading<T> {
        Reading::Unsupported {
            reason: reason.to_owned(),
        }
    }

    fn rows(s: &DeviceSnapshot) -> Vec<Row> {
        match page(s, &Writes::new(), &now()) {
            Some(Page::Groups { groups, .. }) => groups.into_iter().flat_map(|g| g.rows).collect(),
            other => panic!("not groups: {other:?}"),
        }
    }

    fn strip(s: &DeviceSnapshot) -> ModeStrip {
        match rows(s).into_iter().next() {
            Some(Row::ModeStrip(m)) => m,
            other => panic!("not a strip: {other:?}"),
        }
    }

    #[test]
    fn a_device_without_edifier_readings_has_no_page() {
        let mut s = buds(live(WriteState::Confirmed(NoiseMode::Off)));
        s.edifier = None;
        assert_eq!(page(&s, &Writes::new(), &now()), None);
    }

    #[test]
    fn the_strip_selects_the_reported_mode_and_sets_the_others() {
        let m = strip(&buds(live(WriteState::Confirmed(NoiseMode::Ambient))));
        let shown: Vec<_> = m.block.buttons.iter().map(|b| (b.label, b.on)).collect();
        assert_eq!(
            shown,
            [
                ("Noise Cancelling", false),
                ("Ambient", true),
                ("Off", false)
            ]
        );
        let set = |mode| Some(Setting::Edifier(EdifierSetting::NoiseControl(mode)));
        assert_eq!(m.write(0), set(NoiseMode::NoiseCancelling));
        assert_eq!(m.write(1), None, "it is on");
        assert_eq!(m.write(2), set(NoiseMode::Off));
    }

    #[test]
    fn a_waiting_change_does_not_move_the_strip() {
        let m = strip(&buds(live(WriteState::Pending {
            requested: NoiseMode::Off,
            last_confirmed: NoiseMode::Ambient,
            since: at("2026-11-25T14:32:00Z"),
        })));
        assert!(m.block.buttons[1].on && m.block.buttons[2].pending);
        assert_eq!([m.write(0), m.write(1), m.write(2)], [None, None, None]);
    }

    #[test]
    fn the_model_is_said_to_be_not_known() {
        let s = buds(live(WriteState::Confirmed(NoiseMode::Off)));
        assert_eq!(
            rows(&s).last(),
            Some(&Row::Reason(MODEL_NOT_KNOWN.to_owned()))
        );
        // Nothing was read: the row says why, and nothing else.
        assert_eq!(rows(&buds(Reading::Error(ReadError::NoReply))).len(), 1);
    }

    #[test]
    fn a_known_model_has_the_rows_of_what_it_has() {
        let rows = rows(&headphones());
        assert!(!rows.contains(&Row::Reason(MODEL_NOT_KNOWN.to_owned())));
        let [
            Row::ModeStrip(_),
            Row::Choice(mode),
            Row::Choice(eq),
            Row::Value(ldac),
        ] = rows.as_slice()
        else {
            panic!("other rows: {rows:?}");
        };
        let shown = |c: &Choice| -> Vec<(String, bool)> {
            c.options.iter().map(|o| (o.label.clone(), o.on)).collect()
        };
        assert_eq!(
            shown(mode),
            [("Music".to_owned(), false), ("Game".to_owned(), true)]
        );
        assert_eq!(
            shown(eq),
            [("Classic".to_owned(), false), ("Pop".to_owned(), true)]
        );
        assert_eq!(
            mode.write(0),
            Some(Setting::Edifier(EdifierSetting::SoundMode(
                SoundMode::Music
            )))
        );
        assert_eq!(
            eq.write(0),
            Some(Setting::Edifier(EdifierSetting::Equalizer(
                EqPreset::Classic
            )))
        );
        assert_eq!(
            (ldac.title.as_str(), ldac.value.as_deref()),
            ("LDAC", Some("Up to 96 kHz"))
        );
    }

    #[test]
    fn what_can_only_be_read_has_no_control() {
        let mut s = headphones();
        let e = s.edifier.as_mut().unwrap();
        e.noise_control = unsupported("device-center does not read it on this model");
        e.noise_modes.clear();
        e.sound_mode = unsupported("device-center does not read it on this model");
        e.eq_presets.clear();
        s.settings = SettingsSupport::ReadingsOnly;
        let shown: Vec<_> = rows(&s)
            .into_iter()
            .map(|r| match r {
                Row::Value(v) => (v.title, v.value),
                other @ (Row::ModeStrip(_)
                | Row::Choice(_)
                | Row::Switch(_)
                | Row::Slider(_)
                | Row::Reason(_)) => panic!("not a value: {other:?}"),
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("Equalizer".to_owned(), Some("Pop".to_owned())),
                ("LDAC".to_owned(), Some("Up to 96 kHz".to_owned())),
            ]
        );
        // Nothing but batteries: the page's notice says so.
        let e = s.edifier.as_mut().unwrap();
        e.equalizer = unsupported("device-center does not read it on this model");
        e.ldac = unsupported("device-center does not read it on this model");
        assert_eq!(page(&s, &Writes::new(), &now()), None);
    }

    #[test]
    fn six_modes_are_chips_and_five_a_strip() {
        let mut s = buds(live(WriteState::Confirmed(NoiseMode::Light)));
        s.model = Some("NeoBuds Evo");
        let modes = [
            NoiseMode::Deep,
            NoiseMode::Comfort,
            NoiseMode::Light,
            NoiseMode::Wind,
            NoiseMode::Ambient,
            NoiseMode::Off,
        ];
        s.edifier.as_mut().unwrap().noise_modes = modes.to_vec();
        let all = rows(&s);
        let Some(Row::Choice(c)) = all.first() else {
            panic!("not chips: {all:?}");
        };
        let labels: Vec<_> = c.options.iter().map(|o| (o.label.as_str(), o.on)).collect();
        assert_eq!(
            labels,
            [
                ("Deep", false),
                ("Comfort", false),
                ("Light", true),
                ("Wind", false),
                ("Ambient", false),
                ("Off", false)
            ]
        );
        assert_eq!(
            c.write(0),
            Some(Setting::Edifier(EdifierSetting::NoiseControl(
                NoiseMode::Deep
            )))
        );
        s.edifier.as_mut().unwrap().noise_modes.truncate(5);
        assert_eq!(strip(&s).block.buttons.len(), 5);
    }

    #[test]
    fn what_dc_api_refuses_has_its_reason_and_no_control() {
        for (reason, line) in [
            (
                "no Edifier control channel found; reconnect the device to try again",
                "No Edifier control channel found; reconnect the device to try again.",
            ),
            (
                "these earbuds use noise control modes device-center does not know",
                "These earbuds use noise control modes Device Center does not know.",
            ),
        ] {
            let rows = rows(&buds(unsupported(reason)));
            let Some(Row::Value(v)) = rows.first() else {
                panic!("not a value row: {rows:?}");
            };
            assert_eq!((v.value.as_deref(), v.sub.as_deref()), (None, Some(line)));
        }
    }

    // design/mock/brands/edifier.js, scene `edifier-touch`: a row of chips for each tap the earbuds say they have.
    #[test]
    fn each_tap_the_earbuds_have_gets_a_row_that_sets_it() {
        let mut s = buds(unsupported("not on this model"));
        let e = s.edifier.as_mut().unwrap();
        e.touch = vec![TouchReading {
            gesture: Gesture::LeftDouble,
            reading: live(WriteState::Confirmed(TouchAction::PlayPause)),
            choices: vec![TouchAction::PlayPause, TouchAction::PreviousTrack],
            before: None,
        }];
        let row = rows(&s).into_iter().find_map(|r| match r {
            Row::Choice(c) => (c.title == "Left earbud, double tap").then_some(c),
            Row::ModeStrip(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        });
        let Some(row) = row else {
            panic!("no row for the tap: {:?}", rows(&s));
        };
        let set = |action| {
            Some(Setting::Edifier(EdifierSetting::Touch(
                Gesture::LeftDouble,
                action,
            )))
        };
        assert_eq!(row.write(0), None, "it is on");
        assert_eq!(row.write(1), set(TouchAction::PreviousTrack));
    }

    // design/mock/brands/edifier.js, scene `edifier-touch-before`: the chip below the tap that was changed, and nothing more.
    #[test]
    fn what_a_tap_did_before_is_offered_below_it_with_one_chip() {
        let mut s = buds(unsupported("not on this model"));
        s.edifier.as_mut().unwrap().touch = vec![TouchReading {
            gesture: Gesture::LeftDouble,
            reading: live(WriteState::Confirmed(TouchAction::PreviousTrack)),
            choices: vec![TouchAction::PlayPause, TouchAction::PreviousTrack],
            before: Some(TouchAction::PlayPause),
        }];
        let row = rows(&s).into_iter().find_map(|r| match r {
            Row::Choice(c) => {
                (c.title == "Left earbud, double tap, before the first change").then_some(c)
            }
            Row::ModeStrip(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        });
        let Some(row) = row else {
            panic!("no row to put it back: {:?}", rows(&s));
        };
        assert_eq!(row.options.len(), 1);
        assert_eq!(row.options[0].label, "Put back: Play or pause");
        assert_eq!(
            row.write(0),
            Some(Setting::Edifier(EdifierSetting::PutBackTouch(
                Gesture::LeftDouble
            )))
        );
        assert!(row.notes.is_empty(), "{:?}", row.notes);
    }

    // design/mock/brands/edifier.js, scene `edifier-timer`.
    #[test]
    fn the_power_off_timer_is_a_row_of_chips_with_a_put_back_below() {
        let mut s = buds(unsupported("not on this model"));
        let e = s.edifier.as_mut().unwrap();
        e.power_off = live(WriteState::Confirmed(60));
        e.power_off_choices = vec![0, 10, 60];
        e.power_off_before = Some(0);
        let named = |title: &str| {
            let all = rows(&s);
            let found = all.iter().find_map(|r| match r {
                Row::Choice(c) => (c.title == title).then(|| c.clone()),
                Row::ModeStrip(_)
                | Row::Switch(_)
                | Row::Slider(_)
                | Row::Value(_)
                | Row::Reason(_) => None,
            });
            found.unwrap_or_else(|| panic!("no row {title}: {all:?}"))
        };
        let set = |s| Some(Setting::Edifier(s));
        let row = named("Turn off after");
        let labels: Vec<_> = row.options.iter().map(|o| o.label.as_str()).collect();
        assert_eq!(labels, ["Never", "10 minutes", "60 minutes"]);
        // No source says when the time runs.
        assert_eq!(
            row.sub.as_deref(),
            Some("We do not know if it also turns off while music plays.")
        );
        assert_eq!(row.write(1), set(EdifierSetting::PowerOffTimer(10)));
        assert_eq!(row.write(2), None, "it is on");
        let back = named("Turn off after, before the first change");
        assert_eq!(back.options[0].label, "Put back: Never");
        assert_eq!(back.write(0), set(EdifierSetting::PutBackPowerOffTimer));
        assert!(back.notes.is_empty(), "{:?}", back.notes);
    }

    // The coordinator's doubt about `D3`: a number read back after a change may be the time left, so the line says what was
    // read and not that the change failed.
    #[test]
    fn a_timer_that_was_not_confirmed_says_what_the_earbuds_report() {
        let mut s = buds(unsupported("not on this model"));
        let e = s.edifier.as_mut().unwrap();
        e.power_off = live(WriteState::NotConfirmed {
            requested: 60,
            last_confirmed: 59,
        });
        e.power_off_choices = vec![0, 30, 60];
        let row = rows(&s).into_iter().find_map(|r| match r {
            Row::Choice(c) => (c.title == "Turn off after").then_some(c),
            Row::ModeStrip(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        });
        assert_eq!(
            row.map(|r| r.line),
            Some(WriteLine::NotConfirmed {
                text: "Not confirmed: the earbuds report 59 minutes.".to_owned()
            })
        );
    }
}
