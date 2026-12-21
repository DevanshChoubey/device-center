//! Noise control options that a P30i / R50i NC takes in some modes only, and the page of a device whose
//! model is not known yet (design/mock/brands/soundcore.js, scenes `soundcore-p30i-*`, `soundcore-checking`).

use dc_api::testing::soundcore_state;
use dc_core::LinkState;

use super::tests::{P30I, body, choice, drawn, readings};
use super::*;
use crate::view::device::{MODEL_NOT_KNOWN, model_label, settings_in_app, settings_notice};
use crate::view::fixtures::{at, live_at, now};
use crate::view::kit::{Row, Switch};

/// The recorded state with this mode (byte 64) and type of noise cancelling (byte 67).
fn p30i(mode: u8, kind: u8) -> DeviceSnapshot {
    let mut bytes = body(P30I.1);
    bytes[64] = mode;
    bytes[67] = kind;
    let when = at("2026-11-25T14:31:00Z");
    soundcore_state(P30I.0, "Harbour Buds", Some(&bytes), when).expect("a state")
}

fn wind(s: &DeviceSnapshot) -> Switch {
    let (groups, _) = drawn(s);
    let found = groups
        .into_iter()
        .flat_map(|g| g.rows)
        .find_map(|r| match r {
            Row::Switch(w) if w.title == "Wind noise reduction" => Some(w),
            Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::Value(_)
            | Row::Reason(_) => None,
        });
    found.expect("the switch")
}

const NC: &str = "Turn on Noise Cancelling to change this.";
const NC_MANUAL: &str = "Turn on Noise Cancelling and choose the Manual type to change this.";
const MANUAL: &str = "Choose the Manual type to change this.";
const NC_SCENE: &str = "Turn on Noise Cancelling and choose the Multi scene type to change this.";
const SCENE: &str = "Choose the Multi scene type to change this.";
const NC_CLEAR: &str = "Turn on Noise Cancelling or Transparency to change this.";

// The scenes `soundcore-p30i`, `-manual`, `-transparency` and `-normal`. provenance: derived-upstream, OpenSCQ30
// a3959/structures/sound_modes.rs:21-43, b9d2bab (which option needs which mode). Modes: 0 noise cancelling, 1 transparency, 2
// normal; types: 0 manual, 1 adaptive, 2 multi scene. `None` is an option that is on.
#[test]
fn an_option_is_off_in_a_mode_that_does_not_take_it_and_says_what_to_turn_on() {
    for (mode, kind, off) in [
        (0, 2, [None, Some(MANUAL), None, None]),
        (0, 0, [None, None, Some(SCENE), None]),
        (0, 1, [None, Some(MANUAL), Some(SCENE), None]),
        (1, 2, [Some(NC), Some(NC_MANUAL), Some(NC_SCENE), None]),
        (
            2,
            0,
            [Some(NC), Some(NC_MANUAL), Some(NC_SCENE), Some(NC_CLEAR)],
        ),
    ] {
        let s = p30i(mode, kind);
        let (groups, _) = drawn(&s);
        let rows = ["Noise cancelling type", "Noise cancelling level", "Scene"];
        for (name, why) in rows.into_iter().zip(off) {
            let c = choice(&groups, name);
            assert_eq!(c.enabled, why.is_none(), "{mode} {kind} {name}");
            if why.is_some() {
                assert_eq!(c.sub.as_deref(), why, "{mode} {kind} {name}");
                assert!((0..c.options.len()).all(|i| c.write(i).is_none()));
            }
        }
        let w = wind(&s);
        assert_eq!((w.enabled, w.sub.as_deref()), (off[3].is_none(), off[3]));
    }
}

// Rule A1: the mode that decides is the one the device confirmed, not the one that was asked for.
#[test]
fn a_mode_that_was_not_confirmed_does_not_turn_an_option_on() {
    let mut s = p30i(2, 0);
    readings(&mut s).ambient = Reading::Value {
        value: WriteState::NotConfirmed {
            requested: AmbientMode::NoiseCancelling,
            last_confirmed: AmbientMode::Normal,
        },
        freshness: live_at("2026-11-25T14:32:00Z"),
    };
    let (groups, _) = drawn(&s);
    let level = choice(&groups, "Noise cancelling level");
    assert_eq!(
        (level.enabled, level.sub.as_deref()),
        (false, Some(NC_MANUAL))
    );
}

// Our rule (docs/soundcore-id-audit.md, "Models tried by their name"): nothing of a model is shown before its state names it.
#[test]
fn a_model_that_is_not_known_yet_has_no_settings() {
    for link in [
        LinkState::Connecting,
        LinkState::NotConnected { last_seen: None },
    ] {
        let mut s = DeviceSnapshot::not_connected(
            p30i(0, 0).id,
            Some("Soundcore Life Q30".to_owned()),
            None,
            None,
        );
        s.identified = false;
        s.link = link;
        assert_eq!(page(&s, &Writes::new(), &now()), None);
        assert!(!settings_in_app(&s));
        assert_eq!(settings_notice(&s), Some(MODEL_NOT_KNOWN));
        assert_eq!(model_label(&s), "Model not known yet");
        assert!(crate::view::device::batteries(&s).is_empty());
        assert_eq!(crate::view::home::mode_line(&s), "");
    }
}
