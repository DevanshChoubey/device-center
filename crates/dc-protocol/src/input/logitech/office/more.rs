//! What else an office keyboard and an MX Master 4 have: keys that are switched off, the system the keys are for, how long the light stays on,
//! how strongly the mouse shakes, and how the crown of a Craft turns. Sources: Logitech's papers, and for the shaking `docs/input-id-audit.md`, "Settings".

use dc_core::ReadError;
use dc_core::input::{
    InputField, InputSetting, KeyLight, KeySystems, Limits, LitWhile, LockKey, Offer,
};

use super::{Lit, SWITCHED_OFF, byte, offer};
use crate::input::logitech::dialog::{Talk, push};
use crate::input::logitech::line::{Walk, first, word};
use crate::input::logitech::stored::AFTER;
use crate::input::logitech::wire::{
    BACKLIGHT, CROWN, DISABLE_KEYS, DISABLED, HAPTICS, LAST_HOST, MULTI_PLATFORM, SHAKES, SHAKING,
    WAYS,
};
use crate::input::settings::Settings;

/// Why the times of the light cannot be changed now: all of it would go back with them, and no program can ask for this.
pub(in crate::input::logitech) const BY_HAND: &str = "the light was set with the keyboard's own keys, and that could not go back. Choose \"Automatic\" or a level first";
/// The strengths that the maker's app has: off, subtle, low, medium, high.
const STRENGTHS: [u16; 5] = [0, 25, 45, 60, 100];
/// The times that can be chosen, in seconds, beside the usual one of the keyboard and the one it has.
const TIMES: [u16; 9] = [5, 10, 30, 60, 180, 300, 600, 1800, 7200];
/// The unit of the times, in seconds.
const UNIT: u16 = 5;
/// A program can choose the system.
const CAN_CHOOSE: u8 = 2;

/// The bit of a key that can be switched off.
const fn bit(key: LockKey) -> u8 {
    match key {
        LockKey::CapsLock => 1,
        LockKey::NumLock => 2,
        LockKey::ScrollLock => 4,
        LockKey::Insert => 8,
        LockKey::Windows => 16,
    }
}

/// Where the time is among the three.
const fn place(state: LitWhile) -> usize {
    match state {
        LitWhile::HandsAway => 0,
        LitWhile::HandsNear => 1,
        LitWhile::Charging => 2,
    }
}

fn seconds(times: &[u8], state: LitWhile) -> Option<u16> {
    let units = times.as_chunks::<2>().0.get(place(state))?;
    u16::from_le_bytes(*units).checked_mul(UNIT)
}

impl Lit {
    /// The parameters that change one time and leave the rest. `None` when the rest could not go back.
    fn lasting(self, state: LitWhile, seconds: u16) -> Option<Vec<u8>> {
        let mut new = self;
        let units = seconds.checked_div(UNIT)?.to_le_bytes();
        *new.times.as_chunks_mut::<2>().0.get_mut(place(state))? = units;
        // The mode is the same, so nothing but the time differs.
        new.changed(self.value(self.level)?)
    }

    fn times_are_fixed(self) -> Option<&'static str> {
        match self.value(self.level) {
            Some(KeyLight::Automatic | KeyLight::Level(_)) => None,
            Some(KeyLight::SwitchedOff) => Some(SWITCHED_OFF),
            Some(KeyLight::ByHand(_)) | None => Some(BY_HAND),
        }
    }
}

impl Talk {
    /// Goes through these settings, as far as the answers reach.
    pub(super) fn office_more(&self, out: &mut Settings) -> Walk<()> {
        if LitWhile::ALL
            .iter()
            .any(|s| self.wants(InputField::LitFor(*s)))
        {
            self.lit_for(out)?;
        }
        if LockKey::ALL
            .iter()
            .any(|k| self.wants(InputField::KeyOff(*k)))
        {
            self.keys_off(out)?;
        }
        if self.wants(InputField::KeySystem) {
            self.key_system(out)?;
        }
        if self.wants(InputField::Haptics) {
            self.haptics(out)?;
        }
        if self.wants(InputField::CrownSmooth) {
            self.crown(out)?;
        }
        Ok(())
    }

