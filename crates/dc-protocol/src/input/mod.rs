//! Mice and keyboards on USB, by their cable or their own receiver, and some on Bluetooth: which ones are known,
//! and what they are asked. What changes a device is in [`settings`] and [`keys`].
//!
//! Every family is asked the same way: a report goes out, the device takes a moment, and its answer is read
//! ([`Channel`]). A [`Conversation`] says what to send next and reads the answers; it
//! does no I/O. Every report it sends is a [`Frame`], which only [`guard`] makes.
//!
//! Which models, and from which sources: `docs/input-id-audit.md`.

use std::borrow::Cow;
use std::time::Duration;

use crate::headsets::descriptor::Descriptor;

pub mod asus;
pub mod atk;
pub mod aula;
pub mod corsair;
pub mod extras;
pub mod fetched;
pub mod glorious;
pub mod guard;
pub mod keys;
pub mod lamzu;
pub mod logitech;
pub mod macros;
pub mod mchose;
pub mod mchose_he;
pub mod ninjutso;
pub mod rapoo;
pub mod razer;
pub mod rongyuan;
pub mod screen;
pub mod settings;
pub mod steelseries;
pub mod trial;
pub mod unread;
pub mod unstored;
pub mod via;
pub mod wooting;

pub use guard::Frame;

/// What kind of device it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// A mouse.
    Mouse,
    /// A keyboard.
    Keyboard,
    /// Something else, or not known: a receiver that may carry either, a presenter.
    Other,
}

/// How a device is talked to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// Razer's 90-byte report ([`razer`]).
    Razer,
    /// Keyboards and mice on `RongYuan` hardware: `MonsGeek`, Akko and others ([`rongyuan`]).
    RongYuan,
    /// Logitech's HID++ 2.0 ([`logitech`]).
    Logitech,
    /// `SteelSeries` mice and keyboards ([`steelseries`]).
    SteelSeries,
    /// Corsair's Bragi protocol ([`corsair`]).
    Corsair,
    /// Corsair's older wired mice ([`corsair::nxp`]).
    CorsairNxp,
    /// Keyboards that speak VIA ([`via`]). They have no USB ids of their own: [`recognise`].
    Via,
    /// ATK, VXE and VGN wireless mice ([`atk`]).
    Atk,
    /// MCHOSE mice ([`mchose`]).
    Mchose,
    /// ASUS ROG and TUF mice ([`asus`]).
    Asus,
    /// Rapoo mice ([`rapoo`]).
    Rapoo,
    /// Ninjutso mice ([`ninjutso`]).
    Ninjutso,
    /// The newer wireless mice of Glorious ([`glorious`]).
    Glorious,
    /// AULA mice ([`aula`]).
    Aula,
    /// Lamzu mice from the Maya X on, and `WLmouse` mice ([`lamzu`]).
    Lamzu,
    /// Wooting keyboards with the ARM firmware ([`wooting`]).
    Wooting,
    /// MCHOSE magnetic keyboards of the Ace 68 and Mix 87 series ([`mchose_he`]).
    MchoseHe,
}

/// How it is connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plug {
    /// Its own cable.
    Cable,
    /// Its wireless receiver.
    Receiver,
    /// Bluetooth Low Energy, without a receiver. Its ids are then the ones it has there, not those of its cable.
    Bluetooth,
}

