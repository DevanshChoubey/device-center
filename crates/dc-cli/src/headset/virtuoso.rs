//! The three Virtuoso XT controls that require switching briefly into settings mode.

use dc_api::WriteOutcome;
use dc_api::headsets::{
    HeadsetSnapshot, HeadsetState, Headsets, VIRTUOSO_WARNING, VirtuosoSetting, VirtuosoState,
};

use super::{HeadsetChange, batteries};
use crate::corsair_wake::after_wake;
use crate::{Failure, NOT_CONFIRMED, USAGE, render, say};

pub(super) fn lines(s: &HeadsetSnapshot, xt: &VirtuosoState) -> Vec<(&'static str, String)> {
    let read_at = xt
        .read_at
        .filter(|_| s.state == HeadsetState::On && !xt.recovery_pending);
    let known = |value: Option<String>| match (value, read_at) {
        (Some(value), Some(at)) => format!("{value}  read {}", render::clock_time(at)),
        _ => "not confirmed".to_owned(),
    };
    let mut rows = batteries(s);
    rows.extend([
        (
            "Sidetone level",
            known(xt.sidetone.map(|v| format!("{v}%"))),
        ),
        (
            "Power-off timer",
            known(xt.power_off.map(|v| match v {
                0 => "never".to_owned(),
                1 => "after 1 minute".to_owned(),
                v => format!("after {v} minutes"),
            })),
        ),
        (
            "Light brightness",
            known(xt.brightness.map(|v| format!("{v}%"))),
        ),
    ]);
    rows
}

pub(super) fn describe(xt: &VirtuosoState) -> Result<(), Failure> {
    say(VIRTUOSO_WARNING)?;
    if xt.recovery_pending {
        say(
            "The headset may still be in settings mode. Run `dcx headset restore <headset>` to restore normal operation.",
        )?;
    }
    Ok(())
}

fn change_of(change: &HeadsetChange) -> Option<(VirtuosoSetting, u8)> {
    if let HeadsetChange::Sidetone { level } = change {
        return Some((VirtuosoSetting::Sidetone, *level));
    }
    if let HeadsetChange::PowerOff { minutes } = change {
        return Some((VirtuosoSetting::PowerOff, *minutes));
    }
    if let HeadsetChange::Brightness { level } = change {
        return Some((VirtuosoSetting::Brightness, *level));
    }
    None
}

pub(super) fn set(
    headsets: &Headsets,
    s: &HeadsetSnapshot,
    change: &HeadsetChange,
    allow_pop: bool,
) -> Result<u8, Failure> {
    let (setting, value) = change_of(change).ok_or_else(|| {
        Failure::new(
            USAGE,
            "The Corsair Virtuoso XT offers sidetone level, power-off timer and light brightness.",
        )
    })?;
    say(VIRTUOSO_WARNING)?;
    if !allow_pop {
        return Err(Failure::new(
            USAGE,
            "Take the Corsair Virtuoso XT off and pass `--allow-pop` before the setting name to proceed.",
        ));
    }
    match after_wake(|| {
        headsets
            .set_virtuoso(&s.peripheral.id, setting, value)
            .wait()
    })
    .map_err(|error| Failure::new(1, error.to_string()))?
    {
        WriteOutcome::Confirmed => {
            say("Confirmed")?;
            Ok(0)
        }
        WriteOutcome::NotConfirmed => {
            say("The headset did not confirm the requested value.")?;
            Ok(NOT_CONFIRMED)
        }
    }
}

pub(super) fn restore(headsets: &Headsets, s: &HeadsetSnapshot) -> Result<u8, Failure> {
    if headsets.virtuoso(&s.peripheral.id).is_none() {
        return Err(Failure::new(
            USAGE,
            "This recovery command is for the Corsair Virtuoso XT.",
        ));
    }
    after_wake(|| headsets.restore_virtuoso(&s.peripheral.id).wait())
        .map_err(|error| Failure::new(1, error.to_string()))?;
    say("Normal operation confirmed.")?;
    Ok(0)
}