    fn lit_for(&self, out: &mut Settings) -> Walk<()> {
        if !self.line.has(BACKLIGHT)? {
            return Ok(());
        }
        let now = self.line.call(BACKLIGHT, 0, vec![0; 3])?;
        // One without a mode does not make sense.
        let of = |p: Vec<u8>| Lit::of(&p).filter(|l| l.value(l.level).is_some());
        let Ok(Some(before)) = now.map(of) else {
            return Ok(());
        };
        // After its levels and what it shows: the usual times.
        let Ok(usual) = self.line.call(BACKLIGHT, 2, vec![0; 3])? else {
            return Ok(());
        };
        let usual = usual.get(4..10).unwrap_or_default();
        for state in LitWhile::ALL {
            let field = InputField::LitFor(state);
            let Some(has) = seconds(&before.times, state).filter(|_| self.wants(field)) else {
                continue;
            };
            let known = seconds(usual, state).filter(|s| (UNIT..=7200).contains(s));
            let mut choices: Vec<u16> = TIMES.into_iter().chain([has]).chain(known).collect();
            choices.sort_unstable();
            choices.dedup();
            let offer = Offer {
                read_only: before.times_are_fixed().map(str::to_owned),
                ..offer(field, Limits::Choices(choices))
            };
            let mut value = Ok(has);
            if let Some(InputSetting::LitFor(_, wanted)) = self.wanted_of(&offer)
                && let Some(params) = before.lasting(state, *wanted)
            {
                let _ = self.line.call(BACKLIGHT, 1, params)?;
                let now = self.line.call_in(AFTER, BACKLIGHT, 0, vec![0; 3])?;
                value = now.and_then(|p| {
                    let now = Lit::of(&p).and_then(|l| seconds(&l.times, state));
                    now.ok_or(ReadError::NotReported)
                });
            }
            push(out, offer, value.map(|s| InputSetting::LitFor(state, s)));
        }
        Ok(())
    }

    fn keys_off(&self, out: &mut Settings) -> Walk<()> {
        if !self.line.has(DISABLE_KEYS)? {
            return Ok(());
        }
        let Ok(can) = self.line.call(DISABLE_KEYS, 0, vec![0; 3])? else {
            return Ok(());
        };
        let Ok(before) = self.line.call(DISABLE_KEYS, 1, vec![0; 3])? else {
            return Ok(());
        };
        let (can, before) = (first(&can), first(&before));
        // All of them are written together, so every one that is off must be one that can go back.
        if can & !DISABLED != 0 || before & !can != 0 {
            return Ok(());
        }
        for key in LockKey::ALL {
            let field = InputField::KeyOff(key);
            if can & bit(key) == 0 || !self.wants(field) {
                continue;
            }
            let offer = Offer {
                // Seen on a K400 Plus; the paper does not say that they are stored.
                kept: false,
                ..offer(field, Limits::Fixed)
            };
            let mut value = Ok(before & bit(key) != 0);
            if let Some(InputSetting::KeyOff(_, off)) = self.wanted_of(&offer) {
                let new = before & !bit(key) | if *off { bit(key) } else { 0 };
                let _ = self.line.call(DISABLE_KEYS, 2, vec![new, 0, 0])?;
                let now = self.line.call_in(AFTER, DISABLE_KEYS, 1, vec![0; 3])?;
                value = now.map(|p| first(&p) & bit(key) != 0);
            }
            push(out, offer, value.map(|off| InputSetting::KeyOff(key, off)));
        }
        Ok(())
    }

    /// The systems that each way of the keys is for; `None` when that is not clear.
    fn ways(&self, ways: u8, parts: u8) -> Walk<Option<Vec<u16>>> {
        let mut all = vec![0_u16; usize::from(ways)];
        for part in 0..parts {
            let Ok(p) = self.line.call(MULTI_PLATFORM, 1, vec![part, 0, 0])? else {
                return Ok(None);
            };
            // Which way it belongs to, its own number, the systems, and which versions of them.
            let Some(way) = all.get_mut(usize::from(first(&p))) else {
                return Ok(None);
            };
            if byte(&p, 1) != part || !KeySystems(word(&p, 2)).is_known() {
                return Ok(None);
            }
            *way |= word(&p, 2);
        }
        let mut once = all.clone();
        once.sort_unstable();
        once.dedup();
        Ok((once.len() == all.len() && !once.contains(&0)).then_some(all))
    }

