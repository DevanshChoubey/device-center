//! Noise control, touch controls and the equalizer as each model's row has them.

use dc_protocol::soundcore::messages::{AmbientMode, GestureAction, NcMode};

use super::rows::{
    AEROCLIP, applied_body, bad, capture_body, one_earbud, read_session, row, unsupported,
};
use super::*;
use crate::soundcore::{SoundcoreOffer, SoundcoreSetting};

// observed, second hand: the captures named here, from dc-protocol; the values its `the_noise_control_of_each_model` has
// with their sources. Our rule A1: a field the model's block does not have gives a reason, never off or a default.
#[tokio::test(start_paused = true)]
async fn the_noise_control_is_shown_as_the_model_has_it() {
    let at = snapshot_at(140);
    let a40 = include_str!("../../../../../dc-protocol/src/soundcore/captures/a3936_05.33.txt");
    let s = read_session(row([0x39, 0x36]), a40).await;
    let r = s.soundcore.as_ref().unwrap();
    assert_eq!(r.ambient, confirmed(AmbientMode::Transparency, at));
    assert_eq!(r.nc_mode, confirmed(NcMode::Manual, at));
    assert_eq!(r.manual_level, confirmed(3, at));
    assert_eq!(r.manual_level_max, Some(3));
    assert_eq!(r.wind_noise, confirmed(false, at));
    let none = Some("not available on Space A40");
    assert_eq!(unsupported(&r.transport), none);
    assert_eq!(unsupported(&r.environment_detection), none);

    let q20i = include_str!("../../../../../dc-protocol/src/soundcore/captures/a3004_05.08.txt");
    let s = read_session(row([0x30, 0x04]), q20i).await;
    let r = s.soundcore.as_ref().unwrap();
    assert_eq!(r.ambient, confirmed(AmbientMode::Transparency, at));
    assert_eq!(r.wind_noise, confirmed(true, at));
    let unread = Some("this app cannot read this part of the noise control of this model yet");
    assert_eq!(unsupported(&r.nc_mode), unread);
    assert_eq!(unsupported(&r.manual_level), unread);
    assert_eq!(r.manual_level_max, None);

    let aeroclip = row([0x33, 0x88]);
    let s = read_session(aeroclip, AEROCLIP).await;
    let r = s.soundcore.as_ref().unwrap();
    assert_eq!(unsupported(&r.ambient), Some("not available on AeroClip"));
}

// our rule A1: a push that does not decode spoils what the model's block has, and not the reasons of the rest.
#[test]
fn a_bad_push_keeps_the_reasons() {
    let model = row([0x30, 0x04]);
    let q20i = include_str!("../../../../../dc-protocol/src/soundcore/captures/a3004_05.08.txt");
    let mut s = applied_body(model, capture_body(q20i));
    super::super::values::apply_undecodable(&mut s, model, 0x0601);
    let r = s.soundcore.as_ref().unwrap();
    assert!(matches!(r.ambient, Reading::Error(_)));
    assert!(unsupported(&r.nc_mode).is_some());
}

/// What each touch control does, as the snapshot has it.
fn actions(s: &DeviceSnapshot) -> Vec<Option<GestureAction>> {
    let r = s.soundcore.as_ref().unwrap();
    let action = |g: &crate::soundcore::GestureReading| g.reading.value().map(|w| w.shown().action);
    r.gestures.iter().map(action).collect()
}

// observed, second hand: the captures named here, from dc-protocol; the values its `the_touch_controls_of_each_model` has
// with their sources. Our rule A1: a link flag with no known meaning picks neither action.
#[tokio::test(start_paused = true)]
async fn the_touch_controls_are_shown_for_the_link_state() {
    use GestureAction::{Next, NoAction, NoiseControl, PlayPause};
    let a40 = include_str!("../../../../../dc-protocol/src/soundcore/captures/a3936_05.33.txt");
    let s = read_session(row([0x39, 0x36]), a40).await;
    let shown = [
        NoAction,
        NoAction,
        Next,
        PlayPause,
        NoiseControl,
        NoiseControl,
    ];
    assert_eq!(actions(&s), shown.map(Some));

    let p40i = row([0x39, 0x55]);
    let alone = one_earbud(p40i, 1, 0);
    assert_eq!(actions(&alone).get(2), Some(&Some(PlayPause)));
    let both = one_earbud(p40i, 1, 1);
    assert_eq!(actions(&both).get(2), Some(&Some(Next)));
    let unknown = one_earbud(p40i, 1, 7);
    let r = unknown.soundcore.as_ref().unwrap();
    for g in &r.gestures {
        assert_eq!(g.reading, bad("earbud connection", 7));
    }
}

// Our rule A1: a HearID switch that is neither on nor off leaves the equalizer unknown, with the byte.
#[test]
fn an_unknown_hearing_switch_is_not_a_preset() {
    let a40 = row([0x39, 0x36]);
    let mut body = vec![0; a40.layout.body_len];
    // the model code that its serial number starts with (a3936_05.33.txt)
    body[16..20].copy_from_slice(b"3936");
    body[55] = 7;
    let s = applied_body(a40, body);
    let r = s.soundcore.as_ref().unwrap();
    assert_eq!(r.equalizer, bad("HearID", 7));
}

// observed: the owner's pair, Linux, 2026-12-31 (dc-protocol captures/a3969_18.46_one_earbud.txt): with the right earbud linked
// alone, the half for one earbud alone is what applies, and it has nothing for every left press. Our rule A1: the page says
// that these are the actions for one earbud alone. derived-upstream: a write then would change that half (OpenSCQ30
// common/structures/button_configuration.rs, b9d2bab); none is recorded, so nothing is changed.
#[test]
fn one_earbud_alone_shows_its_own_actions_and_takes_no_change() {
    use GestureAction::{Next, NoAction, PlayPause};
    let capture = include_str!(
        "../../../../../dc-protocol/src/soundcore/captures/a3969_18.46_one_earbud.txt"
    );
    let mut s = applied_body(row([0x39, 0x69]), capture_body(capture));
    (s.brand, s.model) = (Some(dc_core::Brand::Soundcore), Some("R50i VI"));
    let shown = [NoAction, NoAction, NoAction, PlayPause, NoAction, Next];
    assert_eq!(actions(&s), shown.map(Some));
    let offer = SoundcoreOffer::of(&s).unwrap();
    for g in &s.soundcore.as_ref().unwrap().gestures {
        let change = SoundcoreSetting::Gesture {
            button: g.button,
            action: PlayPause,
        };
        let why = offer.refusal(change).unwrap_or_default();
        assert!(why.contains("for one earbud alone"), "{why}");
    }
}
