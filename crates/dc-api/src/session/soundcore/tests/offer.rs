//! What a device can be asked to change: the offer has the session's answer, setting by setting.
//!
//! The states are captures of dc-protocol, whose headers say what each is; which model takes what is
//! its `guard.rs`, with the sources there.

use dc_core::Brand;
use dc_protocol::soundcore::eq::EqPreset;
use dc_protocol::soundcore::guard::{mode_only, nothing_sent, read_only};
use dc_protocol::soundcore::messages::{AmbientMode, GestureAction, SoundcoreAutoPowerOff};
use dc_protocol::soundcore::models::{Button, Flag, Press, Side};

use super::*;
use crate::soundcore::{SoundcoreOffer, SoundcoreSetting};
use crate::testing::soundcore_state;

const A40: &str = include_str!("../../../../../dc-protocol/src/soundcore/captures/a3936_06.43.txt");
const A40_HEARING: &str =
    include_str!("../../../../../dc-protocol/src/soundcore/captures/a3936_05.33.txt");

fn body(capture: &str) -> Vec<u8> {
    bytes_of(
        capture
            .lines()
            .find_map(|l| l.strip_prefix("< 0101 "))
            .unwrap(),
    )
}

fn unread(model: &str) -> SoundcoreOffer {
    let s = soundcore_state(model, "Harbour Buds", None, ms(1)).unwrap();
    assert_eq!(s.brand, Some(Brand::Soundcore));
    SoundcoreOffer::of(&s).unwrap()
}

fn read(model: &str, body: &[u8]) -> SoundcoreOffer {
    let s = soundcore_state(model, "Harbour Buds", Some(body), ms(1)).unwrap();
    SoundcoreOffer::of(&s).unwrap()
}

const MODE: SoundcoreSetting = SoundcoreSetting::Ambient(AmbientMode::Transparency);

// guard.rs decides per model; the offer needs no reading for it (the page is there before the first read).
#[test]
fn the_offer_follows_the_guard_for_every_model() {
    for model in &SOUNDCORE_MODELS {
        let offer = unread(model.name);
        assert_eq!(offer.not_read(), nothing_sent(model), "{}", model.name);
        assert_eq!(offer.read_only(), read_only(model), "{}", model.name);
        assert_eq!(offer.only_the_mode(), mode_only(model), "{}", model.name);
        if offer.read_only().is_some() {
            assert!(offer.takes(MODE).is_err(), "{}", model.name);
            assert!(offer.eq_presets().is_empty(), "{}", model.name);
        }
        if let Some(reason) = offer.only_the_mode() {
            assert_eq!(offer.takes(MODE), Ok(()), "{}", model.name);
            let preset = SoundcoreSetting::EqPreset(EqPreset::Flat);
            assert_eq!(offer.refusal(preset).as_deref(), Some(reason));
        }
    }
}

// guard.rs OFF_PRESETS and OFF_FLAGS: the disputed preset and the one-source flag of the Liberty 4 NC.
#[test]
fn a_liberty_4_nc_takes_all_but_the_disputed() {
    let offer = unread("Liberty 4 NC");
    assert_eq!(offer.eq_presets().len(), 21);
    assert!(!offer.eq_presets().contains(&EqPreset::Rock));
    assert_eq!(offer.manual_levels(), [1, 2, 3, 4, 5]);
    assert!(
        offer
            .refusal(SoundcoreSetting::Flag(Flag::TouchLock, true))
            .is_some()
    );
    assert_eq!(
        offer.refusal(SoundcoreSetting::Flag(Flag::GamingMode, true)),
        None
    );
    let presets = [EqPreset::Flat, EqPreset::Rock].map(SoundcoreSetting::EqPreset);
    let left = offer.left_out(&presets);
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].0, SoundcoreSetting::EqPreset(EqPreset::Rock));
}

// models.rs and guard.rs: no recording shows 60 minutes on the P30i.
#[test]
fn a_p30i_has_no_hour() {
    use SoundcoreAutoPowerOff::{Minutes, Off};
    assert_eq!(
        unread("P30i / R50i NC").power_off_times(),
        [Off, Minutes(10), Minutes(20), Minutes(30)]
    );
}

// observed, second hand: a3936_05.33.txt has bytes in the hearing test block that no recording sends
// back, a3936_06.43.txt has none. Our rule: a write must not damage a hearing profile.
#[test]
fn hearing_test_data_refuses_the_equalizer_only() {
    let preset = SoundcoreSetting::EqPreset(EqPreset::Jazz);
    let without = read("Space A40", &body(A40));
    assert_eq!(without.refusal(preset), None);
    let with = read("Space A40", &body(A40_HEARING));
    assert!(with.refusal(preset).is_some_and(|r| r.contains("HearID")));
    assert!(
        with.refusal(SoundcoreSetting::EqCustom([0; 8]))
            .is_some_and(|r| r.contains("HearID"))
    );
    assert_eq!(with.refusal(MODE), None);
}

// guard.rs: a single tap of the Space A40 takes neither noise control nor the voice assistant, and
// no touch control of it can be turned off.
#[test]
fn a_touch_control_takes_what_its_press_does() {
    let offer = read("Space A40", &body(A40));
    let button = |press| Button {
        press,
        side: Side::Left,
    };
    let double = offer.gesture_actions(button(Press::Double));
    assert!(double.contains(&GestureAction::NoiseControl));
    assert!(!double.contains(&GestureAction::NoAction));
    assert!(!double.contains(&GestureAction::GamingMode));
}

// derived-upstream: OpenSCQ30 a3959/structures/sound_modes.rs:21-43, b9d2bab. The mode is the snapshot's own: the
// recorded state (a3959_01.65.txt) is in Normal, and nothing is said of a mode that is not read.
#[test]
fn the_reported_mode_decides_which_options_are_off() {
    const P30I: &str =
        include_str!("../../../../../dc-protocol/src/soundcore/captures/a3959_01.65.txt");
    let level = SoundcoreSetting::ManualLevel(3);
    let normal = read("P30i / R50i NC", &body(P30I));
    assert!(normal.off_in_this_mode(level).is_some());
    assert_eq!(normal.off_in_this_mode(MODE), None);
    // the setting is still one the model takes
    assert_eq!(normal.refusal(level), None);
    let mut cancelling = body(P30I);
    (cancelling[64], cancelling[67]) = (0, 0);
    let cancelling = read("P30i / R50i NC", &cancelling);
    assert_eq!(cancelling.off_in_this_mode(level), None);
    assert_eq!(unread("P30i / R50i NC").off_in_this_mode(level), None);
}

// Another brand's device, and a Soundcore one the table does not have, are offered nothing.
#[test]
fn only_a_soundcore_model_of_the_table_has_an_offer() {
    let mut s = soundcore_state("Space A40", "Harbour Buds", None, ms(1)).unwrap();
    s.model = Some("Space A41");
    assert!(SoundcoreOffer::of(&s).is_none());
    s.model = Some("Space A40");
    s.brand = Some(Brand::Sony);
    assert!(SoundcoreOffer::of(&s).is_none());
}
