//! Picking the device a command names, and knowing when a device's readings have settled.

use dc_api::DeviceSnapshot;
use dc_api::pixel::PixelSwitch;
use dc_api::sennheiser::Switch;
use dc_core::{Freshness, LinkState, ReadError, Reading, WriteState};

/// The shortest id prefix `dcx` accepts.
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
            | ReadError::HeldBySystem
            | ReadError::ConnectionRefused
            | ReadError::NotReported
            | ReadError::InvalidValue { .. } => false,
        },
    }
}

/// Whether the settings read after the first four (speak-to-chat, DSEE, pause, auto power off,
/// voice notifications, paired hosts) have their answer. Only a connected device is waited for.
pub(crate) fn settings_settled(s: &DeviceSnapshot) -> bool {
    match s.link {
        // Nothing will be read until the OS identifies the device: do not wait the settle limit.
        LinkState::Connected { .. } if !s.identified => true,
        LinkState::Connected { .. } => {
            !(waiting(&s.speak_to_chat)
                || waiting(&s.speak_to_chat_config)
                || waiting(&s.dsee)
                || waiting(&s.pause_when_taken_off)
                || waiting(&s.auto_power_off)
                || waiting(&s.voice_notifications)
                || waiting(&s.paired_hosts)
                || waiting(&s.touch_functions)
                || waiting(&s.nc_cycle)
                || s.listed.values().any(waiting)
                || s.listed_unnamed)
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
        // Nothing is read until the OS identifies the device, so there is nothing to wait for (I3).
        LinkState::Connected { .. } if !s.identified => true,
        LinkState::Connected { .. } if s.gfps.is_some() => gfps_settled(s),
        LinkState::Connected { .. } => {
            // Every part of the model needs an answer ("not reported" is one). A recognised
            // model has battery parts; none listed means none read yet.
            let part_missing = s
                .parts
                .iter()
                .any(|part| !s.battery.iter().any(|p| p.part == *part));
            // An OPPO-family device whose model is not identified has no parts to wait for.
            let no_parts_expected = s.oppo.is_some() && s.parts.is_empty();
            let battery_waiting = (s.model.is_some() && s.battery.is_empty() && !no_parts_expected)
                || part_missing
                || s.battery.iter().any(|p| waiting(&p.reading));
            !(battery_waiting
                || waiting(&s.listening)
                || waiting(&s.equalizer)
                || s.ten_band_equalizer.as_ref().is_some_and(waiting)
                || waiting(&s.firmware))
                && galaxy_settled(s)
                && pixel_settled(s)
                && nothing_settled(s)
                && soundcore_settled(s)
                && bose_settled(s)
                && oppo_settled(s)
                && !s.cambridge.as_ref().is_some_and(|c| {
                    waiting(&c.mono)
                        || waiting(&c.ambient_mode)
                        || waiting(&c.game_mode)
                        || waiting(&c.wear_detect)
                        || waiting(&c.sleep_mode)
                        || waiting(&c.loudness)
                        || waiting(&c.side_tone)
                        || waiting(&c.auto_power_off)
                })
                && xiaomi_settled(s)
                && sennheiser_settled(s)
                && airpods_settled(s)
                && !s.edifier.as_ref().is_some_and(|e| {
                    waiting(&e.noise_control)
                        || waiting(&e.sound_mode)
                        || waiting(&e.equalizer)
                        || waiting(&e.ldac)
                        || waiting(&e.power_off)
                        || e.touch.iter().any(|t| waiting(&t.reading))
                })
                && vivo_settled(s)
                && !s
                    .earbuds
                    .iter()
                    .flat_map(|e| &e.settings)
                    .any(|x| waiting(&x.reading))
                && jbl_settled(s)
                && huawei_settled(s)
                && jabra_settled(s)
        }
    }
}

/// Whether every Huawei or Honor setting has this link's answer. Which earbud is worn is only ever
/// pushed, never asked for, so it is not waited for.
fn huawei_settled(s: &DeviceSnapshot) -> bool {
    !s.huawei.as_ref().is_some_and(|h| {
        waiting(&h.noise_control)
            || waiting(&h.cancelling_level)
            || waiting(&h.wear_detection)
            || waiting(&h.low_latency)
            || waiting(&h.eq_preset)
            || waiting(&h.honor.ai_awareness)
            || waiting(&h.honor.awareness_time)
            || waiting(&h.honor.double_tap_left)
            || waiting(&h.honor.double_tap_right)
            || waiting(&h.honor.hold)
            || waiting(&h.honor.hold_modes)
    })
}

/// Whether a connected Fast Pair device has said what it will say: the battery parts it has
/// learned and the noise control readings have this link's answer (a value, or no reply within
/// the session's 5 s). The firmware and the model ID are only ever pushed, never asked for, so
/// they are not waited for.
fn gfps_settled(s: &DeviceSnapshot) -> bool {
    let Some(g) = &s.gfps else {
        return true;
    };
    !(s.battery.iter().any(|p| waiting(&p.reading))
        || waiting(&g.noise_control)
        || waiting(&g.noise_modes))
}

/// Whether every JBL reading has this link's answer.
fn jbl_settled(s: &DeviceSnapshot) -> bool {
    let Some(j) = &s.jbl else {
        return true;
    };
    !(waiting(&j.noise_control)
        || waiting(&j.noise_cancelling_level)
        || waiting(&j.equalizer)
        || waiting(&j.spatial_sound)
        || waiting(&j.low_volume_equalizer)
        || waiting(&j.voice_prompts)
        || waiting(&j.voice_aware)
        || waiting(&j.balance)
        || waiting(&j.power_off)
        || waiting(&j.adaptive_noise_cancelling)
        || waiting(&j.auto_compensation)
        || waiting(&j.auto_play)
        || waiting(&j.left_touch)
        || waiting(&j.right_touch))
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
        || waiting(&g.ambient_custom)
        || waiting(&g.low_latency)
        || g.more.switches.values().any(waiting))
}