/// How reports go to a device and back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    /// Feature reports without number, of this length. A [`Frame`] and an answer have no number either.
    Feature(usize),
    /// Output reports; the answers are input reports. A [`Frame`] and an answer start with the report's number,
    /// which is 0 on an interface that numbers no reports. Only for a collection of the maker's own usage page
    /// (FF00 and up): what is typed or moved is never read.
    Interrupt {
        /// The reports the interface must take: number, and length without it.
        reports: &'static [(u8, usize)],
        /// The longest wait for an answer. Without one the conversation gets an empty answer.
        limit: Duration,
    },
    /// Two kinds beside each other: feature reports, which are asked and answered as with [`Channel::Feature`], and
    /// output reports, which get no answer. No input report is read. Only for an interface whose every collection
    /// is the maker's own.
    Both {
        /// The length of the feature report. Its [`Frame`] and answer have no number.
        feature: usize,
        /// The length of the output report without its number, 0, with which its [`Frame`] starts. With the number
        /// it must differ from `feature`: that is how the two are told apart.
        output: usize,
    },
    /// Numbered feature reports: number, and length without it. A [`Frame`] and an answer start with the number. The
    /// answer is read with the number of the report that was last sent.
    Numbered(&'static [(u8, usize)]),
    /// Short numbered feature reports for questions, and numbered output reports for changes; the answers are input reports. A [`Frame`] and an answer
    /// start with the number. Only for a collection of the maker's own usage page, as with [`Channel::Interrupt`].
    Commands {
        /// The length of the feature report with its number, 0 where there is none. No output report is as long.
        feature: usize,
        /// The output and input reports: number, and length without it.
        reports: &'static [(u8, usize)],
        /// The longest wait for an answer. Without one the conversation gets an empty answer.
        limit: Duration,
    },
    /// Output reports. The answer is fetched as the input report of the same number, and nothing else that the interface sends is
    /// read. A [`Frame`] and an answer start with the number. An answer is empty when the device did not take the question.
    Fetched {
        /// Its number, and its length without it.
        report: (u8, usize),
        /// When what is fetched is the answer.
        how: fetched::Fetching,
    },
}

/// The kinds of report that are sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportKind {
    /// A feature report, sent without a number.
    Feature,
    /// An output report, which starts with its number.
    Output,
}

impl Channel {
    /// Which report of this channel `bytes` are, exactly as long as the device wants it; `None` when they are none.
    #[must_use]
    pub fn kind_of(self, bytes: &[u8]) -> Option<ReportKind> {
        let output = |number: u8, length: usize| {
            bytes.first() == Some(&number) && Some(bytes.len()) == length.checked_add(1)
        };
        let (feature, output) = match self {
            Self::Numbered(reports) => (reports.iter().any(|r| output(r.0, r.1)), false),
            Self::Feature(length) => (bytes.len() == length, false),
            Self::Interrupt { reports, .. } => (false, reports.iter().any(|r| output(r.0, r.1))),
            Self::Fetched { report, .. } => (false, output(report.0, report.1)),
            Self::Both {
                feature,
                output: length,
            } => (bytes.len() == feature, output(0, length)),
            Self::Commands {
                feature, reports, ..
            } => (
                feature > 0 && bytes.len() == feature && bytes.first() == Some(&1),
                reports.iter().any(|r| output(r.0, r.1)),
            ),
        };
        match (feature, output) {
            (true, false) => Some(ReportKind::Feature),
            (false, true) => Some(ReportKind::Output),
            (true, true) | (false, false) => None,
        }
    }
}

/// Instead of the number of an interface: the usage page and usage alone say which one it is.
pub const ANY_INTERFACE: u8 = u8::MAX;

/// What is plugged in: a device, or the receiver of one.
#[derive(Debug, PartialEq, Eq)]
pub struct Model {
    /// USB vendor id, which a device on Bluetooth has too.
    pub vendor: u16,
    /// USB product id, or the one it has on Bluetooth.
    pub product: u16,
    /// The maker.
    pub maker: &'static str,
    /// The model name. For a receiver many models share, what is known of all of them; a
    /// [`Found::name`] is then more exact.
    pub name: &'static str,
    /// What kind of device it is.
    pub kind: Kind,
    /// Its cable, its receiver or Bluetooth.
    pub plug: Plug,
    /// How it is talked to.
    pub family: Family,
    /// The USB interface that is opened. No other is. 0 for one on Bluetooth, which has none; [`ANY_INTERFACE`] where
    /// it differs between devices of the family.
    pub interface: u8,
    /// The usage page and usage a top-level collection of that interface must have.
    pub usage: (u16, u16),
    /// How reports go to it and back.
    pub channel: Channel,
    /// What its family needs to know about it: Razer, the transaction id.
    pub variant: u8,
    /// Whether it can say if it charges. If not, it is not asked.
    pub charging: bool,
    /// How long it needs before its answer can be read.
    pub wait: Duration,
}

