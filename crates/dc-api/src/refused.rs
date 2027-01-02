//! A refused open, shown in a snapshot of any brand.
//!
//! When the OS refuses to open a device's control channel (`Unsupported`, `PermissionDenied`),
//! nothing can be read until the refusal is cleared. A brand's own fill for an unreadable device
//! (its `*_unreadable`) already says which readings the model lacks (`Unsupported` with that
//! model's reason) and marks every other reading as an error. [`errors_to_refusal`] then turns
//! each such error into `Unsupported` with the refusal's text, so the user sees why and what to
//! do (rule A1), and never a retryable "not connected".
//!
//! Every struct is taken apart field by field, without `..`, so a reading added to the snapshot
//! or to a brand's readings fails to compile here until it is handled.

use dc_core::{PartReading, Reading};

use crate::DeviceSnapshot;
use crate::airpods::AirpodsReadings;
use crate::bose_snapshot::BoseReadings;
use crate::cambridge::CambridgeReadings;
use crate::edifier::EdifierReadings;
use crate::galaxy_snapshot::GalaxyReadings;
use crate::gfps_snapshot::GfpsReadings;
use crate::huawei::{HonorReadings, HuaweiReadings};
use crate::jabra::JabraReadings;
use crate::jbl::JblReadings;
use crate::nothing::NothingReadings;
use crate::oppo::OppoReadings;
use crate::pixel_snapshot::PixelReadings;
use crate::sennheiser::SennheiserReadings;
use crate::soundcore::{FlagReading, GestureReading, SoundcoreReadings};
use crate::vivo::VivoReadings;
use crate::xiaomi::XiaomiReadings;

/// Every reading of `s` that is an error becomes `Unsupported` with `reason`. Values and
/// readings already `Unsupported` (what the model lacks) are kept.
#[expect(
    clippy::too_many_lines,
    reason = "one exhaustive destructuring of the snapshot; splitting it would list every field twice"
)]
pub(crate) fn errors_to_refusal(s: &mut DeviceSnapshot, reason: &str) {
    let DeviceSnapshot {
        id: _,
        name: _,
        model: _,
        identified: _,
        listed_by: _,
        listed_unnamed: _,
        touch_choices: _,
        class: _,
        brand: _,
        listening_modes: _,
        link: _,
        silence: _,
        awaiting_first_read: _,
        parts: _,
        battery,
        listening,
        equalizer,
        ten_band_equalizer,
        firmware,
        speak_to_chat,
        speak_to_chat_config,
        dsee,
        pause_when_taken_off,
        auto_power_off,
        voice_notifications,
        paired_hosts,
        touch_functions,
        nc_cycle,
        listed,
        galaxy,
        pixel,
        nothing,
        soundcore,
        bose,
        gfps,
        oppo,
        cambridge,
        xiaomi,
        sennheiser,
        airpods,
        edifier,
        vivo,
        earbuds,
        jbl,
        huawei,
        jabra,
        settings: _,
        find_answers: _,
    } = s;
    parts(battery, reason);
    one(listening, reason);
    one(equalizer, reason);
    if let Some(reading) = ten_band_equalizer {
        one(reading, reason);
    }
    one(firmware, reason);
    one(speak_to_chat, reason);
    one(speak_to_chat_config, reason);
    one(dsee, reason);
    one(pause_when_taken_off, reason);
    one(auto_power_off, reason);
    one(voice_notifications, reason);
    one(paired_hosts, reason);
    one(touch_functions, reason);
    one(nc_cycle, reason);
    for reading in listed.values_mut() {
        one(reading, reason);
    }
    if let Some(r) = galaxy {
        galaxy_readings(r, reason);
    }
    if let Some(r) = pixel {
        pixel_readings(r, reason);
    }
    if let Some(r) = nothing {
        nothing_readings(r, reason);
    }
    if let Some(r) = soundcore {
        soundcore_readings(r, reason);
    }
    if let Some(r) = bose {
        bose_readings(r, reason);
    }
    if let Some(r) = gfps {
        gfps_readings(r, reason);
    }
    if let Some(r) = oppo {
        oppo_readings(r, reason);
    }
    if let Some(r) = cambridge {
        cambridge_readings(r, reason);
    }
    if let Some(r) = xiaomi {
        xiaomi_readings(r, reason);
    }
    if let Some(r) = sennheiser {
        sennheiser_readings(r, reason);
    }
    if let Some(r) = airpods {
        airpods_readings(r, reason);
    }
    if let Some(r) = edifier {
        edifier_readings(r, reason);
    }
    if let Some(r) = vivo {
        vivo_readings(r, reason);
    }
    if let Some(r) = earbuds {
        for setting in &mut r.settings {
            one(&mut setting.reading, reason);
        }
    }
    if let Some(r) = jbl {
        jbl_readings(r, reason);
    }
    if let Some(r) = huawei {
        huawei_readings(r, reason);
    }
    if let Some(r) = jabra {
        jabra_readings(r, reason);
    }
}