    fn key_system(&self, out: &mut Settings) -> Walk<()> {
        if !self.line.has(MULTI_PLATFORM)? {
            return Ok(());
        }
        let Ok(info) = self.line.call(MULTI_PLATFORM, 0, vec![0; 3])? else {
            return Ok(());
        };
        let Some(&[can, _, count, parts, hosts, host, now]) = info.first_chunk() else {
            return Ok(());
        };
        let sound = (1..=WAYS).contains(&count) && parts <= WAYS && host < hosts && now < count;
        if can & CAN_CHOOSE == 0 || !sound || host > LAST_HOST {
            return Ok(());
        }
        let Some(ways) = self.ways(count, parts)? else {
            return Ok(());
        };
        let of = |way: u8| {
            let systems = ways.get(usize::from(way)).copied();
            systems.map(KeySystems).ok_or(ReadError::NotReported)
        };
        let offer = offer(InputField::KeySystem, Limits::Choices(ways.clone()));
        let mut value = of(now);
        if let Some(InputSetting::KeySystem(KeySystems(wanted))) = self.wanted_of(&offer)
            && let Some((way, _)) = (0_u8..).zip(&ways).find(|(_, s)| *s == wanted)
        {
            let _ = self.line.call(MULTI_PLATFORM, 3, vec![host, way, 0])?;
            let now = self.line.call_in(AFTER, MULTI_PLATFORM, 0, vec![0; 3])?;
            // Still with the same computer.
            value = now.and_then(|p| {
                let same = byte(&p, 5) == host;
                same.then(|| byte(&p, 6))
                    .ok_or(ReadError::NotReported)
                    .and_then(of)
            });
        }
        push(out, offer, value.map(InputSetting::KeySystem));
        Ok(())
    }

    fn crown(&self, out: &mut Settings) -> Walk<()> {
        if !self.line.has(CROWN)? {
            return Ok(());
        }
        // Whether a program gets its turns, then 1 for smoothly and 2 for steps.
        let read = |p: Vec<u8>| match byte(&p, 1) {
            1 => Ok(true),
            2 => Ok(false),
            other => Err(ReadError::InvalidValue {
                what: "mode of the crown",
                raw: other.into(),
            }),
        };
        let offer = offer(InputField::CrownSmooth, Limits::Fixed);
        let mut value = self.line.call(CROWN, 1, vec![0; 3])?.and_then(read);
        if value.is_ok()
            && let Some(InputSetting::CrownSmooth(smooth)) = self.wanted_of(&offer)
        {
            let mode = if *smooth { 1 } else { 2 };
            let _ = self.line.call(CROWN, 2, vec![0, mode, 0])?;
            let now = self.line.call_in(AFTER, CROWN, 1, vec![0; 3])?;
            value = now.and_then(read);
        }
        push(out, offer, value.map(InputSetting::CrownSmooth));
        Ok(())
    }

    fn haptics(&self, out: &mut Settings) -> Walk<()> {
        if !self.line.has(HAPTICS)? {
            return Ok(());
        }
        // Whether it shakes and whether it saves the battery with it, then how strongly.
        let read = |p: &[u8]| {
            let known = first(p) & !SHAKES == 0 && byte(p, 1) <= 100;
            known.then(|| (first(p), byte(p, 1)))
        };
        let shown = |(flags, strength): (u8, u8)| if flags & SHAKING == 0 { 0 } else { strength };
        let now = self.line.call(HAPTICS, 1, vec![0; 3])?;
        let Ok(Some((flags, strength))) = now.map(|p| read(&p)) else {
            return Ok(());
        };
        let offer = offer(InputField::Haptics, Limits::Choices(STRENGTHS.to_vec()));
        let mut value = Ok(shown((flags, strength)));
        if let Some(InputSetting::Haptics(wanted)) = self.wanted_of(&offer) {
            // Off, it keeps its strength.
            let params = match wanted {
                0 => vec![flags & !SHAKING, strength, 0],
                wanted => vec![flags | SHAKING, *wanted, 0],
            };
            let _ = self.line.call(HAPTICS, 2, params)?;
            let now = self.line.call_in(AFTER, HAPTICS, 1, vec![0; 3])?;
            value = now.and_then(|p| read(&p).map(shown).ok_or(ReadError::NotReported));
        }
        push(out, offer, value.map(InputSetting::Haptics));
        Ok(())
    }
}
