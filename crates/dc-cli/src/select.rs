//! Picking the device a command names, and knowing when a device's readings have settled.

use dc_api::DeviceSnapshot;
use dc_core::{Freshness, LinkState, ReadError, Reading, WriteState};

/// The shortest id prefix `dc` accepts.
pub(crate) const MIN_PREFIX: usize = 4;

/// The devices `query` names: those whose id starts with it (when it is at least
/// [`MIN_PREFIX`] hex characters) and those whose name is exactly it. In list order, each once.
pub(crate) fn matching<'a>(devices: &'a [DeviceSnapshot], query: &str) -> Vec<&'a DeviceSnapshot> {
    let prefix = (query.len() >= MIN_PREFIX && query.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| query.to_ascii_lowercase());
    devices
        .iter()
        .filter(|d| {
            d.name.as_deref() == Some(query)
                || prefix
                    .as_deref()
                    .is_some_and(|p| d.id.to_string().starts_with(p))
        })
        .collect()
}

/// Whether a reading is still waiting for this link's first answer: nothing read on this link
/// yet (`Error(NotReadYet)`, as a session shows before its first reply) or a
/// value carried over from an earlier link (stale).
fn waiting<T>(r: &Reading<T>) -> bool {
    match r {
        Reading::Value { freshness, .. } => match freshness {
            Freshness::Live { .. } | Freshness::Snapshot { .. } => false,
            Freshness::Stale { .. } => true,
        },
        Reading::Unsupported { .. } => false,
        Reading::Error(e) => match e {
            ReadError::NotConnected | ReadError::NotReadYet => true,
            ReadError::ModelNotRecognised
            | ReadError::FeatureNotOnModel
            | ReadError::NoReply
            | ReadError::LinkDropped
            | ReadError::ControlChannelBusy
            | ReadError::NotReported
            | ReadError::InvalidValue { .. } => false,
        },
    }
}

/// Whether the settings read after the first four (speak-to-chat, DSEE, pause, auto power off,
/// voice notifications, paired hosts) have their answer. Only a connected device is waited for.
pub(crate) fn settings_settled(s: &DeviceSnapshot) -> bool {
    match s.link {
        LinkState::Connected { .. } => {
            !(waiting(&s.speak_to_chat)
                || waiting(&s.speak_to_chat_config)
                || waiting(&s.dsee)
                || waiting(&s.pause_when_taken_off)
                || waiting(&s.auto_power_off)
                || waiting(&s.voice_notifications)
                || waiting(&s.paired_hosts))
        }
        LinkState::Connecting
        | LinkState::Reconnecting { .. }
        | LinkState::Lost { .. }
        | LinkState::NotConnected { .. } => true,
    }
}

/// Whether `status` and `set` can show the device as it is: the link is not being set up, and
/// while connected, every reading has its answer (a value, unsupported, or an error such as no
/// reply or a busy channel). The device API publishes readings one by one, so this is checked
/// on every change.
pub(crate) fn settled(s: &DeviceSnapshot) -> bool {
    match s.link {
        LinkState::Connecting | LinkState::Reconnecting { .. } => false,
        LinkState::Lost { .. } | LinkState::NotConnected { .. } => true,
        LinkState::Connected { .. } => {
            // Every part of the model needs an answer ("not reported" is one). A recognised
            // model has battery parts; none listed means none read yet.
            let part_missing = s
                .parts
                .iter()
                .any(|part| !s.battery.iter().any(|p| p.part == *part));
            let battery_waiting = (s.model.is_some() && s.battery.is_empty())
                || part_missing
                || s.battery.iter().any(|p| waiting(&p.reading));
            !(battery_waiting
                || waiting(&s.listening)
                || waiting(&s.equalizer)
                || waiting(&s.firmware))
                && galaxy_settled(s)
                && sennheiser_settled(s)
        }
    }
}

/// Whether every Sennheiser reading has this link's answer (a device without them has none to
/// wait for).
fn sennheiser_settled(s: &DeviceSnapshot) -> bool {
    let Some(r) = &s.sennheiser else {
        return true;
    };
    !(r.wear.iter().any(|p| waiting(&p.reading))
        || waiting(&r.anc)
        || waiting(&r.anti_wind)
        || waiting(&r.adaptive)
        || waiting(&r.noise_level)
        || waiting(&r.audio_mode)
        || waiting(&r.eq)
        || waiting(&r.bass_boost)
        || waiting(&r.crossfeed)
        || waiting(&r.sidetone)
        || waiting(&r.comfort_call)
        || waiting(&r.pause_on_transparency)
        || waiting(&r.on_head_detection)
        || waiting(&r.smart_pause)
        || waiting(&r.auto_answer)
        || waiting(&r.auto_power_off)
        || waiting(&r.codec))
}

/// Whether a connected Sennheiser has not yet said which model it is, so a listing would show
/// no model for a device that is about to have one. It stops waiting once the device has
/// answered (or the reading says it did not).
pub(crate) fn model_pending(s: &DeviceSnapshot) -> bool {
    matches!(s.link, LinkState::Connected { .. })
        && crate::render::model_unread(s)
        && waiting(&s.firmware)
}

