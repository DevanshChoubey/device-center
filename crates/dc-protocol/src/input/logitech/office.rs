//! The settings that mice and keyboards of offices have, with a receiver or by Bluetooth: how fast a turn frees the wheel,
//! the direction of both wheels, the pointer speed of those without resolutions, and what F1 to F12 do.
//!
//! As in the `dialog` module, a setting is offered only when the device has its feature and answered the question for it
//! in the form both sources describe; a change is written once, and asked for again. Sources:
//! `docs/input-id-audit.md`, "Settings".

use dc_core::ReadError;
use dc_core::input::{InputField, InputSetting, Limits, NEVER_FREED, Offer};

use super::dialog::{Talk, push};
use super::line::{Walk, first, word};
use super::stored::AFTER;
use super::wire::{
    FN_KEYS, FN_KEYS_2, FN_KEYS_HOSTS, HIRES_WHEEL, HOSTS_INFO, POINTER_SPEED, RELEASES,
    SMART_SHIFT, SMART_SHIFT_ENHANCED, SPEEDS, THIS_HOST, THUMB_WHEEL, WHEEL_FINE, WHEEL_REVERSED,
};
use crate::input::settings::Settings;

/// Why the direction of a wheel cannot be changed now.
pub(super) const TAKEN: &str =
    "another program has taken this wheel over, so its direction can only be read here";
/// Why the speed that frees a wheel cannot be changed.
pub(super) const NO_WAY_BACK: &str =
    "it is set to a speed that Device Center could not put back, so it can only be read here";
/// The usual pointer speed.
const USUAL: u32 = 256;
/// The pointer speeds that are offered, in percent: within [`SPEEDS`].
const PERCENT: (u16, u16, u16) = (20, 195, 1);

fn byte(params: &[u8], at: usize) -> u8 {
    params.get(at).copied().unwrap_or(0)
}

fn odd(what: &'static str, raw: u8) -> ReadError {
    ReadError::InvalidValue {
        what,
        raw: u32::from(raw),
    }
}

/// A pointer speed of the device in percent, to the nearest one.
fn percent(speed: u16) -> Option<u16> {
    let hundredfold = u32::from(speed).checked_mul(100)?.checked_add(USUAL / 2)?;
    u16::try_from(hundredfold.checked_div(USUAL)?).ok()
}

/// The pointer speed of the device for a percentage.
fn speed(percent: u16) -> Option<u16> {
    let parts = u32::from(percent).checked_mul(USUAL)?.checked_add(50)?;
    let speed = u16::try_from(parts.checked_div(100)?).ok()?;
    SPEEDS.contains(&speed).then_some(speed)
}

/// Whether F1 to F12 are those keys first. The device counts the other way: 1 is what is printed beside it.
fn keys_first(state: u8) -> Result<bool, ReadError> {
    match state {
        0 => Ok(true),
        1 => Ok(false),
        other => Err(odd("mode of the F keys", other)),
    }
}

fn offer(field: InputField, limits: Limits) -> Offer {
    Offer {
        field,
        limits,
        read_only: None,
        kept: true,
    }
}

impl Talk {
    /// Goes through these settings, as far as the answers reach.
    pub(super) fn office(&self, out: &mut Settings) -> Walk<()> {
        if self.wants(InputField::WheelRelease) {
            self.release(out)?;
        }
        if self.wants(InputField::ScrollReversed) {
            self.scroll(out)?;
        }
        if self.wants(InputField::ThumbWheelReversed) {
            self.thumb(out)?;
        }
        if self.wants(InputField::PointerSpeed) {
            self.pointer(out)?;
        }
        if self.wants(InputField::FnKeysFirst) {
            self.fn_keys(out)?;
        }
        Ok(())
    }

