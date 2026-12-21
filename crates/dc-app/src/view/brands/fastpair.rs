//! The settings of a generic Google Fast Pair device on its device page: a device whose maker has no
//! module of its own.
//!
//! The device itself lists the noise control modes it has and the ones it accepts at this moment, so
//! the page offers those and no others. Many devices answer nothing about noise control
//! (`docs/gfps-id-audit.md`): their page shows what they did report and says that nothing can be
//! changed. The battery is in the hero and the firmware is under About, as on every page.

use dc_api::{
    AncState, ApiError, DeviceSnapshot, GfpsReadings, GfpsSetting, Setting, gfps_can_set,
};
use dc_core::{ReadError, Reading, WriteState};

use crate::view::device::link_is_connected;
use crate::view::kit::{Face, Field, Kit, Page, Segment, unrecognised};
use crate::view::time::Now;
use crate::writes::Writes;

/// What the page covers, under the Fast Pair group.
pub const SCOPE_NOTE: &str = "Device Center reads only what the device shares through Google Fast Pair. The maker's app may have more settings.";
/// The footnote of a device on which nothing can be changed.
pub const NOTHING_TO_CHANGE: &str = "Device Center found no setting it can change on this device.";
/// The line under a noise control row of a device that lists no mode.
pub const NO_MODES: &str = "The device lists no noise control modes";
/// The line under the noise control of a device that lists a single mode.
pub const ONE_MODE: &str = "The device lists no other mode";

const NOISE: &str = "Noise control";
const NOT_REPORTED: &str = "Not reported";

/// The settings of `s`, or `None` for a device this module does not draw. See [`crate::view::kit`].
pub fn page(s: &DeviceSnapshot, writes: &Writes, now: &Now) -> Option<Page> {
    let g = s.gfps.as_ref()?;
    let mut k = Kit::new(s, writes, now);
    k.group(NOISE);
    let can_change = noise(&mut k, s, g, writes);

    k.group("Google Fast Pair");
    // The model ID and the battery are only ever pushed. "Not reported" is this link's answer once
    // the session has settled without them; it is not a value that could not be read.
    if matches!(g.model_id, Reading::Error(ReadError::NotReported)) {
        k.fixed("Model ID", Some(NOT_REPORTED.to_owned()));
    } else {
        k.value("Model ID", Field::reported(&g.model_id), |id| {
            format!("0x{id:06X}")
        });
    }
    let settled = link_is_connected(s) && !unread(&g.noise_control);
    if settled && s.parts.is_empty() {
        k.fixed("Battery", Some(NOT_REPORTED.to_owned()));
    }
    k.group_note(SCOPE_NOTE);
    if settled && !can_change {
        k.values_only(NOTHING_TO_CHANGE);
    }
    Some(k.finish())
}

/// The noise control rows. Whether the device has a mode to change to.
fn noise(k: &mut Kit<'_>, s: &DeviceSnapshot, g: &GfpsReadings, writes: &Writes) -> bool {
    let Reading::Value { value: offered, .. } = &g.noise_modes else {
        k.value(NOISE, &g.noise_control, words);
        return false;
    };
    match offered.as_slice() {
        [] => {
            k.value(NOISE, Field::reported(&g.noise_modes), |_| {
                "Not offered".to_owned()
            })
            .sub(NO_MODES);
            return false;
        }
        [_] => {
            k.value(NOISE, &g.noise_control, words).sub(ONE_MODE);
            return false;
        }
        [_, _, ..] => {}
    }
    let write = g.noise_control.value();
    let in_play = |mode: AncState| match write {
        Some(WriteState::Confirmed(shown)) => *shown == mode,
        Some(
            WriteState::Pending {
                requested,
                last_confirmed,
                ..
            }
            | WriteState::NotConfirmed {
                requested,
                last_confirmed,
            },
        ) => *requested == mode || *last_confirmed == mode,
        None => false,
    };
    let refused = |mode: AncState| gfps_can_set(s, GfpsSetting::NoiseControl(mode)).err();
    // With no mode accepted now, for example while the earbuds are not worn, all of them stay on the
    // page, off, with the reason.
    let lock = offered
        .iter()
        .map(|mode| refused(*mode))
        .collect::<Option<Vec<ApiError>>>()
        .and_then(|errors| errors.first().map(sentence));
    let (drawn, left_out): (Vec<AncState>, Vec<AncState>) = offered
        .iter()
        .partition(|mode| lock.is_some() || in_play(**mode) || refused(**mode).is_none());
    // The one mode accepted now is the one that is on: there is none to change to at this moment.
    if let [_] = drawn.as_slice() {
        k.value(NOISE, &g.noise_control, words);
    } else {
        let segments: Vec<Segment<AncState>> =
            drawn.iter().filter_map(|mode| segment(*mode)).collect();
        k.modes(NOISE, &g.noise_control, &segments, words, to)
            .locked(lock.clone());
    }
    // The kit says "did not confirm"; the device may also have said why.
    if let (Some(WriteState::NotConfirmed { requested, .. }), Some((setting, error))) =
        (write, writes.refusal_of(s.id))
        && *setting == to(*requested)
        && lock.as_ref() != Some(&sentence(error))
    {
        k.reason(sentence(error));
    }
    if !left_out.is_empty() {
        let names: Vec<String> = left_out.iter().map(words).collect();
        k.reason(format!("Not accepted right now: {}", names.join(", ")));
    }
    true
}