/// Whether every Galaxy Buds reading has this link's answer (a device without them has none to
/// wait for).
fn galaxy_settled(s: &DeviceSnapshot) -> bool {
    let Some(g) = &s.galaxy else {
        return true;
    };
    !(g.wear.iter().any(|p| waiting(&p.reading))
        || waiting(&g.noise_control)
        || waiting(&g.ambient_level)
        || waiting(&g.anc_level)
        || waiting(&g.noise_cycle)
        || waiting(&g.detect_conversations)
        || waiting(&g.conversation_timeout)
        || waiting(&g.eq)
        || waiting(&g.stereo_balance)
        || waiting(&g.touch_lock)
        || waiting(&g.touch_and_hold)
        || waiting(&g.sidetone)
        || waiting(&g.one_earbud)
        || waiting(&g.outside_double_tap)
        || waiting(&g.ambient_custom))
}

/// Whether a write to any setting of the device waits for the device to confirm it.
pub(crate) fn write_pending(s: &DeviceSnapshot) -> bool {
    fn pending<T>(r: &Reading<WriteState<T>>) -> bool {
        matches!(
            r,
            Reading::Value {
                value: WriteState::Pending { .. },
                ..
            }
        )
    }
    let sony = pending(&s.listening)
        || pending(&s.equalizer)
        || pending(&s.speak_to_chat)
        || pending(&s.speak_to_chat_config)
        || pending(&s.dsee)
        || pending(&s.pause_when_taken_off)
        || pending(&s.auto_power_off)
        || pending(&s.voice_notifications);
    let sennheiser = s.sennheiser.as_ref().is_some_and(|r| {
        pending(&r.anc)
            || pending(&r.anti_wind)
            || pending(&r.adaptive)
            || pending(&r.noise_level)
            || pending(&r.audio_mode)
            || pending(&r.eq)
            || pending(&r.bass_boost)
            || pending(&r.crossfeed)
            || pending(&r.sidetone)
            || pending(&r.comfort_call)
            || pending(&r.pause_on_transparency)
            || pending(&r.on_head_detection)
            || pending(&r.smart_pause)
            || pending(&r.auto_answer)
            || pending(&r.auto_power_off)
    });
    sony || sennheiser
        || s.galaxy.as_ref().is_some_and(|g| {
            pending(&g.noise_control)
                || pending(&g.ambient_level)
                || pending(&g.anc_level)
                || pending(&g.noise_cycle)
                || pending(&g.detect_conversations)
                || pending(&g.conversation_timeout)
                || pending(&g.eq)
                || pending(&g.stereo_balance)
                || pending(&g.touch_lock)
                || pending(&g.touch_and_hold)
                || pending(&g.sidetone)
                || pending(&g.one_earbud)
                || pending(&g.outside_double_tap)
                || pending(&g.ambient_custom)
        })
}

/// Whether another app holds the device's control channel.
pub(crate) fn busy(s: &DeviceSnapshot) -> bool {
    let is_busy = |e: Option<&ReadError>| e == Some(&ReadError::ControlChannelBusy);
    is_busy(error(&s.firmware))
        || is_busy(error(&s.listening))
        || is_busy(error(&s.equalizer))
        || s.battery.iter().any(|p| is_busy(error(&p.reading)))
}

fn error<T>(r: &Reading<T>) -> Option<&ReadError> {
    match r {
        Reading::Error(e) => Some(e),
        Reading::Value { .. } | Reading::Unsupported { .. } => None,
    }
}

#[cfg(test)]
mod tests {
    use dc_api::{ListeningMode, NcAsmSetting};
    use dc_core::{
        Battery, DeviceClass, DeviceId, Part, PartReading, Percent, Timestamp, WriteState,
    };

    use super::*;

    fn device(byte: u8, name: &str) -> DeviceSnapshot {
        let mut id = [0u8; 16];
        id[0] = byte;
        DeviceSnapshot::not_connected(
            DeviceId::from_bytes(id),
            Some(name.to_owned()),
            Some("WH-1000XM4"),
            Some(DeviceClass::Headphones),
        )
    }

    fn connected(mut s: DeviceSnapshot) -> DeviceSnapshot {
        s.link = LinkState::Connected {
            since: Timestamp::from_millis(0),
        };
        s
    }

    fn read<T>(value: T) -> Reading<T> {
        Reading::Value {
            value,
            freshness: Freshness::Snapshot {
                read_at: Timestamp::from_millis(1),
            },
        }
    }

    fn all_read(mut s: DeviceSnapshot) -> DeviceSnapshot {
        s.battery = vec![PartReading {
            part: Part::Single,
            reading: read(Battery {
                percent: Percent::new(50).unwrap(),
                charging: None,
            }),
        }];
        s.listening = read(WriteState::Confirmed(NcAsmSetting {
            mode: ListeningMode::Off,
            focus_on_voice: false,
            ambient_level: 0,
        }));
        s.equalizer = Reading::Unsupported {
            reason: "x".to_owned(),
        };
        s.firmware = read("1.0".to_owned());
        s
    }