/// Whether every Pixel Buds reading has this link's answer (a device without them has none to
/// wait for).
fn pixel_settled(s: &DeviceSnapshot) -> bool {
    let Some(p) = &s.pixel else {
        return true;
    };
    !(waiting(&p.noise_control)
        || waiting(&p.noise_modes)
        || waiting(&p.volume_eq)
        || waiting(&p.eq)
        || waiting(&p.eq_preset)
        || waiting(&p.last_saved_eq)
        || waiting(&p.hold_modes)
        || waiting(&p.hold_actions)
        || waiting(&p.balance)
        || PixelSwitch::ALL.iter().any(|s| waiting(p.switch(*s))))
}

/// Whether every Bose reading has this link's answer (a device without them has none to wait
/// for).
fn bose_settled(s: &DeviceSnapshot) -> bool {
    let Some(b) = &s.bose else {
        return true;
    };
    !(b.in_ear.iter().any(|p| waiting(&p.reading))
        || waiting(&b.anr)
        || waiting(&b.noise_cancelling)
        || waiting(&b.audio_mode)
        || waiting(&b.eq)
        || waiting(&b.spatial)
        || waiting(&b.multipoint)
        || waiting(&b.auto_answer)
        || waiting(&b.auto_pause)
        || waiting(&b.auto_transparency)
        || waiting(&b.sidetone)
        || waiting(&b.voice_prompts)
        || waiting(&b.auto_power_off)
        // What else it has is known once every question was asked.
        || s.awaiting_first_read)
}

/// Whether a write to a Bose setting waits for the device.
fn bose_pending(s: &DeviceSnapshot) -> bool {
    s.bose.as_ref().is_some_and(|b| {
        pending(&b.anr)
            || pending(&b.noise_cancelling)
            || pending(&b.audio_mode)
            || pending(&b.eq)
            || pending(&b.spatial)
            || pending(&b.multipoint)
            || pending(&b.auto_answer)
            || pending(&b.auto_pause)
            || pending(&b.auto_transparency)
            || pending(&b.sidetone)
            || pending(&b.voice_prompts)
            || pending(&b.auto_power_off)
            || b.own.values().any(pending)
            || b.shortcuts.iter().any(|s| pending(&s.action))
    })
}

/// Whether every Nothing reading has this link's answer (a device without them has none to
/// wait for).
fn nothing_settled(s: &DeviceSnapshot) -> bool {
    let Some(n) = &s.nothing else {
        return true;
    };
    !(waiting(&n.model_id)
        || waiting(&n.noise_control)
        || waiting(&n.personalized_anc)
        || waiting(&n.eq_preset)
        || waiting(&n.enhanced_bass)
        || waiting(&n.low_latency)
        || waiting(&n.power_off)
        || waiting(&n.in_ear_detection)
        || waiting(&n.spatial_audio)
        || waiting(&n.multipoint)
        || waiting(&n.custom_eq)
        || waiting(&n.gestures)
        || waiting(&n.paired_devices))
}