fn unread<T>(reading: &Reading<T>) -> bool {
    matches!(reading, Reading::Error(ReadError::NotReadYet))
}

fn to(mode: AncState) -> Setting {
    Setting::Gfps(GfpsSetting::NoiseControl(mode))
}

fn segment(mode: AncState) -> Option<Segment<AncState>> {
    let (face, label) = match mode {
        AncState::Off => (Face::Off, "Off"),
        AncState::Transparency => (Face::Transparency, "Transparency"),
        AncState::Adaptive => (Face::Adaptive, "Adaptive"),
        AncState::NoiseCancelling => (Face::NoiseCancelling, "Noise Cancelling"),
        AncState::Unknown(_) => return None,
    };
    Some(Segment::new(face, label, mode))
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "the kit asks for words of a reference, whatever the type"
)]
fn words(mode: &AncState) -> String {
    match mode {
        AncState::Off => "Off".to_owned(),
        AncState::Transparency => "Transparency".to_owned(),
        AncState::Adaptive => "Adaptive".to_owned(),
        AncState::NoiseCancelling => "Noise cancelling".to_owned(),
        AncState::Unknown(raw) => unrecognised(u32::from(*raw)),
    }
}

/// dc-api's reason, which is written for the inside of a sentence, as a line of its own.
fn sentence(error: &ApiError) -> String {
    let text = error.to_string();
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

#[cfg(test)]
mod tests {
    use dc_api::SettingsSupport;
    use dc_core::{LinkState, Timestamp};

    use super::*;
    use crate::view::fixtures::{at, live_at, now, studio_cans};
    use crate::view::kit::{ModeStrip, Row};

    const NOT_NOW: &str = "The device does not allow this change right now; it may have to be worn";
    const ALL: [AncState; 4] = [
        AncState::Off,
        AncState::Transparency,
        AncState::Adaptive,
        AncState::NoiseCancelling,
    ];

    fn live<T>(value: T) -> Reading<T> {
        Reading::Value {
            value,
            freshness: live_at("2026-11-25T14:32:00Z"),
        }
    }

    /// Connected since 14:00, so nothing is still being read; the model ID is synthetic.
    fn device(offered: &[AncState], accepted: &[AncState], state: AncState) -> DeviceSnapshot {
        let mut s = studio_cans(80);
        s.model = Some("Fast Pair device");
        s.brand = None;
        s.settings = SettingsSupport::CliOnly;
        s.gfps = Some(GfpsReadings {
            noise_control: live(WriteState::Confirmed(state)),
            noise_modes: live(offered.to_vec()),
            noise_modes_now: live(accepted.to_vec()),
            model_id: live(0x00aa_bbcc),
        });
        s
    }

    /// A device that never answered about noise control, as a JBL Wave Buds 2 (docs/gfps-id-audit.md).
    fn silent_about_noise() -> DeviceSnapshot {
        let mut s = device(&[], &[], AncState::Off);
        s.settings = SettingsSupport::ReadingsOnly;
        s.gfps = Some(GfpsReadings {
            noise_control: Reading::Error(ReadError::NoReply),
            noise_modes: Reading::Error(ReadError::NoReply),
            noise_modes_now: Reading::Error(ReadError::NoReply),
            model_id: live(0x00aa_bbcc),
        });
        s
    }

    fn drawn(s: &DeviceSnapshot, writes: &Writes) -> (Vec<Vec<Row>>, String) {
        match page(s, writes, &now()).unwrap() {
            Page::Groups { groups, footnote } => (
                groups.into_iter().map(|g| g.rows).collect(),
                footnote.unwrap_or_default(),
            ),
            other @ (Page::Loading { .. } | Page::Notice(_)) => panic!("{other:?}"),
        }
    }

    fn strip(rows: &[Row]) -> &ModeStrip {
        match rows.first() {
            Some(Row::ModeStrip(strip)) => strip,
            other => panic!("{other:?}"),
        }
    }

    fn labels(strip: &ModeStrip) -> Vec<&str> {
        strip.block.buttons.iter().map(|b| b.label).collect()
    }

    fn value_row(row: &Row) -> (&str, Option<&str>, Option<&str>) {
        match row {
            Row::Value(v) => (&v.title, v.value.as_deref(), v.sub.as_deref()),
            other @ (Row::ModeStrip(_)
            | Row::Choice(_)
            | Row::Switch(_)
            | Row::Slider(_)
            | Row::Reason(_)) => panic!("{other:?}"),
        }
    }

    // our rules A10 and C5: the strip has the modes the device lists, each sending its own setting
    #[test]
    fn the_strip_offers_the_modes_the_device_lists() {
        let s = device(&ALL, &ALL, AncState::Off);
        let (groups, _) = drawn(&s, &Writes::new());
        let strip = strip(&groups[0]);
        assert_eq!(
            labels(strip),
            ["Off", "Transparency", "Adaptive", "Noise Cancelling"]
        );
        assert_eq!(strip.write(0), None, "it is on");
        assert_eq!(strip.write(1), Some(to(AncState::Transparency)));
        assert_eq!(strip.write(3), Some(to(AncState::NoiseCancelling)));
        assert_eq!(
            value_row(&groups[1][0]),
            ("Model ID", Some("0xAABBCC"), None)
        );

        let two = [AncState::Off, AncState::NoiseCancelling];
        let (groups, _) = drawn(&device(&two, &two, AncState::Off), &Writes::new());
        assert_eq!(labels(self::strip(&groups[0])), ["Off", "Noise Cancelling"]);
    }

    // our rule A10: a mode the device does not accept now is named, and is no segment
    #[test]
    fn a_mode_not_accepted_now_is_not_offered() {
        let s = device(
            &ALL,
            &[AncState::Off, AncState::Transparency],
            AncState::Off,
        );
        let (groups, _) = drawn(&s, &Writes::new());
        assert_eq!(labels(strip(&groups[0])), ["Off", "Transparency"]);
        assert_eq!(
            groups[0][1],
            Row::Reason("Not accepted right now: Adaptive, Noise cancelling".to_owned())
        );
        // the one that is on stays, though the device would not accept it again
        let s = device(
            &ALL,
            &[AncState::Off, AncState::Transparency],
            AncState::NoiseCancelling,
        );
        let (groups, _) = drawn(&s, &Writes::new());
        let strip = strip(&groups[0]);
        assert_eq!(labels(strip), ["Off", "Transparency", "Noise Cancelling"]);
        assert!(strip.block.buttons[2].on);
        assert_eq!(strip.write(2), None);
    }

    // observed (dc-protocol gfps/captures): while nobody wears it a device offers its modes and accepts
    // none; the reason is dc-api's
    #[test]
    fn not_worn_locks_the_strip_with_the_reason() {
        let s = device(&ALL, &[], AncState::Off);
        let (groups, _) = drawn(&s, &Writes::new());
        let strip = strip(&groups[0]);
        assert_eq!(strip.block.buttons.len(), 4);
        assert!((0..4).all(|i| strip.write(i).is_none()));
        assert_eq!(strip.notes, [NOT_NOW]);
        assert_eq!(groups[0].len(), 1, "the reason is said once");
    }

    // our rule A1: no answer about noise control is said as such, with no control and no promise
    #[test]
    fn a_device_without_noise_control_has_values_only() {
        let (groups, note) = drawn(&silent_about_noise(), &Writes::new());
        assert_eq!(
            value_row(&groups[0][0]),
            (NOISE, None, Some("Studio Cans did not answer."))
        );
        assert_eq!(value_row(&groups[1][0]).1, Some("0xAABBCC"));
        assert_eq!(note, NOTHING_TO_CHANGE);

        let (groups, note) = drawn(&device(&[], &[], AncState::Off), &Writes::new());
        assert_eq!(
            value_row(&groups[0][0]),
            (NOISE, Some("Not offered"), Some(NO_MODES))
        );
        assert_eq!(note, NOTHING_TO_CHANGE);

        let one = [AncState::Off];
        let (groups, note) = drawn(&device(&one, &one, AncState::Off), &Writes::new());
        assert_eq!(
            value_row(&groups[0][0]),
            (NOISE, Some("Off"), Some(ONE_MODE))
        );
        assert_eq!(note, NOTHING_TO_CHANGE);
    }

    // our rule A1: what the device never pushed is "not reported", not an unreadable value
    #[test]
    fn a_model_id_and_a_battery_never_sent_are_not_reported() {
        let mut s = silent_about_noise();
        s.parts = &[];
        s.battery = Vec::new();
        s.gfps.as_mut().unwrap().model_id = Reading::Error(ReadError::NotReported);
        let (groups, _) = drawn(&s, &Writes::new());
        let rows: Vec<_> = groups.iter().flatten().map(value_row).collect();
        assert!(rows.contains(&("Model ID", Some("Not reported"), None)));
        assert!(rows.contains(&("Battery", Some("Not reported"), None)));
    }

    // our rules A2 and A5: with the link down the last modes stay, off, and the page does not say that
    // the device has nothing to change
    #[test]
    fn a_dropped_link_turns_the_modes_off() {
        let mut s = device(&ALL, &ALL, AncState::Off);
        s.link = LinkState::Lost {
            at: at("2026-11-25T14:29:00Z"),
        };
        s.make_stale(at("2026-11-25T14:29:00Z"));
        let (groups, note) = drawn(&s, &Writes::new());
        assert!((0..4).all(|i| strip(&groups[0]).write(i).is_none()));
        assert!(
            note.ends_with("Changes are off while not connected."),
            "{note}"
        );

        let mut s = silent_about_noise();
        s.link = LinkState::NotConnected { last_seen: None };
        let (_, note) = drawn(&s, &Writes::new());
        assert_ne!(note, NOTHING_TO_CHANGE);
    }

    // our rule A5: the device's own reason stands beside "did not confirm"
    #[test]
    fn a_refused_change_says_what_the_device_said() {
        let mut s = device(&ALL, &ALL, AncState::Off);
        s.gfps.as_mut().unwrap().noise_control = live(WriteState::NotConfirmed {
            requested: AncState::Transparency,
            last_confirmed: AncState::Off,
        });
        let mut writes = Writes::new();
        writes.refuse(
            s.id,
            to(AncState::Transparency),
            ApiError::Refused {
                reason: "the device is busy; try again",
            },
        );
        let (groups, _) = drawn(&s, &writes);
        assert_eq!(strip(&groups[0]).retry, Some(to(AncState::Transparency)));
        assert_eq!(
            groups[0][1],
            Row::Reason("The device is busy; try again".to_owned())
        );
    }

    // A5: a waiting change shows as pending on its own segment, and nothing else can be clicked
    #[test]
    fn a_waiting_change_is_pending() {
        let mut s = device(&ALL, &ALL, AncState::Off);
        s.gfps.as_mut().unwrap().noise_control = live(WriteState::Pending {
            requested: AncState::Adaptive,
            last_confirmed: AncState::Off,
            since: Timestamp::from_millis(0),
        });
        let (groups, _) = drawn(&s, &Writes::new());
        let strip = strip(&groups[0]);
        assert!(strip.block.buttons[2].pending && strip.block.buttons[0].on);
        assert!((0..4).all(|i| strip.write(i).is_none()));
    }

    // our rule A1: until the device answers there are placeholders, and none of them draws modes the
    // device may not have
    #[test]
    fn nothing_is_promised_while_reading() {
        let mut s = silent_about_noise();
        s.link = LinkState::Connected {
            since: at("2026-11-25T14:31:59Z"),
        };
        let unread = || Reading::Error(ReadError::NotReadYet);
        s.gfps = Some(GfpsReadings {
            noise_control: Reading::Error(ReadError::NotReadYet),
            noise_modes: unread(),
            noise_modes_now: unread(),
            model_id: Reading::Error(ReadError::NotReadYet),
        });
        let Some(Page::Loading { groups, .. }) = page(&s, &Writes::new(), &now()) else {
            panic!("not loading");
        };
        assert!(
            groups
                .iter()
                .flat_map(|g| &g.1)
                .all(|r| matches!(r, crate::view::kit::Skeleton::Row(..)))
        );
    }

    #[test]
    fn only_a_fast_pair_device_has_this_page() {
        assert_eq!(page(&studio_cans(80), &Writes::new(), &now()), None);
    }
}