    fn release(&self, out: &mut Settings) -> Walk<()> {
        let (feature, get) = if self.line.has(SMART_SHIFT_ENHANCED)? {
            (SMART_SHIFT_ENHANCED, 1_u8)
        } else if self.line.has(SMART_SHIFT)? {
            (SMART_SHIFT, 0)
        } else {
            return Ok(());
        };
        // How it turns, then how fast a turn frees it. 0 is no speed: it means "as it is" in a change.
        let read = |p: &[u8]| {
            (1..=2)
                .contains(&first(p))
                .then(|| byte(p, 1))
                .filter(|v| *v != 0)
        };
        let Ok(Some(before)) = self.line.call(feature, get, vec![0; 3])?.map(|p| read(&p)) else {
            return Ok(());
        };
        let speeds: Vec<u16> = RELEASES.chain([NEVER_FREED]).map(u16::from).collect();
        let back = speeds.contains(&u16::from(before));
        let offer = Offer {
            read_only: (!back).then(|| NO_WAY_BACK.to_owned()),
            ..offer(InputField::WheelRelease, Limits::Choices(speeds))
        };
        let mut value = Ok(before);
        if let Some(InputSetting::WheelRelease(speed)) = self.wanted_of(&offer) {
            let _ = self
                .line
                .call(feature, get.saturating_add(1), vec![0, *speed, 0])?;
            let now = self.line.call_in(AFTER, feature, get, vec![0; 3])?;
            value = now.and_then(|p| read(&p).ok_or(ReadError::NotReported));
        }
        push(out, offer, value.map(InputSetting::WheelRelease));
        Ok(())
    }

    fn scroll(&self, out: &mut Settings) -> Walk<()> {
        if !self.line.has(HIRES_WHEEL)? {
            return Ok(());
        }
        // How finely it counts, then what it can: bit 3, turn the direction round.
        let Ok(can) = self.line.call(HIRES_WHEEL, 0, vec![0; 3])? else {
            return Ok(());
        };
        if byte(&can, 1) & 8 == 0 {
            return Ok(());
        }
        let Ok(before) = self.line.call(HIRES_WHEEL, 1, vec![0; 3])? else {
            return Ok(());
        };
        let mode = first(&before);
        // The sources write what else is there differently, so nothing else may be there.
        let plain = mode & !(WHEEL_REVERSED | WHEEL_FINE) == 0 && word(&before, 1) == 0;
        let offer = Offer {
            read_only: (!plain).then(|| TAKEN.to_owned()),
            // The kernel's driver sets the usual direction whenever the device connects (Linux 204d9a62,
            // `hid-logitech-hidpp.c` L3915-L3921).
            kept: false,
            ..offer(InputField::ScrollReversed, Limits::Fixed)
        };
        let mut value = Ok(mode & WHEEL_REVERSED != 0);
        if let Some(InputSetting::ScrollReversed(reversed)) = self.wanted_of(&offer) {
            let turned = if *reversed { WHEEL_REVERSED } else { 0 };
            let mode = mode & WHEEL_FINE | turned;
            let _ = self.line.call(HIRES_WHEEL, 2, vec![mode, 0, 0])?;
            let now = self.line.call_in(AFTER, HIRES_WHEEL, 1, vec![0; 3])?;
            value = now.map(|p| first(&p) & WHEEL_REVERSED != 0);
        }
        push(out, offer, value.map(InputSetting::ScrollReversed));
        Ok(())
    }

    fn thumb(&self, out: &mut Settings) -> Walk<()> {
        if !self.line.has(THUMB_WHEEL)? {
            return Ok(());
        }
        // Whether a program gets its turns; then bit 0, the direction. The other bits say whether a thumb is on it.
        let Ok(before) = self.line.call(THUMB_WHEEL, 1, vec![0; 3])? else {
            return Ok(());
        };
        let offer = Offer {
            read_only: (first(&before) != 0).then(|| TAKEN.to_owned()),
            ..offer(InputField::ThumbWheelReversed, Limits::Fixed)
        };
        let mut value = Ok(byte(&before, 1) & 1 != 0);
        if let Some(InputSetting::ThumbWheelReversed(reversed)) = self.wanted_of(&offer) {
            let params = vec![0, u8::from(*reversed), 0];
            let _ = self.line.call(THUMB_WHEEL, 2, params)?;
            let now = self.line.call_in(AFTER, THUMB_WHEEL, 1, vec![0; 3])?;
            value = now.map(|p| byte(&p, 1) & 1 != 0);
        }
        push(out, offer, value.map(InputSetting::ThumbWheelReversed));
        Ok(())
    }

