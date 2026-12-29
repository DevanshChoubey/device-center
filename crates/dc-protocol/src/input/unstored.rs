//! Which changes a device is known **not** to store, so that a game or the program in front may make them again and again without
//! wearing its memory, and what may be sent for them.
//!
//! "Nobody showed that it is there after unplugging" is something else, and is not enough: the light of a VIA keyboard up to version
//! 10 was such a case, and each change of it was written down with `09`. So every entry here says why its write is not stored: the
//! maker's own text, a real device that was seen to forget it, or two separate projects. A test fails without that.
//!
//! [`change`] makes such a change. Whatever conversation it has, only reports in the form that is not stored get through
//! ([`super::Frame::keeps_nothing`]): one in the stored form ends it before it goes out.

use dc_core::ReadError;
use dc_core::input::{InputField, InputSetting, Unstored};

use super::settings::{Dialog, Settings};
use super::{Exchange, Family, Model, corsair, logitech, razer, steelseries, unread, via};

/// Why a change was taken back that the device was not to store.
pub const MOVED: &str =
    "the device stored the change, which it was not to do; the old value was set again";

/// Why it is known that a write is not stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// The maker's own text or published source says so ([`crate::sources::official`]).
    Official(&'static str),
    /// A real device had the old value again after it was without power, or its stored value was seen to stay as it was.
    Seen(&'static str),
    /// Two separate projects say so.
    Separate([&'static str; 2]),
}

/// A kind of setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The resolution now.
    Dpi,
    /// The DPI stages.
    Stages,
    /// How often it reports.
    Rate,
    /// Effect and colour of any light.
    Light,
    /// Brightness of any light.
    Brightness,
}

impl Part {
    fn of(field: InputField) -> Option<Self> {
        match field {
            InputField::Dpi => Some(Self::Dpi),
            InputField::DpiStages => Some(Self::Stages),
            InputField::PollingRate => Some(Self::Rate),
            InputField::Light(_) => Some(Self::Light),
            InputField::Brightness(_) => Some(Self::Brightness),
            InputField::StageColours
            | InputField::DpiShift
            | InputField::DpiStart
            | InputField::LiftOff
            | InputField::LitFor(_)
            | InputField::SleepAfter
            | InputField::Sleep(_)
            | InputField::StraightLines
            | InputField::MotionSync
            | InputField::RippleControl
            | InputField::SensorAngle
            | InputField::SensorMode
            | InputField::ArrowSwap
            | InputField::Layers
            | InputField::KeySystem
            | InputField::LayoutOptions
            | InputField::Debounce
            | InputField::Wheel
            | InputField::WheelAcceleration
            | InputField::SmartReel
            | InputField::Haptics
            | InputField::WheelForce
            | InputField::WheelRelease
            | InputField::WheelStage
            | InputField::KeyLight
            | InputField::ScrollReversed
            | InputField::KeysLit
            | InputField::KeyOff(_)
            | InputField::PerformanceMode
            | InputField::ThumbWheelReversed
            | InputField::Rotation
            | InputField::DynamicSensitivity
            | InputField::SensitivityCurve
            | InputField::ReceiverLamp
            | InputField::ReceiverLamps
            | InputField::ScreenBrightness
            | InputField::More(_)
            | InputField::CrownSmooth
            | InputField::PointerSpeed
            | InputField::RapidAllTheWay
            | InputField::FnKeysFirst
            | InputField::Profile
            | InputField::OnboardProfiles => None,
        }
    }
}

/// What some models do not store.
#[derive(Debug, Clone, Copy)]
pub struct Entry {
    /// Their family.
    pub family: Family,
    /// Their product ids; empty for every one of the family.
    pub products: &'static [u16],
    /// Which settings.
    pub parts: &'static [Part],
    /// Why that is known.
    pub why: Why,
    /// The ones on which somebody is known to have made such a change.
    pub tried: &'static [u16],
}

const OPENSNEK: &str = "https://github.com/gh123man/OpenSnek/blob/9fc182bc7f5953020f9377523cdb5b2385e5149e/docs/protocol/USB_PROTOCOL.md#L354-L359";
const OPENRAZER: &str = "https://github.com/openrazer/openrazer/blob/d2ef6275b0a4b8accc30df10993dd0c2ed7f26dd/driver/razermouse_driver.c#L2584-L2601";
const LIGHTS: &[Part] = &[Part::Light, Part::Brightness];

/// Every entry. What a Logitech device does not store it says itself, or its feature does (`logitech/dialog.rs`).
///
/// Razer: the first argument of these commands is the profile, and 0 is what the mouse does now. A cable and a receiver reach the
/// same mouse: the receiver hands the report over as it is, and the profiles and what is done now are in the mouse. So what was
/// seen by the receiver of a V3 Pro (00AB) and by the cable of a 35K (00CC) counts for the other way to the same mouse; both ways
/// are one entry in every source of these commands, `OpenRazer` among them. And after each change the stored value is asked for
/// (`razer/for_now.rs`): if it moved, the change is taken back.
pub static UNSTORED: &[Entry] = &[
    Entry {
        // Basilisk V3.
        family: Family::Razer,
        products: &[0x0099],
        parts: &[Part::Dpi, Part::Light, Part::Brightness],
        // After the mouse was unplugged the brightness was the stored one again; the others are kept the same way.
        why: Why::Separate([
            "https://github.com/tactical-snacks/razbaswin/blob/5dd29a1c7670d54b4e085d32b8baef0361dae545/docs/PROTOCOL.md#L21-L54",
            "https://github.com/geezmolycos/razerqdhid/blob/4363a8836ab970c712fa8f2a9dd530a7e7bc5011/docs/cmd_basic-en.md#L94",
        ]),
        tried: &[0x0099],
    },
    Entry {
        // Basilisk V3 Pro: cable, receiver. The stored profile stayed as it was.
        family: Family::Razer,
        products: &[0x00AA, 0x00AB],
        parts: LIGHTS,
        why: Why::Seen(
            "https://github.com/bhattyash32/razer-basilisk-v3-pro/blob/67d6a782da7b04595ab6a6d45d13b4c7d1e851140cb8834dca8e7ade2dea8ff4/probe/PHASE3.md#L392-L399",
        ),
        tried: &[0x00AB],
    },
    Entry {
        family: Family::Razer,
        products: &[0x00AA, 0x00AB],
        parts: &[Part::Dpi],
        why: Why::Separate([
            OPENRAZER,
            "https://github.com/justinthevoid/uncoil/blob/18c6b69f1e46fe281d4c2f76e9995895bb795ba4/docs/PROTOCOL.md#L100",
        ]),
        tried: &[],
    },
    Entry {
        // Basilisk V3 35K. Of its lights only the reading was seen.
        family: Family::Razer,
        products: &[0x00CB],
        parts: &[Part::Dpi],
        why: Why::Seen(OPENSNEK),
        tried: &[0x00CB],
    },
    Entry {
        // Basilisk V3 Pro 35K: cable, receiver.
        family: Family::Razer,
        products: &[0x00CC, 0x00CD],
        parts: &[Part::Dpi, Part::Light, Part::Brightness],
        why: Why::Seen(
            "https://github.com/cemozkeser/rz3/blob/0d5ef35c30b68511a19b38b5d1b988039e28e13c/docs/PROTOCOL.md#L354-L463",
        ),
        tried: &[0x00CC],
    },
    Entry {
        // The firmware changes the light in its working memory, whichever version of VIA it speaks; only `09` writes it down.
        family: Family::Via,
        products: &[],
        parts: LIGHTS,
        why: Why::Official(
            "https://github.com/qmk/qmk_firmware/blob/6edd6171afbf32db7149817868f47aadf6259ebe/quantum/via.c#L508-L825",
        ),
        tried: &[],
    },
    Entry {
        // Rival 3 Gen 2: back at 1000 Hz after it was unplugged.
        family: Family::SteelSeries,
        products: &[0x1870],
        parts: &[Part::Rate],
        why: Why::Seen(
            "https://github.com/Ven0m0/steelseriesgg-rs/blob/7805ec17f911b06b0678297fd59865fbbf68b896/.claude/rules/experimental-protocol.md#L88",
        ),
        tried: &[0x1870],
    },
    Entry {
        // Aerox 9 Wireless by its receiver: back at 1000 Hz after it was switched off. By cable the command is another one.
        family: Family::SteelSeries,
        products: &[0x1858],
        parts: &[Part::Rate],
        why: Why::Seen(
            "https://github.com/galdorork/ratcommander-linux/blob/2879347435dcfd16ffa63a37002afc7d0a9fc9b3/docs/HARDWARE-RESULTS.md#L43",
        ),
        tried: &[0x1858],
    },
    Entry {
        // Apex 3 TKL: its author's own one loses its light when it is unplugged.
        family: Family::SteelSeries,
        products: &[0x1622],
        parts: &[Part::Brightness],
        why: Why::Seen(
            "https://github.com/hex-dump/perihub/blob/b8d47ad7ea0039e21ac43eda7b99e9fbeb8206ed/crates/perihub-core/src/apex/mod.rs#L218-L230",
        ),
        tried: &[0x1622],
    },
    Entry {
        // Nightsword RGB: the stages were the stored ones again after it was unplugged. Of the Ironclaw nobody says it.
        family: Family::CorsairNxp,
        products: &[0x1B5C],
        parts: &[Part::Stages],
        why: Why::Seen(
            "https://github.com/OpenMouse-Project/mouse-protocol/blob/da38edb512abda0cabde626f6f60c0aab914e8ae/captures/corsair-nightsword/PROTOCOL.md#L46",
        ),
        tried: &[0x1B5C],
    },
];

fn listed(model: &Model, field: InputField) -> Option<&'static Entry> {
    let part = Part::of(field)?;
    UNSTORED.iter().find(|e| {
        e.family == model.family
            && (e.products.is_empty() || e.products.contains(&model.product))
            && e.parts.contains(&part)
    })
}

/// Whether somebody is known to have changed `field` of this model so that it was not stored.
#[must_use]
pub fn was_tried(model: &Model, field: InputField) -> bool {
    listed(model, field).is_some_and(|e| e.tried.contains(&model.product))
}

/// The settings of a device of `model` that can be changed without being stored, by what [`super::settings::read`] learned of it.
#[must_use]
pub fn of(model: &Model, known: &Settings) -> Vec<(InputField, Unstored)> {
    let open = known.offers.iter().filter(|o| o.read_only.is_none());
    open.filter_map(|o| {
        let own = known.unstored.iter().find(|(f, _)| *f == o.field);
        let own = own.map(|(_, how)| *how);
        let how = own.or_else(|| listed(model, o.field).map(|_| Unstored::Any))?;
        Some((o.field, how))
    })
    .collect()
}

/// Whether `setting` can be made so: one of the steps in the device where only those can be chosen.
#[must_use]
pub fn takes(model: &Model, known: &Settings, setting: &InputSetting) -> bool {
    let field = setting.field();
    let how = of(model, known).into_iter().find(|(f, _)| *f == field);
    match how {
        Some((_, Unstored::Any)) => true,
        Some((_, Unstored::Steps)) => known.values.iter().any(|(_, value)| {
            matches!((value, setting), (Ok(InputSetting::DpiStages(all)), InputSetting::Dpi(dpi)) if all.stages.contains(dpi))
        }),
        None => false,
    }
}

/// Changes `setting` of the device in `slot` of `model` until it loses power. `known` is what was read of it a moment ago. `None`
/// when that is not known to be possible: then nothing is sent.
#[must_use]
pub fn change(
    model: &'static Model,
    slot: u8,
    known: &Settings,
    setting: &InputSetting,
) -> Option<Box<dyn Dialog>> {
    if !known.offers.iter().any(|o| o.takes(setting)) || !takes(model, known, setting) {
        return None;
    }
    let inner = match model.family {
        Family::Razer => razer::for_now::change(model, setting)?,
        Family::Via => Box::new(via::light::Change::new(known, setting)?.for_now()),
        Family::Logitech => logitech::dialog::change_for_now(model, slot, setting)?,
        Family::SteelSeries => steelseries::settings::change(model, setting)?,
        Family::CorsairNxp => corsair::nxp::change(model, known, setting)?,
        Family::RongYuan
        | Family::Corsair
        | Family::Atk
        | Family::Mchose
        | Family::Asus
        | Family::Lamzu
        | Family::Rapoo
        | Family::Ninjutso
        | Family::Glorious
        | Family::Aula
        | Family::Wooting
        | Family::MchoseHe => {
            return None;
        }
    };
    Some(checked(inner))
}

/// `inner`, which ends before anything goes out that a device would store.
pub(super) fn checked(inner: Box<dyn Dialog>) -> Box<dyn Dialog> {
    Box::new(Checked { inner, over: false })
}

/// A conversation in which nothing in a stored form goes out, whatever is wrong with it.
struct Checked {
    inner: Box<dyn Dialog>,
    over: bool,
}

impl Dialog for Checked {
    fn next(&mut self) -> Option<Exchange> {
        if self.over {
            return None;
        }
        let next = self.inner.next()?;
        self.over = next.frame.as_ref().is_some_and(|f| !f.keeps_nothing());
        (!self.over).then_some(next)
    }

    fn answer(&mut self, report: &[u8]) {
        self.inner.answer(report);
    }

    fn settings(&self) -> Settings {
        let mut said = self.inner.settings();
        if self.over {
            // Nobody knows what it has now.
            for (_, value) in &mut said.values {
                *value = Err(ReadError::NotReadYet);
            }
        }
        said
    }

    fn taken_as(&self) -> Option<InputSetting> {
        self.inner.taken_as().filter(|_| !self.over)
    }
}

/// Whether the change `command` with these bytes is in the form that the family does not store. [`super::Frame::keeps_nothing`].
pub(super) fn is_not_stored(family: Family, command: u16, bytes: &[u8]) -> bool {
    match family {
        Family::Razer => razer::for_now::is_live(bytes),
        // `07` changes the light; `09` keeps it, and `05` a key.
        Family::Via => command >> 8 == 0x07,
        Family::Logitech => logitech::is_not_stored(command, bytes),
        // The commands that save are on the lists of what no question reads back. The settings that a device stores all the same
        // are not in [`UNSTORED`].
        Family::SteelSeries | Family::CorsairNxp => {
            let mut saves = unread::sent(family).iter();
            saves.all(|s| s.command != command)
        }
        Family::RongYuan
        | Family::Corsair
        | Family::Atk
        | Family::Mchose
        | Family::Asus
        | Family::Lamzu
        | Family::Rapoo
        | Family::Ninjutso
        | Family::Glorious
        | Family::Aula
        | Family::Wooting
        | Family::MchoseHe => false,
    }
}

/// The report of a change of a Razer mouse that is not stored ([`super::Frame::razer_for_now`]).
pub(super) fn razer_command(product: u16, bytes: &[u8]) -> Option<u16> {
    let (command, part) = razer::for_now::live_command(bytes)?;
    let mut entries = UNSTORED.iter().filter(|e| e.family == Family::Razer);
    entries
        .any(|e| e.products.contains(&product) && e.parts.contains(&part))
        .then_some(command)
}

#[cfg(test)]
mod tests;