/// An error becomes `Unsupported` with `reason`; anything else is kept.
fn one<T>(reading: &mut Reading<T>, reason: &str) {
    match reading {
        Reading::Error(_) => {
            *reading = Reading::Unsupported {
                reason: reason.to_owned(),
            };
        }
        Reading::Value { .. } | Reading::Unsupported { .. } => {}
    }
}

fn parts<T>(readings: &mut [PartReading<T>], reason: &str) {
    for PartReading { part: _, reading } in readings {
        one(reading, reason);
    }
}

fn galaxy_readings(r: &mut GalaxyReadings, reason: &str) {
    let GalaxyReadings {
        wear,
        noise_control,
        ambient_level,
        anc_level,
        noise_cycle,
        detect_conversations,
        conversation_timeout,
        eq,
        stereo_balance,
        touch_lock,
        touch_and_hold,
        sidetone,
        one_earbud,
        outside_double_tap,
        ambient_custom,
        low_latency,
        more,
        find: _,
    } = r;
    parts(wear, reason);
    one(noise_control, reason);
    one(ambient_level, reason);
    one(anc_level, reason);
    one(noise_cycle, reason);
    one(detect_conversations, reason);
    one(conversation_timeout, reason);
    one(eq, reason);
    one(stereo_balance, reason);
    one(touch_lock, reason);
    one(touch_and_hold, reason);
    one(sidetone, reason);
    one(one_earbud, reason);
    one(outside_double_tap, reason);
    one(ambient_custom, reason);
    one(low_latency, reason);
    for reading in more.switches.values_mut() {
        one(reading, reason);
    }
    if let Some(curve) = more.curve.as_mut() {
        one(curve, reason);
    }
}

fn pixel_readings(r: &mut PixelReadings, reason: &str) {
    let PixelReadings {
        noise_control,
        noise_modes,
        volume_eq,
        eq,
        eq_preset,
        last_saved_eq,
        hold_modes,
        hold_actions,
        balance,
        in_ear_detection,
        touch_controls,
        multipoint,
        mono,
        volume_notifications,
        conversation_detection,
        case_alerts,
        case_return_sound,
        head_gestures,
    } = r;
    one(noise_control, reason);
    one(noise_modes, reason);
    one(volume_eq, reason);
    one(eq, reason);
    one(eq_preset, reason);
    one(last_saved_eq, reason);
    one(hold_modes, reason);
    one(hold_actions, reason);
    one(balance, reason);
    for switch in [
        in_ear_detection,
        touch_controls,
        multipoint,
        mono,
        volume_notifications,
        conversation_detection,
        case_alerts,
        case_return_sound,
        head_gestures,
    ] {
        one(switch, reason);
    }
}

fn nothing_readings(r: &mut NothingReadings, reason: &str) {
    let NothingReadings {
        model_id,
        noise_control,
        personalized_anc,
        eq_preset,
        enhanced_bass,
        low_latency,
        power_off,
        power_off_standby: _,
        power_off_before: _,
        in_ear_detection,
        spatial_audio,
        multipoint,
        custom_eq,
        gestures,
        paired_devices,
        choices: _,
        turned_off: _,
        read_only: _,
    } = r;
    one(model_id, reason);
    one(noise_control, reason);
    one(personalized_anc, reason);
    one(eq_preset, reason);
    one(enhanced_bass, reason);
    one(low_latency, reason);
    one(power_off, reason);
    one(in_ear_detection, reason);
    one(spatial_audio, reason);
    one(multipoint, reason);
    one(custom_eq, reason);
    one(gestures, reason);
    one(paired_devices, reason);
}

fn soundcore_readings(r: &mut SoundcoreReadings, reason: &str) {
    let SoundcoreReadings {
        ambient,
        nc_mode,
        manual_level,
        manual_level_max: _,
        adaptive_level,
        transparency,
        transport,
        wind_noise,
        environment_detection,
        equalizer,
        gestures,
        cycle,
        flags,
        auto_power_off,
        immersive,
        volume_limit,
        ldac,
        multipoint,
        hosts,
        reported_off: _,
    } = r;
    one(ambient, reason);
    one(nc_mode, reason);
    one(manual_level, reason);
    one(adaptive_level, reason);
    one(transparency, reason);
    one(transport, reason);
    one(wind_noise, reason);
    one(environment_detection, reason);
    one(equalizer, reason);
    for GestureReading { button: _, reading } in gestures {
        one(reading, reason);
    }
    one(immersive, reason);
    one(cycle, reason);
    for FlagReading { flag: _, reading } in flags {
        one(reading, reason);
    }
    one(auto_power_off, reason);
    one(volume_limit, reason);
    one(ldac, reason);
    one(multipoint, reason);
    one(hosts, reason);
}

