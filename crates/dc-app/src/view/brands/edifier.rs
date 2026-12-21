//! The settings of Edifier earbuds on their device page (gap G138): noise control, and that the
//! model is not known. Mock: `design/mock/brands/edifier.js`.
//!
//! Which earbuds take a change is dc-api's answer: a mode group it does not know, and a device
//! without a control channel, have an `Unsupported` reading whose reason the row shows.

use dc_api::edifier::{EdifierSetting, NoiseMode, SETTABLE_MODES};
use dc_api::{DeviceSnapshot, Setting};
use dc_core::{ReadError, Reading, WriteState};

use crate::view::kit::{Face, Field, Kit, Page, Segment};
use crate::view::time::Now;
use crate::writes::Writes;

/// The row's title and its group's.
const NOISE: &str = "Noise control";
/// The line under noise control: the title of the page names no model.
const MODEL_NOT_KNOWN: &str = "Device Center does not know which Edifier model this is.";

/// The settings of `s`, or `None` for a device this module does not draw. See [`crate::view::kit`].
pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<Page> {
    let noise = &s.edifier.as_ref()?.noise_control;
    let mut k = Kit::new(s, writes, now);
    k.group(NOISE);
    k.modes(
        NOISE,
        with_sentence(noise),
        &SETTABLE_MODES.map(segment),
        |mode| words(*mode).to_owned(),
        |mode| Setting::Edifier(EdifierSetting::NoiseControl(mode)),
    );
    if answered(noise) {
        k.reason(MODEL_NOT_KNOWN);
    }
    Some(k.finish())
}

fn segment(mode: NoiseMode) -> Segment<NoiseMode> {
    let (face, label) = match mode {
        NoiseMode::NoiseCancelling => (Face::NoiseCancelling, "Noise Cancelling"),
        NoiseMode::Ambient => (Face::Transparency, "Ambient"),
        NoiseMode::Off => (Face::Off, "Off"),
    };
    Segment::new(face, label, mode)
}

/// A mode in a sentence, as `dcx` words it.
fn words(mode: NoiseMode) -> &'static str {
    match mode {
        NoiseMode::NoiseCancelling => "Noise cancelling",
        NoiseMode::Ambient => "Ambient sound",
        NoiseMode::Off => "Off",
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

/// The reading, with dc-api's reason as a sentence.
fn with_sentence(reading: &Reading<WriteState<NoiseMode>>) -> Field<NoiseMode> {
    match reading {
        Reading::Unsupported { reason } => Field::from(&Reading::Unsupported {
            reason: sentence(reason),
        }),
        Reading::Value { .. } | Reading::Error(_) => Field::from(reading),
    }
}

/// dc-api's reason (lower case, the program's name as the command line writes it) as a sentence
/// on a page.
fn sentence(reason: &str) -> String {
    let named = reason.replace("device-center", "Device Center");
    let mut chars = named.chars();
    let Some(first) = chars.next() else {
        return named;
    };
    let mut text: String = first.to_uppercase().collect();
    text.push_str(chars.as_str());
    if !text.ends_with('.') {
        text.push('.');
    }
    text
}

#[cfg(test)]
mod tests {
    //! The lines of the kit's states are the kit's own tests; these are what this page decides.
    //! Expected texts are the mock's (design/mock/brands/edifier.js) or dc-api's reasons as
    //! sentences.

    use dc_api::edifier::EdifierReadings;
    use dc_core::{DeviceClass, DeviceId, LinkState};

    use super::*;
    use crate::view::fixtures::{at, live_at, now};
    use crate::view::kit::{ModeStrip, Row};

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
        s.edifier = Some(EdifierReadings { noise_control });
        s
    }

    fn live(value: WriteState<NoiseMode>) -> Reading<WriteState<NoiseMode>> {
        Reading::Value {
            value,
            freshness: live_at("2026-11-25T14:32:00Z"),
        }
    }

    fn unsupported(reason: &str) -> Reading<WriteState<NoiseMode>> {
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
}