    #[test]
    fn exact_name_or_id_prefix_of_four_or_more() {
        let devices = vec![device(0xab, "Studio Cans"), device(0xac, "Studio")];
        let names = |q: &str| -> Vec<String> {
            matching(&devices, q)
                .iter()
                .filter_map(|d| d.name.clone())
                .collect()
        };
        assert_eq!(names("Studio Cans"), vec!["Studio Cans"]);
        assert_eq!(names("studio cans"), Vec::<String>::new());
        assert_eq!(names("Studio C"), Vec::<String>::new());
        assert_eq!(names("ab00"), vec!["Studio Cans"]);
        assert_eq!(names("AB00"), vec!["Studio Cans"]);
        assert_eq!(names("ab0"), Vec::<String>::new());
        assert_eq!(names("0000"), Vec::<String>::new());
    }

    #[test]
    fn a_name_shared_by_two_devices_matches_both() {
        let devices = vec![device(0xab, "Studio Cans"), device(0xac, "Studio Cans")];
        assert_eq!(matching(&devices, "Studio Cans").len(), 2);
    }

    #[test]
    fn connecting_is_not_settled_and_not_connected_is() {
        let mut s = device(1, "a");
        assert!(settled(&s));
        s.link = LinkState::Connecting;
        assert!(!settled(&s));
        s.link = LinkState::Reconnecting {
            lost_at: Timestamp::from_millis(0),
        };
        assert!(!settled(&s));
        s.link = LinkState::Lost {
            at: Timestamp::from_millis(0),
        };
        assert!(settled(&s));
    }

    #[test]
    fn connected_waits_for_every_reading() {
        let s = connected(device(1, "a"));
        assert!(!settled(&s), "nothing read yet");
        let done = all_read(s.clone());
        assert!(settled(&done));
        let mut no_battery = done.clone();
        no_battery.battery.clear();
        assert!(!settled(&no_battery), "battery not read yet");
        let mut stale = done.clone();
        stale.firmware = Reading::Value {
            value: "1.0".to_owned(),
            freshness: Freshness::Stale {
                since: Timestamp::from_millis(0),
            },
        };
        assert!(!settled(&stale), "a value from the previous link");
        let mut no_reply = done;
        no_reply.listening = Reading::Error(ReadError::NoReply);
        assert!(settled(&no_reply));
    }

    // our rule A1 (specified behaviour): status waits until every part of the model has an
    // answer, and "not reported" is an answer
    #[test]
    fn every_model_part_needs_an_answer() {
        let mut s = all_read(connected(device(1, "a")));
        s.parts = &[Part::Left, Part::Right, Part::Case];
        let level = |p| {
            read(Battery {
                percent: Percent::new(p).unwrap(),
                charging: None,
            })
        };
        s.battery = vec![
            PartReading {
                part: Part::Left,
                reading: level(40),
            },
            PartReading {
                part: Part::Right,
                reading: level(70),
            },
        ];
        assert!(!settled(&s), "the case is not read yet");
        s.battery.push(PartReading {
            part: Part::Case,
            reading: Reading::Error(ReadError::NotReported),
        });
        assert!(settled(&s));
        for p in &mut s.battery {
            p.reading = Reading::Error(ReadError::NotReported);
        }
        assert!(settled(&s), "the device answered for every part");
    }

    #[test]
    fn busy_and_unrecognised_are_settled() {
        let mut s = connected(device(1, "a"));
        s.battery = vec![PartReading {
            part: Part::Single,
            reading: Reading::Error(ReadError::ControlChannelBusy),
        }];
        s.listening = Reading::Error(ReadError::ControlChannelBusy);
        s.equalizer = Reading::Error(ReadError::ControlChannelBusy);
        s.firmware = Reading::Error(ReadError::ControlChannelBusy);
        assert!(settled(&s));
        assert!(busy(&s));

        let mut unknown = connected(device(2, "b"));
        unknown.model = None;
        unknown.listening = Reading::Error(ReadError::ModelNotRecognised);
        unknown.equalizer = Reading::Error(ReadError::ModelNotRecognised);
        unknown.firmware = Reading::Error(ReadError::ModelNotRecognised);
        assert!(settled(&unknown));
        assert!(!busy(&unknown));
    }

    fn unsupported<T>() -> Reading<T> {
        Reading::Unsupported {
            reason: "x".to_owned(),
        }
    }

    #[test]
    fn connected_waits_for_the_settings_read_after_the_first_four() {
        let s = connected(device(1, "a"));
        assert!(!settings_settled(&s), "nothing read yet");
        let mut done = s.clone();
        done.speak_to_chat = unsupported();
        done.speak_to_chat_config = unsupported();
        done.dsee = Reading::Error(ReadError::NoReply);
        done.pause_when_taken_off = unsupported();
        done.auto_power_off = unsupported();
        done.voice_notifications = unsupported();
        assert!(!settings_settled(&done), "hosts not read yet");
        done.paired_hosts = Reading::Error(ReadError::NotReported);
        assert!(settings_settled(&done));
        // a device that is not connected has nothing to wait for
        assert!(settings_settled(&device(2, "b")));
    }
}