impl Model {
    /// Whether interface `number` can be the one that is opened. What it must have is in [`Self::usage`].
    #[must_use]
    pub fn is_on(&self, number: u8) -> bool {
        self.interface == ANY_INTERFACE || self.interface == number
    }
}

/// The next thing to do on the open interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exchange {
    /// What to send first; `None` to only read the answer again.
    pub frame: Option<Frame>,
    /// How long to wait after sending, before reading.
    pub wait: Duration,
    /// Whether an answer is read. It then goes to [`Conversation::answer`].
    pub read: bool,
}

/// Whether the device itself is there. A receiver answers for a device that is off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    /// It answered.
    On,
    /// Its receiver says that it is asleep, switched off or out of reach.
    Off,
    /// Nothing usable came.
    NoAnswer,
}

/// One device, as the conversation left it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Tells apart the devices of one receiver; 0 when there is only one.
    pub slot: u8,
    /// What kind of device it is.
    pub kind: Kind,
    /// Its own name, when it said which model it is.
    pub name: Option<Cow<'static, str>>,
    /// Whether it is there.
    pub presence: Presence,
    /// Its battery in percent; `None` when it reported none. Never 0 for "not known" (rule A1).
    pub percent: Option<u8>,
    /// Whether it charges; `None` when it does not say.
    pub charging: Option<bool>,
}

/// Asks one device for its battery.
pub trait Conversation: Send {
    /// What to do next; `None` when it is over. It ends by itself after a bounded number of exchanges.
    fn next(&mut self) -> Option<Exchange>;

    /// The answer of the last exchange, without the report's number.
    fn answer(&mut self, report: &[u8]);

    /// What was learned.
    fn found(&self) -> Vec<Found>;

    /// The slots that gave no answer or were not asked, and are not in [`Self::found`]: whether a device is
    /// there is not known.
    fn unheard(&self) -> Vec<u8> {
        Vec::new()
    }
}

/// Every device and receiver that is known.
pub fn models() -> impl Iterator<Item = &'static Model> {
    razer::mice::MODELS
        .iter()
        .chain(razer::keyboards::MODELS)
        .chain(razer::wired::MODELS)
        .chain(rongyuan::MODELS)
        .chain(logitech::MODELS)
        .chain(steelseries::MODELS)
        .chain(corsair::MODELS)
        .chain(corsair::nxp::MODELS)
        .chain(atk::MODELS)
        .chain(mchose::MODELS)
        .chain(asus::MODELS)
        .chain(rapoo::MODELS)
        .chain(ninjutso::MODELS)
        .chain(glorious::MODELS)
        .chain(aula::MODELS)
        .chain(lamzu::models())
        .chain(wooting::MODELS)
        .chain(mchose_he::MODELS)
}

/// The known device or receiver with these USB ids.
#[must_use]
pub fn find(vendor: u16, product: u16) -> Option<&'static Model> {
    models().find(|m| (m.vendor, m.product) == (vendor, product))
}

/// Why the battery of `model` cannot be read this way; `None` when it can.
#[must_use]
pub fn no_battery(model: &Model) -> Option<&'static str> {
    match (model.family, model.plug) {
        (Family::RongYuan, Plug::Cable) => Some(rongyuan::NO_BATTERY_BY_CABLE),
        (Family::Corsair, Plug::Cable) => Some(corsair::cable::NO_BATTERY),
        (Family::RongYuan | Family::Corsair, Plug::Receiver | Plug::Bluetooth)
        | (
            Family::Razer
            | Family::Logitech
            | Family::SteelSeries
            | Family::CorsairNxp
            | Family::Via
            | Family::Atk
            | Family::Mchose
            | Family::Asus
            | Family::Lamzu
            | Family::Rapoo
            | Family::Ninjutso
            | Family::Glorious
            | Family::Aula
            | Family::Wooting
            | Family::MchoseHe,
            _,
        ) => None,
    }
}