fn bose_readings(r: &mut BoseReadings, reason: &str) {
    let BoseReadings {
        in_ear,
        anr,
        noise_cancelling,
        audio_mode,
        eq,
        spatial,
        multipoint,
        auto_answer,
        auto_pause,
        auto_transparency,
        sidetone,
        voice_prompts,
        auto_power_off,
        own,
        shortcuts,
    } = r;
    parts(in_ear, reason);
    one(anr, reason);
    one(noise_cancelling, reason);
    one(audio_mode, reason);
    one(eq, reason);
    one(spatial, reason);
    one(multipoint, reason);
    one(auto_answer, reason);
    one(auto_pause, reason);
    one(auto_transparency, reason);
    one(sidetone, reason);
    one(voice_prompts, reason);
    one(auto_power_off, reason);
    for reading in own.values_mut() {
        one(reading, reason);
    }
    for shortcut in shortcuts {
        one(&mut shortcut.action, reason);
    }
}

fn gfps_readings(r: &mut GfpsReadings, reason: &str) {
    let GfpsReadings {
        noise_control,
        noise_modes,
        noise_modes_now,
        model_id,
    } = r;
    one(noise_control, reason);
    one(noise_modes, reason);
    one(noise_modes_now, reason);
    one(model_id, reason);
}

fn oppo_readings(r: &mut OppoReadings, reason: &str) {
    let OppoReadings {
        noise_control,
        eq_preset,
        bass_level,
        bass_tones,
        bass_range,
        in_ear_detection,
        game_mode,
        dual_connection,
        wind_noise,
        vocal_enhancement,
        spatial_audio,
        high_res,
        dynamic_bass,
        auto_answer,
        hearing_profile,
        custom_eq,
        // Not a reading: what is kept on this computer.
        custom_before: _,
        hosts,
        gestures,
        // Not a reading: what was sent to the earbuds, which the channel's state does not change.
        find: _,
        product_id: _,
        by_name: _,
        silent_link: _,
        noise_unread,
        link_switches,
    } = r;
    noise_unread.clear();
    link_switches.clear();
    one(hearing_profile, reason);
    one(custom_eq, reason);
    one(hosts, reason);
    one(noise_control, reason);
    one(eq_preset, reason);
    one(bass_level, reason);
    one(bass_tones, reason);
    *bass_range = None;
    one(in_ear_detection, reason);
    one(game_mode, reason);
    one(dual_connection, reason);
    one(wind_noise, reason);
    one(vocal_enhancement, reason);
    one(spatial_audio, reason);
    one(high_res, reason);
    one(dynamic_bass, reason);
    one(auto_answer, reason);
    gestures.each_mut(|_, _, reading| one(reading, reason));
}

fn cambridge_readings(r: &mut CambridgeReadings, reason: &str) {
    let CambridgeReadings {
        noise_control,
        mono,
        ambient_mode,
        game_mode,
        wear_detect,
        sleep_mode,
        loudness,
        side_tone,
        auto_power_off,
    } = r;
    one(noise_control, reason);
    one(mono, reason);
    one(ambient_mode, reason);
    one(game_mode, reason);
    one(wear_detect, reason);
    one(sleep_mode, reason);
    one(loudness, reason);
    one(side_tone, reason);
    one(auto_power_off, reason);
}

fn xiaomi_readings(r: &mut XiaomiReadings, reason: &str) {
    let XiaomiReadings {
        noise_control,
        noise_level,
        auto_noise,
        auto_answer,
        eq_preset,
        low_latency,
        gestures,
    } = r;
    one(noise_level, reason);
    one(auto_noise, reason);
    one(auto_answer, reason);
    one(noise_control, reason);
    one(eq_preset, reason);
    one(low_latency, reason);
    one(gestures, reason);
}

fn sennheiser_readings(r: &mut SennheiserReadings, reason: &str) {
    let SennheiserReadings {
        noise_cancelling,
        adaptive,
        anti_wind,
        transparency,
        pause_in_transparency,
        transparency_level,
        on_head_detection,
        smart_pause,
        auto_answer,
        comfort_call,
        bass_boost,
        auto_power_off,
        sidetone,
        sound_mode,
        equalizer,
        paired_devices,
        touch_controls,
        battery_protection,
        low_latency,
        immersive_audio,
        head_tracking,
        voice_prompts,
        tap_sensitivity,
        codec,
        taps,
        picks,
    } = r;
    for tap in taps.values_mut() {
        one(tap, reason);
    }
    for reading in picks.values_mut() {
        one(reading, reason);
    }
    one(touch_controls, reason);
    one(battery_protection, reason);
    one(low_latency, reason);
    one(immersive_audio, reason);
    one(head_tracking, reason);
    one(voice_prompts, reason);
    one(tap_sensitivity, reason);
    one(codec, reason);
    one(noise_cancelling, reason);
    one(adaptive, reason);
    one(anti_wind, reason);
    one(transparency, reason);
    one(pause_in_transparency, reason);
    one(transparency_level, reason);
    one(on_head_detection, reason);
    one(smart_pause, reason);
    one(auto_answer, reason);
    one(comfort_call, reason);
    one(bass_boost, reason);
    one(auto_power_off, reason);
    one(sidetone, reason);
    one(sound_mode, reason);
    one(equalizer, reason);
    one(paired_devices, reason);
}