/// Whether every Soundcore reading has this link's answer (a device without them has none to
/// wait for).
fn soundcore_settled(s: &DeviceSnapshot) -> bool {
    let Some(r) = &s.soundcore else {
        return true;
    };
    !(waiting(&r.ambient)
        || waiting(&r.nc_mode)
        || waiting(&r.manual_level)
        || waiting(&r.adaptive_level)
        || waiting(&r.transparency)
        || waiting(&r.transport)
        || waiting(&r.wind_noise)
        || waiting(&r.environment_detection)
        || waiting(&r.equalizer)
        || r.gestures.iter().any(|g| waiting(&g.reading))
        || waiting(&r.cycle)
        || r.flags.iter().any(|f| waiting(&f.reading))
        || waiting(&r.auto_power_off)
        || waiting(&r.volume_limit)
        || waiting(&r.ldac)
        || waiting(&r.multipoint)
        || waiting(&r.hosts))
}

/// Whether a write to a Soundcore setting waits for the device.
fn soundcore_pending(s: &DeviceSnapshot) -> bool {
    s.soundcore.as_ref().is_some_and(|r| {
        pending(&r.ambient)
            || pending(&r.nc_mode)
            || pending(&r.manual_level)
            || pending(&r.transparency)
            || pending(&r.transport)
            || pending(&r.wind_noise)
            || pending(&r.environment_detection)
            || pending(&r.equalizer)
            || r.gestures.iter().any(|g| pending(&g.reading))
            || pending(&r.cycle)
            || r.flags.iter().any(|f| pending(&f.reading))
            || pending(&r.auto_power_off)
    })
}
/// Whether every OPPO-family reading has this link's answer (a device without them has none to
/// wait for).
/// Whether connected Xiaomi earbuds have answered every setting their model reads on this link.
fn xiaomi_settled(s: &DeviceSnapshot) -> bool {
    let Some(x) = &s.xiaomi else {
        return true;
    };
    !(waiting(&x.noise_control)
        || waiting(&x.noise_level)
        || waiting(&x.auto_noise)
        || waiting(&x.auto_answer)
        || waiting(&x.eq_preset)
        || waiting(&x.low_latency)
        || waiting(&x.gestures))
}

/// Whether a connected Sennheiser device has answered every setting its model reads on this link.
fn sennheiser_settled(s: &DeviceSnapshot) -> bool {
    let Some(h) = &s.sennheiser else {
        return true;
    };
    !(waiting(&h.noise_cancelling)
        || waiting(&h.adaptive)
        || waiting(&h.anti_wind)
        || Switch::ALL.iter().any(|s| waiting(h.switch(*s)))
        || waiting(&h.transparency_level)
        || waiting(&h.auto_power_off)
        || waiting(&h.sidetone)
        || waiting(&h.sound_mode)
        || waiting(&h.equalizer)
        || waiting(&h.paired_devices)
        || waiting(&h.voice_prompts)
        || waiting(&h.tap_sensitivity)
        || h.taps.values().any(waiting)
        || h.picks.values().any(waiting)
        || waiting(&h.codec))
}

/// Whether a connected Jabra device has reported every setting its model has on this link (a
/// value, or no reply within the session's 5 s).
fn jabra_settled(s: &DeviceSnapshot) -> bool {
    let Some(j) = &s.jabra else {
        return true;
    };
    !(waiting(&j.noise_mode)
        || waiting(&j.hear_through_level)
        || waiting(&j.equalizer)
        || waiting(&j.in_ear_detection)
        || waiting(&j.auto_pause)
        || waiting(&j.reduce_wind)
        || j.extras.values().any(waiting))
}

/// Whether a connected AirPods or Beats device has reported every setting its model has on this
/// link (a value, or no reply within the session's 5 s). Ear detection is not waited for: it is
/// reported when an earbud moves, and that may be never.
fn airpods_settled(s: &DeviceSnapshot) -> bool {
    let Some(a) = &s.airpods else {
        return true;
    };
    !(waiting(&a.noise_control)
        || dc_api::airpods::TuneKind::ALL
            .into_iter()
            .any(|kind| waiting(a.tune(kind))))
}