/// Whether `model` has a battery. One without is only asked whether it is there; it is listed for its settings.
#[must_use]
pub fn has_battery(model: &Model) -> bool {
    match model.family {
        Family::Razer => razer::has_battery(model),
        Family::Via | Family::CorsairNxp | Family::Wooting | Family::MchoseHe => false,
        Family::SteelSeries => steelseries::has_battery(model),
        Family::Asus => asus::has_battery(model),
        Family::Logitech => logitech::has_battery(model),
        Family::RongYuan
        | Family::Corsair
        | Family::Atk
        | Family::Mchose
        | Family::Rapoo
        | Family::Ninjutso
        | Family::Glorious
        | Family::Aula
        | Family::Lamzu => true,
    }
}

/// What a device whose USB ids [`find`] does not know may be, by the report descriptor of one of its interfaces.
/// `ids` are there to say what it is not: some use the same descriptor for something else.
/// Only its answers show that it is: until a [`Found`] says [`Presence::On`], it is a device like any other.
#[must_use]
pub fn recognise(ids: (u16, u16), descriptor: &Descriptor) -> Option<&'static Model> {
    via::recognise(ids, descriptor).then_some(&via::MODEL)
}

/// Whether the interface of `model` that would be opened also sends the keys that its buttons press, or it is not known
/// that it does not. Where the system hands over everything an interface sends, the app does not open such a one: what is typed
/// is never read by it.
#[must_use]
pub fn sends_keys_too(model: &Model) -> bool {
    match model.family {
        Family::Atk => atk::is_shared(model),
        Family::Mchose => mchose::keys_not_known(model),
        Family::SteelSeries => steelseries::keys_not_known(model),
        Family::Corsair => corsair::cable::is(model),
        Family::Asus => asus::carries_a_keyboard(model),
        Family::Rapoo | Family::Ninjutso | Family::Aula => true,
        Family::Razer
        | Family::Glorious
        | Family::RongYuan
        | Family::Logitech
        | Family::CorsairNxp
        | Family::Via
        | Family::Lamzu
        | Family::Wooting
        | Family::MchoseHe => false,
    }
}

/// Whether on Linux the helper program asks `model`, because it [`sends_keys_too`]. It speaks feature reports, and
/// output and input reports with a number, and takes no receiver of which nothing shows that it is a mouse's own.
#[must_use]
pub fn through_helper(model: &Model) -> bool {
    match model.family {
        Family::Atk => atk::is_shared(model),
        Family::Mchose => mchose::through_helper(model),
        Family::Asus => asus::carries_a_keyboard(model),
        Family::Rapoo | Family::Ninjutso | Family::Aula => true,
        Family::Razer
        | Family::Glorious
        | Family::RongYuan
        | Family::Logitech
        | Family::SteelSeries
        | Family::Corsair
        | Family::CorsairNxp
        | Family::Via
        | Family::Lamzu
        | Family::Wooting
        | Family::MchoseHe => false,
    }
}

/// Whether `model` is a receiver that can carry a keyboard beside the mouse, on the interface that is asked.
#[must_use]
pub fn carries_a_keyboard(model: &Model) -> bool {
    model.family == Family::Asus && asus::carries_a_keyboard(model)
}

/// Whether an input report of `model` with this number is overwritten and dropped before anything looks at it.
#[must_use]
pub fn is_left_unread(model: &Model, number: u8) -> bool {
    model.family == Family::Asus && asus::is_left_unread(model, number)
}

/// Of one that [`sends_keys_too`]: whether that is only not known. Then its descriptor says it, on a system that shows it
/// before the interface is opened.
#[must_use]
pub fn keys_not_known(model: &Model) -> bool {
    match model.family {
        Family::Mchose => mchose::keys_not_known(model),
        Family::SteelSeries => steelseries::keys_not_known(model),
        Family::Corsair => corsair::cable::is(model),
        Family::Asus => asus::carries_a_keyboard(model),
        Family::Rapoo => rapoo::keys_not_known(model),
        // No source lists every collection of the interface.
        Family::Ninjutso => true,
        Family::Atk
        | Family::Glorious
        | Family::Aula
        | Family::Razer
        | Family::RongYuan
        | Family::Logitech
        | Family::CorsairNxp
        | Family::Via
        | Family::Lamzu
        | Family::Wooting
        | Family::MchoseHe => false,
    }
}