fn airpods_readings(r: &mut AirpodsReadings, reason: &str) {
    let AirpodsReadings {
        noise_control,
        conversational_awareness,
        ear_detection,
        personalized_volume,
        volume_swipe,
        volume_swipe_length,
        one_bud_noise_cancelling,
        press_speed,
        press_and_hold: _,
        ear_detection_switch: _,
        sent: _,
        link: _,
    } = r;
    one(one_bud_noise_cancelling, reason);
    one(press_speed, reason);
    one(personalized_volume, reason);
    one(volume_swipe, reason);
    one(volume_swipe_length, reason);
    one(noise_control, reason);
    one(conversational_awareness, reason);
    one(ear_detection, reason);
}

fn edifier_readings(r: &mut EdifierReadings, reason: &str) {
    let EdifierReadings {
        noise_control,
        sound_mode,
        equalizer,
        ldac,
        noise_modes: _,
        sound_modes: _,
        eq_presets: _,
        touch,
        power_off,
        power_off_choices: _,
        power_off_before: _,
    } = r;
    one(noise_control, reason);
    one(sound_mode, reason);
    one(equalizer, reason);
    one(ldac, reason);
    one(power_off, reason);
    for t in touch {
        one(&mut t.reading, reason);
    }
}

fn vivo_readings(r: &mut VivoReadings, reason: &str) {
    let VivoReadings {
        noise_control,
        noise_level,
        transparency,
        equalizer,
        game_mode,
        wear_detection,
        places,
    } = r;
    one(noise_control, reason);
    one(noise_level, reason);
    one(transparency, reason);
    one(equalizer, reason);
    one(game_mode, reason);
    one(wear_detection, reason);
    one(places, reason);
}

fn jbl_readings(r: &mut JblReadings, reason: &str) {
    let JblReadings {
        noise_control,
        noise_cancelling_level,
        equalizer,
        spatial_sound,
        low_volume_equalizer,
        voice_prompts,
        voice_aware,
        balance,
        power_off,
        adaptive_noise_cancelling,
        auto_compensation,
        auto_play,
        left_touch,
        right_touch,
        link_refused: _,
    } = r;
    one(noise_control, reason);
    one(noise_cancelling_level, reason);
    one(equalizer, reason);
    one(spatial_sound, reason);
    one(low_volume_equalizer, reason);
    one(voice_prompts, reason);
    one(voice_aware, reason);
    one(balance, reason);
    one(power_off, reason);
    one(adaptive_noise_cancelling, reason);
    one(auto_compensation, reason);
    one(auto_play, reason);
    one(left_touch, reason);
    one(right_touch, reason);
}

fn huawei_readings(r: &mut HuaweiReadings, reason: &str) {
    let HuaweiReadings {
        noise_control,
        cancelling_level,
        in_ear,
        wear_detection,
        low_latency,
        touch_controls,
        eq_preset,
        eq_offered: _,
        honor:
            HonorReadings {
                ai_awareness,
                awareness_time,
                double_tap_left,
                double_tap_right,
                taps_offered: _,
                hold,
                hold_modes,
            },
        gestures,
    } = r;
    for gesture in gestures {
        one(&mut gesture.reading, reason);
    }
    one(noise_control, reason);
    one(cancelling_level, reason);
    parts(in_ear, reason);
    one(wear_detection, reason);
    one(low_latency, reason);
    one(touch_controls, reason);
    one(eq_preset, reason);
    one(ai_awareness, reason);
    one(awareness_time, reason);
    one(double_tap_left, reason);
    one(double_tap_right, reason);
    one(hold, reason);
    one(hold_modes, reason);
}

fn jabra_readings(r: &mut JabraReadings, reason: &str) {
    let JabraReadings {
        noise_mode,
        hear_through_level,
        equalizer,
        equalizer_bands: _,
        in_ear_detection,
        auto_pause,
        reduce_wind,
        extras,
    } = r;
    one(noise_mode, reason);
    one(hear_through_level, reason);
    one(equalizer, reason);
    one(in_ear_detection, reason);
    one(auto_pause, reason);
    one(reduce_wind, reason);
    for reading in extras.values_mut() {
        one(reading, reason);
    }
}