    fn pointer(&self, out: &mut Settings) -> Walk<()> {
        if !self.line.has(POINTER_SPEED)? {
            return Ok(());
        }
        let read = |p: &[u8]| Some(word(p, 0)).filter(|v| *v != 0).and_then(percent);
        let before = self.line.call(POINTER_SPEED, 0, vec![0; 3])?;
        let Ok(Some(before)) = before.map(|p| read(&p)) else {
            return Ok(());
        };
        let (min, max, step) = PERCENT;
        let offer = offer(InputField::PointerSpeed, Limits::Range { min, max, step });
        let mut value = Ok(before);
        if let Some(InputSetting::PointerSpeed(wanted)) = self.wanted_of(&offer)
            && let Some(speed) = speed(*wanted)
        {
            let [high, low] = speed.to_be_bytes();
            let _ = self.line.call(POINTER_SPEED, 1, vec![high, low, 0])?;
            let now = self.line.call_in(AFTER, POINTER_SPEED, 0, vec![0; 3])?;
            value = now.and_then(|p| read(&p).ok_or(ReadError::NotReported));
        }
        push(out, offer, value.map(InputSetting::PointerSpeed));
        Ok(())
    }

    /// The computer the keyboard is with, by its number. The number for "this one" can be read with but is ignored in a
    /// change by an MX Keys S (`OpenLogi` 7e4aa67d, `write/fn_lock.rs` L13-L22, on Solaar issue 2280), so it is used only where the keyboard cannot say the real one.
    fn host(&self) -> Walk<Option<u8>> {
        match self.line.index(HOSTS_INFO)? {
            Ok(Some(_)) => {
                let info = self.line.call(HOSTS_INFO, 0, vec![0; 3])?;
                // What it can, two bytes; how many; which one now.
                Ok(info
                    .ok()
                    .map(|p| (byte(&p, 2), byte(&p, 3)))
                    .and_then(|(all, now)| (now < all && now <= 3).then_some(now)))
            }
            Ok(None) => Ok(Some(THIS_HOST)),
            Err(_) => Ok(None),
        }
    }

    fn fn_keys(&self, out: &mut Settings) -> Walk<()> {
        // The host in front, where there is one, and where the state is in an answer.
        let (feature, host) = if self.line.has(FN_KEYS_HOSTS)? {
            let Some(host) = self.host()? else {
                return Ok(());
            };
            (FN_KEYS_HOSTS, Some(host))
        } else if self.line.has(FN_KEYS_2)? {
            (FN_KEYS_2, None)
        } else if self.line.has(FN_KEYS)? {
            (FN_KEYS, None)
        } else {
            return Ok(());
        };
        // Asked for this computer, it says which one that is: it must be the one a change goes to.
        let read = |p: &[u8]| match host {
            Some(host) if host != THIS_HOST && first(p) != host => Err(ReadError::NotReported),
            Some(_) => keys_first(byte(p, 1)),
            None => keys_first(first(p)),
        };
        let ask = vec![host.map_or(0, |_| THIS_HOST), 0, 0];
        let Ok(Ok(before)) = self.line.call(feature, 0, ask.clone())?.map(|p| read(&p)) else {
            return Ok(());
        };
        let offer = offer(InputField::FnKeysFirst, Limits::Fixed);
        let mut value = Ok(before);
        if let Some(InputSetting::FnKeysFirst(wanted)) = self.wanted_of(&offer) {
            let state = u8::from(!*wanted);
            let params = match host {
                Some(host) => vec![host, state, 0],
                None => vec![state, 0, 0],
            };
            let _ = self.line.call(feature, 1, params)?;
            let now = self.line.call_in(AFTER, feature, 0, ask)?;
            value = now.and_then(|p| read(&p));
        }
        push(out, offer, value.map(InputSetting::FnKeysFirst));
        Ok(())
    }
}

#[cfg(test)]
mod tests;