/// Whether connected vivo earbuds have answered everything their model reads on this link.
fn vivo_settled(s: &DeviceSnapshot) -> bool {
    let Some(v) = &s.vivo else {
        return true;
    };
    !(waiting(&v.noise_control)
        || waiting(&v.noise_level)
        || waiting(&v.transparency)
        || waiting(&v.equalizer)
        || waiting(&v.game_mode)
        || waiting(&v.wear_detection)
        || waiting(&v.places))
}

fn oppo_settled(s: &DeviceSnapshot) -> bool {
    let Some(o) = &s.oppo else {
        return true;
    };
    !(waiting(&o.noise_control)
        || waiting(&o.eq_preset)
        || waiting(&o.bass_level)
        || waiting(&o.bass_tones)
        || waiting(&o.in_ear_detection)
        || waiting(&o.game_mode)
        || waiting(&o.dual_connection)
        || waiting(&o.wind_noise)
        || waiting(&o.vocal_enhancement)
        || waiting(&o.spatial_audio)
        || waiting(&o.high_res)
        || waiting(&o.dynamic_bass)
        || waiting(&o.auto_answer)
        || waiting(&o.hearing_profile)
        || waiting(&o.custom_eq)
        || waiting(&o.hosts)
        || o.gestures.all().any(|(_, _, r)| waiting(r)))
}

/// Whether a write to an OPPO-family setting waits for the device.
fn oppo_pending(s: &DeviceSnapshot) -> bool {
    s.oppo.as_ref().is_some_and(|o| {
        pending(&o.noise_control)
            || pending(&o.eq_preset)
            || pending(&o.bass_level)
            || pending(&o.bass_tones)
            || pending(&o.in_ear_detection)
            || pending(&o.game_mode)
            || pending(&o.dual_connection)
            || pending(&o.wind_noise)
            || pending(&o.vocal_enhancement)
            || pending(&o.spatial_audio)
            || pending(&o.high_res)
            || pending(&o.dynamic_bass)
            || pending(&o.auto_answer)
            || pending(&o.hearing_profile)
            || o.gestures.all().any(|(_, _, r)| pending(r))
    })
}

/// Whether a change of this setting waits for the device to confirm it.
fn pending<T>(r: &Reading<WriteState<T>>) -> bool {
    matches!(
        r,
        Reading::Value {
            value: WriteState::Pending { .. },
            ..
        }
    )
}

/// Whether a write to any setting of the device waits for the device to confirm it.
pub(crate) fn write_pending(s: &DeviceSnapshot) -> bool {
    pending(&s.listening)
        || pending(&s.equalizer)
        || s.ten_band_equalizer.as_ref().is_some_and(pending)
        || pending(&s.speak_to_chat)
        || pending(&s.speak_to_chat_config)
        || pending(&s.dsee)
        || pending(&s.pause_when_taken_off)
        || pending(&s.auto_power_off)
        || pending(&s.voice_notifications)
        || pending(&s.touch_functions)
        || pending(&s.nc_cycle)
        || s.listed.values().any(pending)
        || soundcore_pending(s)
        || bose_pending(s)
        || oppo_pending(s)
        || s.cambridge.as_ref().is_some_and(|c| {
            pending(&c.mono)
                || pending(&c.ambient_mode)
                || pending(&c.game_mode)
                || pending(&c.wear_detect)
                || pending(&c.sleep_mode)
                || pending(&c.loudness)
                || pending(&c.side_tone)
                || pending(&c.auto_power_off)
        })
        || sennheiser_pending(s)
        || s.airpods
            .as_ref()
            .is_some_and(|a| pending(&a.noise_control))
        || s.edifier.as_ref().is_some_and(|e| {
            pending(&e.noise_control)
                || pending(&e.sound_mode)
                || pending(&e.equalizer)
                || pending(&e.power_off)
                || e.touch.iter().any(|t| pending(&t.reading))
        })
        || jbl_pending(s)
        || vivo_pending(s)
        || s.earbuds
            .iter()
            .flat_map(|e| &e.settings)
            .any(|x| pending(&x.reading))
        || huawei_pending(s)
        || jabra_pending(s)
        || xiaomi_pending(s)
        || pixel_pending(s)
        || s.gfps.as_ref().is_some_and(|g| pending(&g.noise_control))
        || galaxy_pending(s)
        || nothing_pending(s)
}