/// Whether nothing is asked of `model` to see that it is there, so that it is not opened for that either. Every program that has such a keyboard open can
/// get what another one asked it: how deep each key is. Nor is there a question that the older mice of `SteelSeries` with a cable answer.
#[must_use]
pub fn opened_only_for_settings(model: &Model) -> bool {
    match model.family {
        Family::Wooting | Family::MchoseHe => true,
        Family::SteelSeries => steelseries::is_silent(model),
        Family::Razer
        | Family::RongYuan
        | Family::Logitech
        | Family::Corsair
        | Family::CorsairNxp
        | Family::Atk
        | Family::Via
        | Family::Asus
        | Family::Rapoo
        | Family::Ninjutso
        | Family::Glorious
        | Family::Aula
        | Family::Lamzu
        | Family::Mchose => false,
    }
}

/// Whether every program that may open the interface with the settings of `model` can ask there how deep each key is now, and so see what is typed. Device
/// Center never asks that. Where a source names the command: [`Family::Wooting`] `49` and `4A`, [`Family::MchoseHe`] the debug mode, Razer `02/9C`,
/// `RongYuan` `E5` with table FE, the Apex Pro of `SteelSeries` `D7`, `F3 50` or `A2`. The keyboards of VIA have words of their own in the app.
#[must_use]
pub fn tells_how_deep(model: &Model) -> bool {
    match model.family {
        Family::Wooting | Family::MchoseHe => true,
        Family::Razer => razer::hall::is(model),
        Family::RongYuan => model.kind == Kind::Keyboard,
        Family::SteelSeries => steelseries::is_magnetic(model),
        Family::Logitech
        | Family::Corsair
        | Family::CorsairNxp
        | Family::Atk
        | Family::Via
        | Family::Asus
        | Family::Lamzu
        | Family::Rapoo
        | Family::Ninjutso
        | Family::Glorious
        | Family::Aula
        | Family::Mchose => false,
    }
}

/// Whether no source shows what else the interface with the settings of this keyboard sends, so that no rule for Linux comes along for it. The person can
/// install one once its descriptor shows that nothing else is there.
#[must_use]
pub fn interface_not_shown(model: &Model) -> bool {
    model.family == Family::Razer && razer::interface_not_shown(model.product)
}

/// Whether the rules for Linux that come with Device Center may have `model`: not one whose [`interface_not_shown`], and not one that [`tells_how_deep`] its keys are, unless a release opened it before
/// that was known. Taking those away again would break what works, and is for the owner to decide (2026-12-27).
#[must_use]
pub fn rule_comes_along(model: &Model) -> bool {
    let released = match model.family {
        Family::Razer => razer::hall::rule_was_released(model),
        Family::SteelSeries => steelseries::rule_was_released(model),
        Family::RongYuan => true,
        Family::Wooting
        | Family::MchoseHe
        | Family::Logitech
        | Family::Corsair
        | Family::CorsairNxp
        | Family::Atk
        | Family::Via
        | Family::Asus
        | Family::Lamzu
        | Family::Rapoo
        | Family::Ninjutso
        | Family::Glorious
        | Family::Aula
        | Family::Mchose => false,
    };
    released || !(tells_how_deep(model) || interface_not_shown(model))
}

/// Starts asking `model` which devices it has, for one whose battery the system already reads. A family whose
/// batteries the system never reads asks as [`ask`] does.
#[must_use]
pub fn ask_without_battery(model: &'static Model) -> Box<dyn Conversation> {
    match model.family {
        Family::Logitech => Box::new(logitech::Battery::without_battery(model)),
        Family::Atk => Box::new(atk::Battery::without_battery(model)),
        Family::Razer
        | Family::RongYuan
        | Family::SteelSeries
        | Family::Corsair
        | Family::CorsairNxp
        | Family::Via
        | Family::Mchose
        | Family::Asus
        | Family::Lamzu
        | Family::Rapoo
        | Family::Ninjutso
        | Family::Glorious
        | Family::Aula
        | Family::Wooting
        | Family::MchoseHe => ask(model),
    }
}