/// Whether a write to a Sennheiser setting waits for the device.
fn sennheiser_pending(s: &DeviceSnapshot) -> bool {
    s.sennheiser.as_ref().is_some_and(|h| {
        pending(&h.noise_cancelling)
            || pending(&h.adaptive)
            || pending(&h.anti_wind)
            || Switch::ALL.iter().any(|s| pending(h.switch(*s)))
            || pending(&h.transparency_level)
            || pending(&h.auto_power_off)
            || pending(&h.sidetone)
            || pending(&h.sound_mode)
            || pending(&h.voice_prompts)
            || pending(&h.tap_sensitivity)
            || h.taps.values().any(pending)
            || h.picks.values().any(pending)
            || pending(&h.equalizer)
    })
}

/// Whether a write to a JBL setting waits for the device.
fn jbl_pending(s: &DeviceSnapshot) -> bool {
    s.jbl.as_ref().is_some_and(|j| {
        pending(&j.noise_control)
            || pending(&j.noise_cancelling_level)
            || pending(&j.equalizer)
            || pending(&j.spatial_sound)
            || pending(&j.low_volume_equalizer)
            || pending(&j.voice_prompts)
            || pending(&j.voice_aware)
            || pending(&j.balance)
            || pending(&j.power_off)
            || pending(&j.adaptive_noise_cancelling)
            || pending(&j.auto_compensation)
            || pending(&j.auto_play)
            || pending(&j.left_touch)
            || pending(&j.right_touch)
    })
}

/// Whether a write to a vivo setting waits for the device.
fn vivo_pending(s: &DeviceSnapshot) -> bool {
    s.vivo.as_ref().is_some_and(|v| {
        pending(&v.noise_control)
            || pending(&v.noise_level)
            || pending(&v.transparency)
            || pending(&v.equalizer)
            || pending(&v.game_mode)
            || pending(&v.wear_detection)
    })
}

/// Whether a write to a Huawei or Honor setting waits for the device.
fn huawei_pending(s: &DeviceSnapshot) -> bool {
    s.huawei.as_ref().is_some_and(|h| {
        pending(&h.noise_control)
            || pending(&h.cancelling_level)
            || pending(&h.wear_detection)
            || pending(&h.low_latency)
            || pending(&h.eq_preset)
            || pending(&h.honor.ai_awareness)
            || pending(&h.honor.awareness_time)
            || pending(&h.honor.double_tap_left)
            || pending(&h.honor.double_tap_right)
            || pending(&h.honor.hold)
            || pending(&h.honor.hold_modes)
    })
}

/// Whether a write to a Jabra setting waits for the device.
fn jabra_pending(s: &DeviceSnapshot) -> bool {
    s.jabra.as_ref().is_some_and(|j| {
        pending(&j.noise_mode)
            || pending(&j.hear_through_level)
            || pending(&j.equalizer)
            || pending(&j.in_ear_detection)
            || pending(&j.auto_pause)
            || pending(&j.reduce_wind)
            || j.extras.values().any(pending)
    })
}

/// Whether a write to a Xiaomi or Redmi setting waits for the device.
fn xiaomi_pending(s: &DeviceSnapshot) -> bool {
    s.xiaomi.as_ref().is_some_and(|x| {
        pending(&x.noise_control)
            || pending(&x.noise_level)
            || pending(&x.auto_noise)
            || pending(&x.auto_answer)
            || pending(&x.eq_preset)
            || pending(&x.low_latency)
            || pending(&x.gestures)
    })
}

/// Whether a write to a Pixel Buds setting waits for the device.
fn pixel_pending(s: &DeviceSnapshot) -> bool {
    s.pixel.as_ref().is_some_and(|p| {
        pending(&p.noise_control)
            || pending(&p.volume_eq)
            || pending(&p.eq)
            || pending(&p.hold_modes)
            || pending(&p.hold_actions)
            || pending(&p.balance)
            || PixelSwitch::ALL.iter().any(|s| pending(p.switch(*s)))
    })
}

/// Whether a write to a Galaxy Buds setting waits for the device.
fn galaxy_pending(s: &DeviceSnapshot) -> bool {
    s.galaxy.as_ref().is_some_and(|g| {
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
            || pending(&g.low_latency)
            || g.more.switches.values().any(pending)
            || g.more.curve.as_ref().is_some_and(pending)
    })
}