/// The colour of the light `model` shows while it uses `profile`, counted from 0. `None` when it has none, or its colours
/// are not known from two sources.
#[must_use]
pub fn profile_light(model: &Model, profile: u8) -> Option<&'static str> {
    match model.family {
        Family::Razer => razer::profile_light(model, profile.checked_add(1)?),
        Family::RongYuan
        | Family::Logitech
        | Family::SteelSeries
        | Family::Corsair
        | Family::CorsairNxp
        | Family::Via
        | Family::Atk
        | Family::Mchose
        | Family::Asus
        | Family::Lamzu
        | Family::Rapoo
        | Family::Ninjutso
        | Family::Glorious
        | Family::Aula
        | Family::Wooting
        | Family::MchoseHe => None,
    }
}

/// Starts asking `model` for its battery.
#[must_use]
pub fn ask(model: &'static Model) -> Box<dyn Conversation> {
    match model.family {
        Family::Razer => Box::new(razer::Battery::new(model)),
        Family::RongYuan => Box::new(rongyuan::Battery::new(model)),
        Family::Logitech => Box::new(logitech::Battery::new(model)),
        Family::SteelSeries => Box::new(steelseries::Battery::new(model)),
        Family::Corsair if corsair::cable::is(model) => Box::new(corsair::cable::Present::new()),
        Family::Corsair => Box::new(corsair::Battery::new(model)),
        Family::CorsairNxp => Box::new(corsair::nxp::Present::new(model)),
        Family::Via => Box::new(via::Battery::new()),
        Family::Atk => Box::new(atk::Battery::new(model)),
        Family::Mchose => Box::new(mchose::Battery::new(model)),
        Family::Asus => Box::new(asus::Battery::new(model)),
        Family::Lamzu => Box::new(lamzu::Battery::new(model)),
        Family::Rapoo => Box::new(rapoo::Battery::new(model)),
        Family::Ninjutso => Box::new(ninjutso::Battery::new(model)),
        Family::Glorious => Box::new(glorious::Battery::new(model)),
        Family::Aula => Box::new(aula::Battery::new(model)),
        Family::Wooting => Box::new(wooting::Battery),
        Family::MchoseHe => Box::new(mchose_he::Battery),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_entries_have_the_same_usb_ids() {
        let mut ids: Vec<_> = models().map(|m| (m.vendor, m.product)).collect();
        let all = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), all);
    }

    #[test]
    fn input_reports_are_read_only_from_a_makers_own_collection() {
        for model in models() {
            if let Channel::Interrupt { .. } | Channel::Both { .. } = model.channel {
                assert!(model.usage.0 >= 0xFF00, "{}", model.name);
            }
        }
    }

    #[test]
    fn the_two_kinds_of_one_device_cannot_be_mixed_up() {
        let both = Channel::Both {
            feature: 8,
            output: 4,
        };
        assert_eq!(both.kind_of(&[0; 8]), Some(ReportKind::Feature));
        assert_eq!(both.kind_of(&[0; 5]), Some(ReportKind::Output));
        for bytes in [&[1, 0, 0, 0, 0][..], &[0; 4], &[0; 9], &[]] {
            assert_eq!(both.kind_of(bytes), None);
        }
        // Were they equally long, nothing would be sent.
        let same = Channel::Both {
            feature: 5,
            output: 4,
        };
        assert_eq!(same.kind_of(&[0; 5]), None);
        for model in models() {
            if let Channel::Both { feature, output } = model.channel {
                assert_ne!(feature, output + 1, "{}", model.name);
            }
        }
    }

    #[test]
    fn every_model_is_asked_only_what_the_guard_allows_and_stops_without_an_answer() {
        for model in models() {
            let mut talk = ask(model);
            let mut exchanges = 0;
            while let Some(next) = talk.next() {
                exchanges += 1;
                assert!(exchanges < 100, "{} never ends", model.name);
                if let Some(frame) = next.frame {
                    assert!(guard::allowed(model.family, frame.bytes()));
                    assert!(
                        model.channel.kind_of(frame.bytes()).is_some(),
                        "{}",
                        model.name
                    );
                }
                if next.read {
                    talk.answer(&[0; 64]);
                }
            }
            for found in talk.found() {
                assert_eq!(found.percent, None, "{}", model.name);
            }
        }
    }
}