/// Whether a write to a Nothing or CMF setting waits for the device.
fn nothing_pending(s: &DeviceSnapshot) -> bool {
    s.nothing.as_ref().is_some_and(|n| {
        pending(&n.noise_control)
            || pending(&n.personalized_anc)
            || pending(&n.eq_preset)
            || pending(&n.enhanced_bass)
            || pending(&n.low_latency)
            || pending(&n.power_off)
            || pending(&n.in_ear_detection)
            || pending(&n.spatial_audio)
            || pending(&n.multipoint)
            || pending(&n.custom_eq)
            || pending(&n.gestures)
    })
}

/// Whether another app holds the device's control channel.
pub(crate) fn busy(s: &DeviceSnapshot) -> bool {
    says(s, &ReadError::ControlChannelBusy)
}

/// Whether the device refused the connection to its control channel.
pub(crate) fn refused(s: &DeviceSnapshot) -> bool {
    says(s, &ReadError::ConnectionRefused)
}

fn says(s: &DeviceSnapshot, why: &ReadError) -> bool {
    let is_busy = |e: Option<&ReadError>| e == Some(why);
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

    /// An OPPO-family snapshot with every reading read, the gestures included.
    fn oppo_all_read() -> DeviceSnapshot {
        let mut s = all_read(connected(device(1, "Studio Cans")));
        s.oppo = Some(Box::new(dc_api::oppo::OppoReadings {
            noise_control: no(),
            eq_preset: no(),
            bass_level: no(),
            bass_tones: no(),
            bass_range: None,
            in_ear_detection: no(),
            game_mode: no(),
            dual_connection: no(),
            wind_noise: no(),
            vocal_enhancement: no(),
            spatial_audio: no(),
            high_res: no(),
            dynamic_bass: no(),
            auto_answer: no(),
            hearing_profile: no(),
            custom_eq: no(),
            custom_before: Vec::new(),
            hosts: no(),
            gestures: dc_api::oppo::OppoGestures::each(|_, _| {
                read(WriteState::Confirmed(dc_api::oppo::GestureAction::None))
            }),
            product_id: None,
            by_name: None,
            silent_link: false,
            noise_unread: Vec::new(),
            link_switches: Vec::new(),
            find: dc_api::FindSound::Quiet,
        }));
        s
    }

    fn no<T>() -> Reading<T> {
        Reading::Unsupported {
            reason: "x".to_owned(),
        }
    }

    fn waits_for<T>(requested: T, last_confirmed: T) -> Reading<WriteState<T>> {
        read(WriteState::Pending {
            requested,
            last_confirmed,
            since: Timestamp::from_millis(1),
        })
    }

    // our rule A5: a change is not over until the device confirms it, whichever setting it is, and a
    // status is complete only once every reading of the model has its answer.
    #[test]
    fn a_nothing_device_waits_for_its_curve_and_its_gestures() {
        use dc_api::nothing::{NothingChoices, NothingCurve, NothingReadings};
        let mut s = all_read(connected(device(1, "Studio Cans")));
        s.nothing = Some(Box::new(NothingReadings {
            model_id: no(),
            noise_control: no(),
            personalized_anc: no(),
            eq_preset: no(),
            enhanced_bass: no(),
            low_latency: no(),
            power_off: no(),
            power_off_standby: None,
            power_off_before: None,
            in_ear_detection: no(),
            spatial_audio: no(),
            multipoint: no(),
            custom_eq: no(),
            gestures: no(),
            paired_devices: no(),
            choices: NothingChoices::default(),
            turned_off: Vec::new(),
            read_only: Vec::new(),
        }));
        assert!(nothing_settled(&s) && !write_pending(&s));
        let with = |change: fn(&mut NothingReadings)| {
            let mut s = s.clone();
            change(s.nothing.as_mut().unwrap());
            s
        };
        let curve = |bass| NothingCurve {
            bass,
            mid: 0,
            treble: 0,
        };
        let mut writing = s.clone();
        writing.nothing.as_mut().unwrap().custom_eq = waits_for(curve(3), curve(0));
        assert!(write_pending(&writing), "custom equalizer");
        assert!(
            write_pending(&with(|n| n.gestures = waits_for(Vec::new(), Vec::new()))),
            "gestures"
        );
        let unread = || Reading::Error(ReadError::NotReadYet);
        let mut unanswered = s.clone();
        unanswered.nothing.as_mut().unwrap().custom_eq = unread();
        assert!(!nothing_settled(&unanswered), "custom equalizer");
        assert!(
            !nothing_settled(&with(|n| n.gestures = Reading::Error(ReadError::NotReadYet))),
            "gestures"
        );
        assert!(
            !nothing_settled(&with(
                |n| n.paired_devices = Reading::Error(ReadError::NotReadYet)
            )),
            "paired devices"
        );
    }

    #[test]
    fn a_sennheiser_anti_wind_change_is_waited_for() {
        use dc_api::sennheiser::{AntiWind, SennheiserReadings};
        let mut s = all_read(connected(device(1, "Studio Cans")));
        let mut readings = SennheiserReadings {
            noise_cancelling: no(),
            adaptive: no(),
            anti_wind: no(),
            transparency: no(),
            pause_in_transparency: no(),
            transparency_level: no(),
            on_head_detection: no(),
            smart_pause: no(),
            auto_answer: no(),
            comfort_call: no(),
            bass_boost: no(),
            auto_power_off: no(),
            sidetone: no(),
            sound_mode: no(),
            equalizer: no(),
            paired_devices: no(),
            touch_controls: no(),
            battery_protection: no(),
            low_latency: no(),
            immersive_audio: no(),
            head_tracking: no(),
            voice_prompts: no(),
            tap_sensitivity: no(),
            taps: std::collections::BTreeMap::default(),
            picks: std::collections::BTreeMap::default(),
            codec: Reading::Error(ReadError::NotConnected),
        };
        s.sennheiser = Some(Box::new(readings.clone()));
        assert!(!write_pending(&s));
        readings.anti_wind = waits_for(AntiWind::Max, AntiWind::Off);
        s.sennheiser = Some(Box::new(readings));
        assert!(write_pending(&s));
    }

    // The gesture table is the init's last read: status waits for it, and a gesture write counts
    // as one waiting for the device.
    #[test]
    fn an_oppo_device_waits_for_its_gestures() {
        use dc_api::oppo::GestureAction;
        let s = oppo_all_read();
        assert!(oppo_settled(&s) && !oppo_pending(&s));
        let mut unread = s.clone();
        unread.oppo.as_mut().unwrap().gestures.left.long_press =
            Reading::Error(ReadError::NotReadYet);
        assert!(!oppo_settled(&unread));
        // The dual connection list too.
        let mut unread = s.clone();
        unread.oppo.as_mut().unwrap().hosts = Reading::Error(ReadError::NotReadYet);
        assert!(!oppo_settled(&unread));
        let mut writing = s;
        let o = writing.oppo.as_mut().unwrap();
        let reading = &mut o.gestures.right.double_tap;
        if let Reading::Value { value, .. } = reading {
            *value = value
                .clone()
                .request(GestureAction::PlayPause, Timestamp::from_millis(2))
                .unwrap();
        }
        assert!(oppo_pending(&writing) && write_pending(&writing));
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
    fn a_device_not_identified_yet_is_settled_at_once() {
        // M3 review I3: its readings stay NotReadYet until the OS identifies it; waiting the
        // settle limit would only delay the "not identified yet" answer.
        let mut s = connected(device(3, "c"));
        s.model = None;
        s.identified = false;
        s.listening = Reading::Error(ReadError::NotReadYet);
        s.equalizer = Reading::Error(ReadError::NotReadYet);
        s.firmware = Reading::Error(ReadError::NotReadYet);
        assert!(settled(&s));
        assert!(settings_settled(&s));
    }

    // docs/soundcore-id-audit.md, "Models tried by their name": the answer is on its way, so `status` waits for it.
    #[test]
    fn a_device_that_is_being_asked_for_its_model_is_not_settled() {
        let mut s = connected(device(3, "c"));
        s.model = None;
        s.identified = false;
        s.link = LinkState::Connecting;
        assert!(!settled(&s));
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
        assert!(!settings_settled(&done), "touch settings not read yet");
        done.touch_functions = unsupported();
        assert!(!settings_settled(&done), "cycle not read yet");
        done.nc_cycle = unsupported();
        assert!(settings_settled(&done));
        // a device that is not connected has nothing to wait for
        assert!(settings_settled(&device(2, "b")));
    }
}
